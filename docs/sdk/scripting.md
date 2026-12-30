# Script a mod in Luau

Press F4 in [Quarry](editor.md) to open the script window. Pick a thing and choose what should happen. Quarry creates the files and writes the first lines for you. It also completes names and underlines mistakes. See [Scripts in Quarry](../editor/scripts.md) for the controls.

Without Quarry, set `script = scripts/main.luau` in `mod.txt`. Put this code in `scripts/main.luau` to count monsters and show the first one’s health in the log.

Each mod has its own state. The loader compiles source and runs each main chunk in load order. Register handlers and define messages there. Wait for a map before using the world. Start drawing after the HUD, in `ui_draw`.

```luau
local world = require("zt/world")

on("map_start", function(map, from_save)
    local monsters = world.find("beast_*")
    local found, total = world.secrets()
    log.info(map, if from_save then "loaded" else "new", #monsters, "monsters")
    if total then log.info("Secrets", found, "of", total) end
    local first = monsters[1]
    if first and first.hp_max then log.info(first.kind, first.hp, "of", first.hp_max) end
end)
```

Load your own `scripts/util/maths.luau` with `require("util/maths")`. A module runs once per state. Circular imports raise an error. Each built-in below is also a global under its short name, except `zt/sync`, which needs `require`.

## Pick an event

