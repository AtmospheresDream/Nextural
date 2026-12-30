# Compare each guest with the host

Run two to four games at once. Each robot has its own display and writes what the game draws. Each guest has a relay that can delay or drop packets. `compare` checks every guest against the host.

```sh
export Z="/path/to/the/test/harness"
make -j4 coop-rig
tests/coop/run -n monsters -P 4 -j 1 horde-near horde-bad
tests/coop/run -n monsters -o /tmp/after.md
make test-coop-tools
bash tests/coop/run_check build/coop/compare
```

The last command checks the tables with made-up recordings. If one fight is too short, `run` prints the rows for the others and returns failure. It also returns failure if it cannot write the table.

Give `-n` a name of your own. It becomes the folder `run/rigs/c-NAME` of the test harness, so several people can measure at the same time. Build first: `run` takes the loader from `build/win32/coop/wsteam.dll` and does not notice that a source file is newer.

`Z` names the folder of the test harness, which is not part of this repository. It holds a copy of the game in `run/foehn/game`. The parts `ember` and `boss` need the campaign, `build/nextural-VERSION-ember.zip` from `tools/pack-ember`, or `COOP_EMBER` with the place of another one.

Each session waits for a place in `tools/smoke/turn`. Start with `-j 1` on a shared machine.

| Part | What happens there |
| --- | --- |
| `ember` | Ember Station, first level. Few monsters at a time. |
| `floor` | Bottomless, seed 5, floor 8 (`COOP_FLOOR=12` for another one). |
| `horde` | `mods/coop_horde`: a hall with 46 monsters, and 14 more that a script of the host makes during the fight. |
| `zoo` | `mods/coop_zoo`: the same hall. A script of the host makes one monster of each kind, one a second, and leaves each 1 health after six seconds. Takes `-t 90`. Only when asked for by name. |
| `boss` | The last level of Ember Station, right beside the boss. |
| `hall` | The hall of `horde` with nobody in it, for looking at a player. Only when asked for by name. |
| `keys` | `mods/coop_keys`: a hall with a red, a green and a blue key and their doors. The green key is linked to a block. Only when asked for by name. |
| `press` | `mods/coop_press`: a hall with a lever, a switch and a valve that open things, a button that calls a lift, a use door, a key door with its key, and the exit button. For the plan lines `stop`, see below. Only when asked for by name. |
| `late` | `mods/coop_late`: gates, fields, doors, timers, counters, boxes and lifts that hang on numbers, for a guest who comes after the others opened things. See "A friend who comes late". |
| `share` | `mods/coop_share` has glass over an exit, a crate, a generator, shot switches and doors, a timed field and an explosive barrel beside a turret. Only when asked for by name. |
| `way` | From the exit of one map to the first step in the next, and to the end of the campaign. `COOP_SKILL=5` begins on another difficulty than the 2 that `act = 6 start MAP` uses. `COOP_MOD` is the folder of a campaign, `COOP_MAP` the map to begin with, and the plan lines `leg` and `act` say what the robots do, see below. Only when asked for by name. |
| `start` | The first level of the game with `examples/horde_coop`: all players begin without a weapon. Only when asked for by name. |

| Condition | Line between the games |
| --- | --- |
| `near` | nothing added |
| `far` | 60 ms there and back, up to 6 ms more each way |
| `bad` | 250 ms there and back, up to 25 ms more each way, 5 percent of the packets lost in each direction. `COOP_DELAY`, `COOP_JITTER` and `COOP_LOSS` change it: milliseconds each way, milliseconds, percent |

| Option | |
| --- | --- |
| `-t 50` | seconds of play |
| `-P 2` | players including the host, from 2 to 4 |
| `-j 3` | sessions at the same time |
| `-w 640x480` | size of all windows. Small windows keep the pictures per second near 60. |
| `-s 4` | take four pictures of all windows at the same moment, `both-N.png`. Use `-w 1024x768` with it. For a picture the guest is put beside the host and looks the same way, so do not mix picture runs into the numbers. |
| `-f` | with `-s`: the guests face the host and everyone fires |
| `-d 12` | each guest dies after 12 seconds of play |
| `-e 12` | the host dies after 12 seconds of play |
| `-l 20` | the host fights 20 seconds alone before the guests come |
| `-b 25:400,40:200` | breaks: nothing passes the line in the 400 ms after second 25 and in the 200 ms after second 40, counted from the first packet, which is a few seconds before the fight |
| `-k` | with `-b`: the host kills all its monsters a tenth of a second after the first break begins, so their deaths fall into it |
| `-o FILE` | write the tables into a file as well |
| `-g 10` | film all windows side by side for 10 seconds, `film.mkv`, 10 pictures a second (`COOP_FPS`), with the time of day in the middle |

