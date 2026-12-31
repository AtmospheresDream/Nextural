# Mod folder layout and load order

## `mods/`

```
mods/
  active.txt            enabled mods and options (written by the menu)
  loadorder.txt         order, lowest priority first (written by the menu, may be hand-edited)
  loadorder.mine.txt    the player's own order while the mods run in the order of a host (see below)
  join.txt              the join code from before a restart, read and deleted at the next start (net.md)
  loader.log            loader log, capped. loader-2.log to loader-4.log if a file, folder or link blocks it
  loader-YYYYMMDD-HHMMSSZ.log   nine newest archives by last write time (UTC), with .01, .02 and so on for ties
  conflicts.log         generated: overridden paths and gameplay-data keys
  schema.txt            generated: supported gameplay-data keys
  startup.lock          present only during mod start-up
  bans.txt              host multiplayer bans (see net.md)
  test_run.txt          plan for one test run, read once and deleted (see "Test runs")
  test_shot_<n>.bmp     screenshots of the last test run
  test_steps.txt        steps for the player of a test run, read and deleted (see "Test runs")
  test_steps.log        what came of each step
  test_run.lock         held by a tool while its test run is going, always empty
  active.txt.<run>      the player's own active.txt while such a run is going
  startup.lock.<run>    the same for a startup.lock
  use.lock              empty, locked by every game that runs with mods (see get-mods.md)
  <mod_id>/
    mod.txt             manifest (required)
    scripts/            Luau source, *.luau only
    maps/map_<name>/    one folder per map, same file set as a game custom map
    assets/data/...     overrides for paths in the game's main archive
    assets/data3/...    overrides for sound
    assets/data5/...    overrides for music
    music/<name>.ogg    mod-only music
    sky/<name>/         mod-only skies
    mapskin/            map tile textures
    gamedata/*.gd       gameplay-data files
    ui/                 *.png and *.txt for the mod's own script
    log.txt             created by the loader
modsaves/               saves and stores, written by the loader
  _tainted/             saves made while tainted outside a mod campaign
  <mod_id>/
    store.dat           global-scope store
    <campaign>/         saves and store of one campaign
modsget/                work folder of "Get mods" (see get-mods.md)
  state.txt             highest serial number of a list seen so far
  new-<n>/              being unpacked, removed at the next start
  ready/<mod_id>/       moves into mods/ at the next start
  old/<mod_id>/         the folder that was replaced, until the move is done
  kept/<mod_id>-<n>/    replaced folders that you had changed, never deleted
online/                 never opened for a mod or for the game (see online.md)
  token                 links the game with an account, readable by the player alone
  players.txt           the last 30 people played with
  mark                  random bytes from which the service makes the number of a household, for bans of one day
```

- The loader reads only the folders above, and only files whose extension is on the VFS allowlist. Loose `.dll`, `.exe`, `.bat`, `.cmd`, `.lnk`, `.luauc` and any other extension are never opened.
- `modsaves/` stands beside `mods/`, not in it, so a mod folder cannot bring a save or a store with it. The game reads a save without checking it, and a save made for that purpose can close the game.
- A mod that ships `save/`, `store.dat` or `log.txt` has them ignored (and they are left out of the mod-set hash). `log.txt` is replaced at each start.
- The loader writes only to a real folder and file. If the name or a folder in its path is a link, also a Unix symbolic link under Wine, it leaves the file alone. The same holds for its own files in `mods/`.
- A folder name that is not a valid mod id is skipped with a log line. So is a `mod.txt` that lies in `mods/` itself. The line says which folder it needs, and the mod folders around it that belong to it are named as parts of a mod.
- Discovery retains up to 256 mod records. Folders missing `mod.txt` are skipped. A folder with an unreadable or malformed manifest can occupy a record and show its issue. Folders requested in `active.txt` rank first. Within each group, the lowest folder ids in byte order win. Each folder left out by this limit is logged and counted in `over_limit`, and discovery continues.
- Mods are folders only. Packed (ZIP) mods are not supported in v1.

## `active.txt`

Same syntax as a manifest, with no sections.

```
format = 1
enabled = base_tweaks
enabled = ember_station
last_campaign = ember_station:ember
allow_hash_mismatch = 0
```

