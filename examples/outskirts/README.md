# Outskirts

One timed course for Zortch, along the outside of a power station at a canyon wall. You need [Nextural](https://github.com/AtmospheresDream/Nextural) 1.0.2 or newer and your own copy of the game.

## Install

1. Unpack the archive into the game's `mods` folder, so that `mods/outskirts/mod.txt` exists.
2. Start the game and choose **MODS**, then **Outskirts**, then **Enable**. Close the game and start it again.
3. Choose **MODS → Campaigns → Outskirts**, then **New**.

## How it works

The clock starts when you step over the striped line on the start slab and stops on the floor inside the tower. Hold sprint from the first step. The yellow and black edges and the lamps show the plain way.

| Section | What you do |
| --- | --- |
| Gantry | Jump from deck to deck along the canyon wall |
| Pits | Cross three cooling pits, one slab in each |
| Stacks | Run up three ramps to the roof |
| Belts | Jump on belts that run against you, then leap to the tower |
| Rings | Climb round the outside of the tower |
| Drop | Go down inside it, plate by plate |

If you fall, you stand at the last checkpoint a moment later and the clock keeps running. The blue pads start a new run. There is one next to the start, one at every checkpoint and one at the finish. You never have to load a save. The red button inside the tower ends the level.

The clock at the edge of the screen shows each section against your best run: green is ahead, red is behind. **Possible** is the time you would have with your best try of every section in one run. There are three times to beat:

| Time | Who |
| --- | --- |
| 1:15 | Trainee |
| 0:50 | Fitter |
| 0:35 | Rigger |

The plain way is not the fast way. Ten shortcuts are counted, and the counter tells you when you find a new one. Most of them are on the outside, where nobody put a yellow edge. There may be more than ten.

Your best times and the shortcuts you found stay when you close the game or choose **New**. A run does not go on after you load a save: its clock is void until you start again. To forget all times and shortcuts, close the game and delete the folder `modsaves/outskirts` in the game folder.

## Make your own from it

In Nextural's repository, `examples/outskirts` holds the plan of the level instead of the built level:

| File | What it is |
| --- | --- |
| `mod.txt` | The campaign, and title, music and sky of the level |
| `plans/outskirts.json` | The plan |
| `mapskin/` | Two pictures: the striped edge and the hot slag |
| `scripts/main.luau` | Clock, checkpoints, best times and shortcuts |

`tools/pack-outskirts` builds the level and writes the archive.

## Made by

Atmosphere Studios. The level was planned by an AI agent with Nextural's level tools, and built and tested in the game. Every level file, picture and script in this folder was made for it. The textures, sounds and music of the game are used by name and come from your own copy.

You may use, change and share it under the [PolyForm Noncommercial License 1.0.0](https://polyformproject.org/licenses/noncommercial/1.0.0), as the rest of Nextural.

Required Notice: Copyright (c) 2026 Atmosphere Studios
