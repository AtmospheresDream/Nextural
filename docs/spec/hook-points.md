# Hook points

This file lists every place where the loader touches the game. Each entry is named by behaviour only. Addresses, calling conventions and verification bytes for each game build live in that build's address table, filled in from behaviour notes. Loader code refers to entries by id and never contains a game address.

## Kinds

| Kind | Meaning |
|-|-|
| `detour` | The loader redirects the game function's entry to its own handler. The handler may call the original through a trampoline. |
| `call` | The loader calls the game function. |
| `data` | The address of a game global the loader reads (or writes, where stated). |
| `field` | An offset inside a game structure. |
| `gd` | One gameplay value (gamedata.md). |

## Address table format

One file per supported game build, `addr/<build>.tbl` in this repository. It is the only file in the repository that may contain game addresses. It is compiled into the loader at build time; the loader never reads tables from disk at run time.

Syntax follows the manifest rules (key and value lines, `#` comments) with one entry per line:

```
format = 1
build = 2008
exe_sha256 = <64 hex>
hook = <id> <kind> <address> <convention> <arg bytes> <steal> <check len> <check sha256>
field = <id> <offset> <type>
data = <id> <address> <type> <access> <check address> <check len> <check sha256>
gd = <section.key> <address> <type> <min> <max> <check address> <check len> <check sha256>
```

