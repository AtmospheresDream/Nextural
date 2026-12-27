# Luau engine adapter

The adapter implements `nx_engine.h` for build 17658549. Its game-facing inputs are the verified address table and the entity, player/world, map, frame and UI behaviour notes cited in `addr/PROVENANCE.md`. The native fixture has a separate synthetic table.

## Loader integration

Install `nx_engine_binds` in modded mode. `nx_engine_init` copies the build ID, checks each entry's kind, type or calling convention and argument size, and returns 1 for a known build. Call it before exposing the API. The callbacks installed by `nx_engine_fill_api` use private state. The integration supplies `ctx`, `map_info`, `ent_peer`, `player_set_down`, `ui_project`, `want`, `ui_image`, `read_file` and `log_write`.

Call `nx_engine_map_reset()` at the start of every level or save load, before creating entities. It closes map access, drops entity records, class names and zone contacts, and invalidates any observation spanning the reset. Mark the map active with `nx_engine_frame(ctx, 1)` before dispatching `map_start` so handlers can enumerate the initial population. Subsequently call it once per simulation step. Pass 0 during out-of-map frames. Call `nx_engine_shutdown` on the main thread at teardown.

The host checks a handle's generation before using its ID. Resolution checks list membership, `ent.by_id`, `ent.id` and the removal byte. A missing free trampoline disables handles. Generations last for the process and never wrap. The step check reads tracked lives directly until `ent.freed` retires them. A ray reads the list after checking its bounds.

## Calls

| API member | Game data and behaviour |
|---|---|
| `in_map`, `build` | Return the map phase supplied by the integration and the matched loader build. |
| `map_bounds`, `ent_pos`, `ent_set_pos` | Read `map.bounds` and `map.bounds_max` as finite, ordered corners. Read or write the live entity's `ent.pos`. Writes clamp each component to these bounds. For a living player or monster, move `ent.body` with `vt.place` and call `vt.link` after writing `ent.pos`. Otherwise the next step would put them back. |
| `ent_gen`, `ent_alive` | Resolve the issued ID. A missing, replaced or removed entity returns generation zero and alive false. A corpse keeps its generation and is not alive: its health is zero or less. |
| `ent_kind`, `find` | Scan the current `ent.list` pointer array, skip holes and removed entities, and cross-check each candidate via `ent.by_id`. Match an exact kind or `*`, up to the caller's capacity and 256 results. A span of more than 65,536 slots fails validation. |
| `kind_registered` | Search the current `type.names` factory tree by key. Check the sentinel, count, node and key ranges, a bounded search depth and a non-null, executable constructor. Unknown keys cause no insertion. |
| `spawn` | Verify the factory key, both bounds, `ent.create` and the `ent.add` alias before construction. Pass an owned game string to the factory. For an unadded entity, set `ent.pos`, the spawn-position copy documented by the creation routine, and `ent.ori`, then call `ent.add`. Return the generation captured by the spawn detour only if it is still live after the sink returns. Invalid construction or a failed add disables further construction. The table provides no destructor for reclaiming an unadded object on that error path. |
| `ent_ori` | Convert the single `ent.ori` heading from radians to yaw in degrees. For the local player the yaw and pitch come from his view instead. Otherwise pitch reads as zero, and roll always does. Creation uses only yaw. |
| `ent_hp`, `ent_set_hp` | Read finite `ent.hp` and positive finite starting health from `ent.hp_max`. The ceiling is starting health for other entities and the higher of 200 and `player.start_health` for the player. The script API refuses writes by guests and writes to another player. Missing health support reads as nil. A lethal write returns false because a direct zero write bypasses the game's class-specific death logic. |
| `trigger` | Parse a nonzero signed decimal 32-bit tag and call `world.trigger` with the player's ID, or zero, and the message `open`. The script API carries only a tag. True means the call ran. The game suppresses repeat delivery to the same recipient within a step. |
| `player_get` | Read the current `player.entity` ID and resolve it with `ent.by_id` on each call. |
| `ent_peer`, `player_set_down` | Co-op supplies the peer number and keeps a down mark for each mod. The mark leaves local health alone. Other games see the player as down with zero health and keep the peer number. |
| `ent_vel`, `ent_awake` | Return speed in units per second, but not for a held monster, whose stored speed is not the one it is seen with. A monster is awake if its sleep byte is clear and its state is below 3500. Held monsters use their saved sleep flag. Neither read works on a friend's body. |
| `ent_order` | Queue a hurt, kill or push for a living target. Check its generation again before the call. Hurt uses the class's damage rules. Kill uses the player's kill slot or tries stronger hits on a resistant monster. Push takes units per second. A friend's body accepts only hurt. A guest can only push their own player. |
| `player_view`, `ui_project` | Read the eye and forward direction while the camera follows the player or has no target. Project a world point into the screen fractions used by `ui_text`. Points behind the camera or more than half a screen beyond an edge fail. |
| `raycast` | Trace the full line against the level and entities at radius 1. Skip the supplied ID and up to eight objects containing the start. Restore their flags and all mover contacts. The nearer hit wins, with ties going to the level. A level hit has an empty handle. Lines must be longer than zero and at most 32,768 units. |
| `skill`, `time` | Read `game.skill` and invoke `game.skill_name` with the ID in EAX and the output game string in ESI. Return the lowercase name and original ID. Convert `game.map_time` from steps to seconds at 60 steps/s. |
| `ui_text` | Read both window dimensions at `ui.screen`. Map normalized coordinates to the game's 2D layer, which is 480 units high and 640 * (2 - 1.33 * height / width) units wide, never less than 640 (`nx_screen_width`; 801 units at 16:9). Its middle is always at 320. The same numbers stand at `ui.left` and `ui.right`, but only while the layer is drawn: during the world pass the game keeps others there. The loader breaks a text into lines itself, because the game breaks left-aligned text 640 units from its start in the middle of a word. Every line of a text whose place lies between 0 and 1 is then moved inwards as far as it needs to stay 4 units away from every edge, with room for the shadow (2 units) and for letters such as `j` that start left of their place. Call `ui.draw_text` with integer virtual coordinates, the owned string, font size and four color components. Center and right alignment add up the letter widths of the game's `tfont` table, which `nx_glyph_advance` holds for printable ASCII at the font's size of 86. A mod that replaces `tfont.xfnt` with other widths moves aligned text a little. |
| `ui_rect` | Use the same coordinate conversion. Save the current GL attributes, set blend and color, disable depth testing and texturing, call the game's `ui.draw_rect` quad and restore the attributes. The existing game texture binding stays valid. |
| `ui_message` | The main thread passes an owned game string to `ui.message`. A message of more than 80 letters becomes several, because the game writes the second line of a long message over the next message. During the first 100 steps of a map, while it fades in, it queues the message instead. Worker callers copy at most 128 bytes into a synchronized 64-message queue under the loader read lock. A full queue drops the new message. The main thread drains the queue on the next frame. Shutdown closes and clears it. |