`COOP_FRAMES=999` runs all games with the video option Uncap, where the game draws several pictures for one step and in another order. Set `vblank_mode=0` with it, or the display of the test holds the game at 60 pictures a second. `run` names every game whose log says that names and texts were away for a moment (`screen:` in `loader.log`).

`COOP_WITH="folder folder"` switches on more mods in every game, for example `COOP_WITH=examples/recipes/kill_board`.

Look in `run/rigs/c-NAME/out/PART-CONDITION`. The games are called `host`, `join`, `join2` and `join3`. Each has a recording and logs. Each guest has a traffic log (`wire.txt`, `wire2.txt` or `wire3.txt`). With more than two players the tables name the guest in each row. Set `COOP_LEAVE=1` to keep the game folders as well, for example to read the `log.txt` of a mod. For one guest in full sentences:

```sh
at=$Z/run/rigs/c-NAME/out
build/coop/compare "$at"/horde-far/{host.bin,join.bin,wire.txt}
build/coop/compare --players 4 "$at"/horde-far/{host.bin,join.bin,wire.txt,join2.bin,wire2.txt,join3.bin,wire3.txt}
```

`compare` reads two to eight recordings, host first. Give a traffic log after every guest or leave them all out. It also takes `--lag 130`, to judge against a delay you intend instead of the one it finds.

## Try chat with a keyboard

Use the test loader from `make coop-rig` with a private copy of the game for each player. In each `mods/test_run.txt` set `route = 0` and leave out `film`. In each `mods/coop_test.txt` add `act = 0 keys live`. Once everyone is in the map this gives the game the keyboard and mouse and ends the block on chat. Routes and films keep the block.

Hold W, press T, let go of W and press Esc. Check that the player stops and the menu stays closed. Send a line from each window and check that it appears once in all of them. Repeat with **Text chat** off on the host. The two guests should still see each other's lines. Check the logs and the robot's recording for a distinctive word you typed.

## Play Horde Co-op

Use `start-near` for [Horde Co-op](../../examples/horde_coop) on the first level. `horde-near` runs the separate hall test.

```sh
COOP_LEAVE=1 COOP_HOST_PLAN=$'horde = 1\ntake = left' COOP_JOIN_PLAN=$'horde = 1\ntake = right' \
    tests/coop/run -n offers start-near
```

| Line in `mods/coop_test.txt` | What the test player does |
| --- | --- |
| `horde = 1` | Fights and helps fallen friends without test supplies, forced moves or fixed health. For solo play omit `role`. |
| `start = 6` | The host or solo player waits this many seconds before holding USE. The default is 6, the range 0 to 600. |
| `take = left` | Presses USE for supplies. Set `right` for KICK or `mix` to alternate presses (the default). |
| `again = 1` | The host or solo player tries to start another run after 25 seconds without a live enemy. |
| `clumsy = 40` | On 40% of aim adjustments the shot can go up to six degrees either side. The player also pauses while dodging. Set 0 to 100. |
| `idle = 1` | Looks around without starting a run, fighting or choosing an offer. |
| `weak = 40` | Has two health points left after 40 seconds in the level, so the next hit brings the player down. |
| `die = 40`, `leave = 40` | Really dies, or leaves the session, after 40 seconds in the level. |

Each game writes a line a second to `mods/arena_robot.txt` with the player's position, health, ammunition, nearby enemies and current action. `COOP_LEAVE=1` keeps the game folders after the test.

For a closer look, copy [judge](mods/judge) into `mods` and enable it on every computer. Put it first in `mods/loadorder.txt` to see hits before Horde changes them. In solo play or on the host, `mods/judge/log.txt` records where monsters appeared, when a player first saw them and how they died. Look for `STUCK` when a monster stays out of sight in one spot and `HURT` for damage by kind.

## One player shows, the other looks

Set `COOP_HOST_PLAN` for the host and `COOP_JOIN_PLAN` for the guests. `COOP_JOIN2_PLAN` and `COOP_JOIN3_PLAN` replace the guest plan for those robots. Give each a name with `COOP_HOST_NAME`, `COOP_JOIN_NAME`, `COOP_JOIN2_NAME` or `COOP_JOIN3_NAME`. For example, to have just the last guest die, use `COOP_JOIN3_PLAN='die = 12' tests/coop/run -P 4 -j 1 -n last hall-near`.

```sh
COOP_HOST_PLAN=$'place = 0 8 900 1\nshow = 2\nonly = 7' COOP_JOIN_PLAN=$'watch = 420\nangle = 100' \
	tests/coop/run -n look -w 800x600 -t 14 -g 10 hall-near
```

