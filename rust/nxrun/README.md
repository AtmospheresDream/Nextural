# nxrun

Starts a map of a mod in the real game and follows what happens. `nextural-mcp` uses it for its test runs, and a level editor uses it to put the author into the map. It has no window and draws nothing. How the loader takes part is in [Test runs](../../docs/spec/layout-and-load-order.md#test-runs).

## A run for the author

```rust
fn main() {
    if std::env::args().nth(1).as_deref() == Some("--watch") {
        return nxrun::watch::main();
    }
    ...
}

let folder = Folder::open(&game, &work)?;
let left_out = folder.install(&my_mod, "my_mod")?;
let starts = Host::default().starts(&folder.game, &folder.work, false)?;
let start = starts.first().ok_or(nxrun::host::NONE)?;
let plan = Plan::Author { map: "my_mod__yard", skill: 2, place: Some(Place { at, yaw, pitch }), endless: false, film: false };
let mut run = folder.play(start, "my_mod", &plan)?;
```

**The first lines of `main` are needed.** `nxrun` starts the program it is part of a second time with `--watch`. That second process holds the player's files and stops the game when the first one closes or crashes. Without these lines the program would open a second window instead.

| Call | What it does |
|-|-|
| `games()` | Every folder with the game in Steam's libraries, on Linux and Windows. |
| `Folder::open(game, work)` | Checks the game's folder and its `mods` folder. `work` is a folder of your own for the note about a run. Give the one that `nextural-mcp` uses, `nextural-mods` in the home folder, so that each program can put right what the other left behind. |
| `folder.recover()` | Puts the player's files back after a run that was cut off. `play` does it too. Call it when the program starts, so that the next normal start of the game is right. |
| `folder.install(from, id)` | Copies the mod into the game. Maps that are not built yet are left out, and their names are returned. A `README.md`, a licence and the credits at the top of the mod stay behind too. Saves, the store and the log of the installed mod stay. End a run before this: the game reads its files while it plays. |
| `Host::starts(game, work, silent)` | The programs that can start the game: Foehn beside this program or on the `PATH`, then Wine, or Windows itself. Try the next one when a run ends without any line in the log. |
| `folder.play(start, id, plan)` | Switches on this mod and what it requires, and starts the game. It fails when the game is already open from this folder. So end the old run first and wait until it has ended. |
| `run.events()` | What happened since the last call. Call it from the drawing loop, for example 20 times a second. It waits only once, for about a tenth of a second, while the files go back at the end of the run. |
| `run.read_scripts(from, id)` | Copies the changed scripts into the game and asks it to read them again. |
| `run.stop()` | Asks the game to close. After four seconds it is ended. |

| Event | Meaning |
|-|-|
| `Playing(map)` | The map runs. Nothing before this proves it. |
| `Standing([x, y, z])` | The player's feet are on the floor below the place. |
| `StartPoint(why)` | He stands at the start point of the map instead. |
| `ScriptError { id, file, line, message }` | `file` is the path in the mod's folder. The line is 0 when it is not known. |
| `ScriptsRead(errors)`, `ScriptsKept(why)` | The answer to `read_scripts`. |
| `Log(line)` | Every line of the loader log that this run wrote, also those above. That is `mods/loader.log`, or `loader-2.log` to `loader-4.log` if the loader could not write the first name. |
| `Ended(Ok(answer))` | The run is over and the player's files are back. `answer.ended` is `stopped`, `closed` when the author closed the game, or `crashed`. `answer.output` holds the last 8 KiB of standard error. It is empty when Quarry embeds the game on Windows. |
| `Ended(Err(why))` | The game could not be started, or a file could not go back. |

Text in the events comes from the game and from mods. Show it as text, never act on it.

The player's `active.txt` is put aside before the start and comes back at the end, also when the game, the editor or both were killed. In the last case it comes back with the next `recover`.

`examples/author.rs` does all of this in a terminal: it builds a plan with quick light, starts the map and prints every event with the time.

## A level played to the end

```rust
let order = Order { id: "my_mod".into(), map: "yard".into(), skill: 2, by: By::Pilot, film: true };
let mut takes = Takes::begin(&folder, start, &order)?;
```

`Takes` plays an installed level from its start to its exit in the real game. It needs the same first lines of `main`. Ask `takes.events()` from the drawing loop. `takes.stop()` ends it early.

| Event | Meaning |
|-|-|
| `Playing(map)` | The level runs. It comes again for each try. |
| `Said(line)` | A line for the person who waits: which try it is, a door that opened, an enemy group that is dead, a time. |
| `Filming` | The filmed game starts now. Begin to pack the film before the next event, see `nxfilm`. It can come a second time. Then drop what was packed. |
| `Log(line)` | Lines of the loader, and notes of the test player that begin with `pilot: `. |
| `Ended(Ok(played))` | `played.steps` is the time that the loader counted, 60 in a second. `secrets` holds the steps at which a secret was found, `needed` those that lie on the way. `route` holds the orders and `keys` every key and look, so that the run can be played again. |
| `Ended(Err(lost))` | `lost.text` says in plain words why, and in which room. `lost.part` holds the run that came furthest, or the part that a person played. |

`lost.code` is `stuck`, `died`, `late` (more than ten minutes), `crashed`, `disk` (the film stopped), `old` (the game runs, but Nextural wrote nothing into its log for 90 seconds) or `stopped`.

**The test player** (`By::Pilot`) knows the level as `nxmap` reads it: rooms, doors, keys, lifts, shafts of air, switches, trigger boxes, enemies that open something. `Routes` finds the way, `track` turns it into a line with a speed at each point, and the loader runs along it with the game's own keys. When something stands in his way that the plan does not show, an open door leaf or a crate, he looks for a free lane beside it and goes round. When he does not get on, he remembers the place and takes another way. A landing that he missed three times, for example on a crane that has moved on, and an exit of a shaft of air that he did not reach are left out from then on, also in the later tries. While he hunts an enemy, he does not go back to a place from where he saw nobody. While he waits for a timer or a lift he looks around and shoots back. The first try is careful. Each later one changes the speed in corners and before edges, stretch by stretch, and keeps what was quicker. It stops after 24 tries, after six without a better time, or after about three minutes. Then the best try is played once more from its keys for the film. In a long fight the same keys can go another way. Then he plays afresh with what he learned in the best try, so the film can be a few seconds slower or quicker than that.

**For a film** he plays like a person, and these tries come first. He runs only where the way ahead is open and nobody is there, takes stairs instead of short jumps, and fights what he meets.

- **The view** (`src/common/nx_hand.h`) moves as a hand moves a mouse: one pull at a time, quick at the start and slow at the end, longer for a bigger turn, sometimes a little too short with a second pull after it. Between two pulls it rests completely. It counts whole steps of the mouse, like the game. The numbers were measured on recordings of a person. No recording is in here, and none is read.
- **What he looks at** (`src/loader/steps_human.inc`): a far point of his way that he can see, and the same point until he is near it. In a bend he looks to the side where the view is deepest. An enemy, a thing that he picks up and a button come before the way.
- **Fights**: he notices an enemy in front of him, or anyone who hurts him, after 12 to 23 steps. He turns to him and stays until one of them is dead or four seconds bring no hit. He uses the shotgun near, the machine gun far, the launcher against big ones, shoots in short bursts, and steps to the side, back and closer. A big enemy for whom he has not enough rounds he only shoots at in passing. When a fight took him away from his way, he answers `astray` and gets a new one from where he stands.
- **Things**: he goes to guns that he does not have, to rounds when he has few, and to first-aid kits, and uses a kit below 75. He does not go into a secret for any of this.
- **Health** falls while he is hit. It is filled up only below 55, or when one more blow like the hardest so far would kill him, each time to another value between 95 and 165. Near an enemy with heavy blows, for example a big one or one with rockets, it is filled up below 165 to at least 170, three quarters of a second after the last hit, because one such blow takes up to 160. After two deaths the first limit is 140.
- **A grate** that lies across a shaft: he shoots it, walks into the middle, falls through and looks ahead while he falls.
- **A steep bank** on which he slides back: he looks along his way and jumps again and again until he is up.
- **Waiting**: for a lift, a timer or the next group he turns every two seconds to another open view, and he fights whoever comes from any side.

There are up to four such tries in two and a half minutes. The shortest one that reaches the exit is played again from its keys and filmed, and `played.steps` is its own time. When none gets there, the quick tries above follow, and the best of them is filmed.

Person and test player in numbers, at 60 steps a second:

| | A person | `falls` | `skua` |
|-|-|-|-|
| Length in seconds | 330 | 30.9 | 58.0 |
| Steps in which the view rests | 30 % | 38 % | 36 % |
| Steps slower than half a degree | 53 % | 58 % | 63 % |
| Steps over 3°, over 6° | 7 %, 1.5 % | 6 %, 1 % | 5 %, 0 % |
| Turns of 5° and more in a second | 0.84 | 0.77 | 0.79 |
| Middle turn, longest turn | 34°, 276° | 41°, 142° | 37°, 127° |

**A person** (`By::Person`) plays from the start point of the level. When he closes the game before the exit, `lost.part` holds what he played.

Times of the best quick try, without a film, at skill 2 in seconds, with health filled up, counted by the loader. They change by a few seconds from one computer to the next, because a faster one has time for more tries.

| Level | Time | Level | Time |
|-|-|-|-|
| Two Rooms, `rooms` | 2.7 | Outposts, `gorge` | 30.6 |
| Two Rooms, `parts` | 4.3 | Outposts, `pit` | 47.1 |
| Outposts, `warehouse` | 13.4 | Outposts, `drain` | 92.2 |
| Outposts, `falls` | 12.5 | Ember Station, `ember_a` | 16.2 |
| Outposts, `silo` | 15.6 | Ember Station, `ember_b` | 59.2 |
| Outposts, `slimeline` | 21.8 | Ember Station, `ember_boss` | 106.4 |
| Outposts, `ward` | 16.9 | Outskirts | 49.4 |
| Outposts, `skua` | 38.2 | Bottomless, seed 3, floors 1, 4 and 9 as single maps | 16.7, 14.5 and 19.8 |

The calm player reaches the exit of every level in this table too. He needs longer, up to five times as long in `gorge`. Only in `slimeline` he is faster, with 16.8 seconds, because he takes another way.

What he does not do: he uses no jumps with a kick, which go higher and further, and he does not sprint sideways, which is a little faster. He does not dodge, so with real health he would die in most of these levels. He uses the rocket launcher only against big enemies. When all rounds are gone he kicks, so an enemy that flies can then stop him. In most of the later tries he then fetches the nearest gun with its rounds first.

`examples/takes.rs` does all of this in a terminal. `FILM=1` films, `ROUTE=file` keeps the orders and the keys.

## Times

From the key to standing in the map, on Foehn, with `"draft": true`. Middle of six runs each, in milliseconds:

| Map | Built | Installed | Loader begins | Main menu | Map runs | Standing | Build with full light instead |
|-|-|-|-|-|-|-|-|
| `two_rooms`, 2 rooms | 23 | 25 | 2807 | 3799 | 4150 | 4216 (3839 to 4623) | 468 |
| `shapes`, `works` | 32 | 33 | 2669 | 3657 | 4119 | 4180 (3681 to 4398) | 262 |
| `ember_station`, `ember_a` | 536 | 540 | 3047 | 3900 | 4938 | 5061 (4612 to 5604) | 12198 |
| `ember_station`, `ember_boss` | 628 | 655 | 3510 | 4377 | 5431 | 5598 (4751 to 6906) | 23522 |

Measured on a busy computer, with the picture drawn by the processor on a hidden display. The game reads its own models and pictures for more than two seconds before it loads the loader's DLL, so neither the loader nor this crate can shorten that part.

## Tests

`make test-nxrun` runs the unit tests. `tests/takes.rs` plays the take of a person and `tests/author.rs` a whole run with a script in place of the game: events, scripts read again, the end, a closed window, a crash. `make test-mcp` tests the runs of a tool.
