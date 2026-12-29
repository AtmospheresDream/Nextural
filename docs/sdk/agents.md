# Make mods with an agent

`nextural-mcp` lets an agent such as Claude Code make a Zortch mod from start to finish. The agent can read the SDK docs and check the files it writes with the loader's own code. It can also install the mod, walk through the maps in Zortch and inspect the screenshots and log. The server speaks the [Model Context Protocol](https://modelcontextprotocol.io) over standard input and output, so any MCP client can use it.

It runs on Linux and Windows and needs your own copy of the game with Nextural installed. On Linux it starts the game with Foehn or Wine. So far we've only tested the Windows build in Wine. The program itself also runs on Windows Vista and 7, but the agent has to run there too, and Claude Code needs Windows 10 (1809) or newer.

## Set up

[Install Nextural](../../README.md#install). Then add the server to Claude Code with one line. On Linux the installer puts it into `~/.local/share/nextural`, together with Foehn, and prints the line for your computer:

```sh
claude mcp add --scope user nextural -- ~/.local/share/nextural/nextural-mcp --game "/path/to/Zortch"
```

With Nextural 1.0.0 the server was in the game's folder, where a mod could replace it. The installer takes it away there, so run `claude mcp remove --scope user nextural` before the line above.

On Windows it is in the folder `nextural` in the game's folder, and finds the game by itself:

```bat
claude mcp add --scope user nextural -- "C:\path\to\Zortch\nextural\nextural-mcp.exe"
```

Then ask for a mod in your own words, or start with the `make_a_mod` prompt, which Claude Code shows as `/mcp__nextural__make_a_mod`. Other clients take the same program path as a stdio server. It needs no arguments and no keys.

## What the agent can do

| Tool | What it does |
|-|-|
| `search_docs`, `read_doc` | Finds and reads the SDK guide, the Luau API, the file formats, the design rules and the examples. The same files are offered as resources. |
| `list_gameplay_keys` | Lists each number a `gamedata/*.gd` file can change, with its limits and stock value. |
| `list_entities` | Lists what a map or a script can place: enemies, weapons, items, triggers, doors, lifts, lights and scenery, with stock health, settings and example maps, and what a weapon or a box of ammunition gives. Counted in your own copy of the game. |
| `show_textures` | Shows the textures of the game and of a mod as pictures, with the place where stock maps use them: floor, wall, ceiling or sky. |
| `list_sounds` | Lists the sounds, music and skies of the game, and says how a map uses one. |
| `find_asset` | Finds a sound, music track, model, sky or thing by what it is, in the [catalogue](catalogue.md). |
| `list_stock_maps`, `describe_map` | Measures the game's own maps, names their music and sky, and shows one place in one: floor, ceiling, walls, light, textures and what stands nearby. With `search` it lists every thing of a kind in the whole map with its settings. `describe_map` also reads the maps of your mod. |
| `create_mod` | Starts a mod or a campaign from a template. |
| `read_mod`, `write_file`, `delete_file` | Reads, writes and deletes files inside that mod. |
| `build_map` | Writes a playable map from a [plan](levels.md) of rooms, tunnels, doors, windows, slopes, props, sky, lights, enemies, movers and triggers, with its lighting baked in. Returns the same faults and numbers as `nxmap check` and `nxmap measure`. The mod keeps its old map if the new one has errors. The plan stays beside the map as `plan.txt`, so a later call can send only what it changes. |
| `check_mod` | Runs the loader's manifest, content, script and gameplay data checks, and checks each map of a campaign. |
| `install_mod`, `uninstall_mod` | Copies a mod that passes the check into the game's `mods` folder, and takes it out again. |
| `walk_through` | Lets a test player walk a map from the start to the exit in the real game. Tells whether the exit can be reached or where the player got stuck, and shows pictures of the way. |
| `run_game` | Plays the mod in the real game for up to 600 seconds, and returns the problems, the script log and pictures. It can take up to 100 steps: go to a place, look, use, jump, kick, fire, fight, heal, weaken the enemies, wait and take a picture. |
| `stop_run` | Stops the current run. |

The agent works in `nextural-mods` in your home folder. You can open the mod in [Quarry](editor.md) and keep drawing while the agent works. Quarry shows changes straight away and asks which version to keep if you both edit the same file.

The game only accepts files listed in the [manifest guide](manifest.md). Leave notes for the next author in script comments or outside the mod. Once installed, the mod appears under **MODS**. Enable it there to play.

## What it cannot do

- It writes only inside the mod being made, and the installed copy of that mod in the game's `mods` folder. Links are never followed, so a link inside a mod cannot lead it elsewhere. It never changes the game's own files, and it refuses to replace a mod in `mods` that it did not install itself.
- A mod file is at most 8 MiB, a message at most 16 MiB, and at most 8 requests run at once. A plan has a limit for each kind of thing.
- Each map is read, checked and built in a process of its own that may use 1 GiB of memory. Building stops after two minutes, checking and describing after one. Many rooms lit by lights with a very large radius can reach that limit. A map with a texture that neither the game nor the mod has is refused.
- It has no network code.
- It starts the game only when `run_game` or `walk_through` is called, one run at a time, with a time limit. The game is stopped when the run ends, when you cancel, and when the client or the server goes away.
- During a run only the mod under test and the mods it needs are on. Your `active.txt` is put back afterwards, also after a crash. Steam is left out of a test run, so nothing reaches your achievements or stats.
- Stock maps are read from your copy of the game when a tool asks for them. Only measurements and names reach the agent, never the map files. The first look takes a few seconds, because every map is read once.
- Logs, mod files and maps are returned as data. The agent is told so, because a log can hold text that a mod wrote.

A mod's scripts run in the same [sandbox](../spec/sandbox.md) as any other mod. Installing a mod from an agent is as safe as installing one from a person, so read what it made before you share it.

## How a test run works

The server writes `mods/test_run.txt` and starts the game. The loader reads the file once, deletes it, starts the named map from the first menu, saves the screenshots and closes the game. The [file format](../spec/layout-and-load-order.md#test-runs) is documented, so other tools can use it. The same page describes a run in which a person plays the map, for level editors. The Rust crate `rust/nxrun` in the source code does all of this for both.

The keyboard, the mouse and gamepads do nothing in the game during a test run, and the game does not hold your mouse pointer. You can go on working in other windows. When a run has steps, the loader itself turns the player and presses the game's own keys, so nothing is typed or clicked on your desktop.

| Step | What the player does |
|-|-|
| `go` | Walks to `at` and finds the way. He sprints where a gap needs it, crawls, swims and dives. He does not open what is locked. When a teleporter takes him, the step fails and names it. |
| `put` | Stands at `at` at once, without walking. For pictures of several places in one run. |
| `look`, `picture` | Turns to `at`. `picture` also saves what he sees, at most 24 in a run. |
| `use`, `kick`, `jump` | Uses the nearest thing, or the one near `at`, kicks or jumps. |
| `fire`, `fight` | `fire` shoots for `seconds`, towards `at` when it is given. `fight` shoots every enemy he can hit within 1500 units. |
| `heal`, `weaken` | Uses the first-aid kit he carries. Leaves every enemy one point of health. |
| `wait` | Waits for `seconds`, or `for` one of `moved`, `still` and `clear`. |

`run_game` with steps finds the way to each place from the map file, with the same rules as the map check: stairs, jumps, drops, ladders, water, lifts and teleporters. Each step returns the room, position, health, armour, ammunition, keys and time. `use` says what it pressed, and fails when nothing is within reach. `fight` says when nobody was near. The player stands still while he shoots and does not dodge, so he loses more health than a person: use his fights to compare two versions of a room, not to judge how hard it is. The first step that fails ends the run, with the reason and a picture. `heal` presses the key for the first-aid kit, which helps only when the player carries one. A kit that he has just picked up stays in his hands and hides much of a picture. `fight` takes a gun again, also when nobody is near. `weaken` is for tests only: it leaves every enemy one point of health.

Both tools accept `from` to move the player before the first step. Try it to inspect the end of a long level. You get the usual starting kit and any doors you skipped stay as they were.

`walk_through` plans the whole way. When a door on the way is locked, the player first fetches the key, or walks into the trigger, presses the switch, kills the enemy or blows up the generator that opens it. When something is in the way, the player uses it, kicks it and jumps, then looks for another way. The report says:

- whether the exit was reached and ended the level, or where and why the player got stuck
- what was opened, taken and pressed, with the time
- how much damage the player took
- how many enemies there were at the start and how many are left
- which rooms are not on the way to the exit, by the names in the plan
- where each picture was taken: one in each new room, and one after every 700 units in a large one. When there are more than 24, the ones you get are spread from the start to the end

A successful walk-through tells you there's a route to the exit. Play it yourself to judge the fights. By default the test player takes the shortest route, ignores secrets and regains full health after every hit. It only looks for a weapon and ammo if a kill opens a door.

With `real_health` the test player has normal health, picks up weapons along the way, fights every enemy in range and heals with whatever it's carrying. The report tells you where it died. A human player usually does better, so a death alone is a poor guide to difficulty. Even a playable map can stump the test player if it needs a rocket jump, a climb through a window with a `sill` or a shove from an enemy.

The walk-through is made for maps built with `build_map`. It cannot finish most of the game's own maps, because they need jump pads, long swims or scenes that move the player. It then says what stopped it.

Test runs are silent in Foehn and with the OpenAL library bundled with the game. Check sound names with `list_sounds` and listen for yourself to see if they fit. To hear a run, start the server with `ALSOFT_DRIVERS` set to your desktop driver, such as `pulse`, or `mmdevapi` under Wine. Do not set it to `null` under Wine as that OpenAL library crashes in some maps.

A test run always starts a new game. So these cannot be tried in it: saving and loading in the middle of a level, and what a script reads back from the [store](scripting.md) after the game was closed.

The game window opens on your desktop during a run, on the display named in `DISPLAY`. To keep it away from the desktop, start the server with `DISPLAY` set to a second X server. The server starts the game with Foehn when the `foehn` program lies beside the server or on your `PATH`. It uses Wine when there is no Foehn, or when Foehn cannot start the game. The report names the program that was used. `--foehn` or `--wine` leaves only that program. Under Wine it uses `WINEPREFIX`, or its own folder `nextural-mods/.wine`.

## Options

```
nextural-mcp [--game DIR] [--work DIR] [--check FILE] [--foehn FILE] [--wine FILE] [--prefix DIR] [--loading N]
```

`--game` names the folder with `Zortch.exe`. A server inside that folder, as on Windows, does not need it. Use `--work` to make mods in another folder. `--loading` is the time in seconds that the game may take to start, 180 by default. Put options after the program in the setup line.

## Without an MCP client

`tools/mcp-call` sends one tool call and prints the answer. The list names every argument, those of `steps` included. Pictures are saved in the current folder, or in the one after `--images`, under the next free name. Their names go to the error output, so the answer can be read by a program such as `jq`. Options of the server come first, then `--`, then `--images` and the tool:

```sh
tools/mcp-call                                    # lists the tools and their arguments
tools/mcp-call search_docs '{"query": "damage event"}'
tools/mcp-call --game "/path/to/Zortch" -- --images pictures run_game '{"id": "my_mod", "seconds": 10}'
```

## When a run fails

| Result | Meaning |
|-|-|
| `the game did not start` | The game never reached Nextural. Start the game by hand to see its error window. Check that Nextural is installed in this folder. With Wine 11, an OpenGL error can go away after `wine reg add "HKCU\Software\Wine\X11 Driver" /v UseEGL /d N /f` in the prefix the server uses. |
| `a step failed` | A step of `run_game` could not be done. `problem` says which one and why. The mod itself started. |
| `got stuck` | The player could not go on. `stuck` says where and why, and the last picture shows the place. |
| `the 600 seconds were over` | The player was still on his way. The result says what he was doing, such as how many enemies a gate waits for. Use `from` for the last part. Two walks through one level can differ, because the enemies do. |
| `the route was not walked` | The map could not be read, or it has no floor at the start. `why` says more. |
| `the map did not start` | The map is missing or broken. The loader log says which file. |
| `the game closed early or crashed` | Look at the last lines of `loader_log` and at `host_output`. |
| `loader` in the report | The installed Nextural is older than the server, so some steps do less. Run the installer again. |
| `stopped at the time limit` | The game hung, or the machine is slow. Try a larger `--loading`. |

## Tests

`make test-mcp` checks the protocol, the limits, hostile requests and a full session against a stand-in for the game. `make test-mcp-game` builds a level, plays it and walks through it in a real game folder. Give the folder in `NX_TEST_GAME`, and the program that starts the game in `NX_TEST_FOEHN` or `NX_TEST_WINE`.
