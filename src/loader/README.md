# Loader and feature modules

This module is the mod loader itself. It builds `wsteam.dll`, a proxy for the game's Steam wrapper, which the installers put into the game as `nextural/<version>/nextural.dll` behind the [starter](../starter/README.md). It also works in the place of the game's `wsteam.dll`, as the tests use it, but then it does not update itself. The module holds the start-up sequence from [overview.md](../../docs/spec/overview.md), the build check, the x86-32 detour engine and the module interface that every feature plugs into. The achievement rules come from [achievements.md](../../docs/spec/achievements.md).

The loader builds for i686-w64-mingw32 with C99 and an x86 call thunk. The DLL statically links the feature lanes, nxparse and Luau. Its five exports use the original wrapper ABI.

## Files

| File | Contents |
|-|-|
| `nx_modules.h` | Public module interface, included by the feature modules |
| `nx_addr.h` | Address table types, the build check and the core-hook rule |
| `nx_loader.h` | Internal API: decisions, proxy rules, detours, thunks |
| `decide.c` | Portable logic: mode decisions, `-nomods` parsing, taint rules, name sanitising, bind and call checks, game string layout |
| `addr.c` | Table lookup by executable hash, check-hash verification, core and menu rules |
| `detour.c` | Detour engine, executable code pool, notify, no-op and custom-convention thunks, memory hashing |
| `call32.S` | `nx_call_raw`: one call thunk for cdecl, stdcall, thiscall and fastcall; `nx_call_str28_raw` for the game-string convention |
| `startup.c` | Start-up steps, `mods/loader.log`, `mods/startup.lock`, frame dispatch, the state lock, `nx_game_call`, game buffers and game strings |
| `proxy.c` | The five exports, the load of `wsteam_orig.dll` and the text `nextural version <version>`, by which the publishing tool knows a loader |
| `wsteam.def` | Export list, undecorated cdecl names |
| `mod_mods.c`, `mod_vfs.c`, `mod_filter.c` | [Mod discovery](../mods/README.md), ordered file lookup and content validation |
| `mod_textures.c` | Replaces textures the game loaded before the loader started |
| `mod_campaign.c`, `mod_files.c`, `mod_saves.c` | [Episode registration](../campaign/README.md), save redirection, metadata and store snapshots |
| `mod_gamedata.c` | [Verified schema](../gamedata/README.md), conflict reporting and per-map overrides |
| `mod_numbers.c`, `mod_numbers.h` | Weapon, item and player values, including the ratios used by co-op |
| `mod_menu.c`, `menu_model.c` | Game menu drawing, persistent selections and restart state |
| `mod_luau.c`, `game_api.c`, `engine_events.inc` | [Script lifecycle](../luau/README.md), [engine events](README-engine.md#events), game calls and images |
| `mod_screen.c` | The picture without the drawing of mods for the pause menu, and the `screen:` lines in the log, see below |
| `mod_net.c`, `mod_replica.c` | [Host and join sessions](../net/README.md), schema registration, messages and entity replication |
| `mod_match.c` | What differs between two players' mods, when the load order matters, and taking over a host's order |
| `mod_coop.c` | Co-op layer (docs/spec/net.md): session, rounds, messages, the frame |
| `mod_coop_beasts.c` | Co-op: the host's side of the monsters, what it sends to whom, and the lines in the log |
| `mod_coop_puppets.c` | Co-op: the client's side, which shows the monsters of the host |
| `mod_coop_beasts.h` | Co-op: the entries of the monster messages. `rust/src/coop` writes and reads them |
| `mod_coop_people.c` | Co-op: the other players, what they send and where they are shown |
| `mod_coop_shots.c` | Co-op: the shots of the other players' guns |
| `mod_body.c`, `mod_body.h` | The body of a player that is not the own one: reads the own player's pose, and draws another one with his gun |
| `mod_coop_doors.c` | Co-op: switches, keys and doors |
| `mod_coop_breakables.c`, `mod_coop_breakables.h` | Breaks, shot switches, drops and the copy of the map sent to a new player |
| `engine_breakables.inc` | Matches a placement to an object, watches the game's damage and drop calls and applies a break or a saved state |
| `mod_coop_lifts.c` | Co-op: lifts |
| `mod_coop_exit.c` | Co-op: the end of a level, who waits for whom, and the way to the next map |
| `mod_coop_chat.c` | Co-op chat, the key and setting, the last ten lines and delivery through the host |
| `mod_coop_text.c`, `mod_coop_name.h` | Co-op: names and texts on the screen. They keep clear of the game's own displays, see below |
| `mod_coop_view.c`, `mod_coop_view.h` | Co-op: from a point in the world to a place on the screen, and places for boxes that must not cover each other |
| `mod_coop_wire.c`, `mod_coop_wire.h` | Co-op: the list of messages |
| `mod_coop_time.c`, `mod_coop_time.h` | Co-op: one clock for all games and the smoothing between two known states, see below |
| `mod_coop_state.h` | What the co-op files share: session state, the table of players, the calls from one file to another |
| `mod_testrun.c` | Plays the map named in `mods/test_run.txt`, saves screenshots and closes the game (layout-and-load-order.md "Test runs") |
| `mod_author.c` | A test run in which the author plays: the floor below the given place, and script errors as lines that a tool can read |
| `mod_steps.c` | Moves the player through the steps in `mods/test_steps.txt` and writes what came of each. Keeps the real mouse, keyboard and gamepads out of a test run |

`decide.c` and `addr.c` also build natively and are unit tested there. The generated tables come from `tools/tbl2c.c`.

## Time in co-op

Every game shows the other players 100 ms in the past, between two states it knows. Guests see monsters the same way. The times in the messages are milliseconds of the host's clock, 16 bits of them. `coop_clock_hear` learns from every message how far the clock of the sender is ahead: the fastest message of the last three to six seconds counts, so a late one changes nothing. `coop_clock_show` gives the moment to draw. It runs at most 5 percent faster or slower than time and never backwards. `coop.then` holds that moment on a guest, once for every step.

`coop_track` keeps the last 16 states of one thing: place, direction, up and down, and one more number. `coop_track_look` gives the state at a moment. Between two states it goes in a straight line, directions the short way round. After the last one it goes on for 120 ms and then stands. When a message shows that a guess was wrong, the difference fades within about a tenth of a second instead of a jump, unless it is more than 200 units. A state with `jump` set is reached at once.

`coop_steady` turns the uneven times of the pictures into even ones, because the game moves everything by the same step in every picture. `make test-loader-coop-time` runs it over lines with 0, 30 and 125 ms one way, up to 25 ms of jitter and up to 20 percent loss.

## Monsters in co-op

Only the host's game thinks. The formats are in `docs/spec/net.md`.

`mod_coop_beasts.c` keeps the herd: up to 512 monsters, each with its last known pose. It looks at all of them from the first step of a map, also while nobody has joined, so a client who comes late learns which ones are dead. `share_with` fills one message a step for each client and goes on in the next step where it stopped. `on_shot`, `on_sound`, `on_hurt` and `on_kill` are called by the engine layer when a monster does something.

`mod_coop_puppets.c` holds the monsters of the client still (`nx_engine_hold`), pairs them with the herd in `coop_meet`, and sets the pose of the moment `coop.then` in every step (`follow`). Monsters that wait for a partner are the strays. A number that the host gives again takes the monster away that had it, its corpse too, and a new round takes away the corpses and all monsters that were made for the host. So a host cannot leave more than 512 monsters in a client's map. What the dead throw (`xWalkItem`) stays in the game until somebody takes it. While 512 of them lie in the map, counted every 30 steps, the dead throw nothing (`skill.no_item_drop`). `put` takes the place of a monster as the host says it, also outside of the map: a blast can throw a flyer through the ceiling, and if the client kept it inside, it would hang there alive and nobody could hit it. A saved game must not contain held monsters, so `nx_engine_beasts_rest` gives them back to the game while a save is written.

The host finds its monsters by their class, `nx_engine_beasts`. `nx_engine_is_beast` holds the names of all 74. A name from the network is looked up there before anything is made, because making some of the other classes ends the game. A mod cannot add a class to the game, so the list is complete for build 17658549. Fields that a kind does not have stay out of the messages.

At the end of a map each game writes a few lines to `mods/loader.log`, without names, addresses or join codes. They answer the usual questions about a report:

```text
co-op: 105 s on this map as guest, 1 others, round trip 76 to 100 ms
co-op: 5463 updates, 0 lost, 0 parts for unknown monsters, largest correction 4 units, 61 hits sent
co-op: 132 monsters of the host, 90 made here, 0 not possible here, 11 only here and removed
co-op: 123 deaths, 0 shown late, 1 did not agree, 762 of 762 shots shown
```

`did not agree` counts monsters that left this game without a word of the host, and ends of monsters that this game never had. [`tests/coop`](../../tests/coop/README.md) measures the same with two real games.

## Texts on the screen

`ui_text` in `engine_ui.inc` is the one place that puts a text on the screen, for mods and for co-op. It keeps the text inside (README-engine.md). Names of players and long lines are shortened with `...` by `nx_text_cut`. The pages of the menu have fixed places within the 640 by 480 units that every window shows.

The game's own displays, in units of the 2D layer, with L and R for the left and the right edge of the screen: messages L+3 from y 3 down, 10 units a line; boss, big message and row of weapons in the middle, y 25-84; scuba mask R-95 to R-14, y 24-116; keys L+14 to L+65, y 343-371; armour and health L+5 to L+131, y 380-475; ammunition R-100 to R-3, y 411-479; `USE` and the like in the middle, y 416-435. So the list of players starts at y 125 at the right edge, the pointers to players keep between y 118 and 410, and the news lines end at y 412 in the middle and grow upwards. On the end screen of a level they end at y 379, because some levels show that screen upside down, and then the title stands at the bottom, from y 403 on.

Chat fits between the game's messages and the keys on the left. When a player opens the line, `play_input` in `mod_steps.c` releases held keys and mouse buttons and takes the typing before the game can act on it. The host checks the sender and the rate. If a player's send queue fills, the host tries again in order for up to ten seconds. Chat stays in memory and leaves no text in the log.

Chat clears both sticks and the button mask in the main thread's copy of the gamepad state. It does this when the line opens, since Start and uncapped look can use the previous sample, and after each `input.pad_sample` call while typing. The sticks work again as soon as chat closes. Each held button, including either trigger, has to be released before it works again.

`make test-loader-edges` draws all of it at seven screen sizes with up to 25 players and the widest names, and fails when a text leaves the screen or lies over another one or over a display of the game. `make test-loader-features` does the same for the pages of the menu. `foehn/tools/edges` takes pictures of all of it in the real game.

## The picture behind the pause menu

When the menu opens, the game reads its whole last picture back with `glReadPixels` and shows it dark behind the menu. The names of friends and the texts of mods do not belong there. So `nx_screen_ours` copies the picture into a texture right before the first of them is drawn, and when the game asks for the whole picture, `on_read` answers with that copy. As soon as the game starts the next picture with `glClear`, the copy is out of date and no longer used: the pictures for saves and the key for screenshots are read later, in the middle of a picture, and go to the real one.

Nothing may be painted in `frame.menu_tick` or `frame.tick`. The order in one pass of the game depends on its video option for the frames:

| Option | Number in `settings.conf` | Order |
| --- | --- | --- |
| 60, 30, 15 | `SETFRAMEMODE` 1, 2, 3 | `frame.menu_tick`, drawing, `frame.tick`, swap |
| Uncap | `SETFRAMEMODE` 999 | drawing, `frame.menu_tick`, `frame.tick`, swap. Passes without a step have neither of the two |

Up to 1.1.0-beta.2 the loader painted the copy back in `frame.menu_tick`. With Uncap that was after the drawing, so names, texts and clocks were missing in every picture with a step, up to 60 times a second, on every graphics card. Counted with every picture in a row: 447 of 1,800 at 228 a second, and none since.

**What the log says.** `screen:` lines help with a report of flickering, because nobody has every graphics card. The first one names the graphics card and driver, the size and rate of the display, window or full screen, and the video options. It comes again when one of them has changed and OpenGL can still name the card and driver. -1 stands for an option that is not in `settings.conf`. The second one comes after every minute on a map, at its end and when the game closes:

- how many pictures the game showed, and how many of them had something of Nextural or of mods in them;
- how often that was away for at most 12 pictures and then came back. Our own code left it out then;
- how many swaps came without a new picture. A driver may show any old picture then;
- how often the loader checked the last line of text just before the swap, and how often the pixels matched the picture from before drawing. It samples up to 96 by 24 pixels halfway down the letters. The loader looks once in five seconds, because reading from the screen makes the graphics card wait.

If a player sees flickering and all of these are 0, the pictures leave the game whole, and the fault lies behind the swap: driver, overlay or display. The rate comes from `GetDeviceCaps`. With two displays of different rates it can be the rate of the other one.

## Other players

**Body.** The game has the player's own body, `zortch3`, and shows it only on monitors. `nx_body_wear` gives a held `xFemBrute` a private copy of its class table with three slots replaced: draw, hurt and push. The draw slot fills an empty block with the pose and calls the game's own `player.draw` on it, hides the gun that is built into the model, and draws the model of the right weapon in the hand. A dead player or one marked down with `player.set_down(true)` tips over backwards within 0.4 seconds and lies there without a gun, since the model has no death. The colour of the player is multiplied into the light at his place, and he never gets darker than 40 percent, so that he can be told apart in a dark hall. Hits go to `nx_body_touched`. The host's scripts can change or cancel a hit there. The guest's scripts can do the same when it reaches the player.

The height that is sent is that of the feet. The game keeps the place of a player at his eyes and gives the way down to the feet in `player.height_now`: 128 standing, less while he crouches. At his death that number jumps to 24 while the place is still up there and falls within about 25 steps. `fallen` therefore ignores the number for a dead player and takes the floor under him, so the body on the other screen stays on the ground.

After `ready`, a guest who starts within 64 units of the host or at least 1,000 units away looks for a place beside the host. Both must be alive and standing. The host must be off the lift and can be waiting at the exit. At other distances, guests who share a start spread out round it. The lowest player number keeps the start. With up to four players, walking 32 units from the start or reaching the exit cancels the search.

With up to four players the guest checks the centre and four corners for headroom and a floor at 16 places, 96 or 176 units away. A clear path must return 1 from `world.sight`. Glass can let the player see through and still block the way. The search skips occupied places and reserves places for guests with lower numbers who are still arriving. If no place fits, the guest stays put.

With five or more players the guest tries up to five positions per tick in four square rings, 80 units apart. The search checks the floor, the path, headroom and nearby players and monsters. A guest without a place reports `PRESENT | QUEUED`. Other games keep that guest off the map until a place opens. Retry times depend on the player number.

Above six players, the HUD sorts the list by condition and distance. Page Up and Page Down move through it in groups of six when chat is closed. At most three players get arrows. Aiming at someone gives their name priority over nearby names.

A crouching player is drawn with the model's only crouching picture, also while he walks, because the model has no crouched walk; he rises and sinks a little with his steps. He keeps that picture while he fires. His kick is only heard, because the pictures for aiming and kicking exist only for a standing player: with them he would jump up and stand above his own height.

The model holds a gun of its own in every picture. For a standing player with a weapon the game leaves it out when `ent.kind` and `view.follow` say so, and then it always draws the picture for aiming. For a crouching player and for one without a weapon, as at the start of the first level, `gun_of_the_model` sets the size of the bone of that gun to 0 in all pictures while the game draws the body, and puts it back after that. `draw_gun` draws the right gun in the hand. A player without a weapon does not aim: the game says that he does while he gets up at the start of the first level.

A save must not contain these bodies: `nx_coop_people_out` marks them dead before the game writes the file, and they are made again in the next frame. Saves of 1.0.0 and 1.0.1 can contain one, an `xFemBrute` with 100,000 health. `nx_coop_clean_map` removes it after such a save is loaded.

**What the list says.** `tell_self` sends the state that the others read. Measured frame by frame, `game.state` goes from 0 to -8 while the screen of a dead player fades (about 260 ms), to -7 for the one frame before the map is loaded again, and back to 0. At the start of a map it is -3 and then -2. When no level is running, the others read `loading` with -2, -3, -5, -7 and -8, and `in the menu` with every other value. The message at the start of loading goes out three times, because a game says nothing while it loads and one message can get lost.

**Shots.** `nx_engine_watch_added` sees every entity at the moment the game adds it. A shot whose owner is the own player goes into the next `people` message with its place and speed. The others make the same shot in their game at the moment they show the body of the shooter, 100 ms in the past, with the sound of the weapon, and let it start at the gun and not between the eyes. Its damage is 0, and so is that of everything it leaves behind, because the shooter's own game decides what he hits. Two things in the game do not ask for that field. A grenade that touches a monster with little health (300 dies, 700 does not) does 1,000 to it at once, so `on_hurt` of the host refuses all damage that the body of the shooter does while his shown shot makes its step (`nx_body_showing`). The grenade still goes off there, and the hit of the shooter's own game follows as a message. The other one is fire, and there the host's game counts: a monster that a shown flame or a burning floor touches burns there by itself and loses half a point of health in every step. The shooter's game reports only the 4 points of each flame that hits and not the burning, so nothing counts twice. Measured for 25 s on a monster with 50,000 health: 1,711 lost to the flame gun of the host, 1,634 and 1,734 to that of a guest, about 760 of it from burning. A shot of a friend goes through the own player: while it moves, the two flags that let shots and blasts find him are off, and his class table is a copy whose hurt and push do nothing (`shield`). Otherwise it would burst in his face, and the game plays his pain and throws him back even for a hit of 0. Flames do not ask for the flags, and one that touches a player leaves an `xFlameFx` that goes on burning him with a damage of its own, so `added` refuses that one. In the host's game his own flames and blasts reach the body of a friend; `coop_touched` passes on only what did not come from a player, with the push that belongs to it. Dynamite stays where it lies until the thrower's stick is gone. The hit with the wrench and the kick make no shot. A friend who strikes or throws with the wrench is heard, and the wrench tips forward in his hand and comes back within 15 steps (`stroke` in `nx_body`, turned in `draw_gun`): the model shows the picture for aiming all the time while it holds a weapon, and has none for a stroke. Only the kinds before `NX_SHOT_TOOL` come out of a muzzle, so only they light up the body of the shooter for 3 steps. The shield of the pistol and a trip mine on the wall are not shown to others.

**Dynamite of a friend.** `theirs` in `mod_coop_shots.c` knows the shown sticks of every other player. They go away when he leaves, goes to his menu, or starts his map again (his load number changes), because his own sticks are gone then as well. They are not written into a save: `coop_charges_out` takes them out with the bodies and makes them again in the next frame. When a friend says that a stick blew up and none is known at that place, because the map was loaded after he laid it, a stick is made there for the blast. Own sticks from a loaded save are watched like new ones, so their blast is told to the others.

The owner of a shown shot is the body of the shooter. The game's own drawing of flames and lightning looks for that owner. Three things belong to the first-person weapon in the game and are drawn by the loader for others: the flash at the muzzle (`draw_flash`, the model `muzzle`), the beam of the bloop gun (`draw_flow`, a ribbon with three kinks between the last place of the shot and this one) and the start of the lightning of its second fire (`draw_bolt`). The burning floor after a flame bomb travels as a shot of its own, `NX_SHOT_FIRE`, with its life in the place of the speed, and burns no player in the other games. The monsters in the host's game burn on it, see above.

The three floats at +0x78 of a shot are not in the behaviour notes. Measured in the running game: they are the way from the start of the shot, which is the eye, to the gun of the shooter, along the axes of the world, and the game multiplies them by 0.8 in every step. The pictures of the beams, tracers and flames are drawn at the place of the shot plus this way. For a shown shot the loader writes the way to the muzzle of the drawn gun there. If the field meant something else, only the first tenth of a second of these pictures would be wrong.

**The burst of the large bloop shot.** An `xAccBull` that hits something bursts, with lightning around it, only when the whole number at +0x128 is large enough. The game writes 10 there for its own player, and a shot made by the loader has 0. Found by comparing the memory of both in two running games: +0x64 (damage), +0x78 (the way to the gun), +0x9c (owner), +0xd8, +0xdc and +0x128 differ, and of these +0x128 alone brings back the burst. With 1 or 4 there is no lightning. `dress` writes 10 for a shown shot. The game then also makes a blast of 512 damage within 360 units that does not ask for the damage of the shot. In the host's game it would count the hits of a guest twice. The shot adds the picture of its beam, `xAccFx`, right before that blast, so `added` takes the two flags that let blasts find something from every entity at that moment (`nx_engine_spare`), and `shot_update` gives them back when the step of the shot is over. The lightning itself has a damage of 0 like everything a shown shot leaves behind.

**Limits for shown shots.** A shot is made in the game of everybody else, and a player can claim any shot. So `mod_coop_shots.c` limits what is shown, and what the host passes on:

| Limit | Value |
|-|-|
| Weight of a shot | bullet, flame, stream, tool 1; ball of the pistol 3; grenade, rocket, flame bomb, dynamite that blows up 8; large bloop shot and burning floor 16 |
| New shots of one player | 160 of weight in a second, at most 160 at once (`MOST_OF_ONE`) |
| New shots of all players | 480 in a second, at most 480 at once (`MOST_OF_ALL`) |
| Shown per step | Up to 60 pellets from players. A volley that does not fit waits for a later step. It expires after 600 ms |
| New shots of monsters | 1,024 in a second. Rockets, grenades and bombs weigh 16, the others 1 |
| Alive at the same time | 160 of weight of one player, 480 of all players, 256 shots of monsters. A quarter above it, the oldest go until the number fits again |
| Slowest | `slowest` multiplies the minimum in `fair` by the smallest of 1 and the applicable speed ratios. Slower shots are dropped |
| Life | burning floor 400 steps, shots of monsters 600. The longest ones measured in the game are 350 and 600 |
| Distance from the body of the shooter | 1,024, burning floor 8,192 |

Honest play stays below all of it. Measured in the running game: 51 flames at once in a long hall, 26 shots with the other weapons, 69 shots of monsters with 462 entities on the map. When a limit was reached, `loader.log` says `co-op: too many shots at once, N of them left out` at the end of the map. Without the limits a player who claimed burning floor 156 times in every step brought the game of the other one from 60 pictures a second to 1 within ten seconds. `tests/loader/coop.c` (`floods`) and `coop_beasts.inc` (`flood_of_beasts`) send such floods and honest fire, and `flood` in `tests/coop` does it between two real games.

**Fields without a name in the address table.** They were read in the running game and are not in the behaviour notes.

| Where | Type | Meaning, and how it was found |
|-|-|-|
| shot of a monster, +0x1cc | i32 | 10 in the pellets of the three monsters with a shotgun when the game adds them, 0 in a pellet that is made by hand. `on_shot` sends it, and `nx_engine_fire` writes it into the copy. Values outside 1 to 15 are not sent |
| shot, +0x78 | 3 × f32 | the way from the eye to the gun, see above |
| `xAccBull`, +0x128 | i32 | the burst, see above |
| model, +0x2b0 | u32 | number of bones |
| model, +0x2b4 | u32 | number of pictures of the movement |
| model, +0x2b8 | pointer | the poses: for every picture every bone, 40 bytes each. The three floats at +28 are the size of the bone |

The three of the model were found in the loaded `zortch3`: 33 bones and 201 pictures are also what its file says (`zortch3_anim.xska`), and the poses have the order of that file. Picture 54 is the crouching one. `gun_of_the_model` uses the poses only when both numbers are plausible, the memory is readable and the size of the bone of the gun is 1 there. If one of it is wrong, a crouching player and one without a weapon are drawn with the gun of the model.

**Names.** The place above the head goes through `view.matrix` and `view.projection`, the two matrices that the picture was drawn with, so it is right at every size, view angle, zoom and tilt. A standing player is 157 units high, a crouching one 118. Letters are 21 units high in the world, and on the screen between 9.5 and 15.5 of 480 lines, 12.5 with more than four players. Names are placed from the nearest player to the farthest, and one that would cover another moves up, else down, else aside. `world.sight` to head and chest is asked every third picture, three equal answers in a row change it, and behind a wall the name fades to 38 percent within a tenth of a second. A player outside the picture gets a pointer at the edge on the side of the shorter turn, or at the top or bottom, with the distance: 100 units are one metre. Directly behind the own back a pointer stays on its side until the other way is clearly shorter.

In a sentence, the loader quotes a name if it contains a double quote, or a `.`, `!`, `?` or `:` at its end or before a space. It changes double quotes inside the name to apostrophes. `Big Bob` stays plain. Tags and the player list keep the original name.

The list of players, names and pointers also keep off the text of mods. While the mods draw, `ui_text` reports the place of every line through `nx_ui_text_seen`, and `take_text_of_mods` adds the first 32 of them to the places that are taken. Rectangles and pictures of mods are not avoided.

`make test-loader-edges` compares the arithmetic with a camera of its own at 36 views, and walks eight players around the whole sphere.

## Buttons and lifts in co-op

**Whose scene.** The game shows no scene for a lever, a use door or a key door. Only the exit button has one: the use routine writes 3 into `level.end`, and the game then takes the weapon away, turns the view to the button and draws the fist and the glass. `repeat_uses` therefore looks at `level.end` around `nx_engine_use`, takes a new value out again and gives it to `coop_exit` together with the number of the player who pressed. For everybody else the level ends with 5, the short fade of an exit zone.

**The exit.** `coop_exit_frame` in `mod_coop_exit.c` looks at `level.end` before every step and takes a new value back, so the player stays in the level until the host says that it ends (docs/spec/net.md, "The end of a level"). Until then `ui_draw` goes on, also in the pictures between a press on the button and the next step. Once the host ends the level, `level.end` is written in all games, and from then on it stays at that value whatever the world does. `nx_coop_exit_line` also supplies the pause menu. It leaves out the first player when naming anyone still needed. The line disappears when nobody is left to wait for or the countdown runs out. The next map clears the notice about who ended the level. Other news keeps its usual lifetime. On the end screen `map.choose_next` asks `nx_coop_goes_on` first. It answers 0 until all are ready, and then the game asks again.

**The end of a campaign.** In state -50 the game shows "Custom episode complete!" and waits for Escape without a word about it. `say_ending` in `mod_coop_text.c` writes "Press Escape for the main menu" below it, alone and in co-op, only for a campaign of a mod. The game's own last episode shows pages with a button there, and a hint about Escape would make people skip them.

**The partner at the button.** `nx_body` has a `press` from 0 to 1. While it is above 0 the gun is not drawn, the arms are held forward as for aiming, and the body stands up to 26 units further in front. `dress` runs it up in 6 steps and down in 12.

**Fields that shut.** `leave_fields_open` in `mod_coop_doors.c` runs before the box of another player goes off in this game. `nx_engine_wire` reads the tag an object hears (`ent.tag`), the one it sends (`ent.sends`) and whether a field is off (`field.off`), and writes only the tag. A field that would shut gets the tag 2147483647, which nobody sends. `own_timers` turns the bits of the tag of every timer named `own` (`ent.name`) around when a partner's use would set it off, and back again after 60 steps, or at once when the own player uses the same object. That has to last a while, because a switch sends its tag only about 18 steps after it was pressed.

**Breaking things.** On build 17658549, `map.place` scopes each call to `ent.add` to a row in `map.zone`. Keep only a single root of a known class. Check the table and local generation again on use. A new map clears these handles. A save with no matching placement gets no guessed handles.

For ordinary scenery the kill slot marks the object before its effects run. A generator or shot mover stays in the map, so check its state before and after hurt instead. A large generator sends its tag and takes the force fields away about two seconds later, in each game by itself. For a guest who comes late its tag is taken off first and the wait is cut short, because the map pages already told what the tag opened. The local game runs those calls immediately. During a replay `coop_relay_prop` keeps the same tag out of `use` and protects timers named `own`. A barrel identifies its monster hits by row. The guest keeps the hits through a host pause and sends them only if the host accepted the break.

The spawn observer records the local shot number on the entity handle. On a known projectile it checks the update slot at +0x0c and copies the table for that class. Only local shots use the copy. While the original method runs, any break carries that shot's number. For other impacts the loader checks recent paths and travel times. The loader reads the pickup's kind and position after the caller of `map.drop` finishes. The host shares both because the crate may have moved and the roll depends on the player's inventory.

Each switch has separate counts for turns sent to the host, turns the host accepted and turns that sent a tag here. A missing shot or a full queue can delay a turn. The host holds later requests for that switch until the gap closes. On a shot door, starting from rest below the last frame counts even if the direction stays the same.

Corrections follow tags through shared timers and counters, including when the host ignored the tag. To lock an exit again the guest restores the tag it read at map start, enables reception and clears the unlock timer and permission to use it. A spent counter has already left the map. If the host still has it, rejoin to get a fresh copy.

`coop_break_intro` takes one copy per joining player. `coop_break_frame` installs it after `ready`, between steps. A historical break clears collision and marks the object for normal removal. The loader restores linked exits, fields, timers and shot movers separately. See [the map messages](../../docs/spec/net.md#the-map-messages) and [the two-game test](../../tests/coop/README.md#breaking-things).

**What hangs on a number.** `prop_told` in `engine_breakables.inc` sits in the message slot of exit buttons, fields, timers, counters, `xPathDest`, `xHardDeco` and `xTrig`. `coop_prop_listens` lets a message through on the host, in a map without a proof, for a number a script sends, and for the timers named `own` with all that hangs on them. Elsewhere the guest waits for the page of the host. `hear_receiver` then gives the thing the message "open" itself. A gate needs that: with only its sleep flag cleared it does not move, and it does not start later either. `look_after` compares every 30 steps and writes the host's state after three misses.

`coop_uses_recall` runs when the host starts a session in a running level and after he loads a save. It reads which switches are down, which `usedoorstay` doors are open and which trigger boxes are gone, and puts them into the list of uses for later guests. A guest who loads a save takes no use for a switch that is down already. If his save is ahead of the host, `ahead` asks for a fresh map.

`tell_fallen` in `mod_coop_rows.c` looks every 20 steps for rocks and one-time triggers that went at the host only. In `e5m3` three rocks broke at the host while they still stood for the guest.

**Lifts.** `mod_coop_lifts.c` keeps up to 32 lifts of a map. `lead` runs in the host's game, `follow` in the others, and `hold` keeps a lift at one height although the game goes on moving it. Seen in the running game:

- A lift that is written from rest to moving starts at once when its frame is at least 1. With frame 0 it waits for the next think pass, up to 30 steps. Its own start under the player of this game waits in the same way (`lift.still` and `lift.up` set, frame 0), and what is written then is overwritten in the next step, so `follow` leaves that state alone.
- At the top `lift.wait` counts down from 60 when the player of this game is not on it. Held at 59 the lift stays.
- A frame above the last one of the path puts the lift at the origin of the map. So nothing is written above the highest frame at which the lift was seen at rest.
- A lift that comes down on the player of this game stops by itself: its frame does not change any more while `lift.still` is 0. That is how a client notices it. After half a second `coop_lift_hangs` is true and the player reads "Step aside, then the lift comes down."

`make test-loader-coop` runs both sides with a small model of the game's lift, late and lost messages included.

## Proxy

The loader loads the game's own wrapper, renamed `wsteam_orig.dll`, with `LoadLibraryExW` and a full path built from the path of the game's program, so the search order is never used. The load is lazy and logged once. If `wsteam_orig.dll` is missing, every export returns 0 and the game runs without Steam.

| Export | Behaviour |
|-|-|
| `steamStart` | Runs the start-up sequence, then forwards |
| `steamStop` | Calls every module's shutdown in reverse order, then forwards |
| `steamAch`, `steamDelAch` | Forwarded when the session is not tainted. When tainted, returns 0 and logs `blocked <export> <name>` |
| `steamResetAll` | Same as above, without a name |

Taint is set during `steamStart` before the original is forwarded, and only when the mode becomes modded. The logged name is sanitised: at most 64 bytes, printable ASCII only, everything else replaced by `?`, and a NULL pointer logs `(null)`. A hostile pointer is not followed beyond those 64 bytes.

## Address tables

`tools/tbl2c` compiles `addr/*.tbl` into C at build time; there is no table parser in the DLL. The release DLL gets every `.tbl` except `test.tbl`, checked against `addr/PROVENANCE.md`; the test DLL gets the four synthetic tables in `tests/loader/`, checked against `tests/loader/test-provenance.md`. `tbl2c` fails the build on any syntax error, unknown key, duplicate id, duplicate executable hash, or an entry with no provenance row.

File rules: ASCII only, at most 4 MiB, lines at most 1024 bytes, at most 4096 entries and 4096 hit sites, `#` starts a comment line, a UTF-8 BOM and CRLF line ends are accepted. `format = 1`, `build = <n>` and `exe_sha256 = <64 hex>` must each appear once. Ids are `[a-z][a-z0-9_.]*`, contain a dot and are at most 63 bytes.

```
hook  = <id> detour|call <addr> <conv> <arg bytes> <steal> <check len> <sha256> [call <second id>]
field = <id> <offset> <type>
data  = <id> <addr> <type> r|rw <check addr> <check len> <sha256>
site  = KIND[:REGISTER] ADDRESS...
gd    = <id> <addr> <type> <min> <max> <check addr> <check len> <sha256>
num   = <id> here|cell|live <type> <operand addr> <factor> <addend> <check addr> <check len> <sha256>
```

Choices made where the spec left room:

- An optional [second id](../../docs/spec/hook-points.md#address-table-format) names a call at the same address.
- `conv` is `cdecl`, `stdcall`, `thiscall`, `fastcall` or `custom:<text>` (1 to 64 bytes of letters, digits and `_.,=+:-`).
- `arg bytes` is the total size of the parameters including those passed in registers (the MSVC `@N` meaning), at most 256. So a thiscall with one stack argument has 8, a fastcall with two register arguments and one stack argument has 12.
- `steal` is 5 to 32 for a detour and must be covered by the checked bytes (`check addr` is the hook address for hooks). For a call entry it is `-` or `0`.
- `check len` is 1 to 4096. The check hash is the SHA-256 of that many bytes at the check address, read from the running process.
- `data` and `gd` entries carry their own check address, because the bytes at a data address change at run time. The check address normally points at code that reads the variable.
- `field` entries are struct offsets up to `0xfffff` with no check; they are always marked verified.
- [`site`](../../docs/spec/hook-points.md#address-table-format) names a kind of hit by the return address of the call.
- Types: `u8`, `i32`, `u32`, `f32`, `f64`, `ptr`, `vec3f`, `cstr<N>` and `gstr<N>` with N from 1 to 4096. `gstr<N>` is the game's own string object. The loader reads it only through `nx_gstr_read` (see "Game strings").

### Numbers in the code

Use `section.key` for the first place a number occurs. Append `.2`, `.3` and so on for the rest. A provenance row such as `gun_shotgun.*` covers every `num` id starting with `gun_shotgun.`. It covers no other kind of entry. The compiler rejects operands that overlap each other or the bytes a detour replaces.

At start-up the loader checks each hash once. It also checks the stock value at every `here` and `cell` site. A mismatch disables the whole key. At map start, before campaign scripts run and except in the title scenes, the loader merges the mods, applies the limits and caps `loaded` at `magazine`. Each site gets the result times its factor plus its addend. Whole numbers round to the nearest integer at this point.

* `here` replaces an `i8`, `i32` or `f32` in the instruction.
* `cell` points the instruction at a private `f32` or `f64`. Other instructions can keep using the original constant.
* `live` sets an `i32` in the inventory. The game can reset these words. The loader checks active limits at the end of loading and before each game step. The most an item can hold has a second place, the copy a restart after dying brings back. A slot saved with mods can hold limits of its own, so after such a load every limit that no current mod sets goes back to stock.

Before changing code the loader compares the operand with its original bytes or its last write. If another writer changed it, the loader leaves it alone. A mismatch or failed write disables the key for the session and restores the other sites. The loader puts the original bytes back when the key leaves scope or the loader shuts down. This also restores the writable `gd` value for `player.jump_speed`.

## Build check

At start-up the loader hashes the running executable (the file named by `GetModuleFileNameW(NULL)`) and picks the table with that exact hash. No match means an unknown build and vanilla mode. With a match, every entry is verified: the check range must lie in committed readable memory (`VirtualQuery`, 64-bit bounds arithmetic) and its hash must match. For `num` entries the log gives the total verified and lists each failure. Other entries appear as `entry <id> verified` or `entry <id> MISSING (check failed)`. A module that binds a missing entry logs `hook <id> missing, not installed` and carries on without it.

Modded mode needs verified and installed file, save and map hooks plus both game allocator calls. Build 17658549 uses `fs.open_read`. Menu support requires `menu.frame`, `menu.button`, `menu.open` and `menu.page`. Missing menu support selects vanilla. Missing core support selects menu-only and sets the unsupported-build notice. The font of the game's buttons, `outx`, has `{` and `}` the wrong way round, so `button` in `mod_menu.c` swaps them. The game looks at the mouse button once in a frame, so a press shorter than a frame did nothing. `catch_click` in `mod_menu.c` sees at the start of `menu.frame` that such a press came and went in this frame (`mouse.pressed` is the present `mouse.tick` and `mouse.down` is 0) and holds the button down for this one frame. It works for the game's own menus too.

## Modes and the start-up sequence

| Mode | When | Detours |
|-|-|-|
| vanilla | `-nomods`, unknown build, menu support missing, or a loader error | none |
| menu-only | safe mode, core entries missing, no enabled mods, or the lock could not be written | `menu.*`, `input.text`, `save.path` and `save.written` |
| modded | everything else | all |

### Startup and data flow

1. `steamStart` opens the loader log, checks `-nomods`, and selects and verifies the executable's address table. An unknown executable runs vanilla.
2. Discovery reads manifests, `active.txt` and `loadorder.txt`. A previous startup lock selects safe mode. Safe mode presents the mod list and keeps vanilla saves and achievements. An empty mod directory leaves the game menu untouched.
3. With enabled mods, startup creates the crash lock and installs the required file, map and save hooks. An installation failure restores earlier patches and falls back to menu-only. Successful activation sets process-lifetime taint before forwarding any Steam calls.
4. VFS indexes files in load order and hashes the effective set. The filter checks indexed assets. Campaign registration prepares the generated episode script. The save layer pins directories while redirecting opens under the game directory. Gameplay data captures verified defaults and publishes `schema.txt`.
5. Startup installs the frame, menu, engine, campaign and achievement detours before running mod code. Luau gets one slot per enabled mod and runs each main chunk with its own budget. The host records failures against the individual mod. A stopped script leaves its mod enabled unless the manifest says `script_required = 1`. When a whole mod fails, the registry regenerates `nxep.script` from the surviving mods. The post-call episode hook passes this virtual filename to the game. Conflict reporting uses the original existence probe once the game has loaded its archives.
6. The network adapter registers surviving mods and their schemas sorted by id, so that the load order of two players may differ. Only a player action starts a session. The host screen accepts a local bind address and a separate address to advertise. Join accepts a code or its three components. The transport owns Steam authentication, bans, UDP and packet validation.
7. Each map load resets engine handles, selects the campaign and save context, activates scoped scripts, and restores and applies gameplay values before entities spawn. Map completion delivers `map_start`. When the map comes from a slot, the script stores are restored right before that, and `load` follows once the game reports success. Save metadata and snapshots are published beside the redirected slot.
8. The first presented main menu releases the startup lock. If its hook is unavailable, startup falls back to the first simulation tick or to startup completion when neither callback is available. Shutdown closes the session, saves live stores, detaches the engine sink and tears down the modules in reverse order.

The game loads `wsteam.dll` only after it has read its sprite sheets, fonts, shared textures and most sounds, so the file hooks never see those reads. On the first menu frame `mod_textures.c` takes each mod PNG that shadows an archive file, uploads the archive's version through the game's own decoder, finds the loaded textures with the same size and pixel hash, and writes the mod's pixels into them. It handles at most 512 images of up to 8192 pixels a side. Two archive files with identical pixels cannot be told apart, so both change. `ui.texture_from_png` returns a GL texture name in build 17658549, not a slot for `ui.bind_texture`. The refresh binds GL names directly and then resets the game's bind cache by binding an out-of-range slot. `ui.image` draws the same way and deletes its textures at every map load.

`mod_early.c` then loads the other early files again. For a mod's WAV that shadows one in `data3/sound` or `data3/sound_glob`, it looks up the library slot, stops the sound sources once and calls the game's own WAV loader. For `outx`, `tfont` and `lcdfont` in `data/font`, it calls the game's font loader on the same tables. Both loaders read through `fs.open_read`, so they get the mod's checked bytes. The content check holds an `xfnt` file to the shape of the game's own fonts because the font table has 256 entries. Sprite sheets (`xms`) cannot be loaded again: every load adds records to a table of fixed size, and the call is not described well enough. `conflicts.log` names `_game` first for them and `loader.log` says so. The same happens to a sound or font whose second read fails: its index entry is marked `NX_FILE_UNUSED` and the conflict list is written again. A sound slot without an OpenAL buffer means that the game runs without a sound device.

The menu model writes requested changes to disk immediately. The running VFS, Lua states and transport slot numbering retain their startup order. A script that fails at run time is stopped on its own. The mod's assets, maps and gameplay data stay in use, the MODS page and `loader.log` name the script, and a session with the old set ends. Only a mod with `script_required = 1` is removed from later lookups and from the mod-set hash.

The log is capped at 1 MiB (then one `log full` line), each line at 1 KiB, and control bytes in logged text become `?`.

## Module interface

`nx_modules.h` declares one `nx_module` per feature: `nx_mod_mods`, `nx_mod_vfs`, `nx_mod_filter`, `nx_mod_campaign`, `nx_mod_gamedata`, `nx_mod_menu`, `nx_mod_luau`, `nx_mod_net`, `nx_mod_online`. The release links each descriptor from its module. The test proxy substitutes fixture descriptors for controlled startup failures.

| Entry point | Called |
|-|-|
| `int init(nx_ctx *ctx)` | Once at start-up, in the order of the steps above; non-zero turns the feature off |
| `void frame(nx_ctx *ctx, int in_map)` | Every menu frame (`in_map` 0) and map frame (`in_map` 1), while the feature is on |
| `void shutdown(nx_ctx *ctx)` | From `steamStop`, in reverse order, for features still on |
| `binds[]` | Detours the module wants: `{id, conv, custom, handler, &orig}` |

The helpers synchronize access to loader state. Calls into the game also require the target routine’s documented thread.

| Helper | Does |
|-|-|
| `nx_log(fmt, ...)` | Writes one line to `mods/loader.log` |
| `nx_hook_ok(id)` | Whether an entry verified |
| `nx_addr_of(id)` | The entry's address, or 0 when missing |
| `nx_game_call(id, args, n, &ret)` | Calls a `call` entry; refused in vanilla mode, for unverified entries, custom conventions and a wrong argument count |
| `nx_game_buffer(data, len)` | A copy of `data` in a `crt.malloc` buffer of `len + 1` bytes with a 0 at `[len]`, for buffers the game will free (`fs.open_read`) |
| `nx_main_thread()` | 1 on the thread that called `steamStart` |
| `nx_read_lock()`, `nx_read_unlock()` | The loader's state lock, shared and re-entrant |
| `nx_gstr_read`, `nx_gstr_make`, `nx_gstr_free` | Game strings, below |
| `nx_str28_call(orig, size_out, str)` | Calls the original of a game-string detour |

`nx_ctx` carries the mode, taint, safe-mode and unsupported flags, the notice text, the enabled-mod count, the build number, and the game and mods folders (wide strings ending in a backslash).

A bind's `conv` must match the table, so a handler written for the wrong convention is refused rather than corrupting the stack. The bind's `orig` pointer is set to the trampoline before the jump is written, so a handler that runs at once on another thread never sees it empty. Two extra conventions work for any entry:

- `NX_CONV_NOTIFY`: the handler is `void handler(nx_regs *r)`, called before the original runs with every register saved and restored. `nx_stack(r)` points at the return address, so `nx_stack(r)[1]` is the first stack argument. The original always runs.
- `NX_CONV_NOOP`: the function returns 0 without running, popping the right number of bytes for its convention. The loader uses it for `ach.unlock` and `ach.reset_all`.

A `custom:` entry is bound only when the bind names the identical custom string and the loader has a hand-written thunk for it; anything else is refused. The one thunk so far is `NX_CUSTOM_STR28` (`ecx=size_out,stack=str28,pop=28`, used by `fs.open_read` in build 17658549): the size out-pointer in `ECX`, one 28-byte game string by value on the stack, the callee pops 28 bytes and destroys the string. The handler is plain C, `uint32_t handler(uint32_t *size_out, void *str)`, where `str` points at the string in the caller's argument area. It must do exactly one of:

- forward: `return nx_str28_call(orig, size_out, str);` the original destroys the string, so the handler must not touch it afterwards;
- serve: `nx_gstr_free(str)`, then return a buffer from `nx_game_buffer` and store its length (without the trailing 0) through `size_out`. Returning 0 makes the game fall back to the loose file.

In menu-only mode only the binds of `menu.*`, `input.text` (the link code on the page Account), `save.path` and `save.written` are installed.

### Threads

The thread that calls `steamStart` owns the registry, Lua states, engine callbacks, rendering and network session. Build 17658549 calls `frame.menu_tick` once per rendered frame in menus and during play. `frame.tick` marks a 1/60-second simulation step. Network I/O polls from the rendered frame with a simulation-tick fallback. Host entity sampling and client replica writes take place on simulation ticks.

Screenshot workers also call `save.path`. The talk-script worker calls `fs.exists`, `fs.open_read` and the game's `ui.message`. File handlers use the shared state lock around lookups. Map transitions publish the save context and active layer under the write lock. Workers never enter Luau. The engine adapter owns the messaging call and queues worker requests for the main thread. Logging has a separate lock.

`fs.exists` takes one 28-byte game string by value. The C wrapper returns an unsigned byte in AL and the caller removes the argument. A positive mod hit destroys the string once. Forwarding transfers that responsibility to the trampoline. `fs.open_read` uses the distinct callee-pop thunk and copies each served buffer into game-owned memory with a trailing zero. The game reads its own `.script` files from the archives into a block of exactly their size and then looks for a zero behind it, so with a block at the end of the heap it could end while loading e3m1, e4m2 or e3boss. The hook hands on such a file as a copy with a zero at the end and frees the game's block. The scripts of the start are read before `wsteam.dll` is loaded, so nothing here can help there.

### Game strings

`gstr<N>` entries and the string argument of `NX_CUSTOM_STR28` use the game's 28-byte string object: 16 bytes of inline text at +4 while the capacity at +24 is 15, otherwise a heap pointer at +4; the length at +20. `nx_gstr_view` in `decide.c` is the one parser of that layout: capacity at least 15, length at most capacity, a non-zero heap pointer whose `length + 1` bytes fit the address space. `nx_gstr_read(str, out, cap)` checks that the object and the heap text are readable memory, copies the text with a trailing 0, and returns the length or -1 (also when `out` is too small); embedded 0 bytes are kept, so use the returned length. `nx_gstr_make(str, s, len)` builds one: inline up to 15 bytes, otherwise a `crt.malloc` buffer of `len + 1` with capacity `len`, as the game's own code does. `nx_gstr_free(str)` frees a heap buffer with `crt.free` and leaves an empty inline string; a malformed object is left unfreed rather than passing a bad pointer to the game's heap.

Feature modules that write typed thiscall or fastcall handlers in C need `#pragma GCC diagnostic ignored "-Wattributes"`: under `-Wpedantic` GCC warns about `__thiscall` in C but still applies it.

## Detour engine

- The patch is `JMP rel32` followed by `INT3` filler up to the table's steal length. Instruction lengths are never decoded: the table author picks a steal length that ends on an instruction boundary, contains no relative branch, and is covered by the check hash.
- The trampoline copies the stolen bytes and jumps back to the address after them. It lives in a code pool of 64 KiB `VirtualAlloc` regions (at most 16) that stay `PAGE_EXECUTE_READ`; each write opens a temporary `PAGE_EXECUTE_READWRITE` window, restores the old protection and calls `FlushInstructionCache`.
- Patching the target writes the tail first and the first byte last, under the same protection window and flush.
- Install refuses a target that is not executable and a range that overlaps an installed detour.
- Remove restores the saved bytes only if the current bytes are still the patch; if something else changed them, removal is refused and logged. Trampolines are not freed, so a thread still inside one stays safe.
- Install and remove run only on the main thread during start-up, before the game starts its worker threads. A 5-byte patch is not written atomically, so patching while another thread runs the same bytes is not supported.

`nx_call_raw(fn, nreg, args, n)` pushes stack arguments right to left, loads `ecx` (thiscall, fastcall) and `edx` (fastcall) from the first slots, calls, restores `esp` from `ebp`, and returns `edx:eax`. Limits: 32-bit argument slots only, no floating-point return value, and `edx` is undefined for a 32-bit return.

`nx_call_str28_raw(fn, size_out, str)` copies the 28-byte string onto the stack, loads `ECX`, calls, and returns `edx:eax` where `edx` is the number of stack bytes the callee failed to pop (0 when the convention matched). `nx_str28_call` logs any non-zero value.

## Verification

- `make test-loader` checks native table verification and mode decisions, then runs the production module adapters against a temporary mod directory and a fake engine. Fixtures cover filtering, hostile inputs, episode generation, scope and save routing, metadata mismatch, store snapshots, gameplay overrides, the engine event sink, menu changes and restart persistence. The native host and join fixture exchanges real protocol messages over in-memory datagrams.
- `make test-loader-wine` runs the i686 proxy against synthetic victim functions and the original-wrapper recorder, followed by the feature fixture with the Win32 filesystem backend. It also exercises forwarded and served 28-byte string calls.
- `make win32` builds the release proxy, Wine fixtures and lane targets. `mk/loader.mk` consumes lane make variables and the Rust link flags. The engine lane's `nx_engine.h` is the boundary for installing binds, filling the game API and forwarding events.
- On build 17658549 the [engine adapter](README-engine.md#events) watches hits and deaths. `mod_luau.c` compares the 15 bound actions after `tick`. See the [checks in the game](README-engine.md#verification).