For type names, `ent.type` supplies the class vtable. A loader-created entity has an exact factory key. The adapter also remembers that key for other instances of the same vtable until two distinct keys have been observed for the class. For an unknown or ambiguous class, `ent.type_name` fills a caller-owned game string using ECX for the entity and one stack argument for the output. The adapter strips the RTTI `class ` prefix and uses a lowercase spelling if that spelling is registered. A different, unobserved factory alias cannot be inferred from RTTI. Output strings are copied before release. Keys borrowed from the factory remain game-owned.

Filled-quad drawing uses the OpenGL library already loaded by the game. The owning HUD hook dispatches `NX_EV_UI_DRAW` after the HUD has drawn. The Luau host enforces the draw-callback window, printable text, draw budgets and message rate limits. Engine drawing also requires the main thread. Worker messages never dispatch Luau or call the game from the worker.

## Events

| Entry | Delivery |
|---|---|
| `ent.spawned` / `ent.add` | One physical detour. `ent.add` is a verified **call** to the same address. Remember an initial ID of -1, run the original, then emit `spawn(entity)` for a surviving list member in an active map. Duplicate adds and initial map population are silent. |
| `ent.freed` | The pre-call notification receives the ID-field pointer in EAX. It invalidates the matching record and in-flight observations before the game erases the entity. Luau has no free event. |
| `item.pickup` | Emit `pickup(player,item)` before the original. On cancellation the handler passes a null item in EAX. |
| `damage` | The first damage or death subscription arms each class's hurt and apply slots. Damage runs before hurt, and before direct crushing or drowning. A handler can cancel the call or change its amount. Zero still calls the original. Guests see hits by or on their own player. Their replies count only for hits on that player. |
| `death` | Report the player or a monster once per life. Check kills, completed hits and state changes each step. During the callback the victim and killer keep their recorded names, positions, angles and health even after removal. The victim reads as dead with zero health. |
| `input` | After tick start, compare the 15 actions with the previous step. Report each change as a name and a down flag. Opening the console releases all actions. Each map starts with none held. |
| `zone.enter` / `zone.enter_multi` | Emit `zone_enter(zone,activator)` with live handles before forwarding the original thiscall. Repeating zones latch each generation pair and re-arm after a full step without contact. The adapter tracks up to 4,096 simultaneous pairs. |
| `secret.found` | Call the original, then emit `secret_found(count)` only if the same secret survived the call, became removed and `secret.count` increased. |

