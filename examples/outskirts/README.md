# Outskirts

Race the clock round a power station on a canyon wall in Zortch. You need [Nextural](https://github.com/AtmospheresDream/Nextural) 1.0.2 or newer and your own copy of the game.

## Install

1. Unpack the archive into the game's `mods` folder, so that `mods/outskirts/mod.txt` exists.
2. Start the game and choose **MODS**, then **Outskirts**, then **Enable**. Close the game and start it again.
3. Choose **MODS → Campaigns → Outskirts**, then **New**.

## How it works

Hold sprint from the first step. The clock starts as you cross the striped line outside the start hall. It stops when you land on the hall floor inside the tower. Follow the yellow and black edges, lamps, arrows and numbered signs for the marked route. There's a plan of the course in the start hall.

| Section | What you do |
| --- | --- |
| Gantry | Jump from deck to deck along the canyon wall |
| Pits | Cross three cooling pits, one slab in each |
| Stacks | Run up three ramps to the roof |
| Belts | Jump on belts that run against you, then leap to the tower |
| Rings | Climb round the outside of the tower |
| Drop | Go down inside it, plate by plate, to the hall at its foot |

Fall and you'll be back at the last checkpoint a moment later, with the clock still running. Fall before the first checkpoint and you go back to the start hall with the clock reset.

Step on a blue pad to start a fresh run without loading a save. There's one by the start, one at each checkpoint and one at the finish.

For another run, take the blue pad. The red button inside the tower ends the level and brings up the campaign's final screen. Press Escape there to return to the menu. The final screen counts all your time in the level. For your best run, check the board at the edge of the screen.

The clock compares each section with your best run. Green means you're ahead and red means you're behind. **Possible** adds up your best times for each section. **All six** is your fastest run through all six checkpoints. Skip one and the run only counts towards **Best**.

Beat the Rigger to reveal a fourth time to aim for.

| Time | Who |
| --- | --- |
| 1:15 | Trainee |
| 0:50 | Fitter |
| 0:35 | Rigger |

To go faster, look beyond the yellow edges. The counter tracks eleven shortcuts and tells you when you find a new one. Most are round the outside. There may be more than eleven.

Your best times and the shortcuts you found stay when you close the game or choose **New**. Loading a save invalidates the clock until you start another run. Saves from version 1.0.0 do not load, because the level has changed too much. You keep your old times and shortcuts. To forget all times and shortcuts, close the game and delete the folder `modsaves/outskirts` in the game folder.

## With friends

Host or join a game under **MODS → Multiplayer**, then start Outskirts as the host. You get your own clock, checkpoints and blue pads. If you fall, everyone else stays put. The board also shows where the others are and their time at the finish.

- Gather in the start hall to start a race. After a countdown from five, all clocks start at "Go". The board says who came first. If you fall, your clock keeps running. If you take a blue pad, you are out of the race and start a run of your own.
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