| Line | |
| --- | --- |
| `place = X Y Z YAW` | where the host stands, and his direction in radians |
| `show = 1` | crouch, stand up, crouch and walk, jump, land crouched, die |
| `show = 2` | every weapon in turn, first fire and second fire. `only = 7` keeps to the weapon on key 7, and `duck = 1` crouches all the time |
| `show = 3` | take MEGAHEALTH and wait |
| `show = 4` | nothing in the hands: stand, kick, walk, jump, crouch, crouch and kick, then take a pistol |
| `show = 5` | lay four sticks of dynamite. `blow = 12` throws one more and fires all after 12 seconds. The robot writes the number of sticks in the level into `loader.log` whenever it changes |
| `show = 6` | get up, kick, go to the first weapon of the level and take it. For `start` |
| `leave = 10` | leave the session after 10 seconds |
| `watch = 420`, `angle = 100` | distance of the guest, and the side he looks from in degrees: 0 is in front of the host, 90 at his side, 180 behind his back. If a wall is there he takes the next free side, and he follows when the other goes away |
| `flood = 12`, `pace = 1000` | a hostile player: from the fifth second he claims 156 shots in every step, of kind `flood - 1` in the order of `NX_SHOT_...` in `mod_coop_wire.h`, each with this speed. The pictures a second of the other game in the table show whether the limits hold |
| `save = 6`, `load = 9` | write slot 0 after 6 seconds, load it after 9, and write slot 1 three seconds after that |

The robots can also go on a tour. The tour starts at the next full ten seconds of the clock after everyone arrives. Put actions on the same line of each plan to do them together.

```sh
COOP_HOST_PLAN=$'stop = -1200 8 -640 0 0 1\nstop = 1040 24 -300 0 0 0' \
COOP_JOIN_PLAN=$'stop = -900 8 -300 0.4 0 0\nstop = 1140 24 -300 0 0 0' \
	tests/coop/run -n buttons -t 24 -g 32 press-bad
```

| Line | |
| --- | --- |
| `stop = X Y Z YAW PITCH WHAT` | up to 16 of them. The robot is put at the place and looks in the direction. WHAT: 0 only looks, 1 presses use, 2 walks forward, 3 stays where he is and presses use, 4 fires, 5 presses use and dies a tenth of a second later, 6 fires the secondary shot |
| `pause = 5000` | milliseconds for each stop |
| `press = 1500` | milliseconds from the start of a stop to its action |

With a tour each game also writes `host-movers.txt` or `join-movers.txt`: an `M` line for every door and lift, then a `T` line for every step with the time in milliseconds, the step, `level.end`, whether he kicks, health, his place, what he stands on, the place where the partner is shown, and for every mover the frame, still, up, height and wait (1000 more when it sleeps).

## Breaking things

```sh
export Z=/path/to/the/test/harness
nice -n 10 make -j3 coop-rig
tests/coop/run -n share-check -j 1 share-near share-bad
tests/coop/run -n share-check-reset -j 1 -l 8 -d 12 -e 30 -b 20:400 share-bad
```

`share-host` and `share-join` give the stops. The guest shoots the glass first. Both fire at the crate. Look for one pickup of the same kind on each side. The generator opens one field and the repeating switch sends to the other through a timer. The once switch has a door beside it. The next door takes a shot itself. At the barrel compare the turret's health and the players' own health. The last stop uses the exit.

With `-l` the host fires at the glass before the guest joins. The guest skips that shot so a missed restore stays visible. The comparison checks for a clear exit within a second of joining and again after the guest dies. The glass must stay gone until the host restarts. Both games must then have a whole pane and a locked exit. The last run also cuts the line for 400 ms.

The mod's script listens for `damage` and `death`, because the loader then also watches every hit, and both have to work on the same objects.

Read `run/rigs/c-NAME/out/share-CONDITION/share.txt`. A negative difference means the guest saw the break first. The first run checks that the glass and generator breaks agree within 500 ms on `near` and a second on `bad`. A missed target or a repeated switch send fails the run. Each pair of loads must finish with matching fields and doors. `make test-coop-tools` checks the comparison on short, made-up records.

In `host-share.txt` and `join-share.txt`, an `S` line gives milliseconds on the same clock, local load number, counts of intact panes, crates, barrels and generators, then the dropped item or `-`. Each object after that gives its kind, XYZ, health, tag, field off, direction and path frame. The comparison pairs XYZ samples in the same 50 ms interval by class and X position. Use `host-movers.txt` and `join-movers.txt` for player health and the exit.