- `<convention>`: `cdecl`, `stdcall`, `thiscall`, `fastcall`, or `custom:<register map>` for functions that pass values in other registers. Custom conventions need a hand-written thunk in the loader, reviewed with the entry.
- `<steal>` (detours only): how many whole instructions' bytes, at least 5, the detour overwrites at the entry. The table author confirms these bytes hold no relative branch or call; if they do, the entry must move or the hook is not used.
- `<check len>` and `<check sha256>`: the loader hashes this many bytes at the address and compares before patching or calling. For `data` and `gd`, the check covers nearby code that references the address, named in the entry. For `data` and `gd` the code address comes first (`<check address>`), then its length and hash.
- `<type>`: `i32`, `u32`, `f32`, `f64`, `ptr`, `vec3f`, `u8`, `cstr<N>` (a fixed char buffer of N bytes), `gstr<N>` (the game's own 28-byte string object whose inline buffer holds N bytes; its layout is in the behaviour note and the loader reads it only through one reviewed accessor).
- `<access>`: `r` or `rw`.

Each entry has a provenance row in `addr/PROVENANCE.md`: id, behaviour note reference, author, reviewer, date. An entry without a provenance row fails the build.

## Verification

Before taint, the loader verifies every entry of the table for the running build (overview.md "Start-up sequence"):

- The executable's SHA-256 must equal `exe_sha256`.
- Every `hook` and `data` check hash must match.
- A failed entry is marked missing for the session and logged.

Detours are written with the page made writable for the patch only, then restored, and the instruction cache flushed. All detours are installed before any mod code runs, on the main thread.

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
| `fs.load_image`, `fs.load_model`, `fs.load_skeleton`, `fs.load_anim`, `fs.load_sound`, `fs.load_music`, `fs.load_script`, `fs.load_map_file` | detour | Per-type loaders, used only if `fs.open_read` does not exist. Each takes a path and produces the loaded object; the loader needs to hand each one a validated buffer instead. | VFS fallback |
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
| `map.leave` | detour | The game is about to leave the current map. The loader needs the reason (exit reached, death, load, quit). | `map_end` event, store writes |
| `map.choose_next` | detour | The game decides which map follows the current one at map end. The loader needs to read and replace the chosen name. | `world.set_next_map` |
| `map.load_named` | call | Loads a map by name, as the game's own map commands do. | Net clients following the host |
| `episode.start` | call | Starts a custom episode at its first map with a given skill. | MODS menu "New" |
| `map.bounds` | data | The current map's bounding box. | Position clamping |
| `map.name` | data | The current map's name. | `world.map_name` |
| `map.title` | data | The title the end screen and new save lines show. The game copies the map's internal name into it at every load, so the loader writes the title from `mod.txt` after `map.load_end` and after a save is loaded. | Campaign maps |
| `save.titles`, `save.notes` | data | The first and second line of the nine slots on the Save and Load pages, as strings. The game fills them at start-up and after a save, so the loader fills them again whenever a map load may have changed the save folder. | Per-campaign saves |
| `save.used` | data | Nine bytes, 1 for each slot that has a save. The pages show no picture for a slot with 0, and the Load page does not load it. | Per-campaign saves |
| `save.picture` | data | The slot whose picture the Save and Load pages hold, -1 for none. | Per-campaign saves |

## Entities

| Id | Kind | Behaviour | Used by |
|-|-|-|-|
| `ent.list` | data | The game's live-entity storage (array and count, or list head). | `world.find`, handle validation |
| `ent.by_id` | call | Returns the live entity with a given id, or none. Ids can restart at every map load and are restored from saves, so loader handles carry a generation bumped at each map load. | Handles, `player.get` |
| `ent.spawned` | detour | An entity has been created during a map. | `spawn` event |
| `ent.freed` | detour | An entity is being destroyed or its slot reused. | Handle generations |
| `ent.create` | call | Creates an entity of a given type string at a position and orientation. | `world.spawn`, sync replicas |
| `ent.damage` | detour | Damage is about to be applied: target, source, amount, kind. The loader needs to change the amount or cancel. | `damage` event |
| `ent.death` | detour | An entity has died, with the killer if known. | `death` event |
| `ent.type` | field | The entity's type string or type id (with `type.names` to map ids). | `ent.kind` |
| `item.type` | field | The map name of a pick-up, a game string at +0x164. Read only when the class name ends in `Item`. | `ent.kind`, `world.find` |
| `ent.pos`, `ent.ori` | field | Position and orientation. | `ent.pos`, `ent.ori`, `ent:set_pos`, sync |
| `ent.hp`, `ent.hp_max` | field | Health and its maximum, for types that have health. | `ent.hp`, `ent:set_hp`, sync |
| `ent.dead` | field | Whether the entity is dead. | `ent.alive` |
| `type.names` | data | The table of entity type strings the game knows. | Kind checks for `world.spawn`, `player.give`, gamedata sections |
| `ent.set_passive` | call | Stops an entity's own behaviour (thinking, attacking) while keeping it drawn. Optional. | Sync replicas |

## Player, world and game state

| Id | Kind | Behaviour | Used by |
|-|-|-|-|
| `player.entity` | data | The local player's entity. May be an entity id rather than a pointer; then `ent.by_id` resolves it on every use, never cached across frames. | `player.get` |
| `player.give` | call | Gives the player an item, ammo, weapon, armour, food or power-up by type string. Not found on build 17658549, where the loader places an `xItem` at the player instead. | `player.give` |
| `item.pickup` | detour | The player is about to pick something up. The loader needs to cancel it. | `pickup` event |
| `zone.enter` | detour | An entity has entered a trigger zone. | `zone_enter` event |
| `secret.found` | detour | The player has found a secret. | `secret_found` event |
| `world.raycast` | call | Traces a line through the map and reports the hit point and entity. | `world.raycast` |
| `world.trigger` | call | Fires the map triggers with a given tag. | `world.trigger` |
| `game.skill` | data | The current skill level id, and the skill table for names. | `game.skill` |
| `game.map_time` | data | Time since the current map started. | `game.time`, log prefixes |
| `video.step_mode` | data | How the steps of the game and the drawn pictures go together. A test run sets 1: one step, one picture. | `route` in a test run |
| `video.leaves_out` | data | Whether pictures are left out on a slow computer. A test run sets 0. | `route` in a test run |
| `input.action` | detour | A game action (fire, jump, use, movement, and so on) changes state. | `input` event |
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
| `ui.screen` | data | The screen or virtual resolution used by 2D drawing. | Coordinate mapping |
| `menu.main_build` | detour | The main menu's entries are being set up. The loader needs to add one entry and learn when it is chosen. | MODS menu |
| `menu.frame` | detour | A menu screen is drawn and its input handled. The loader needs to draw its own screen instead and take the input while a MODS screen is open. | MODS menu |
| `menu.button` | call | Draws one menu button with the game's style and reports whether it was chosen this frame. | MODS entry |
| `menu.open`, `menu.page` | data | Whether a menu is shown, and which menu page. | MODS entry placement, `ui_draw` event |
| `game.state` | data | The game's top-level state. | Mode checks for menu and map frames |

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

`gd` entries, one per schema key (gamedata.md). Each gives the address and type of one value, for example a type's health or a weapon's damage. Values that live in per-type structures use the address of that type's field. The loader writes only these addresses, and only in `map.load_begin`.
