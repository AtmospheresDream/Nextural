# Luau API

Mods are written in [Luau](https://luau.org). Each mod with a `script` key gets its own Luau state. The loader compiles the mod's source and rejects bytecode. See [sandbox limits](sandbox.md).

## Loading

- At start-up, after hooks are installed, the loader runs each mod's main chunk (the `script` file) in load order.
- The main chunk registers handlers with `on`, defines net messages with `net.define`, and sets up its own state. World calls and `player.give` need a map. Drawing needs `ui_draw`. Calling too early raises "not in a map" or "not in ui_draw".
- `require(name)`:
  - `require("zt/<module>")` returns a built-in module: `zt/world`, `zt/light`, `zt/player`, `zt/game`, `zt/ghost`, `zt/ui`, `zt/store`, `zt/assets`, `zt/log`, `zt/net`, `zt/sync`. Each built-in except `zt/sync` is also a global with the same name.
  - Other modules take a path of 1 to 200 bytes under the mod's own `scripts/` folder, without the `.luau` extension. `require("util/maths")` loads `scripts/util/maths.luau`. The path must pass the [VFS path rules](vfs.md#path-rules). The loader caches each module after one run per state. A cycle raises an error.
- `print(...)` writes to the mod's log at info level.

## Events

```lua
on(event: string, handler: (...any) -> ...any) -> ()
```

| Event | Arguments | Return value used | When |
|-|-|-|-|
| `map_start` | `map: string, from_save: boolean` | no | The map and its initial entities are ready. On a slot load `from_save` is true, the stores are restored and `load(slot)` follows. A new map or a restart gives false. |
| `map_end` | `map: string, reason: string` | no | Before the game leaves a map. `reason` is `exit`, `death`, `load`, `quit` or `other`. |
| `run_finish` | `steps: number, info: RunInfo` | no | Once at the first accepted result for flag 1, 3 or 5. |
| `tick` | `dt: number` | no | Once per game simulation step while a map runs. `dt` is in seconds. |
| `spawn` | `ent: Entity` | no | After an entity is created during a map (including by `world.spawn`). Not fired for the initial map population. Use `map_start` and `world.find`. |
| `damage` | `ent: Entity, info: DamageInfo` | yes | Before a hit on a monster, the player or a breakable object such as a barrel, crate or pane of glass. A closed door (`xDoorClose`) that is shot gives it too, so check `ent.kind` if you count hits. Return a number to change the amount, `false` to cancel, nothing to leave it. |
| `death` | `ent: Entity, killer: Entity?` | no | Once per life for each monster and the player. Just after the next `tick`, or before `run_finish` or `map_end` if either comes first. No event for breakable objects. |
| `shot` | `player: Entity, info: ShotInfo` | no | Once for a local weapon action that launched at least one thing. |
| `reload` | `player: Entity, info: ReloadInfo` | no | Once per transfer from the reserve. |
| `weapon_change` | `player: Entity, weapon: string, previous: string` | no | On changing what the local player holds. |
| `pickup` | `player: Entity, item: Entity` | yes | Before a pickup applies. Return `false` to cancel in solo play or as host. |
| `pickup_taken` | `player: Entity, kind: string, pos: vector` | no | Once when the game gives the local player an item and marks it used. The name and position are copied before the game takes it away. |
| `zone_enter` | `zone: Entity, ent: Entity` | no | When an entity enters a trigger zone. |
| `secret_found` | `n: number` | no | When the player finds a secret. `n` is the count found in this map. |
| `input` | `action: InputAction, down: boolean` | no | When the player presses (`true`) or releases (`false`) a control. Observe only. |
| `ui_draw` | none | no | After the HUD on each map frame, except in menus or after map end. The pause background excludes mod drawings. Only this event allows `ui.text`, `ui.rect`, `ui.image` and `ui.project`. |
| `save` | `slot: number` | no | After a slot save and its sidecars are written. |
| `load` | `slot: number` | no | After a slot load has succeeded, after `map_start` of that map. |
| `net_session_start`, `net_session_end`, `net_join`, `net_leave` | see [network events](net.md) | no | Session changes. |

`ShotInfo`, `ReloadInfo` and `RunInfo` are read-only. See [shots and race times](../sdk/runs.md) for the fields, guest rules and reasons a run can lose its clean time.

`DamageInfo` is read-only. `info.amount` starts as the raw hit before armour, difficulty and the target's own rules. `info.source` is the attacker or `nil` if unknown. `info.kind` is `shot`, `head`, `kick`, `blast`, `lightning`, `fire`, `laser`, `melee`, `falling`, `crush`, `drowning`, `zone`, `script` or `other`. The extra damage from a head shot arrives as a separate `head` hit just before `shot`. A thing falling or rolling onto someone gives `falling`. The game can name the player as its source although he never touched it, as it does right at the start of `e1m1`. Deadly zones and floors give `zone`. A hit from `ent:hurt` gives `script`.

Changing or cancelling a hit leaves its push in place. A fallen monster can still take hits, so check `ent.alive` if only the living matter. The player can lose health without a hit on a hard landing, in lava or harmful liquid, when health above `player.drain_above` (normally 200) runs down and from part of a laser barrier. These losses give no `damage` event.

Each player takes a separate copy. A host script sees only the host’s pickups. A key that a friend picked up and the shared effect of a pickup on a door give no second event. The two pickup events cover items offered through `item.pickup`. A weapon granted directly outside that call gives neither. Wait until `tick` to spawn an entity or fire a trigger in response.

During `death` you can still read `ent.kind`, `ent.pos`, `ent.ori` and `ent.id`, even if the body has gone. Health is 0 and `alive` is false. A body that burst leaves a stale handle after the handler. A monster that gets back up can give another `death`. A thing that the map takes away has not died and gives none. The killer can be unknown (`nil`), as with a blast from a barrel, drowning or a fall.

`input` follows the player's keyboard, mouse and pad bindings. It reports the control even if the game ignores it. With the game's toggle settings `run` and `crouch` stay down until the next press. Actions are `forward`, `back`, `left`, `right`, `jump`, `run`, `crouch`, `use`, `reload`, `kick`, `heal`, `fire`, `altfire`, `nightvision` and `flashlight`. There is no event for individual weapon keys or the mouse wheel. The menu suspends events. The console counts every action as released.

In a session the host decides what happens to monsters. Host handlers can change or cancel hits by guests and hits on their bodies. A guest's hits arrive as `other` with the guest's body as `source` and several pellets counted together. Guests see only hits by or on their own player. Their replies count for hits on that player and nowhere else. They receive `death` for their own player. For monsters they get it when the host reports the death, with a killer only for their own kills. A player who is already dead gives no `damage`: the game hits him once more itself before it lets him start again. No game gets `death` for another player, and shots between players give no `damage`, because they do nothing. Some animals, including fish, can simply vanish on a guest.

The game plays recorded scenes on its own maps (`menu1`, `menu2`) behind the main menu. They give no `map_start`, `tick`, `ui_draw` or other map event.

Dispatch rules:

- Handlers run in mod load order, then in registration order within a mod. Campaign-scope mods receive events only while their campaign is active.
- For `damage`, a number returned by one handler becomes `info.amount` for the next. A finite reply is clamped to 0 through 1,000,000. `false` stops the chain and cancels the hit. An error, a budget overrun or a non-finite reply leaves the amount unchanged.
- For `pickup`, `false` stops the chain. It cancels the pickup in solo play and on the host. Guests cannot cancel it.
- Events caused by API calls inside a handler (for example `spawn` from `world.spawn`) are queued and delivered after the current dispatch finishes, never re-entrantly. Queued hits keep their original amount. Replies to queued hits have no effect. The queue holds 256 events per tick or frame. Further events are dropped with a warning. Orders such as `ent:hurt` run separately after `tick`, so the usual damage rules apply to their hits.
- Handlers cannot yield. A handler that yields raises an error.
- Log a handler error with its traceback and continue to the next handler. 50 errors from one mod within 10 seconds stop that mod's script for the session. Errors in message, shared variable, `net_join` and `net_leave` handlers do not count.
- The same exemption covers `spawn`, `damage`, `death`, `pickup`, `pickup_taken`, `zone_enter` and `secret_found` triggered by another mod or during network play. It lasts 10 seconds from the last such event observed in a session.

## Entities

Entities are opaque handles. A handle holds an index and a generation number, never a pointer. When the game frees or reuses the slot, the generation changes and the handle goes stale.

| Member | Type | Notes |
|-|-|-|
| `ent.kind` | `string` | The type string. Monsters have the name of the gameplay table (see [monster health](gamedata.md#monster-health)), for example `beast_brute`. Pick-ups have the name from the map, for example `item_healthkit`. Everything else has its class name, for example `xTrig`. |
| `ent.pos` | `vector` | Position in game units. |
| `ent.ori` | `vector` | Yaw in degrees, then pitch for the local player (0 otherwise), then 0. |
| `ent.vel` | `vector?` | Speed in units per second. Doors, lifts and other things that follow a path can read zero while moving. `nil` for monsters on a guest and for the bodies of other players. |
| `ent.awake` | `boolean?` | False until a monster wakes up. `nil` for everything else. |
| `ent.hp` | `number?` | Health, or `nil` for entities without health. |
| `ent.hp_max` | `number?` | Positive starting health from the game, including on a loaded save. The host supplies it for monsters on guests. Reads `nil` if absent or for a remote player. Current health can exceed it. |
| `ent.alive` | `boolean` | `false` once dead or stale. |
| `ent.id` | `number` | Slot index. Stable while valid. Separate from the network ID. |
| `ent.peer` | `number?` | Read-only player number from `net.peers()`. The host is 1 and guests are 2 to 25. The local player has `net.self()`. Returns `nil` for other entities, stale handles and outside a session. |
| `ent:set_hp(hp: number) -> boolean` | | Joined clients and writes to remote players return `false`. The ceiling is starting HP for other entities and the higher of 200 and `player.start_health` for the local player. 0 or less returns `false` and changes nothing on this game build. |
| `ent:set_pos(pos: vector) -> boolean` | | Clamped to the map bounds. For players and monsters, Y is the centre of the collision box, so `ent:set_pos(ent.pos)` keeps the same height. It is 80 above the floor for a standing player. Too close to a wall they are pushed out of it. Returns `false` for other players. The host still controls monster positions on guests. |
| `ent:hurt(amount: number, source: Entity?) -> boolean` | | A hit above 0 and at most 1,000,000. Raises `damage` with kind `script`. Armour, difficulty and the target's rules apply. |
| `ent:kill(source: Entity?) -> boolean` | | Kills a monster or the player. Anything else with health gets one hit as large as its health and armour, at least 101. A few things, such as the shield some monsters carry, can survive that for a moment. Raises `death` for monsters and the player. The target gets no `damage` event, so a handler cannot prevent the kill. |
| `ent:push(speed: vector) -> boolean` | | A push in units per second. Heavy things move less. Things that cannot move ignore it. |

`hurt`, `kill` and `push` return `true` when the game accepts the order. During `map_end` and the deaths told right before it they return `false`. The game carries out orders just after the `tick` handlers. If those handlers have already finished, the order waits until the next step. Dead targets and stale handles give `false`. So do `hurt` and `kill` on things without health. The source can be omitted or `nil`. In a session only the host can give orders, except that a guest can push their own player. On another player the host can use only `hurt`.

Each mod can give 64 orders per tick across all three methods. A `damage` handler can order another hit, which raises `damage` again. After three such links in a row, further orders in that handler return `false`.

- On a stale handle `id` keeps its index, `alive` reads `false`, other fields read `nil` and methods return `false`.
- Handles compare equal with `==` when they name the same live entity.
- `tostring(ent)` gives `Entity(<kind>#<id>)` or `Entity(stale#<id>)`.
- Fields not listed here do not exist. Handles cannot be given new fields.

## World

| Function | Returns | Notes |
|-|-|-|
| `world.map_name()` | `string` | The game-facing map name (namespaced for mod maps). |
| `world.map_info()` | `{name, mod, local_name, campaign, episode}` | `mod`, `local_name`, `campaign` and `episode` are `nil` on base maps. |
| `world.find(kind: string)` | `{Entity}` | All live matches. Exact names accept a monster’s table name or class name, including aliases. `"player"` includes other players who are alive and [up](../sdk/multiplayer.md#mark-a-player-down). One final `*` matches any suffix of `ent.kind`, including an empty suffix. `"*"` matches all kinds. The name takes 1 to 64 bytes including the star. Other uses of `*` raise an error. |
| `world.secrets()` | `(number?, number?)` | Secrets found, then total on the current map. Reads the local game’s counters, including after a load. Unavailable counters give `nil`. |
| `world.raycast(from: vector, to: vector, ignore: Entity?)` | `(boolean, vector?, Entity?)` | First wall or thing on the line. Returns `true`, the point and the entity (`nil` for a wall), or `false` on a miss or over a limit. A stale `ignore` counts as none. |
| `world.trigger(tag: string)` | `boolean` | Sends "open" to everything with that tag. The tag is a non-zero signed 32-bit integer in decimal text. |
| `world.spawn(kind: string, pos: vector, ori: vector?)` | `Entity?` | `kind` must be a monster's table name or a registered class name. Joined clients get `nil`. Pick-ups cannot be spawned. Counts toward the spawn limits. |
| `world.control(target: Entity, action: string)` | `boolean` | Requests a [named action](../sdk/scripting.md#controlling-things) on a live local actor. False for a stale handle, unsupported class, action or build. Up to 128 moving things, 128 hidden things and 128 frozen enemies at once. Only the host can freeze or wake an enemy in co-op. Movement begins on a game step and can be interrupted by contact. |
| `world.pickup(kind: string, pos: vector)` | `Entity?` | Places a [pick-up](../sdk/scripting.md#give-names) at a finite position. Coordinates outside the map are clamped to its bounds. Nil for an unknown name or when the shared spawn budget is full. Available locally to guests too. |
| `world.set_next_map(name: string)` | `boolean` | See [level order and branching](campaigns.md#level-order-and-branching). |

A ray skips up to eight things it starts inside. It can hit hidden things. It tests items, triggers without a body and creatures against their boxes, and doors and movers against their shapes. Endpoints may lie outside the map. One line can be at most 32,768 units long. Each mod gets 64 calls and 262,144 units in total per tick.

## Player

| Function | Returns | Notes |
|-|-|-|
| `player.get()` | `Entity?` | The local player, or `nil` outside a map. |
| `player.set_down(on: boolean)` | `boolean` | Pass `true` to [mark the local player down in co-op](../sdk/multiplayer.md#mark-a-player-down), or `false` to clear this mod's mark. Returns `true` for a living player in a map, even in solo play. Otherwise returns `false`. |
| `player.view()` | `(vector?, vector?)` | Eye position and unit direction from the previous step. Returns `nil` outside a map or while a map camera has the view. |
| `player.inventory(kind: string)` | `number?` | [Carried amount](../sdk/scripting.md#supplies) for the local player. Nil if unknown or unavailable. Ammunition includes loaded rounds. |
| `player.set_inventory(kind: string, amount: number)` | `boolean` | Set a whole amount. Health 1–200, armour 0–600, weapons 0 or 1, ammunition and first aid 0–999, keys 0–9999. False for unsupported names, dead players or amounts beyond the item's limit. |
| `player.take(kind: string, amount: number)` | `boolean` | Remove up to the given amount. Health stops at 1. `"everything"` with a positive amount takes all supported supplies except health. |
| `player.give(kind: string)` | `boolean` | Places a [named pickup](../sdk/scripting.md#give-names) at the local player's feet, even on clients. Normal rules apply. A full player leaves it on the floor. Raises "not in a map" outside a map. Returns `false` for a dead player, an unknown name or a [spawn limit](sandbox.md#per-tick-call-limits) shared with `world.spawn`. |

The five calls for controlling things, placing pick-ups and checking or changing supplies require `format = 2` in mod.txt and Nextural 1.1.0-beta.11 or later. They need a running map and use the usual script call limits. Inventory setters reject non-finite, fractional and out-of-range arguments outside 0–9999. Native inventory changes go into the game save. When using the API directly, restore persistent controls from the store and send local changes to the other players. [Quarry Rules](../editor/scripts.md) does that for its own steps.

## Game

| Function | Returns | Notes |
|-|-|-|
| `game.skill()` | `(string, number)` | Skill name in lower case and its id. |
| `game.time()` | `number` | Seconds since the current map started. |
| `game.steps()` | `number?` | Whole steps since the map started or the save loaded. Stops at the accepted exit. |
| `game.practice()` | | Marks this run and following maps as practice. A new game clears the mark. Loading a slot restores its mark. |
| `game.build()` | `number` | The running game build. |

## Ghost

[Ghost Race](../sdk/runs.md) shows how to keep a private track and project it on the HUD. A ghost has no entity. Each call acts on the calling mod's own route.

| Function | Returns | Notes |
|-|-|-|
| `ghost.race(limit: number, mode: string?)` | `number?` | Once in `map_start`, alone. Marks practice. Give 1 to 108000 whole steps and either `"last"` (default) or `"best"`. Returns the previous length, 0 if new or `nil` on failure. |
| `ghost.pose(step: number?)` | `(vector?, vector?)` | Position and orientation at the given step of the old track, or at `game.steps()` if omitted. Starts at 1. No sample gives `nil`. |
| `ghost.status()` | `string?` | `off`, `recording`, `full`, `invalid`, `saved`, `kept` or `error`. Returns `nil` when unavailable. |

## UI

Coordinates are normalised: `(0, 0)` is the top left of the screen and `(1, 1)` the bottom right. Colours are `0xRRGGBBAA` numbers. The loader warns once per mod about possible six-digit colours (zero red and less than full opacity, except values 1 to 254).

| Function | Notes |
|-|-|
| `ui.text(x, y, s: string, opts: {size: number?, color: number?, align: ("left" \| "center" \| "right")?}?)` | Up to 256 bytes. Non-printable or non-ASCII bytes draw as `?`. Size is 0.01 to 0.2 of screen height, default 0.03. |
| `ui.aspect() -> number?` | Current picture width in pixels divided by height. Returns `nil` if either dimension is missing or zero. Read it each draw after a resize. |
| `ui.project(pos: vector) -> (number?, number?)` | In `ui_draw`, gives the screen coordinates of a map position in the units of `ui.text`. Returns `nil` behind the camera or far outside the picture. |
| `ui.rect(x, y, w, h, color: number)` | Filled rectangle. |
| `ui.image(path: string, x, y, w, h)` | A PNG in a [readable folder](layout-and-load-order.md), relative to the mod root, e.g. `ui/badge.png`. At most 8 bits per channel. Draws at the requested size. |
| `ui.message(s: string)` | Uses the game's message style. Works outside `ui_draw` during a map. Up to 128 bytes and 4 messages per second per mod. Splits at spaces or 80 bytes. Messages last 2 seconds. The loader queues them during the first 100 steps while the map fades in. |

`ui.text`, `ui.rect` and `ui.image` work only inside a `ui_draw` handler, and each mod gets at most 512 of them per frame.

Text wraps at the smaller of screen width and 600 units, less margins, on a screen 480 units high. For anchors on screen, the loader moves text inwards and shrinks it if necessary. Coordinates outside 0 to 1 let text slide in and out.

The loader caches images on first use and frees them at each map load. Each mod gets 64 images and 64 MiB. Charge the larger of file size and decoded pixel size per image.

## Storage

```lua
store.get(key: string) -> StoreValue?
store.set(key: string, value: StoreValue) -> (boolean, string?)
store.del(key: string) -> ()
```

- `StoreValue` is `boolean`, a finite `number`, `string`, or a flat table whose keys are strings or numbers and whose values are booleans, numbers or strings, with at most 256 entries.
- Keys are 1-64 bytes of UTF-8 without a zero byte. One value is at most 16 KiB once serialised. A mod's store is at most 4,096 entries and 256 KiB per context. `set` returns `false` and a reason when a limit would be broken. The store stays unchanged.
- `store.get` returns a copy of tables, never a live reference.
- The store is per mod and per context (see [store files](saves-and-menu.md#store-files)). It is written at map end, after a save and at exit, and is snapshotted into save sidecars.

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

Writes to `mods/<id>/log.txt`, at most 1 KiB per line. The file is capped at 256 KiB. A final line warns that further lines will be dropped. Lines are prefixed with the game time and level. The first 8 lines of a mod in a frame reach the file at once, so they are there after a crash or a hang.

## Type declarations

These signatures summarise [the SDK declarations](../../sdk/nextural.d.luau). The SDK types each event separately.

```lua
export type Entity = {
  read kind: string,
  read pos: vector,
  read ori: vector,
  read vel: vector?,
  read awake: boolean?,
  read hp: number?,
  read hp_max: number?,
  read alive: boolean,
  read id: number,
  read peer: number?,
  set_hp: (self: Entity, hp: number) -> boolean,
  set_pos: (self: Entity, pos: vector) -> boolean,
  hurt: (self: Entity, amount: number, source: Entity?) -> boolean,
  kill: (self: Entity, source: Entity?) -> boolean,
  push: (self: Entity, speed: vector) -> boolean,
}

export type DamageKind = "shot" | "head" | "kick" | "blast" | "lightning" | "fire" | "laser"
  | "melee" | "falling" | "crush" | "drowning" | "zone" | "script" | "other"
export type DamageInfo = { read amount: number, read source: Entity?, read kind: DamageKind }
export type ShotInfo = { read weapon: string, read mode: "primary" | "alt", read count: number }
export type ReloadInfo = { read weapon: string, read count: number, read loaded: number, read reserve: number }
export type RunInfo = {
  read map: string, read flag: number, read clean: boolean, read loaded: boolean,
  read console: boolean, read practice: boolean, read rules: boolean, read jumped: boolean,
  read session: boolean, read gap: boolean,
}
export type InputAction = "forward" | "back" | "left" | "right" | "jump" | "run" | "crouch" | "use"
  | "reload" | "kick" | "heal" | "fire" | "altfire" | "nightvision" | "flashlight"

export type StoreScalar = boolean | number | string
export type StoreValue = StoreScalar | { [string | number]: StoreScalar }

declare function on(event: string, handler: (...any) -> ...any): ()

declare world: {
  map_name: () -> string,
  map_info: () -> { name: string, mod: string?, local_name: string?, campaign: string?, episode: string? },
  find: (kind_or_prefix: string) -> { Entity },
  secrets: () -> (number?, number?),
  raycast: (from: vector, to: vector, ignore: Entity?) -> (boolean, vector?, Entity?),
  trigger: (tag: string) -> boolean,
  control: (target: Entity, action: string) -> boolean,
  pickup: (kind: string, pos: vector) -> Entity?,
  spawn: (kind: string, pos: vector, ori: vector?) -> Entity?,
  set_next_map: (name: string) -> boolean,
}

declare player: {
  get: () -> Entity?,
  set_down: (on: boolean) -> boolean,
  view: () -> (vector?, vector?),
  give: (kind: string) -> boolean,
  inventory: (kind: string) -> number?,
  set_inventory: (kind: string, amount: number) -> boolean,
  take: (kind: string, amount: number) -> boolean,
}

declare light: {
  set: ((name: string, percent: number) -> boolean)
    & ((name: string, percent: number, red: number, green: number, blue: number) -> boolean)
    & ((name: string, percent: number, red: number, green: number, blue: number, flicker: number) -> boolean),
}

declare game: {
  skill: () -> (string, number),
  time: () -> number,
  steps: () -> number?,
  practice: () -> (),
  build: () -> number,
}

declare ghost: {
  race: (limit: number, mode: ("last" | "best")?) -> number?,
  pose: (step: number?) -> (vector?, vector?),
  status: () -> string?,
}

declare ui: {
  aspect: () -> number?,
  text: (x: number, y: number, s: string, opts: { size: number?, color: number?, align: ("left" | "center" | "right")? }?) -> (),
  rect: (x: number, y: number, w: number, h: number, color: number) -> (),
  image: (path: string, x: number, y: number, w: number, h: number) -> (),
  message: (s: string) -> (),
  project: (pos: vector) -> (number?, number?),
}

declare store: {
  get: (key: string) -> StoreValue?,
  set: (key: string, value: StoreValue) -> (boolean, string?),
  del: (key: string) -> (),
}

declare assets: { read_text: (path: string) -> (string?, string?) }

declare log: { info: (...any) -> (), warn: (...any) -> () }
```

The `net` and `zt/sync` declarations are in [net.md](net.md).

## Argument checks

Numbers must be finite. NaN and infinities raise an error. `world.spawn`, `world.pickup` and `ent:set_pos` clamp positions to the map bounds. Strings are checked for length before use. An API error raises a Luau error in the calling handler.

## Light

From Nextural 1.1.0-beta.11, give a lamp or glowing thing a name in Quarry. Build with Old style, Normal or High. A named source is kept out of the bake, so switching it off leaves no pool behind. Light names must be unique and at most 64 bytes long.

```luau
light.set("loading bay", 0)
light.set("loading bay", 100)
light.set("loading bay", 65, 255, 140, 50)
light.set("loading bay", 65, 255, 140, 50, 12)
```

The second argument is a whole percentage from 0 to 100. Supply all three colour channels together, each from 0 to 255. The last number gives the amount of flicker, from 0 to 100. Omitting the colour keeps the previous colour. Omitting flicker stops it. The call returns false for an unknown or ambiguous name. It needs a running map. Call it on the host. Guests on a matching map receive the current settings. Saving preserves the settings in the matching .rows file. A player's Lighting limit still applies.