`P` gives the stop where the robot pressed fire, counting from zero. `L` records the launch time, load, shot number, weapon, XYZ and first direction in radians. `H` records the local hit time, load, shot number, placement, object kind, damage and whether the object reacted. `T` records a switch send with time in milliseconds, load, placement, turn, shot number, player, request number and tag. The repeating switch sends to 21. Its timer sends to 22. The once switch sends to 23.


## A friend who comes late

```sh
tests/coop/run -n late -j 1 -t 50 -l 8 late-near late-bad
tests/coop/run -n late4 -j 1 -P 4 -t 70 -l 40 late-bad
COOP_JOIN_PLAN="$(cat tests/coop/late-join)"$'\nact = 10 save 0\nact = 13 load 0' \
	tests/coop/run -n late-load -j 1 -t 45 -l 8 late-near
awk -f tests/coop/puzzle.awk OUT/late-bad/host-puzzle.txt OUT/late-bad/join-puzzle.txt
```

`late-host` and `late-join` give the plans. The host presses switches, kills guards and opens doors before the guest is there. Later both of them press and kill once more. Two acts belong to it: `press TAG` uses the nearest thing in the list that sends TAG (`press 13,2` skips two of them), `slay TAG` kills a guard that sends it. A guest has to stand within 512 units of what he presses, so his plan goes there first. `save N` and `load N` write and read a slot, `die 1` kills the player, and `fire 1`, `fire 0` press the button that starts him again.

`puzzle = 1` in the plan, or `COOP_PUZZLE=1` for any other part, writes `ROLE-puzzle.txt`: ten times a second every row of the map with a number, a door, a gate, a field, a timer or a lift that changed. An `S` line has the clock in milliseconds, the load, the step, ready or not, and the map. An `R` line has the row, class, there or not, asleep, still, up, 0, frame, wait, the second wait, tag, sends, count, extra, flags and the place now.

`puzzle.awk` compares two of these files from three seconds after the guest is ready. Rows that moved in the last two seconds are left out. It lists each row that differs, with both lines, and says if it stayed so to the end.

## From one map to the next

```sh
COOP_MOD=/path/to/ember_station COOP_MAP=ember_station__ember_a \
COOP_HOST_PLAN=$'leg = ember_station__ember_a 0 2 0 1536 224 0' \
COOP_JOIN_PLAN=$'leg = ember_station__ember_a 6 2 202 0 -5450 0' \
	tests/coop/run -n exit -t 40 way-bad
```

| Line | |
| --- | --- |
| `leg = MAP AFTER FIRE X Y Z YAW` | up to 8, one for each map. AFTER seconds after the start of the map the robot is put at the place and presses use once a second until the level ends. 0 leaves him where he is. FIRE seconds after the end he begins to press fire, 0 for never |
| `map = MAP` | the `act` lines below it are only for this map |
| `act = SECOND WHAT` | up to 160, counted from the first step in a map. The first map waits for everyone. `menu` opens the pause menu, `menu 0` closes it, `leave` leaves the session, `start MAP` begins a new game there, `die` takes all health, `keep 200` holds it at 200, `go X,Y,Z,YAW` puts the robot at a place, with a fifth number for the tilt of the view, `look YAW,TILT` turns him, `walk 1` and `walk 0` press and let go of forward, `jump` jumps, `fire 1` and `fire 0` press and let go of fire, `tap` presses the use key once, `use` presses use at the nearest lever, `gift NAME` gives a thing, `kill` kills all monsters as the host, `near` writes what stands around into the log, `wait N` changes the setting **Exit waits**, `end N` writes N into `level.end`, `keys` gives keyboard and mouse back to the game, which a test run otherwise takes away, `take NAME` puts the robot on the first thing with this name, `kick N` kicks player N as the host |

While a game runs, write such lines without the second into `mods/coop_orders.txt`, for example `take item_redkey`. The robot does them at once and removes the file. A guest who is not in a session joins with each new `mods/coop_join.txt`.

```sh
COOP_JOIN_PLAN=$'act = 4 take item_redkey\nact = 7 take item_greenkey\nact = 10 take item_bluekey' \
COOP_HOST_PLAN=$'act = 14 go -1200,8,700,3.14\nact = 18 go -550,8,700,3.14\nact = 22 go 50,8,700,3.14' \
	tests/coop/run -n keys -t 26 keys-near keys-bad
```

`keys=` in the lines `ends:` counts the red, blue and green keys of a player. On the stock level `e5m1` the blue key rides on a train that stands elsewhere in each game.