| Key | Type | Meaning |
|-|-|-|
| `format` | integer | `1`. |
| `enabled` | list of id | Mods to load. A mod found in `mods/` but not listed is disabled. New mods start disabled. |
| `last_campaign` | `<mod_id>:<campaign>` | What "Continue" in the menu opens. |
| `allow_hash_mismatch` | `0` or `1` | Lets saves made with a different mod set load (saves-and-menu.md). Default 0. |
| `lighting` | `off`, `old`, `normal` (default) or `high` | The player’s quality limit for maps with Quarry lighting. |
| `trace_vfs` | `0` or `1` | Log file requests in modded mode, once per hook for up to 2,000 distinct paths per launch. Default 0. See [VFS diagnostics](vfs.md#request-tracing). |

A missing `active.txt` means no mod is enabled. A line, id or value that cannot be read is left out, and the rest of the file counts. A file with another `format`, over 64 KiB, over 2,000 lines or with a line over 1,024 bytes enables none. Each of these is logged with its line number, listed under "Not loaded" in the MODS menu and mentioned on the title screen. The first time the menu or a campaign rewrites such a file, the old one is kept as `mods/active.old.txt`.

An enabled id without a folder is named in the same places. It stays in the list, so the mod is on again when its folder is back. **Switch off missing** on the "Not loaded" page takes such ids out.

## `loadorder.txt`

One mod id per line, lowest priority first. `#` comments and blank lines are allowed. Unknown ids are ignored. Mods not listed sort after all listed mods, by id.

### The order of a host

Two players may have different load orders. The loader refuses a different order only when it finds a [conflict](net.md#load-order). The Multiplayer page then has the button **Use the host's order**. It does this and nothing else:

1. It copies `loadorder.txt` byte for byte to `loadorder.mine.txt`. If there was no file, the copy is empty. If the current file already came from a host and nobody has changed it, the copy that exists stays, so it always holds the player's own order.
2. It writes the host's order to `loadorder.txt`, with a first line that says so and has a check number of the lines below it. Mods that are off stay in the list.
3. It keeps the join code for the next start ([net.md](net.md)) and starts the game again, or says that this is needed.

If `loadorder.txt` cannot be written, the page says so and the player's file is as before. **My order back** on the Multiplayer page puts the copy back and removes it, or removes `loadorder.txt` if there was none before. Moving a mod under MODS or changing the file by hand makes the order the player's own from then on, and the button goes away. The copy stays in the folder until the next time a host's order is taken over.

## Load order

1. Start from the enabled mods that parsed without error.
2. Disable any mod whose `requires` names a mod that is missing, disabled, or the wrong version. Repeat until nothing changes, so dependents of disabled mods are disabled too.
3. Build a graph with an edge A before B for every `B requires A` and every `B load_after A` where A is enabled.
4. Sort with Kahn's algorithm. When several mods are ready, take the one earliest in `loadorder.txt`, then by id (byte order).
5. Mods left in a cycle are disabled, with the cycle named in the message. Their dependents are disabled by step 2 again, and the sort reruns.
6. Apply `conflicts`: walk the sorted list; if a mod conflicts with an earlier enabled mod (in either direction of the declaration), disable the later one. Rerun from step 2 if anything changed.

The result is the load order. Later mods have higher priority: they win asset and gameplay-data conflicts, and their Luau handlers run after earlier mods' handlers.

Every disabled mod keeps a reason for the menu: parse error, missing dependency, version, cycle, conflict, or a runtime disable (sandbox.md).

## Scope

- `scope = global`: the mod's Luau handlers and gameplay data are active whenever the mod is enabled.
- `scope = campaign`: the mod's Luau handlers receive events, and its gameplay data applies, only while one of its own campaigns is the active campaign (campaigns.md "Active campaign"). The Luau state still exists the whole time.
- Asset overrides from `assets/` apply whenever the mod is enabled, whatever the scope.

## Conflicts

- **Assets.** One winner per virtual path: the highest-priority mod that has the file, with the active campaign's mod placed above all others (vfs.md). Every path that more than one source provides is written to `mods/conflicts.log`, with the winner first. The menu shows the count per mod.
- **Gameplay data.** Resolved per key, in load order with the mod of the active campaign last (gamedata.md). A key set by more than one mod is logged in `conflicts.log`.
- **Maps and episodes.** Mod maps and episodes are always namespaced (campaigns.md), so they never clash. A mod that replaces a base map does it as an asset override and is flagged "Replaces a map of the game" in the menu.
- **Luau.** No conflicts: one state per mod. Handler order follows load order.

`conflicts.log` format, one line per conflict. A tab stands between two fields, because a file name can contain spaces:

```
asset	<virtual path>	<winner_id>	<loser_id>[	<loser_id>...]
gamedata	<section>.<key>	<winner_id>	<loser_id>[	<loser_id>...]
```

When the base game also supplies an asset, the last loser is the reserved token `_game`. A single mod overriding a base file therefore produces a line such as `asset data/x.png solo _game`. Some base files are read before the loader starts and cannot be read again. For these the game wins, so `_game` comes first: `asset data/x.xms _game solo`. Base-map replacements also set the providing mod's menu flag, including when the base map has no file at that particular path.

## Test runs

A tool can have the loader play one map and close the game. It writes `mods/test_run.txt`, then starts the game with the environment variable `NEXTURAL_RUN` set to any text:

```
map = my_mod__yard
skill = 2
seconds = 15
shots = 2
```

| Key | Meaning |
|-|-|
| `map` | The map's name in the game, which is `<mod_id>__<map>` for a mod map (campaigns.md). Empty means the first stock map. |
| `skill` | 0 to 7: visitor, pushover, warrior, dominator, subjugator, maxed. 6 is not used, 7 is not that maxed. |
| `seconds` | Time in the map, 1 to 600. |
| `shots` | Screenshots, 0 to 16, spread evenly over that time. |
| `route` | A number other than 0 lets the player follow steps, see below. The default is 0: the player stands still. |
| `play` | `1` means that the author of the map plays it, see "The author plays". `seconds`, `shots` and `route` then do nothing. |
| `film` | `1` films the run to the end of the level: from the first step the player can move with `play`, and from the first order that is not `from` with `route`. It goes with `route` or `play`. See "A film of the run". |
| `hold` | `1` lets the game stand still while it waits for steps, see "A quick run". It goes with `route`. |

- Lines are `key = value` with one space on each side of `=`. Other lines are skipped. At most 1,024 bytes are read.
- The loader deletes the file before it acts on it, so a plan is used once. If the file cannot be deleted, the plan is ignored.
- Without `NEXTURAL_RUN` in the environment the plan is deleted and ignored, so a plan that came with a mod does nothing.
- The game's Steam calls are left out for the whole process.
- The map starts from the first main menu. If no mod is active, the game is closed at that menu instead. Screenshots are saved as `mods/test_shot_1.bmp` and so on, bottom row first, 24 bits. If the map does not start within 120 seconds, one screenshot is taken anyway.
- The game is then closed as if the player had closed the window, and after 10 seconds it is ended. `loader.log` gets a line `test run: playing <map>` when the map runs and `test run: done` at the end.
- Without `play = 1` the game gets no input from the keyboard, the mouse or a gamepad during a test run, and it does not hold or move the mouse pointer. It goes on when its window is not in front.
- A mod cannot start a test run: it cannot set the environment of the game, scripts cannot write files, and the loader reads the plan only at start-up from `mods/` itself.

### A film of the run

With `film = 1` the window gets 1280 x 720 at the main menu, whatever the settings say. The settings stay as they are: what the game writes to `settings.conf` during this run goes to `mods/test_film_settings.conf`. The loader takes the finished picture just before the game shows it, with the gun and the display, and writes it to `mods/test_film_<n>.yuv`, one file for each second. The form of these files and who reads them is in [film.md](film.md). The graphics card makes the picture smaller, and a thread of its own writes it, so the game does not wait for the disk.

Steps of the game count, not time: 60 steps give 30 pictures. When the player dies and the level begins again, the film begins again. It ends with the level, and two seconds later the game closes, also with `play = 1`.

| Line in `loader.log` | Meaning |
|-|-|
| `test run: film from step <N>` | The film begins. N is the step of the map. A second line means: from the start again. |
| `test run: secret at step <N> place <x> <y> <z>` | The player found a secret there. |
| `test run: played to step <N>` | Every 60 steps while a person plays for the film. |
| `test run: level ended at step <N>` | The film is over. |
| `test run: film stopped: <why>` | `nobody reads the pieces`, `the disk is full`, `a piece cannot be written`, `ten minutes are over`, `the graphics driver is too old`, `the picture cannot be read`, `the game draws in another way`, `there is not enough memory`. The run goes on. |

### The author plays

A level editor starts a map for its author with `play = 1`:

```
map = my_mod__yard
skill = 2
play = 1
at = 200 141 900
view = 90 -10
```

| Key | Meaning |
|-|-|
| `at` | A point in the air of a room, such as the camera of the editor: x, y and z in the units of the map. |
| `view` | Yaw and pitch in degrees. Yaw 0 looks towards -Z, 90 towards -X, 180 towards +Z. A positive pitch looks up. |
| `keep` | From 1 to 200. Whenever the player's health falls below this, it is filled up to it, once per frame. A single blow that takes all of it still kills. Without this key nothing is filled up. |

Keyboard, mouse, gamepad and sound stay on. There is no time limit, and the game stays open until the author or the tool ends it. The main menu ends it too: when the author picks **End Game**, or presses Escape on the picture after the last map, the loader closes the game, because nothing is left to try there. A death, or the way to the next map, does not close it. The map is started at the first frame of the main menu. The campaign, the scripts and the gameplay numbers of the mod count as in any new game, and every run begins with an empty store.

**The place.** The loader looks down from `at` for the floor and puts the player's feet there. Closer than 32 units to a wall he is moved away from it. The rays are the game's own, the ones monsters see with, so glass counts as a wall and creatures do not. When no such floor is found, he stands at the start point of the map and the log says why. The same place is used each time this map starts again, also after a death. Other maps of the campaign start at their own start points.

**Nothing of the player's is touched.** The loader writes no save, no `globsave.save`, no store and no `startup.lock`. A slot in the save menu answers "Not saved: a test run writes no saves." So a crash leaves no mark that sends the next start into safe mode. The Steam calls are left out, and nobody can host or join. Settings that the player changes in the menu are kept, as always.

**Orders.** The tool writes one word into `mods/test_steps.txt`, under another name first, then renames the file. The loader looks for it ten times a second and deletes it. The orders also work while another window is in front.

| Order | What happens |
|-|-|
| `scripts` | All scripts of the active mods are read again, see below. |
| `end` | The game closes as if the player had closed the window. |

**Lines in `mods/loader.log`.** Each stands alone on its line, exactly in this form:

| Line | Meaning |
|-|-|
| `test run: playing <map>` | The map runs. Only this proves it. |
| `test run: health is filled up to <N>` | The loader knows `keep`. An older one leaves the key out and says nothing. |
| `test run: standing at <x> <y> <z>` | The player's feet were put there. |
| `test run: start point of the map: <why>` | He stands at the map's own start point, because the place is outside of the map, outside of all rooms or too narrow, or no place was given. |
| `script error: <mod> <file>:<line>: <message>` | A script made a mistake. `file` is the path in the mod's folder. The line is 0 when it is not known, for example when the file cannot be read. |
| `test run: scripts read again, errors <N>` | The new scripts run. N counts the errors while they were read and while they handled `map_start`. |
| `test run: scripts not read again: <why>` | The old scripts go on. |
| `test run: back in the main menu` | The author has left the last map, and the loader closes the game. |
| `test run: done` | The loader closes the game, because it was told to or because the map did not start. |
| `shutdown` | The game ended in good order. Without this line it crashed or was ended from outside. |

The same line of the same script is reported once until the scripts are read again, and 64 different ones at most. `<mod>`, `<file>` and `<message>` never hold a line break or another control character. The message is cut after 300 bytes. `mods/<id>/log.txt` has every error with its whole trace.

**Scripts are read again without a restart**, in this kind of run only. In all others the files are read once, so that a running game cannot be changed from outside. The loader makes a second Luau host and then:

1. The old scripts get `map_end` with the reason `other`.
2. Everything that the old scripts spawned is taken out of the map.
3. The old host goes away, with all variables, timers, handlers, network messages and pictures.
4. The [store](luau-api.md) of each mod is set back to what it was when this map began.
5. The new files are read, with the same limits and checks as at the start of the game, and the scripts get `map_start`.

If there is no memory for the second host, the old scripts stay. A script that does not compile stops only its own mod, and the next order can bring it back. The game's world is not set back: doors that were opened stay open, the dead stay dead, and what stands in the map gives no new `spawn` event. A change to the map, to `mod.txt`, to gameplay numbers or to pictures of the map needs a new start.

A map also starts while another window is in front. The game then opens its own pause menu, as always when it loses the focus, and stands still until the author comes back.

### Steps

With `route = N`, the loader writes `ready N 6` into a new `mods/test_steps.log` when the map runs. The 6 is the version of this list of steps. The first version wrote only `ready N`, and did not know `heal`, `foes` and `weaken`. The second did not know `put`, the third `sprint`, `crawl` and `sent`, the fourth none of the steps in [A quick run](#a-quick-run), the fifth neither `hand` nor `shun`, and no outcome `astray`. A tool then writes `mods/test_steps.txt`, one step on each line, with whole numbers. The loader reads the file, deletes it, does the steps in order and adds one line to `test_steps.log` for each. When all are done it waits for the next file. Write the file under another name and rename it, so that the loader never sees half of it. A file holds up to 256 KiB.

| Step | What the player does |
|-|-|
| `go x y z ...` | Walks in straight lines through up to 1,024 floor points. When something is in the way the player uses, kicks and jumps. |
| `crawl x y z ...` | The same with the crouch key held, under a ceiling lower than 160. |
| `leap x y z x y z` | Walks to the first point, jumps there and lands at the second. |
| `sprint x y z x y z` | The same with the run key held. |
| `climb x y z`, `swim x y z` | Goes up or down a ladder, or through water, to the point. |
| `look x y z` | Turns the eyes to the point. |
| `put x y z` | Stands at once at the floor point, wherever it is. |
| `use`, `jump`, `kick`, `heal` | Presses that key once. `heal` is the key for the first-aid kit. |
| `fire N x y z` | Holds the fire button for N game steps, aimed at the point when there is one. |
| `fight N` | Shoots at the nearest enemies until none is left, for at most N game steps. |
| `wait N` | Waits N game steps. `wait N moved`, `wait N still`, `wait N level y` and `wait N clear` end earlier: when the player was carried 40 units, rests, has come to height y, or has no enemy near. |
| `foes` | Does nothing in the game. Its answer line ends with four more values for each living enemy: a number that stays the same while it lives, and x, y and z. |
| `weaken` | Leaves every enemy on the map with 1 health, so that each dies from the next hit. For tests of what happens when all are dead. |
| `shot` | Saves the next `mods/test_shot_<n>.bmp`. |
| `keep LOW FROM TO` | From now on fills the player's health when it falls below LOW, to a value between FROM and TO that changes with the game step. It also fills it 45 steps after the last hit when one more blow like the hardest so far would kill the player, and below 165 while an enemy with heavy blows is nearer than 1400. `keep LOW` alone fills it up to LOW. Gives no answer line. |
| `end` | Ends the test run. |

The game does 60 steps in a second. An answer line has these values, with one space between them:

```
number outcome point x y z yaw health armour hurt seconds ended shots enemy red blue green guns(8) ammo(8) loaded(8)
```

`outcome` is `done`, `stuck`, `fell` (the point is out of reach above the player), `late` (the time was over), `sent` (something put the player elsewhere at once, such as a teleport), `astray` (with `hand`: after a fight he stands far from the points of `dash` and needs a new way), `died` or `bad` (the line was not understood). After anything but `done`, the loader forgets the rest of the steps it has read. `point` counts the points of `go` that were reached. x, y and z are the player's feet. `hurt` is all damage so far. `ended` is not 0 once the level is over. `enemy` is the distance to the nearest living enemy within 1,500, also behind a wall, or -1. The guns and the ammo are those of inventory places 2 to 9, and `loaded` holds the rounds in the shotgun (first), subgun (fifth), pistol, launcher and flame thrower.

The run ends when no new file comes for 60 seconds after the last step.

### A quick run

These steps are for a player who runs through a level without stopping. `nxrun` uses them to find a fast way and to film it. They came with version 5.

| Step | What the player does |
|-|-|
| `dash N x y z s a ... x y z ...` | Runs along N floor points without stopping at them. `s` is the speed at the point in tenths of a unit for each game step. `a` says what happens from this point to the next: 0 runs, 1 jumps, 2 runs with the crouch key held, 3 drops over an edge, 4 comes to the point exactly before he goes on, 5 runs against the point until something carries him off. A value of 10 or more waits there for ten times as many game steps. Points after the first N are only looked at, so that the eyes already turn to the way that comes next. When a wall or a closed door is close in front of them, he looks to the nearest open side and runs on. He shoots at enemies in front of him while he runs. |
| `press x y z` | Walks up to a button or switch, looks at it and uses it until it answers. |
| `clear N` | Shoots at every enemy that he can see until none is left, for at most N game steps. He walks sideways while he shoots, keeps away from big enemies, and fires rockets at them when he has the launcher. Without a round for any gun he goes close and kicks. |
| `ride y x y z` | Stands on a lift over the point until it rests at height y, and looks ahead. |
| `soar x y z x y z` | Lets a shaft of air carry him up over the first point and steps out at the second. |
| `from N` | Waits until game step N of the level. The film begins after it. |
| `again` | Reads `mods/test_again.log`, deletes it and presses the same keys at the same game steps with the same look. Ends with `fell` when the player is more than 24 units away from the place in the record. |
| `keys 1` | From now on writes every game step into `mods/test_keys.log`: the step, the keys as a hexadecimal number, yaw, pitch, x, y, z, the number of the step in this list and its point. While he waits (`wait`), he looks around and shoots at enemies that he sees. Gives no answer line. |
| `hand N` | From now on the player moves like a person, see "The test player" in `rust/nxrun/README.md`. The number N starts his chance: the same number in the same level gives the same run. It changes `dash`, `clear`, `fire`, `press` and the waits. Gives no answer line. |
| `shun x y z x y z` | With `hand`: a box, lowest and highest corner, that he does not enter for a fight or to pick something up. At most 32. Gives no answer line. |
| `hold 1` | From now on the game stands still while it waits for the next file. Gives no answer line. |
| `fast 1` | From now on shows only one picture in 16, so that the level goes by as fast as the computer can. Gives no answer line. |

**The game repeats itself.** In a run with `route` every game step is counted and none is left out, whatever the video options say. With `hold = 1` in `test_run.txt` the game also waits for the first file. The same steps then lead to the same run, to the last digit. That is why a run can be found with `fast 1` and be played once more with `again` for the film. The picture of a level gets light in its first 100 steps, so a run that is filmed waits with `from 100`, and its film and its clock begin with a picture.

`nextural-mcp` keeps `mods/test_run.lock` while its run is going, so that no second run starts. The file is empty.

Before a run the server renames `active.txt` and `startup.lock` to `active.txt.<run>` and `startup.lock.<run>`. This works even for links, folders and unreadable files. Afterwards it restores the original names. Renaming needs no space for a copy and leaves the contents intact.

The server records the run in `.test_run-<folder>` in its working folder. It removes the record only after restoring both files. If the server stops unexpectedly or a restore fails, it retries at startup and before the next run and reports the recovery. If `active.txt` now enables different mods from the interrupted run, the server treats that as the player's new choice. It keeps that file and leaves the old one as `active.txt.<run>`.

The server trusts only its own record. A non-empty `mods/test_run.lock` came from a mod or from version 1.0.1 or earlier. In that case the server refuses to start a run and explains what to do.

## Mod-set hash

The mod-set hash identifies exactly which mods and files are active. Saves use it as it stands. [JOIN](net.md#handshake) also records which scripts stopped.

1. Take the enabled mods after load order is resolved, sorted by id (byte order).
2. For each mod, list every file the loader would read from it (allowlisted extension, inside a read folder, not `save/`, `store.dat` or `log.txt`), as normalised paths relative to the mod folder, sorted by byte order.
3. For each file, emit one record: `id NUL version NUL path NUL hex(SHA-256(file contents)) LF`, with lower-case hex.
4. The mod-set hash is SHA-256 over all records in order, written as 64 lower-case hex characters.

The loader carries its own SHA-256. The hash is computed once at start-up.
