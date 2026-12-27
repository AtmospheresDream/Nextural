# Outskirts

One timed course for Zortch, along the outside of a power station at a canyon wall. You need [Nextural](https://github.com/AtmospheresDream/Nextural) 1.0.2 or newer and your own copy of the game.

## Install

1. Unpack the archive into the game's `mods` folder, so that `mods/outskirts/mod.txt` exists.
2. Start the game and choose **MODS**, then **Outskirts**, then **Enable**. Close the game and start it again.
3. Choose **MODS → Campaigns → Outskirts**, then **New**.

## How it works

The clock starts when you step over the striped line in front of the start hall and stops on the floor of the hall inside the tower. Hold sprint from the first step. The yellow and black edges, the lamps, the arrows and the numbered signs show the plain way. A board in the start hall shows all of it from above.

| Section | What you do |
| --- | --- |
| Gantry | Jump from deck to deck along the canyon wall |
| Pits | Cross three cooling pits, one slab in each |
| Stacks | Run up three ramps to the roof |
| Belts | Jump on belts that run against you, then leap to the tower |
| Rings | Climb round the outside of the tower |
| Drop | Go down inside it, plate by plate, to the hall at its foot |

If you fall, you stand at the last checkpoint a moment later and the clock keeps running. Before the first checkpoint you are back in the start hall and the clock starts again. The blue pads start a new run. There is one next to the start, one at every checkpoint and one at the finish. You never have to load a save.

The red button inside the tower ends the level. After it comes the last screen of the campaign, and Escape leads from there to the menu. If you want to run again, take the blue pad and not the button. The time on the last screen is the whole time you spent in the level. Your best run stands on the board at the edge of the screen.

The clock at the edge of the screen shows each section against your best run: green is ahead, red is behind. **Possible** is the time you would have with your best try of every section in one run. **All six** is your best run that passed all six checkpoints. A run that leaves one out counts for **Best** only. There are three times to beat, and a fourth shows up when you have beaten the Rigger:

| Time | Who |
| --- | --- |
| 1:15 | Trainee |
| 0:50 | Fitter |
| 0:35 | Rigger |

The plain way is not the fast way. Eleven shortcuts are counted, and the counter tells you when you find a new one. Most of them are on the outside, where nobody put a yellow edge. There may be more than eleven.

Your best times and the shortcuts you found stay when you close the game or choose **New**. A run does not go on after you load a save: its clock is void until you start again. Saves from version 1.0.0 do not load, because the level has changed too much. Best times and shortcuts from it stay. To forget all times and shortcuts, close the game and delete the folder `modsaves/outskirts` in the game folder.

## With friends

Host or join a game under **MODS → Multiplayer**, then start Outskirts as the host. Everybody has a clock, checkpoints and blue pads of his own: if you fall, nobody else is moved. The board also shows where the others are and their time at the finish.

- When all players stand in the start hall, a race begins by itself. It counts down from five, and all clocks start at "Go". The board says who came first. If you fall, your clock keeps running. If you take a blue pad, you are out of the race and start a run of your own.
- If somebody crosses the line before "Go", there is no race. Everybody can still run alone, and the next race starts when all are back in the hall.
- The red button ends the level for all.

## Make your own from it

In Nextural's repository, `examples/outskirts` holds the plan of the level instead of the built level:

| File | What it is |
| --- | --- |
| `mod.txt` | The campaign, and title, music and sky of the level |
| `plans/outskirts.json` | The plan |
| `mapskin/` | The striped edge, the hot slag, the signs, the arrows and the board |
| `scripts/main.luau` | Clock, checkpoints, best times, shortcuts and the race |

`tools/pack-outskirts` builds the level and writes the archive.

## Made by

Atmosphere Studios. The level was planned by an AI agent with Nextural's level tools, and built and tested in the game. Every level file, picture and script in this folder was made for it. The textures, sounds and music of the game are used by name and come from your own copy.

You may use, change and share it under the [PolyForm Noncommercial License 1.0.0](https://polyformproject.org/licenses/noncommercial/1.0.0), as the rest of Nextural.

Required Notice: Copyright (c) 2026 Atmosphere Studios
