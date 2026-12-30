# Hook points

This file describes the main entries in the [address table for build 17658549](https://github.com/AtmospheresDream/Nextural/blob/main/addr/17658549.tbl). Each entry is named by behaviour only. Addresses, calling conventions and verification bytes for each game build live in that build's address table, filled in from behaviour notes. Loader code refers to entries by id and never contains a game address.

## Kinds

| Kind | Meaning |
|-|-|
| `detour` | The loader redirects the game function's entry to its own handler. The handler may call the original through a trampoline. |
| `call` | The loader calls the game function. |
| `data` | The address of a game global the loader reads (or writes, where stated). |
| `field` | An offset inside a game structure. |
| `site` | The return address of a call that deals a hit. |
| `gd` | One gameplay value in [gamedata](gamedata.md). |
| `num` | One place the game uses a weapon, item or player value. |

## Address table format

One file per supported game build, `addr/<build>.tbl` in this repository. It is the only file in the repository that may contain game addresses. It is compiled into the loader at build time; the loader never reads tables from disk at run time.

Syntax follows the manifest rules (key and value lines, `#` comments) with one address per line.

```
format = 1
build = 2008
exe_sha256 = <64 hex>
hook = <id> <kind> <address> <convention> <arg bytes> <steal> <check len> <check sha256> [call <second id>]
field = <id> <offset> <type>
data = <id> <address> <type> <access> <check address> <check len> <check sha256>
gd = <section.key> <address> <type> <min> <max> <check address> <check len> <check sha256>
site = KIND[:REGISTER] ADDRESS...
num = <id> <here|cell|live> <type> <operand address> <factor> <addend> <check address> <check len> <check sha256>
```

- Add `call <second id>` to a hook when the loader also calls the same function by another name. Both names use the same convention and byte check. Each needs its own provenance row and counts towards the entry limit.
- `<convention>`: `cdecl`, `stdcall`, `thiscall`, `fastcall`, or `custom:<register map>` for functions that pass values in other registers. Custom conventions need a hand-written thunk in the loader, reviewed with the entry.
- `<steal>` (detours only): how many whole instructions' bytes, at least 5, the detour overwrites at the entry. The table author confirms these bytes hold no relative branch or call; if they do, the entry must move or the hook is not used.
- `<check len>` and `<check sha256>`: the loader hashes this many bytes at the address and compares before patching or calling. For `data`, `gd` and `num`, `<check address>` names the start of the code to check.
- `<type>`: `i32`, `u32`, `f32`, `f64`, `ptr`, `vec3f`, `u8`, `cstr<N>` (a fixed char buffer of N bytes), `gstr<N>` (the game's own 28-byte string object whose inline buffer holds N bytes; its layout is in the behaviour note and the loader reads it only through one reviewed accessor).
- `num` with `here` also accepts `i8`.
- `<access>`: `r` or `rw`.
- `site` names a hit by the return address of the call. Use one to eleven non-zero hexadecimal addresses per line. Each address may appear only once among the sites. `KIND` uses lower-case letters and underscores and may repeat. Give each kind a `site.KIND` provenance row. The optional register (`ebp`, `esi`, `edi` or `ebx`) holds an entity pointer.

Each entry has a provenance row in `addr/PROVENANCE.md`: id, behaviour note reference, author, reviewer, date. A row such as `gun_shotgun.*` covers all `num` entries in that section. An entry without a provenance row fails the build.

## Verification

Before taint, the loader verifies every entry of the table for the running build (overview.md "Start-up sequence"):

- The executable's SHA-256 must equal `exe_sha256`.
- Every `hook`, `data`, `gd` and `num` check hash must match.
- A failed entry is marked missing for the session and logged.

Detours are written with the page made writable for the patch only, then restored, and the instruction cache flushed. The loader installs detours on the main thread. It changes the class slots for hits only when a script listens for `damage` or `death`.

## Missing hooks

**Core hooks** must all verify, or the loader refuses modded mode and runs in menu-only mode with the message "This game build is not fully supported": `fs.open_read` (or every `fs.load_*` fallback), `save.path`, `map.load_begin`, `crt.malloc`, `crt.free`.

**Threads.** Most hooks run on the game's main thread, but not all: in build 17658549, `save.path` is also called on the game's screenshot worker threads, and `fs.open_read`, `fs.exists` and `ui.message` are also called from a script worker thread. Every detour handler for those ids must be thread-safe: it records whether it runs on the main thread (the thread that called `steamStart`), takes the loader's read lock around any lookup into loader state, never calls Luau or other main-thread-only code, and on a worker thread serves only data that was fixed before that thread could call it (the VFS index after start-up, the save prefix). Entries that the behaviour notes mark as multi-threaded carry the same rule.

**Menu verification.** Build 17658549 uses an immediate-mode menu. The loader verifies `menu.frame`, `menu.button`, `menu.open` and `menu.page` together. After the original main page draws, the loader calls `menu.button` while the menu is open on page zero. Missing menu support selects vanilla during startup.

Any other missing entry turns off the features that need it (column "Used by"), and the menu lists what is off. A mod that needs a missing feature still loads; the API calls that need it return their failure value or raise "not supported on this game build".

## Start-up and frame

| Id | Kind | Behaviour | Used by |
|-|-|-|-|
| `frame.tick` | detour | Runs once per game simulation step while a map is active. The loader needs the step length in seconds. | `tick` event, per-tick budgets, net polling, sync updates |
| `frame.menu_tick` | detour | Runs once per frame while a menu screen is shown and no map is active. | net polling in menus, MODS screens, start-up lock removal |
| `frame.hud_drawn` | detour | Runs after the game has drawn its HUD for a frame and before the frame is presented. 2D drawing is possible at this point. | `ui_draw` event, on-screen loader messages |

## Files and memory

| Id | Kind | Behaviour | Used by |
|-|-|-|-|
| `fs.open_read` | detour | The single place the game opens an asset by path and reads it into memory, for packed and loose files alike. The loader needs the requested path, and a way to return a whole-file buffer and its size instead of the game's own read. Buffers returned to the game are allocated with `crt.malloc` at size + 1 bytes with a trailing 0 byte, because some game readers scan for a terminator. | VFS, script filter (core) |
| `fs.load_image`, `fs.load_model`, `fs.load_skeleton`, `fs.load_anim`, `fs.load_sound`, `fs.load_music`, `fs.load_script`, `fs.load_map_file` | detour | Fallback for builds without `fs.open_read`. These entries are absent on 17658549. Each takes a path and produces the loaded object. The loader needs to hand each one a validated buffer instead. | VFS fallback |
| `sound.slot` | call | Returns the library slot of a sound name, 0 for none. | Loading a sound again |
| `sound.load_wav` | call | Reads a WAV file into a library slot and frees the slot's old buffer. | Loading a sound again |
| `sound.stop_main`, `sound.stop_low`, `sound.stop_high` | call | Stop the three groups of sound sources, so no source holds a buffer that is about to be freed. | Loading a sound again |
| `sound.records` | data | The sound slots, 32 bytes each, with the OpenAL buffer at +28. | Loading a sound again |
| `font.load` | call | Reads an `xfnt` file into a font table. | Loading a font again |
| `font.outx`, `font.outx_second`, `font.tfont`, `font.lcdfont` | data | The font tables the game fills at start-up. | Loading a font again |
| `fs.exists` | detour | Tests an asset path before loading. On build 17658549 the caller pops the 28-byte string, the callee destroys it, and the result is in AL. | VFS (mod-only maps, music and other new files) |
| `crt.malloc` | call | The game's own heap allocation function. | Buffers the game will free (core) |
| `crt.free` | call | The game's own heap free function. | Freeing buffers the game allocated (core) |

## Scripts

| Id | Kind | Behaviour | Used by |
|-|-|-|-|
| `script.run_text` | call | Build 17658549 takes a filename as a 28-byte game string and runs the file through the map-list handler. Generated episodes use a virtual file served by `fs.open_read`. | Campaign registration |
| `script.custom_episodes_loaded` | detour | The point right after the game has read its custom episode scripts at start-up, before the custom episode list is first used. | Campaign registration |

## Maps and campaigns

| Id | Kind | Behaviour | Used by |
|-|-|-|-|
| `map.load_begin` | detour | A map load has started; the map name is known and entities have not spawned yet. | Active campaign, gameplay data, VFS layer order, handle reset (core) |
| `map.load_end` | detour | The map has loaded and its initial entities exist. It also runs for the recorded scenes behind the main menu, whose maps are named `menu` and one digit. The loader ignores those. | `map_start` event |
| `map.choose_next` | detour | The game decides which map follows the current one at map end. The loader needs to read and replace the chosen name. | `world.set_next_map` |
| `episode.find_level` | call | Looks up a level in the episode list. | Campaign maps |
| `episode.start` | call | Starts a custom episode at its first map with a given skill. | MODS menu "New" |
| `map.bounds`, `map.bounds_max` | data | The current map's bounding box. | Position clamping |
| `map.name` | data | The current map's name. | `world.map_name` |
| `map.title` | data | The title the end screen and new save lines show. The game copies the map's internal name into it at every load, so the loader writes the title from `mod.txt` after `map.load_end` and after a save is loaded. | Campaign maps |
| `save.titles`, `save.notes` | data | The first and second line of the nine slots on the Save and Load pages, as strings. The game fills them at start-up and after a save, so the loader fills them again whenever a map load may have changed the save folder. | Per-campaign saves |
| `save.used` | data | Nine bytes, 1 for each slot that has a save. The pages show no picture for a slot with 0, and the Load page does not load it. | Per-campaign saves |
| `save.picture` | data | The slot whose picture the Save and Load pages hold, -1 for none. | Per-campaign saves |

## Entities

The loader checks the runtime class before changing whether a player can push or carry a glowing object. The classes are `xBeachBall`, `xBasketBall`, `xHeavyBall`, `xSoccerBall`, `xBarrel`, `xExploBarrel`, `xFireBarrel`, `xCrate`, `xExploCrate`, `xTrashCrate`, `xIceCube`, `xOil`, `xTrashBag` and `xOfficeChair`.

| Id | Kind | Behaviour | Used by |
|-|-|-|-|
| `ent.list` | data | The game's live-entity storage (array and count, or list head). | `world.find`, handle validation |
| `ent.by_id` | call | Returns the live entity with a given id, or none. Ids can restart at every map load and are restored from saves, so loader handles carry a generation bumped at each map load. | Handles, `player.get` |
| `ent.spawned`, `ent.add` | detour, call | The same routine adds an entity to the map. | `spawn` event |
| `ent.freed` | detour | An entity is being destroyed or its slot reused. | Handle generations |
| `ent.create` | call | Creates an entity of a given type string at a position and orientation. | `world.spawn`, sync replicas |
| `vt.hurt`, `vt.apply` | field | The two entries of a class's own function table through which hits come. The loader writes its functions there for the classes on the map, and only once a script listens for `damage` or `death`. The caller's return address, a `site` line, tells the kind of hit. | `damage` event, `ent:hurt`, `ent:kill` |
| `beast.hurt_bone`, `beast.kill` | detour | The extra damage of a head shot, and the end of a monster. | `damage` and `death` events, co-op |
| `ent.state`, `player.dead` | field | Read once in every step for monsters and the player. A step from alive to dead gives the event. | `death` event |
| `vt.push`, `ent.speed`, `ent.asleep` | field | The push function of a class, the speed for one step, and whether a monster sleeps. | `ent:push`, `ent.vel`, `ent.awake` |
| `ent.type`, `ent.type_name` | field, call | The class table and the function that reads the class name. | `ent.kind` |
| `item.type` | field | The map name of a pick-up, a game string at +0x164. Read only when the class name ends in `Item`. | `ent.kind`, `world.find` |
| `ent.pos`, `ent.ori` | field | Position and orientation. | `ent.pos`, `ent.ori`, `ent:set_pos`, sync |
| `ent.hp`, `ent.hp_max` | field | Current and starting health, for types that have health. | `ent.hp`, `ent.hp_max`, `ent:set_hp`, sync |
| `ent.id`, `ent.dead` | field | The entity slot and the flag for removal. A corpse can still have a valid handle. | Handle checks |
| `ent.body`, `vt.place`, `vt.link` | field | Move the body and update its place in the map. | `ent:set_pos` |
| `vt.kill` | field | Kill the local player. | `ent:kill` |
| `type.names` | data | The table of entity type strings the game knows. | Kind checks for `world.spawn`, `player.give`, gamedata sections |

## Player, world and game state

| Id | Kind | Behaviour | Used by |
|-|-|-|-|
| `player.entity` | data | The local player's entity. May be an entity id rather than a pointer; then `ent.by_id` resolves it on every use, never cached across frames. | `player.get` |
| `player.give` | call | Gives the player an item, ammo, weapon, armour, food or power-up by type string. Not found on build 17658549, where the loader places an `xItem` at the player instead. | `player.give` |
| `item.pickup` | detour | The player is about to pick something up. The loader needs to cancel it. | `pickup` event |
| `zone.enter`, `zone.enter_multi` | detour | An entity has entered a trigger zone. | `zone_enter` event |
| `secret.found`, `secret.count` | detour, data | The player has found a secret and the count has gone up. | `secret_found` event |
| `world.trace_level`, `world.trace_entity`, `world.level` | call, data | Trace a line through `world.level` once against walls and once against entities. The nearer hit counts. | `world.raycast` |
| `mover.shape`, `mover.contact`, `vt.shape` | call, field | How a mover answers a trace, and what it notes about the last one. The loader puts the note back after its own trace. | `world.raycast` |
| `view.place`, `view.rotation`, `view.follow` | data | The eye, its rotation and whom the camera follows. | `player.view` |
| `view.matrix`, `view.projection` | data | Convert a point in the world to a place on the screen. | `ui.project`, player names |
| `world.trigger` | call | Fires the map triggers with a given tag. | `world.trigger` |
| `game.skill`, `game.skill_name` | data, call | The current skill level id and the function that gives its name. | `game.skill` |
| `game.map_time` | data | Time since the current map started. | `game.time`, log prefixes |
| `video.step_mode` | data | How the steps of the game and the drawn pictures go together. A test run sets 1: one step, one picture. | `route` in a test run |
| `video.leaves_out` | data | Whether pictures are left out on a slow computer. A test run sets 0. | `route` in a test run |
| `input.forward` and the other 14 action bytes | data | Whether the player holds the control, whichever key or button he has chosen. Compared once in every step. | `input` event |
| `console.open` | data | While the console is open all controls count as released. | `input` event |
| `input.text` | detour | Text characters typed while a menu is shown. | Join code entry |

## UI and menu

| Id | Kind | Behaviour | Used by |
|-|-|-|-|
| `ui.draw_text` | call | Draws a string with a game font at a screen position, size and colour. | `ui.text`, MODS screens |
| `ui.draw_rect` | call | Draws a filled rectangle. It rounds the corner to whole units, so the loader moves the rest through the matrix. | `ui.rect`, MODS screens |
| `ui.texture_from_png` | call | Makes a texture from a PNG in memory. | `ui.image` |
| `ui.bind_texture` | call | Binds a game texture for the following 2D draw. | `ui.image`, MODS screens |
| `ui.draw_image` | call | Draws a texture as a screen rectangle. | `ui.image`, MODS screens |
| `ui.message` | call | Shows a one-line in-game message in the game's message style. | `ui.message`, loader notices |
| `ui.screen` | data | The width and height of the picture in pixels. | Coordinate mapping, `ui.aspect` |
| `menu.frame` | detour | A menu screen is drawn and its input handled. The loader needs to draw its own screen instead and take the input while a MODS screen is open. | MODS menu |
| `menu.button` | call | Draws one menu button with the game's style and reports whether it was chosen this frame. | MODS entry |
| `menu.open`, `menu.page` | data | Whether a menu is shown, and which menu page. | MODS entry placement, `ui_draw` event |
| `mouse.tick`, `mouse.pressed`, `mouse.down` | data | The counter that goes up once a picture, its value when the mouse button was last pressed, and whether the button is down. | Clicks shorter than one picture |
| `game.state` | data | The game's top-level state. | Mode checks for menu and map frames, `map_end` |

## Saves

| Id | Kind | Behaviour | Used by |
|-|-|-|-|
| `save.path` | detour | Where the game builds or opens the path of a slot save, its thumbnail, the temporary save, the global progress file or a demo, for reading or writing. The loader needs to replace the path prefix. | Save redirection (core) |
| `save.written` | detour | A slot save has been written successfully. The loader needs the slot number. | Sidecars, `save` event |
| `save.loaded` | detour | A slot save has been loaded successfully. | Store restore, `load` event |
| `save.before_load` | detour | A slot load is about to start. The loader needs to refuse it. | Mod-set hash check |

## Achievements

| Id | Kind | Behaviour | Used by |
|-|-|-|-|
| `ach.unlock` | detour | The game's routine that unlocks an achievement by name and shows the unlock pop-up. | Blocked when tainted |
| `ach.reset_all` | detour | The game's handler for its reset-Steam command. | Blocked when tainted |

## Gameplay-data tables

`gd` gives the jump speed. A key can have several `num` entries. Each takes the key’s value times its factor plus its addend. The loader changes an operand (`here`), points it at a private value (`cell`) or maintains a limit the game can reset (`live`). See [gameplay data](gamedata.md) for timing and verification.