After input, `nx_engine_tell(0)` delivers up to 256 deaths and runs up to 512 queued orders. Deaths and orders added during delivery wait for the next call. Before `map_end`, `nx_engine_tell(1)` checks lives once more, delivers deaths and discards orders. A map reset clears both queues. Patched slots and their original functions stay in place for the process.

Spawn and trigger calls fail inside game hooks and during final death delivery. Worker threads forward the original calls without entering Luau.

## Monsters of another game

`engine_beasts.inc` is the layer below co-op. It is not open to scripts.

| Call | Effect |
|-|-|
| `nx_engine_is_beast`, `nx_engine_beasts` | Whether a name is one of the 74 monsters: 1 for the 63 ordinary monsters, 2 for bosses and rare ones, 0 for everything else. `nx_engine_beasts` finds the monsters on the map by class |
| `nx_engine_pose`, `nx_engine_pose_set` | Read and write place, heading, move, health, target, flashes and the parts that move by themselves |
| `nx_engine_hold`, `nx_engine_let_go` | Stop and resume the thinking of one monster |
| `nx_engine_beasts_rest` | Give all held monsters back to the game while it writes a save |
| `nx_engine_beast_end`, `nx_engine_beast_lay` | End a monster: fall, burst, remove, or a quiet end that still opens what waits for its death. Lay a corpse without the fall |
| `nx_engine_beast_hurt`, `nx_engine_beast_bleed` | The game's own damage with a part of the body, and only the look of it |
| `nx_engine_fire`, `nx_engine_shot`, `nx_engine_play` | One shot with its light, or a sound, at a monster |
| `nx_engine_beast_watch` | Calls when a monster is born, is hurt, is killed, shoots, makes a sound or rises. An answer of 0 to a hit, a kill or a shot stops it |

`ent.head_gone` is -1 while a monster has its head and 1 when it was shot off.

`nx_engine_play` asks the game once per map whether it knows a sound, because the game keeps every name it is asked for. At most 192 names a map are remembered. A name after that stays silent, and `nx_engine_map_reset()` empties the list, so a host who sends invented names silences nothing on the next map.

## Other calls

`mod_luau.c` connects `world.set_next_map` to `nx_campaign_branch`. Only the mod that owns the active campaign can choose its next map or end it. `player_give` places a named `xItem` at the player for normal pickup. Direct health writes bypass damage handlers. Ordinary removal gives no death event. A missing table entry disables the operations that need it.

## Verification

Run `nice -n 10 make -j4 test-engine test-loader` and `nice -n 10 make -j4 build/win32/loader/wsteam.dll`. The native engine test uses synthetic memory and call targets. It cannot check the game's calling conventions.

Check these behaviours in game before release.

- Log damage and death. Shoot a monster in the head, kick it and let it fall. Check the extra head hit credits the shooter and each life gives one death. Repeat as a guest and cancel a guest hit on the host. Check the monster keeps its health.
- Hold Jump, open the console and close it. Expect down, up and down. Aim at a barrel with a wall behind it. Trace from the eye, skipping the player. Expect the barrel first and the wall when skipping the barrel from outside the player. Project the hit at the centre of the screen.
- Follow `ent.list`, `ent.by_id`, `ent.id` and `ent.freed` across a save load, map change and repeated slot reuse. Compare `ent.type_name` and `ent.type` against `type.names` for native and aliased classes.
- Verify `ent.create` and `ent.add`/`ent.spawned` produce one event, with correct spawn position and facing. Check `ent.ori` on the first rendered frame and spatial-grid updates after writing `ent.pos` near `map.bounds` and `map.bounds_max`. Check `ent.hp_max` on actors, players and non-health entities.
- Exercise cancellation at `item.pickup`, both zone entries across repeated contact, and `secret.found` with `secret.count`. Check numeric tags and the `open` message at `world.trigger`. The documented direct weapon-pickup path and other zone classes bypass these hooks.
- Compare `game.skill_name` and `game.map_time` with the HUD after changing skill or loading a save. Verify `ui.screen`, `ui.draw_text` glyph advance/alignment, `ui.draw_rect` color and state restoration at 4:3 and widescreen. Exercise `ui.message` while the game is running its own talk-script worker.