The movements of doors and lifts are in `host-movers.txt` and `join-movers.txt`, as for a tour. Each game writes a line `ends:` into its `loader.log` whenever the map, `level.end`, `game.state`, the menu or life and death change, with the time in seconds. Both use the same clock, so the difference of two lines is what one player waits for the other.

## The stage

`tests/coop/stage` starts one real game as host in the hall of `horde`, without monsters, and lets `build/accept/crowd` join as seven guests who change places every four seconds: side by side with different guns, in one line, close, above and below, out of sight, running around, dead, in a row. It takes a picture of each scene, `N-sceneM.png`.

```sh
make -j4 coop-rig build/accept/crowd
tests/coop/stage -n names -P 8 -w 1920x1080
tests/coop/stage -n names -w 3440x1440 -p '-1500 8 1500 0.6'
```

`-P` counts the host and guests, from 2 to 8. The default is 8. `-m horde` keeps the monsters of the hall. The line `kB/s sent for them` in `loader.log` is then the sum for all guests. `-l '125 25 5'` puts all guests behind the line `bad` (delay one way, jitter, percent lost), and `wire.txt` counts the bytes as in a pair.

`-p` is the place and the direction of the host in radians. `-m guns` starts without the crowd, and the robot fires every weapon in turn.

## What the numbers mean

The host's record is the truth for monsters. For a player it is the record of his own game. Both use the clock of the same computer, so a moment is the same moment in both.

- **Place, same moment**: distance between what is shown and the truth at that moment, as median / 95 percent / worst, in units. A player is 64 wide.
- **Lag**: how long ago the truth looked most like what is shown now. A game that shows others 100 ms in the past has a lag of 100 ms plus the way of the packet, and that is intended. All columns after it compare with the truth that much earlier.
- **Direction**: median / 95 percent, in degrees, of the angle the body is drawn with (`ent.turn`), not of the angle its thinking wants (`ent.ori`).
- **Other move**: share of the time in which the shown row of pictures is none that the truth had within 50 ms. For players the moves are standing, running, in the air, crouching, firing, pain and dead.
- **Other picture**: the same for the single picture, more than three away.
- **Uneven steps**: share of the steps that are more than 6 units away from the step the truth made. A running player makes about 11.
- **Jumps**: more than 32 units in one step while the truth made no such step in the second around it. **Sudden turns**: more than 20 degrees in one step.
- **Deaths**: those of the host, those the guest never saw, those that only the guest saw, and monsters that got up on the guest's screen without getting up at the host. The delay is negative when the guest saw a death first. A monster that is not drawn counts as not there, and a corpse that lies there from the first picture of a map is no death.

Only monsters that moved or turned within a second count for place, direction and move. Sleeping ones would make every median zero. The places just after a player was put somewhere by the robot do not count for players.

Two runs are never the same fight. Between two full runs of the same code the median of the place differed by up to 30 percent, the median of the direction by up to a factor of 2.5, and jumps a minute by half. Repeat a run before you trust a small difference.

## The parts

| File | |
| --- | --- |
| `relay.c` | UDP relay for up to eight guests, no rights needed. Packets keep their order. A list of breaks as the last argument makes it silent for a while. |
| `record.c`, `record.h` | The recorder and its format. `coop_record()` is called at the start of `nx_coop_draw()`, only with `NX_COOP_RECORD`. |
| `robot.c` | Hosts or joins, then walks, turns, fights and spins in turns of ten seconds. The robots start at equal intervals around a turn. It includes `src/loader/mod_steps.c` and uses its eyes and hands. Who has seen no monster for a second and a half is put near the next one. Health is held at 200. |
| `compare.c` | The comparison. `--check` runs it on two made-up records with known faults. |
| `run`, `stage`, `foehn/tools/slot.sh`, `relay_check` | Start the games, reserve displays and ports, and test the relay. |

The rules of `mk/test_coop.mk` take every object of the normal loader and replace four of them, so the measured code is the shipped code.

If you change how co-op works, three things must stay true or be changed here with it:

1. `coop_beast_number(ent)` in `mod_coop_beasts.c` gives the number that a monster has in both games, or -1.
2. `people[id]` holds the entity that stands for another player, and its `ent.turn`, `ent.aim_pitch` and `ent.frame` are what the screen shows. The function `drawn` in `record.c` reads them and knows the rows of `xFemBrute`. Whoever draws players in another way changes that one function: it sets `yaw` (as `player.yaw`), `pitch`, `frame` and `move`.
3. `nx_coop_draw()` runs once for every picture of a map.

The co-op and Foehn tools share locks in `${XDG_RUNTIME_DIR:-/tmp}/nextural-$UID`. Each run takes a free slot with UDP ports below 32768 and displays from `:704` upwards.