| Event and arguments | When to use it |
| --- | --- |
| `map_start(map, from_save)` | Find the initial entities here. `from_save` is true on a [loaded save](#a-loaded-save-starts-the-map-again), false on a new map or restart. |
| `map_end(map, reason)` | Leaving a map. The reason is `exit`, `death`, `load`, `quit` or `other`. |
| `run_finish(steps, info)` | The game accepted the exit. Read [the finish time and flags](runs.md) here. |
| `tick(dt)` | One simulation step. Time is in seconds. |
| `spawn(ent)` | A new entity appears during play. Initial map population is excluded. |
| `damage(ent, info)` | Before a hit on a player, monster or breakable thing. Return a number to change the amount, `false` to cancel or nothing to leave it alone. |
| `death(ent, killer)` | Once per life for a monster or the local player. Just after the next `tick`, or before `run_finish` or `map_end` if either comes first. The killer can be nil. |
| `shot(player, info)` | A [local shot](runs.md) left the weapon. Read `info.weapon`, `info.mode` and `info.count`. |
| `reload(player, info)` | Rounds moved. Read the weapon, count, amount loaded and reserve in the [reload report](runs.md). |
| `weapon_change(player, weapon, previous)` | The [weapon in hand](runs.md) changed. |
| `input(action, down)` | A bound control was pressed (`true`) or released (`false`). A handler can only observe it. |
| `pickup(player, item)` | Before pickup. Return `false` to cancel in solo play or as host. |
| `pickup_taken(player, kind, pos)` | Once after the game gives the player an item. A full player who leaves it on the floor gets no event. |
| `zone_enter(zone, ent)`, `secret_found(n)` | An entity entered a trigger zone, or the player found the nth secret on this map. |
| `ui_draw()` | The loader calls this handler once per rendered frame while the map is in view. It skips the call while the pause menu is open or after the map has ended. |
| `save(slot)`, `load(slot)` | After the slot and sidecars are written, or after a save was loaded. |
| `net_session_start(is_host)`, `net_session_end(reason)`, `net_join(peer, name)`, `net_leave(peer, reason)` | A session or its peer list changed. |

Register with `on("event", handler)`. Handlers run in mod load order, then in registration order. A campaign-scope mod receives events only in its own active campaign. The scenes behind the main menu give no events. Returning `false` in `pickup` stops later handlers. On a guest the game still tries to give the item.

In `death`, you can read `ent.kind`, `ent.pos`, `ent.ori` and `ent.id` even if the body has gone. Health is 0 and `alive` is false. If the body burst, the handle goes stale after the handler. A monster that gets back up can die again. One that the map takes away has not died. Barrels, crates and glass take hits but give no `death`. A fallen monster can still take hits. A dead player gives no `damage`. Losing health without a hit, for example on a hard landing, gives none either. A guest can change hits only on their own player. See [multiplayer](multiplayer.md#what-the-loader-already-shares).

`input` follows the player's bindings for keys, mouse and pad. You hear the press even if the game ignores it. If the player has set run or crouch to toggle, they stay down until the next press. The menu stops events and the console counts all actions as released. Individual weapon keys and the mouse wheel give no event. See the [action names and kinds of hit](../spec/luau-api.md#events).

### Hear when a player takes something

`kind` is the item’s name and `pos` is where it lay. In a session each player takes a separate copy. A host script hears only the host’s pickups. Both events cover items the game offers to the player. A weapon given directly can bypass them. Wait for `tick` to spawn a monster or open a door in response.

```luau
on("pickup_taken", function(who, kind, pos)
    log.info(who.id, "took", kind, "at", pos)
end)
```

### Halve the damage a brute takes

`info.amount` starts with the raw hit, before armour, difficulty and the target's rules. `info.source` is the attacker or nil. Each handler sees the amount the last one left. Returning `false` stops the chain. A push from the hit still counts.

```luau
on("damage", function(ent, info)
    if ent.kind == "beast_brute" then
        return info.amount / 2
    end
end)
```

### Show the last hit over a monster

Only monsters have an `awake` value. Keep the position so the number stays visible for half a second even if the hit kills the monster.

```luau
local pos, amount, untilTime

on("map_start", function()
    pos = nil
end)

on("damage", function(ent, info)
    if ent.awake == nil or not ent.alive then return end
    local at = ent.pos
    if at then
        pos = at + vector.create(0, 120, 0)
        amount = tostring(info.amount)
        untilTime = game.time() + 0.5
    end
end)

on("ui_draw", function()
    if pos and game.time() < untilTime then
        local x, y = ui.project(pos)
        if x and y then
            ui.text(x, y, amount, { align = "center" })
        end
    end
end)
```

### Draw a laser pointer

Trace from the player's eye and put a red dot on the first thing the line meets. Skip the player's own body.

```luau
on("ui_draw", function()
    local eye, dir = player.view()
    if not eye or not dir then return end
    local hit, point = world.raycast(eye, eye + dir * 8192, player.get())
    if hit and point then
        local x, y = ui.project(point)
        if x and y then
            ui.rect(x - 0.002, y - 0.003, 0.004, 0.006, 0xFF2020FF)
        end
    end
end)
```

### A loaded save starts the map again

A save records the store, not your script variables. Reset temporary variables in `map_start`. Loading runs these steps in order.

1. The loader puts the stores back to what they held when the save was made.
2. `map_start(map, true)` runs. `store.get` gives the saved values here, and what you `store.set` here stays.
3. `load(slot)` runs.

This key gives one gift per map in the current store. Reloading a save made after the gift or visiting again gives no second gift.

```luau
on("map_start", function(map)
    if store.get("gift_" .. map) then
        return
    end
    player.give("gun_shotgun")
    store.set("gift_" .. map, true)
end)
```

Editing `mod.txt` or an indexed mod file changes the mod hash. Older saves then give “Mods changed since this save”. To load your older test saves anyway, set `allow_hash_mismatch = 1` in `mods/active.txt`. Your players meet the same refusal after an update of your mod, unless the update [names the older version](campaigns.md#update-a-mod-without-losing-saves).

Quick saves count as saves. A death also restarts the map, with `map_end(map, "death")` before the new `map_start`, and leaves the stores as they are.

Handlers cannot wait. An event you cause runs after the current one finishes. The loader queues up to 256 events per tick or frame and warns when it drops the rest.

If a handler fails, the loader writes the error and its location to `log.txt`, then runs the next handler. Look for a warning in the mod list. The mod's page names the event and log.

## Draw a page

Draw your own menu in `ui_draw` during a map. There is no separate menu call and `ui_draw` never runs in the main menu. Draw the background first. Later drawings cover earlier ones. Put pictures in `ui/`. This page appears for ten seconds after map start.

```luau
local shown_until = 0

on("map_start", function()
    shown_until = game.time() + 10
end)

on("ui_draw", function()
    if game.time() > shown_until then
        return
    end
    ui.rect(0.25, 0.2, 0.5, 0.5, 0x101820E0)
    local aspect = ui.aspect()
    if aspect then
        local width = 0.13 / aspect
        ui.image("ui/badge.png", 0.5 - width / 2, 0.23, width, 0.13)
    end
    ui.text(0.5, 0.4, "Station rules", { size = 0.05, align = "center" })
    ui.text(0.5, 0.52, "Find the three switches", { align = "center", color = 0xFFD040FF })
end)
```

The picture is the file `mods/<your mod>/ui/badge.png`. The game cannot see this folder, so its names never clash with game files. Pictures you already ship in `assets/`, `maps/` or `mapskin/` can be drawn too, under their path in your mod. If a picture fails to appear, `mods/loader.log` says `ui.image cannot use <path>`. To keep a square after a resize, divide its height by `ui.aspect()` for the width on every draw.

## Choose a module

| Module | Calls and results |
| --- | --- |
| `zt/world` | `map_name()` gives the game-facing name. `map_info()` includes `name`, `local_name`, `mod`, `campaign`, `episode`. All but `name` are nil on base maps. `secrets()` gives the number found and the total for this map, or nil if unavailable. |
| `zt/world` | `find(kind)` returns all live matches. Use `"beast_*"` for monster names, `"ammo_*"` for ammunition and `"*"` for all kinds. Keep the handles if you can. Each search for a prefix scans the map. |
| `zt/world` | `spawn(kind, pos, ori?)` creates a monster and returns a handle, or nil. See [names of things](#names-of-things). `trigger(tag)` opens doors and unlocks an [exit button](campaigns.md#keep-the-exit-shut-until-a-goal-is-reached) with that tag. Write the whole number from the plan or the map editor as text, for example `world.trigger("12")`. Zero, fractions and numbers outside −2,147,483,648 to 2,147,483,647 fail. `true` means the game accepted the call, even if nothing listens. See [branching](campaigns.md#start-and-finish-an-episode) for `set_next_map(name)`. |
| `zt/world` | `raycast(from, to, ignore?)` gives true, the point and the first entity hit (nil for a wall), or false on a miss. It skips the entity you name and up to eight things the line starts inside. A stale `ignore` counts as none. Hidden things can be hit. |
| `zt/player` | `get()` returns the local player or nil outside a map. `view()` gives the eye and unit direction from the previous step, or nil outside a map or while a map camera has the view. `give(kind)` puts one of the [pickups below](#give-names) at his feet and returns success. `set_down(true)` [marks him down in co-op](multiplayer.md#mark-a-player-down). Use `set_down(false)` to clear the mark. Both return false outside a map or if he is dead. |
| `zt/game` | `skill()` returns the lower-case skill name and numeric ID. `time()` gives seconds since map start. `build()` gives the game build. |
| `zt/ui` | `aspect()` gives picture width divided by height, or nil if the size is unknown. In `ui_draw`, use `text(x, y, s, opts?)`, `rect(x, y, w, h, color)` or `image(path, x, y, w, h)`. `project(pos)` gives the screen coordinates for `text` in `ui_draw`, or nil behind the camera or far outside the picture. Use `message(s)` for a one-line notice during play. |
| `zt/store` | `get(key)`, `set(key, value)` and `del(key)` access this mod's persistent data. |
| `zt/assets` | `read_text(path)` reads up to 1 MiB of `.txt`, `.gd`, `.script` or `.luau` in this mod. Put your own text files in `ui/`, for example `ui/story.txt`. Returns text, or nil and a reason. |
| `zt/log` | `info(...)` and `warn(...)` write to this mod's `log.txt`. `print(...)` uses info level. |
| `zt/net`, `zt/sync` | Define messages, send to peers and replicate host state. See [multiplayer](multiplayer.md). |

An entity has `kind`, `pos`, `ori`, `alive` and `id`. Health is `hp`. For a boss bar divide it by `hp_max`, the starting health even after loading a save. Health can exceed that number. Either field can be nil. Other players have no `hp_max`. Positions are vectors in game units. `ent.vel` gives speed in units per second. It can read zero for a moving door or lift, and it is nil for other players and for monsters on a guest. `ent.awake` is false until a monster wakes up and nil for other things. Orientation is a vector with the yaw in degrees first. The second number is the pitch of the view for the local player and 0 for everything else. The third is always 0. Check `alive` before reusing a handle. On a stale handle it is false, `id` keeps its value, other fields read nil and methods fail. `ent:set_hp(hp)` clamps to the type maximum, or to 200 for the player (more if a mod sets a higher `player.start_health`), and returns false for 0 or less. `ent:set_pos(pos)` clamps to map bounds. For the player and monsters `pos` is the middle of the body, which is 80 above the floor when the player stands. Both return false for another player. A guest cannot use `set_hp` even on their own player. Move monsters on the host, as guests follow its positions. A local entity index is only stable for the life of the handle.

In a session, `ent.peer` gives the player's number in `net.peers()`. For the local player it matches `net.self()`. It reads nil on other entities, on stale handles and outside a session.

### Hurt, kill or push a thing

- `ent:hurt(amount, source?)` gives a normal hit of kind `script`. Use more than 0 and at most 1,000,000.
- `ent:kill(source?)` kills outright. No `damage` handler can stop it. Monsters and the player still give `death`.
- `ent:push(speed)` takes a vector in units per second. Heavy things move less and some ignore the push.

True means the game accepted the order. It carries it out just after the `tick` handlers, or after the next `tick` if you ask later in the step. A dead target or stale handle gives false. So do `hurt` and `kill` on things without health. Leave out the source or pass nil if there is no attacker. In [multiplayer](multiplayer.md), guests can only push their own player. Of these orders, only `hurt` works on another player, and only from the host.

## Names of things

`kind` and the names you give to `find` and `spawn` are those of the map files:

| Thing | Name | Can be spawned |
| --- | --- | --- |
| Monster | Its name in the [monster table](../spec/gamedata.md#monster-health), such as `beast_brute` | Yes |
| Pick-up | Its name in the map, such as `food_soda`, `ammo_shell`, `item_healthkit` or `item_redkey` | No. `player.give` can hand [these](#give-names) to the player |
| Player | `player`, for this player and in a session for every other player who is alive and up | No |
| Trigger, door, light and everything else | The game's own class name, such as `xTrig` for a trigger zone | Only things that need no further settings |

A few monster names share one class, for example `beast_undead` and `beast_unclimb`. `find` returns both for either name. A single `*` at the end matches any remaining letters of `ent.kind`, even none. Use up to 64 bytes including the star. The search counts as one call. Reading `kind` on each result costs one more call per thing. A name that no thing in the game has gives one warning in `log.txt`, as do a wrong `player.give` name, a tag that is no number and an unknown map.

## Draw limits

Coordinates run from (0, 0) at top left to (1, 1) at bottom right. Use `0xRRGGBBAA` for colours. The last two digits set opacity. `FF` is solid and `00` is invisible. Add `FF` to a web colour such as `0xFF8000`.

- Each mod can draw 512 times per frame.
- Text takes up to 256 bytes. Nonprintable or non-ASCII bytes appear as `?`. Set `size` to 0.01–0.2 of screen height (default 0.03). Other options are `color` and `align` (`left`, `center`, `right`).
- Each mod can cache 64 PNGs totalling 64 MiB. Each costs its file size or its decoded size, whichever is larger. Use 8 bits per channel. The game cannot read 16. The game draws images at the size you request. The loader frees textures at map changes and reloads them on the next draw.
- Messages last two seconds. Each mod can send four per second, up to 128 bytes each. Messages sent during fade-in wait for the picture, so players can read them even from `map_start`.

## Controlling things

Use `format = 2` in mod.txt for these calls and for supplies below. They need Nextural 1.1.0-beta.11 or later. Run them from a tick while the map is open. Each call affects this copy of the game. In co-op let the host decide and relay steps to the guests. Keep monster orders on the host. [Rules](../editor/scripts.md) takes care of that.

`world.control(thing, action)` returns true when it accepts the request. Movement takes time. Get a fresh entity after a load. Store persistent requests by map and thing, then apply them again after loading. A native save records the position of a moving panel. A script's orders to stop, lock, hide or freeze need restoring.

| Thing | Actions |
| --- | --- |
| Ordinary sliding doors, use and key doors, destination gates and simple lifts | `open`, `close`, `stop`, `lock`, `unlock`, `keep_open` |
| Crate, office chair or fixed mover decoration | `hide`, `show` |
| Live enemy | `freeze`, `wake` |

Opening moves towards the last stop and closing towards the first. Lock closes the panel and holds it. Unlock releases the hold and keeps any key requirement. An explicit movement order replaces a hold. A blocked closing request reopens the panel. Give players a way out on each side. Avoid crushing or explosive movers, linked leaves, swinging doors and winding paths. Use ordinary two-stop movers. A stopped or locked lift releases after ten seconds. A stopped or locked door releases after that time if a player is nearby. A hidden piece no longer blocks the way. Show can fail while a player is in the space.

`world.pickup("ammo_shell", at)` creates a pick-up and gives its entity or nil. The game clamps outside points to the map bounds. It takes the same names and shares the same limits as `player.give` and `world.spawn`. Each guest needs a local copy. For a music change, place Music, choose a track and call `world.trigger` with its tag.

## Supplies

`player.inventory(kind)` gives the amount the local player has now, or nil for an unknown kind or unavailable player. `player.take(kind, amount)` subtracts a whole number up to 9999. `player.set_inventory(kind, amount)` sets the total. Both return true on success. Each player has a separate inventory in a save. Reloading the host's slot can restart a guest with different supplies.

| Kind | Amount to set |
| --- | --- |
| `health`, `armour` | 1–200 health, 0–600 armour |
| `item_redkey`, `item_bluekey`, `item_greenkey` | 0–9999 |
| `gun_tool`, `gun_pistol`, `gun_shotgun`, `gun_subgun`, `gun_remote`, `gun_launcher`, `gun_flame`, `gun_tripmine`, `gun_bloop` | 1 to own it, 0 to lose it and its ammunition |
| `ammo_pistol`, `ammo_shell`, `ammo_mach`, `ammo_remote`, `ammo_grenade`, `ammo_flame`, `ammo_tripmine`, `ammo_bloop`, `item_healthkit` | 0–999 including loaded rounds or first aid charge |

Taking ammunition uses the reserve first. Remote charges and mines also set ownership. Taking health leaves at least one point. `player.take("everything", 1)` clears these weapons, ammunition, first aid, keys and armour. Health, equipment and temporary powers remain. The player can still kick.

## Give names

`player.give` accepts only the names below. The game decides whether the player can take the pickup. If the player can't carry any more, the pickup stays on the floor. A pickup on the floor counts as a spawned entity, so give things when the player needs them and not in every tick.

| Group | Names |
| --- | --- |
| Guns | `gun_tool`, `gun_pistol`, `gun_shotgun`, `gun_shotgun_low`, `gun_subgun`, `gun_remote`, `gun_launcher`, `gun_launcher_low`, `gun_flame`, `gun_bloop` |
| Ammunition | `ammo_pistol`, `ammo_shell`, `ammo_shell3`, `ammo_mach`, `ammo_remote`, `ammo_grenade`, `ammo_grenade3`, `ammo_grenadebox`, `ammo_flame`, `ammo_tripmine`, `ammo_bloop`, `ammo_box` |
| Items | `item_healthkit`, `item_hp`, `item_heart`, `item_chocbar`, `item_redkey`, `item_bluekey`, `item_greenkey`, `item_boot`, `item_scuba`, `item_nightvision` |
| Food | `food_soda`, `food_burger`, `food_sixpack` |
| Armour | `armor_low`, `armor_med`, `armor_high` |
| Power-ups | `powerup_bucket`, `powerup_damage`, `powerup_sphere` |

Each player has a separate inventory. In [Horde Co-op](../../examples/horde_coop/scripts/main.luau) the host shares the number of boxes of shells for the wave. Each game queues its own supplies and calls `player.give` for its own player.

## Keep state between maps

Store booleans, finite numbers, strings or flat tables. Table keys may be finite numbers or strings. Values in a table must be scalars. Tables may contain 256 entries. Top-level keys are 1–64 bytes of UTF-8 text without a zero byte, so convert numbers with `tostring`. Avoid `string.pack`. Limits are 16 KiB per serialised value, 256 KiB per mod per context and 4,096 entries per store file. Check the success result of `store.set`. On failure the second result explains why and the old value survives. `get` returns a copy of a table. Call `set` to write it back.

Campaign-scope stores live in `modsaves/<mod_id>/<campaign>/store.dat`. **New** starts the campaign with an empty one. Global stores live in `modsaves/<mod_id>/store.dat`, and **New** leaves them alone. The loader writes at map end, after save and at exit. A loaded save brings back the store it was made with, before `map_start`. If the save holds nothing for your mod, the store is empty.

## Stay within a tick

| Per-mod budget | What happens at the limit |
| --- | --- |
| Main chunk and all its imports, 200 ms | Overrun or main-chunk failure stops the script immediately. |
| All handlers of one tick together, 2 ms. All handlers of one other event or frame, such as `ui_draw`, 20 ms | An overrun aborts the call. Three CPU strikes within 10 seconds stop the script. |
| All handlers run by network messages in one frame, 2 ms | The mod's next messages wait for a later frame. No strike. |
| 50 handler errors within 10 seconds | The loader stops the script for the session. Errors in handlers for messages, shared variables, `net_join` and `net_leave` do not count, and no more than 50 of them in 10 seconds are logged. |
| Memory, 32 MiB default, 64 MiB maximum | Allocation past the cap stops the script, even inside `pcall`. All scripts together may use 128 MiB. If they need more, the script that holds the most is stopped. Only memory in use counts, not the caps, so any number of small scripts can run. |
| One source file, 256 KiB. All source files of a mod, 2 MiB | `require` fails. A module that could not be read or compiled is not tried again. |
| 2,000 API calls and 16 calls of `world.spawn` and `player.give` per tick. 256 entities still in the map from them, including corpses, 512 for all mods together | Calls over a limit return their failure value. The loader warns once per tick. |
| 64 calls of `hurt`, `kill` and `push` together per tick | Further orders return false. If a hit handler causes another hit, the chain can continue for three such steps before orders return false. |
| 64 calls of `world.raycast` per tick, 32,768 units per line and 262,144 units in total | A ray over any limit returns false. |

Spread a floor search over several ticks. [Horde Co-op](../../examples/horde_coop/scripts/ground.luau) gives its search coroutine up to 24 rays per tick and keeps using the previous list of places until the new one is complete. If a tick is cut short, check `coroutine.status` on the next tick and start a fresh search if the old one is dead.

CPU budgets count script time. They exclude other programs and time the game spends answering calls. When checking for a frozen picture, the loader ignores time spent drawing and pauses when the game thread did not run, but still counts waits for other game calls. A call stops after 2 seconds including game time.

The loader stops scripts that repeatedly freeze the picture or hold up the game for more than half the time over several seconds. It stops the worst offender first. Messages from other players have a separate budget. A handler for another mod's action, such as `spawn`, can spend 2 ms of that mod's budget.

A stopped script receives no more calls until the game is restarted. The rest of the mod stays active. The campaign is still in the menu, its saves load, and its files and gameplay numbers stay in use. The player is told which script stopped and why. If the campaign cannot be finished without its script, write `script_required = 1` in `mod.txt`, and the whole mod is switched off instead. Spawned entities remain and the last written store survives. Achievements stay blocked until exit.

The sandbox restricts Luau's string, table, math, UTF-8, bit, vector, buffer and coroutine libraries. Use the mod APIs for files. Scripts cannot use native code, bytecode, OS or debug access, dynamic loaders or raw networking. The only garbage collection query is `collectgarbage("count")`.

- Each mod gets a random seed per session. `math.randomseed` does nothing.
- Sort keys when order matters. Outside the list part of a table, `pairs` order can differ between starts and between players.
- Pattern subjects fit 4 KiB and patterns fit 256 bytes. A `string.rep` result fits 1 MiB. A `string.split` separator fits 256 bytes. Strings read as numbers fit 1,023 bytes.

See the [full sandbox environment](../spec/sandbox.md#environment).
