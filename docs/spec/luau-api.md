# Luau API

Mods are written in [Luau](https://luau.org). Each mod with a `script` key gets its own Luau state. The loader compiles the mod's source; bytecode is never accepted. Limits are in sandbox.md.

## Loading

- At start-up, after hooks are installed, the loader runs each mod's main chunk (the `script` file) in load order.
- The main chunk registers handlers with `on`, defines net messages with `net.define`, and sets up its own state. Most world, player and UI calls are not available yet and raise an error ("not in a map" or "not in ui_draw").
- `require(name)`:
  - `require("zt/<module>")` returns a built-in module: `zt/world`, `zt/player`, `zt/game`, `zt/ui`, `zt/store`, `zt/assets`, `zt/log`, `zt/net`, `zt/sync`. Each built-in except `zt/sync` is also a global with the same name.
  - Any other name is a path under the mod's own `scripts/` folder, without the `.luau` extension: `require("util/maths")` loads `scripts/util/maths.luau`. The path must pass the VFS path rules. Modules run once per state and are cached; a cycle raises an error.
- `print(...)` writes to the mod's log at info level.

## Events

```lua
on(event: string, handler: (...any) -> ...any) -> ()
```

| Event | Arguments | Return value used | When |
|-|-|-|-|
| `map_start` | `map: string` | no | After a map has loaded and its entities have spawned. Also when a slot is loaded: the stores are already restored then, and `load` follows. |
| `map_end` | `map: string, reason: string` | no | Before the game leaves a map. `reason` is `exit`, `death`, `load`, `quit` or `other`. |
| `tick` | `dt: number` | no | Once per game simulation step while a map runs. `dt` is in seconds. |
| `spawn` | `ent: Entity` | no | After an entity is created during a map (including by `world.spawn`). Not fired for the initial map population; use `map_start` and `world.find`. |
| `damage` | `ent: Entity, info: DamageInfo` | yes | Before damage is applied. Return a number to change the amount, `false` to cancel, nothing to leave it. |
| `death` | `ent: Entity, killer: Entity?` | no | After an entity dies. |
| `pickup` | `player: Entity, item: Entity` | yes | Before a pickup applies. Return `false` to cancel. |
| `zone_enter` | `zone: Entity, ent: Entity` | no | When an entity enters a trigger zone. |
| `secret_found` | `n: number` | no | When the player finds a secret. `n` is the count found in this map. |
| `input` | `action: string, down: boolean` | no | When a game action changes state. Observe only. |
| `ui_draw` | none | no | Once per rendered frame of a map, after the game's HUD, except while a menu is open or once the map has ended. The picture that the game keeps behind the pause menu is taken without what mods drew. The only place `ui.text`, `ui.rect` and `ui.image` work. |
| `save` | `slot: number` | no | After a slot save and its sidecars are written. |
| `load` | `slot: number` | no | After a slot load has succeeded, after `map_start` of that map. |
| `net_session_start`, `net_session_end`, `net_join`, `net_leave` | see net.md | no | Session changes. |

On game build 17658549 `damage`, `death` and `input` never happen and `world.raycast` returns `false`. The first use of each writes a warning to the mod's `log.txt`.

`DamageInfo` is a read-only table: `{ amount: number, source: Entity?, kind: string }`. **(confirm)** the damage kinds the game distinguishes.

The game plays recorded scenes on its own maps (`menu1`, `menu2`) behind the main menu. They give no `map_start`, `tick`, `ui_draw` or other map event.

Dispatch rules:

- Handlers run in mod load order, then in registration order within a mod. Campaign-scope mods receive events only while their campaign is active.
- For `damage`, a number returned by one handler becomes `info.amount` for the next. The amount is clamped to 0-1,000,000 and must be finite. `false` stops the chain and cancels.
- For `pickup`, `false` stops the chain and cancels.
- Events caused by API calls inside a handler (for example `spawn` from `world.spawn`) are queued and delivered after the current dispatch finishes, never re-entrantly. The queue holds 256 events per frame; more are dropped with a warning.
- Handlers cannot yield. A handler that yields raises an error.
- An error in a handler is logged with a traceback and the chain continues with the next handler. 50 errors from one mod within 10 seconds stop that mod's script for the session. Errors that another player can cause (handlers for messages, shared variables, `net_join` and `net_leave`) are not counted.

## Entities

Entities are opaque handles. A handle holds an index and a generation number, never a pointer. When the game frees or reuses the slot, the generation changes and the handle goes stale.

| Member | Type | Notes |
|-|-|-|
| `ent.kind` | `string` | The type string. Monsters have the name of the gameplay table (gamedata.md), for example `beast_brute`. Pick-ups have the name from the map, for example `item_healthkit`. Everything else has its class name, for example `xTrig`. |
| `ent.pos` | `vector` | Position in game units. |
| `ent.ori` | `vector` | Yaw in degrees, then 0 and 0. |
| `ent.hp` | `number?` | Health, or `nil` for entities without health. |
| `ent.alive` | `boolean` | `false` once dead or stale. |
| `ent.id` | `number` | The handle's index; stable while the handle is valid. Not a network id. |
| `ent:set_hp(hp: number) -> boolean` | | Clamped to the type's maximum, and to 200 for the player. 0 or less returns `false` and changes nothing on this game build. |
| `ent:set_pos(pos: vector) -> boolean` | | Clamped to the map bounds. For the player and for monsters `pos` is the middle of the body, as `ent.pos` gives it: 80 above the floor for the player. Too close to a wall they are pushed out of it. |

- On a stale handle every field reads `nil` (except `alive`, which reads `false`) and setters return `false`.
- Handles compare equal with `==` when they name the same live entity.
- `tostring(ent)` gives `Entity(<kind>#<id>)`.
- Fields not listed here do not exist. Handles cannot be given new fields.

## World

| Function | Returns | Notes |
|-|-|-|
| `world.map_name()` | `string` | The game-facing map name (namespaced for mod maps). |
| `world.map_info()` | `{name, mod, local_name, campaign, episode}` | `mod`, `campaign` and `episode` are `nil` on base maps. |
| `world.find(kind: string)` | `{Entity}` | Live entities of that type, at most 256. A thing whose health has reached 0 is left out. `"*"` matches every type. `"player"` matches the local player and, in a session, the bodies of the other players. A monster's table name and its class name both work. Names that share a class find each other. |
| `world.raycast(a: vector, b: vector)` | `(boolean, vector?, Entity?)` | Hit flag, hit position, hit entity. |
| `world.trigger(tag: string)` | `boolean` | Sends "open" to everything with that tag. The tag is a whole number other than 0, as text. |
| `world.spawn(kind: string, pos: vector, ori: vector?)` | `Entity?` | `kind` must be a monster's table name or a registered class name. Pick-ups cannot be spawned. Counts toward the spawn limits. |
| `world.set_next_map(name: string)` | `boolean` | See campaigns.md "Level order and branching". |

## Player

| Function | Returns | Notes |
|-|-|-|
| `player.get()` | `Entity?` | The local player, or `nil` outside a map. |
| `player.give(kind: string)` | `boolean` | Puts a pickup at the local player's feet, and the game hands it over by its own rules: a full player leaves it on the floor. `kind` is one of the names in [scripting](../sdk/scripting.md#give-names). False outside a map, for a dead player, for any other name and over the [limits](sandbox.md#per-tick-call-limits) that it shares with `world.spawn`. Works on clients too. |

## Game

| Function | Returns | Notes |
|-|-|-|
| `game.skill()` | `(string, number)` | Skill name in lower case and its id. |
| `game.time()` | `number` | Seconds since the current map started. |
| `game.build()` | `number` | The running game build. |

## UI

Coordinates are normalised: `(0, 0)` is the top left of the screen and `(1, 1)` the bottom right. Colours are `0xRRGGBBAA` numbers. A colour without red and without full opacity is logged once per mod, because a six-digit colour looks like that.

| Function | Notes |
|-|-|
| `ui.text(x, y, s: string, opts: {size: number?, color: number?, align: ("left" \| "center" \| "right")?}?)` | Printable ASCII only; other bytes draw as `?`. At most 256 bytes. `size` is a fraction of screen height, 0.01-0.2, default 0.03. A text whose place lies on the screen stays on it: near an edge it moves inwards, and a text that is wider than the screen or than 600 of the 480 units that the screen is high goes on in the next line. If all its lines are higher than the screen, it gets smaller. A place outside 0-1 is taken as it is, so that a text can slide in and out. |
| `ui.rect(x, y, w, h, color: number)` | Filled rectangle. |
| `ui.image(path: string, x, y, w, h)` | `path` is a PNG of the mod, relative to the mod folder, for example `ui/badge.png`. It must be in a folder the loader reads (layout-and-load-order.md) and have at most 8 bits per channel. Drawn at the size asked for, whatever the size of the picture. Loaded on first use and freed at every map load; at most 64 images and 64 MiB of decoded pixels per mod. A picture whose file is larger than its pixels counts with the size of the file. |
| `ui.message(s: string)` | A one-line in-game message in the game's own message style. At most 128 bytes and 4 per second per mod. More than 80 letters take two lines. Works outside `ui_draw`. Shown for 2 seconds. During the first 100 steps of a map, while it fades in, the message is held back. |

`ui.text`, `ui.rect` and `ui.image` work only inside a `ui_draw` handler, and each mod gets at most 512 of them per frame.

## Storage

```lua
store.get(key: string) -> StoreValue?
store.set(key: string, value: StoreValue) -> (boolean, string?)
store.del(key: string) -> ()
```

- `StoreValue` is `boolean`, a finite `number`, `string`, or a flat table whose keys are strings or numbers and whose values are booleans, numbers or strings, with at most 256 entries.
- Keys are 1-64 bytes of UTF-8 without a zero byte. One value is at most 16 KiB once serialised. A mod's store is at most 256 KiB per context. `set` returns `false` and a reason when a limit would be broken; nothing changes.
- `store.get` returns a copy of tables, never a live reference.
- The store is per mod and per context (saves-and-menu.md "Store files"). It is written at map end, after a save and at exit, and is snapshotted into save sidecars.

## Assets

```lua
assets.read_text(path: string) -> (string?, string?)
```

Reads a text file (`txt`, `gd`, `script`, `luau`) from the mod's own folder, at most 1 MiB. Returns the contents, or `nil` and a reason. Never reads other mods' files or game files.

## Log

```lua
log.info(...: any) -> ()
log.warn(...: any) -> ()
```

Writes one line to `mods/<id>/log.txt`, at most 1 KiB per line. The file is capped at 256 KiB; after that, lines are dropped and one final line says so. Lines are prefixed with the game time and level. The first 8 lines of a mod in a frame reach the file at once, so they are there after a crash or a hang.

## Type declarations

The SDK ships these as `nextural.d.luau`.

```lua
export type Entity = {
  read kind: string,
  read pos: vector,
  read ori: vector,
  read hp: number?,
  read alive: boolean,
  read id: number,
  set_hp: (self: Entity, hp: number) -> boolean,
  set_pos: (self: Entity, pos: vector) -> boolean,
}

export type DamageInfo = { read amount: number, read source: Entity?, read kind: string }

export type StoreScalar = boolean | number | string
export type StoreValue = StoreScalar | { [string | number]: StoreScalar }

declare function on(event: string, handler: (...any) -> ...any): ()

declare world: {
  map_name: () -> string,
  map_info: () -> { name: string, mod: string?, local_name: string, campaign: string?, episode: string? },
  find: (kind: string) -> { Entity },
  raycast: (a: vector, b: vector) -> (boolean, vector?, Entity?),
  trigger: (tag: string) -> boolean,
  spawn: (kind: string, pos: vector, ori: vector?) -> Entity?,
  set_next_map: (name: string) -> boolean,
}

declare player: {
  get: () -> Entity?,
  give: (kind: string) -> boolean,
}

declare game: {
  skill: () -> (string, number),
  time: () -> number,
  build: () -> number,
}

declare ui: {
  text: (x: number, y: number, s: string, opts: { size: number?, color: number?, align: string? }?) -> (),
  rect: (x: number, y: number, w: number, h: number, color: number) -> (),
  image: (path: string, x: number, y: number, w: number, h: number) -> (),
  message: (s: string) -> (),
}

declare store: {
  get: (key: string) -> StoreValue?,
  set: (key: string, value: StoreValue) -> (boolean, string?),
  del: (key: string) -> (),
}

declare assets: { read_text: (path: string) -> (string?, string?) }

declare log: { info: (...any) -> (), warn: (...any) -> () }
```

The `net` and `zt/sync` declarations are in net.md.

## Argument checks

Every API function checks its argument types and counts. Numbers must be finite; NaN and infinities raise an error. Positions are clamped to the map bounds. Strings are checked for length before use. An API error raises a Luau error in the calling handler.
