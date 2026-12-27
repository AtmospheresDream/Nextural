# Script a mod in Luau

Point `script` at your main `scripts/*.luau` file. Each mod has its own state. The loader compiles source and runs each main chunk in load order. Register handlers and define messages there. Wait for a map before using the world. Start drawing after the HUD, in `ui_draw`.

```luau
local world = require("zt/world")

on("map_start", function(map)
    local count = #world.find("beast_brute")
    log.info(map, "brutes at start", count)
end)
```

Load your own `scripts/util/maths.luau` with `require("util/maths")`. A module runs once per state. Circular imports raise an error. Each built-in below is also a global under its short name, except `zt/sync`, which needs `require`.

## Pick an event

| Event and arguments | When to use it |
| --- | --- |
| `map_start(map)` | Initial entities have spawned. Find them here. It also runs each time the player loads a save, on the saved map with the saved monsters, and `load(slot)` follows. So do not count a visit or hand out a gift here without looking into `zt/store` first, see [below](#a-loaded-save-starts-the-map-again). |
| `map_end(map, reason)` | Leaving a map. The reason is `exit`, `death`, `load`, `quit` or `other`. |
| `tick(dt)` | One simulation step. Time is in seconds. |
| `spawn(ent)` | A new entity appears during play. Initial map population is excluded. |
| `pickup(player, item)` | Before pickup. Return `false` to cancel. |
| `zone_enter(zone, ent)`, `secret_found(n)` | An entity entered a trigger zone, or the player found the nth secret on this map. |
| `ui_draw()` | Draw once per rendered frame while the map is in view. Not called while the pause menu is open or after the map has ended. |
| `save(slot)`, `load(slot)` | After the slot and sidecars are written, or after a save was loaded. |
| `net_session_start(is_host)`, `net_session_end(reason)`, `net_join(peer, name)`, `net_leave(peer, reason)` | A session or its peer list changed. |

Register with `on("event", handler)`. Handlers run in mod load order, then in registration order. A campaign-scope mod receives events only in its own active campaign. The scenes behind the main menu give no events. Returning `false` in `pickup` cancels the pickup and stops the chain.

Three events are planned but never happen on game build 17658549: `damage`, `death` and `input`. You can register a handler for them, and `log.txt` then warns that the event is not supported. To notice a death, keep the handles from `spawn` and `world.find` and check `alive` in `tick`:

```luau
local watched = {}

on("map_start", function()
    watched = world.find("beast_brute")
end)

on("tick", function()
    for i = #watched, 1, -1 do
        if not watched[i].alive then
            table.remove(watched, i)
            ui.message(#watched .. " brutes left")
        end
    end
end)
```

### A loaded save starts the map again

A script keeps nothing in its variables across a load. What happens, in this order:

1. The loader puts the stores back to what they held when the save was made.
2. `map_start(map)` runs. `store.get` gives the saved values here, and what you `store.set` here stays.
3. `load(slot)` runs.

To do something once per visit and not again after a load, remember it in the store:

```luau
on("map_start", function(map)
    if store.get("gift_" .. map) then
        return
    end
    player.give("gun_shotgun")
    store.set("gift_" .. map, true)
end)
```

Every edit to a file of your mod locks the saves you made before it: they are refused with “Mods changed since this save”. To load your older test saves anyway, set `allow_hash_mismatch = 1` in `mods/active.txt`. Your players meet the same refusal after an update of your mod, unless the update [names the older version](campaigns.md#update-a-mod-without-losing-saves).

Quick saves count as saves. A death also restarts the map, with `map_end(map, "death")` before the new `map_start`, and leaves the stores as they are.

You cannot wait inside a handler. If your handler causes another event, that event comes after the current one is finished. Up to 256 events per frame can wait like this, and the rest is dropped with a warning. An error in a handler is written to `log.txt` with its place in the script, and the next handler runs. The mod list marks the mod with a warning, and its page names the event and the log.

## Draw a page

There is no separate call for a menu page. Draw one yourself in `ui_draw`: a rectangle as the background, then text and images on top. Things drawn later cover what was drawn earlier. `ui_draw` runs in a map only, not in the main menu. Pictures go into the `ui/` folder of your mod. This page shows for ten seconds after a map starts:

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
    ui.image("ui/badge.png", 0.45, 0.23, 0.1, 0.133)
    ui.text(0.5, 0.4, "Station rules", { size = 0.05, align = "center" })
    ui.text(0.5, 0.52, "Find the three switches", { align = "center", color = 0xFFD040FF })
end)
```

The picture is the file `mods/<your mod>/ui/badge.png`. The game cannot see this folder, so its names never clash with game files. Pictures you already ship in `assets/`, `maps/` or `mapskin/` can be drawn too, under their path in your mod. If a picture stays away, `mods/loader.log` says `ui.image cannot use <path>`. For a square picture on a 4:3 window, the height value is 4/3 of the width value.

## Choose a module

| Module | Calls and results |
| --- | --- |
| `zt/world` | `map_name()` gives the game-facing name. `map_info()` includes `name`, `local_name`, `mod`, `campaign`, `episode`. The last three are nil on base maps. `find(kind)` returns up to 256 matches. Dead monsters are left out. Use `"*"` for any kind. A search looks at everything on the map, 600 things on a big one, and took 2 to 3 milliseconds there in a test, so search when a map starts and once in a while, not in every tick, and keep the handles. |
| `zt/world` | `spawn(kind, pos, ori?)` creates a monster and returns a handle, or nil. See [names of things](#names-of-things). `trigger(tag)` sets off everything that carries this tag: it opens doors and unlocks an [exit button](campaigns.md#keep-the-exit-shut-until-a-goal-is-reached). It returns false for a tag that is not a number, and true otherwise, even if nothing carries the tag. The tag is the whole number from the plan or the map editor, written as text: `world.trigger("12")`. See [branching](campaigns.md#start-and-finish-an-episode) for `set_next_map(name)`. |
| `zt/player` | `get()` returns the local player or nil outside a map. `give(kind)` puts one of the [pickups below](#give-names) at his feet and returns success. |
| `zt/game` | `skill()` returns the lower-case skill name and numeric ID. `time()` gives seconds since map start. `build()` gives the game build. |
| `zt/ui` | In `ui_draw`, use `text(x, y, s, opts?)`, `rect(x, y, w, h, color)` or `image(path, x, y, w, h)`. Use `message(s)` for a one-line notice during play. |
| `zt/store` | `get(key)`, `set(key, value)` and `del(key)` access this mod's persistent data. |
| `zt/assets` | `read_text(path)` reads up to 1 MiB of `.txt`, `.gd`, `.script` or `.luau` in this mod. Put your own text files in `ui/`, for example `ui/story.txt`. Returns text, or nil and a reason. |
| `zt/log` | `info(...)` and `warn(...)` write to this mod's `log.txt`. `print(...)` uses info level. |
| `zt/net`, `zt/sync` | Define messages, send to peers and replicate host state. See [multiplayer](multiplayer.md). |

An entity has `kind`, `pos`, `ori`, optional `hp`, `alive` and `id`. Positions are vectors in game units. Orientation is a vector with the yaw in degrees first. The second number is the pitch of the view for the local player and 0 for everything else. The third is always 0. Check `alive` before reusing a handle. On a stale handle it is false, other fields read nil and setters fail. `ent:set_hp(hp)` clamps to the type maximum, and to 200 for the player. It needs a number above 0: a script cannot kill, and `set_hp(0)` returns false. `ent:set_pos(pos)` clamps to map bounds. For the player and monsters `pos` is the middle of the body, which is 80 above the floor when the player stands. Both return success. Use the host-assigned network ID for replication. A local entity index is only stable for the life of the handle.

## Names of things

`kind` and the names you give to `find` and `spawn` are those of the map files:

| Thing | Name | Can be spawned |
| --- | --- | --- |
| Monster | Its name in the [monster table](../spec/gamedata.md#monster-health), such as `beast_brute` | Yes |
| Pick-up | Its name in the map, such as `food_soda`, `ammo_shell`, `item_healthkit` or `item_redkey` | No. `player.give` can hand [these](#give-names) to the player |
| Player | `player`, for this player and in a session for every other player who is alive | No |
| Trigger, door, light and everything else | The game's own class name, such as `xTrig` for a trigger zone | Only things that need no further settings |

A few monster names share one class, for example `beast_undead` and `beast_unclimb`. `find` returns both for either name. To see every name on a map, log `kind` for each entry of `world.find("*")`. A name that no thing in the game has gives one warning in `log.txt`, as do a wrong `player.give` name, a tag that is no number and an unknown map.

## Draw limits

UI coordinates run from (0, 0) at top left to (1, 1) at bottom right. Colours are numbers with eight digits, `0xRRGGBBAA`. The last two are the opacity: `FF` is solid, `00` is invisible. A six-digit web colour such as `0xFF8000` needs `FF` added at the end. Text options are `size` (0.01–0.2 of screen height, default 0.03), `color` and `align` (`left`, `center`, `right`). Text is limited to 256 bytes. Nonprintable or non-ASCII bytes draw as `?`. A mod can draw 512 times per frame and cache 64 of its own PNGs totalling 64 MiB decoded. Save a PNG with 8 bits per channel: the game cannot read 16 bits per channel. Messages fit 128 bytes, up to four per second per mod. The game shows each one for two seconds. A message sent while a map fades in waits until the picture is there, so one sent in `map_start` can be read. Images are drawn at any size you ask for, and their textures are freed at every map change and loaded again when you draw them.

## Give names

`player.give` knows these names and no others. The game decides whether the player can take the pickup. If he is full, it stays on the floor. A pickup on the floor counts as a spawned entity, so give things when the player needs them and not in every tick.

| Group | Names |
| --- | --- |
| Guns | `gun_tool`, `gun_pistol`, `gun_shotgun`, `gun_shotgun_low`, `gun_subgun`, `gun_remote`, `gun_launcher`, `gun_launcher_low`, `gun_flame`, `gun_bloop` |
| Ammunition | `ammo_pistol`, `ammo_shell`, `ammo_shell3`, `ammo_mach`, `ammo_remote`, `ammo_grenade`, `ammo_grenade3`, `ammo_grenadebox`, `ammo_flame`, `ammo_tripmine`, `ammo_bloop`, `ammo_box` |
| Items | `item_healthkit`, `item_hp`, `item_heart`, `item_chocbar`, `item_redkey`, `item_bluekey`, `item_greenkey`, `item_boot`, `item_scuba`, `item_nightvision` |
| Food | `food_soda`, `food_burger`, `food_sixpack` |
| Armour | `armor_low`, `armor_med`, `armor_high` |
| Power-ups | `powerup_bucket`, `powerup_damage`, `powerup_sphere` |

In a session each player has his own things, so a script that wants to give something to everybody calls `player.give` in every game, for example when a message arrives. The [horde example](../../examples/horde_coop/scripts/main.luau) does this after each wave.

## Keep state between maps

Store booleans, finite numbers, strings or flat tables. Table keys may be numbers or strings. Values in a table must be scalars. Tables may contain 256 entries. Top-level keys are 1–64 bytes of text without a zero byte, so turn a number into a key with `tostring`, not with `string.pack`. Limits are 16 KiB per serialised value, 256 KiB per mod per context and 4,096 entries per store file. Check the success result of `store.set`. On failure the second result explains why and the old value survives. `get` returns a copy of a table. Call `set` to write it back.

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
| 2,000 API calls and 16 calls of `world.spawn` and `player.give` per tick. 256 live entities from them, 512 for all mods together | Calls over a limit return their failure value. The loader warns once per tick. |

The CPU budgets count only the time the script itself runs. Time taken by other programs, or by the game while it answers an API call, is not charged, but the player still waits for it. A single call that lasts 2 seconds, answers of the game included, is stopped in any case. Scripts that keep the game waiting for more than half of the time over several seconds, or that make the picture stand still again and again, are stopped too, beginning with the one that did the most of it. The time that handlers take for messages of other players does not count against the other work of the scripts. A handler for something that another mod did, such as a `spawn` event, may take 2 ms at that mod's expense.

A stopped script receives no more calls until the game is restarted. The rest of the mod stays: the campaign is still in the menu, its saves load, and its files and gameplay numbers stay in use. The player is told which script stopped and why. If the campaign cannot be finished without its script, write `script_required = 1` in `mod.txt`, and the whole mod is switched off instead. Spawned entities remain and the last written store survives. Achievements stay blocked until exit.

The sandbox provides Luau's string, table, math, UTF-8, bit, vector, buffer and coroutine libraries with restrictions. File access goes through the mod APIs. Native code, bytecode, OS and debug access, dynamic loaders and raw network access are unavailable. The only garbage-collection query is `collectgarbage("count")`. Randomness is seeded per mod and session. `math.randomseed` does nothing. `pairs` visits keys that are not part of a list in an order that differs from one start of the game to the next and between two players, so sort the keys when the order matters. Pattern subjects fit 4 KiB and patterns fit 256 bytes. A `string.rep` result fits 1 MiB, a `string.split` separator 256 bytes, and a string that is read as a number 1,023 bytes. See the [full sandbox environment](../spec/sandbox.md#environment).
