# Shots and race times

## Count shots

Fire both barrels into a wall. With the default settings, that's one shot and 26 pellets. Use `on("shot", handler)` to count shots even when they miss, and `damage` to find out what they hit.

```luau
on("shot", function(me, info)
    log.info(me.id, info.weapon, info.mode, info.count)
end)

on("reload", function(_, info)
    log.info(info.weapon, "added", info.count, "loaded", info.loaded, "left", info.reserve)
end)

on("weapon_change", function(_, weapon, previous)
    log.info(previous, "to", weapon)
end)
```

All three handlers receive the local player first. After the next `tick`, the loader delivers weapon events and deaths in the order it saw them. It delivers any left at the exit before `run_finish`, or before `map_end` if you leave another way. You can read the figures but cannot change them. Return values have no effect.

### shot

`info.weapon` names the weapon in hand. `info.mode` is `"primary"` or `"alt"`. `info.count` counts what left the weapon in that firing action. Firing a single barrel gives the primary mode even if you asked for both. A changed pellet count works too. A dry click, an interrupted switch and an action that produced nothing give no shot.

Swinging or throwing the tool counts. Kicks, placing a mine, using a kit and setting off a charge you already threw give no shot. [Shot Counter](recipes.md#shot-counter) puts both counts on the screen.

### reload

`info.count` is the amount that moved from the reserve into the weapon. `info.loaded` and `info.reserve` are the two amounts straight afterwards. Each transfer gives one event, so you can count shells even if the player breaks off a long reload. Pressing reload with a full gun does nothing.

### weapon_change

The second argument is what the player now holds. The third is what they held before. Asking for another weapon can come much earlier. The first check after a load or spawn sets the starting hand. A change between checks counts when the game next updates the weapon. Names include `gun_tool`, `gun_pistol`, `gun_shotgun`, `gun_subgun`, `gun_remote`, `gun_launcher`, `gun_flame`, `ammo_tripmine`, `gun_bloop` and `item_healthkit`. An empty or unknown hand gives `none`.

A guest can count their own shots, including misses. Only their game saw those shots leave the weapon. Other players see pictures of them. The host can get a hit report with several pellets added together. It cannot tell from that report how many shots the guest fired. Keep personal counts local. See [playing together](multiplayer.md#what-the-loader-already-shares).

## Time a map

```luau
on("run_finish", function(steps, info)
    if info.clean then
        log.info(info.map, steps, string.format("%.3f seconds", steps / 60))
    end
end)
```

### game.steps()

Read the number of completed simulation steps since this map started. It starts at zero, advances 60 times per game second and stops when the game accepts the exit. A pause adds nothing. Every step counts, even if several run in one frame. After a load it counts only what you played since loading. It returns `nil` outside the run, during demo playback or if this build lacks the clock.

### run_finish

`on("run_finish", function(steps, info) ... end)` runs once when the game first accepts the result. `steps` is the same integer as `game.steps()`. Compare integers and divide by 60 only for display. `info.map` names the map. `info.flag` is the game's exit flag, 1, 3 or 5.

Waiting to press Fire can increase `game.time()`. The finish step stays put. Keep choosing the next map in `map_end`. A forced advance such as `NEXTMAP` alone gives no finish. In co-op this measures when the local game accepts the team result. It cannot time each player's arrival.

`info` is read-only. `info.clean` is true only when all these fields are false.

| Field | Why it is set |
| --- | --- |
| `loaded` | The map came from a save. |
| `console` | The loader saw the console open during the run. |
| `practice` | A mod asked for practice or a ghost race, the game was in debug or test mode, or practice carried over from the previous map. |
| `rules` | A mod supplied gameplay data, difficulty settings changed, or a script changed play, for example by giving an item or cancelling a hit. |
| `jumped` | The loader could not trace the start to a new game, ordinary restart or accepted exit. This includes a direct jump to a map. |
| `session` | The game was in a network session, even briefly. |
| `gap` | The map clock disagreed with the steps counted, or the recorder missed a pose. |

These are local checks. They cannot prove a score to another player. Keep times for different maps, builds, difficulty settings and mods separate.

### game.practice()

Call this as soon as you turn on a practice aid. The mark carries over to following maps. A new game, loading a slot and joining a friend's game clear it, and a save does not keep it. If an aid stays on, call this again in `map_start`. Asking for a solo ghost race marks practice even when a load prevents recording.

## Race a ghost

Copy [ghost_race](../../examples/ghost_race) to `mods/ghost_race`, enable **Ghost Race** in **MODS** and restart the game. Start a map alone and finish it. Start it again on the same difficulty with the same mods. A blue figure follows your fastest complete route. Only you can see it. The ghost makes no sound and has no physical presence. You might see it through a closed door, but it can't open one.

Press the night vision key to hide or show the figure and clock. The key still works in the game. To use a different binding, change `toggle` at the top of [the script](../../examples/ghost_race/scripts/main.luau) to another [action](../spec/luau-api.md#events). Hiding the drawing leaves recording on. To leave practice, disable the mod, restart and start a new game.

The script takes three places from your best route, one at each quarter of the time. Cross each place in the same direction within 96 units of the old path. A plus sign means you came through later, a minus sign means earlier. If you miss a split you can still get the next one. When two splits share a spot, the earlier one counts first.

### ghost.race(limit, mode)

To follow your last whole run with a single marker, put this in your script.

```luau
on("map_start", function()
    ghost.race(36000)
end)

on("ui_draw", function()
    local pos = ghost.pose()
    if not pos then return end
    local x, y = ui.project(pos)
    if x and y then ui.text(x, y, "+", {align = "center"}) end
end)
```

Call once per mod in `map_start`. Give a whole number from 1 to 108000 for the most steps you will keep. The optional mode is `"last"` for the last complete route or `"best"` to replace it only with a faster one. Each mode has its own file. The call returns the old route's length in steps, 0 for the first run or `nil` if it could not start.

Only a fresh solo run can record. A load, a jump, opening the console, a session, changing difficulty settings during play or a gap rules out the route. You can race with gameplay mods. If a script moves the player with `set_pos`, for example to a checkpoint, the recording stops. Quitting, dying or passing the limit leaves the previous file alone, even if an exit follows. Ghost races are practice. They never submit times or count towards campaign or floor records.

### ghost.pose(step)

Returns two vectors from the previous file. The first is the player's centre and the second holds yaw and pitch in degrees, then zero. Omit `step` for the current step or give a whole step from 1 to 108000. Step 1 is the first completed step. A missing pose gives `nil`, including before step 1 and after the old finish. Use `ui.project` inside `ui_draw` to draw it.

### ghost.status()

| Result | Meaning |
| --- | --- |
| `"off"` | No race, or a network session is open. |
| `"recording"` | Collecting one pose per step. |
| `"invalid"` | This run can no longer replace a route. |
| `"full"` | The run passed your step limit. |
| `"saved"` | The complete route was saved at the exit. |
| `"kept"` | The previous best was as fast or faster. |
| `"error"` | The loader could not allocate, read or write the track. |
| `nil` | This build lacks the recorder or you spent the call budget. |

### Files

Look under `modsaves/<mod>/` for `last-<key>.nxg` or `best-<key>.nxg`. The key depends on the game build, map name and map data, difficulty settings and enabled mods in load order. The loader needs both the mesh and zone data, including loose files. A mover script can be empty. Moving an exit in the zone file starts a fresh race. These files are separate from saves and the script store.

When two games share a folder, the loader uses the `.nxg.lock` file beside each track to let one game save at a time. Leave that file in place. The loader checks the best again at the exit. If it cannot get the lock or read the track, it leaves the file alone and reports `"error"`.

Each step takes 20 bytes. A file has a 72 byte header and holds at most 2,160,072 bytes. Up to eight mods can race at once. They share the current recording and each reads its own old file. The loader checks the size and checksum before using a route. If a file is damaged or you lower the limit below its length, the loader leaves it alone. Move the file aside with the game closed to start again.
