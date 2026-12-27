# Vesper

A map for Zortch to climb around in: a snowed-in village at night, under a tower with a silent bell. You need [Nextural](https://github.com/AtmospheresDream/Nextural) 1.0.2 or newer and your own copy of the game.

## Install

1. Unpack the archive into the game's `mods` folder, so that `mods/vesper/mod.txt` exists.
2. Start the game and choose **MODS**, then **Vesper**, then **Enable**. Close the game and start it again.
3. Choose **MODS → Campaigns → Vesper**, then **New**.

## How it works

The great bell hangs at the top of the tower, and you see it from the start. It is frozen. Three small bells wake it:

| Bell | Where |
| --- | --- |
| The chapel bell | On the hill, in the bell tower of the chapel |
| The rim bell | On a beam over the edge of the cliffs |
| The bell in the ice | In the cave behind the frozen waterfall |

Ring them in any order, then climb the tower and ring the great one. To ring a bell, touch it.

There is a plain way to every bell, with stairs, ladders, a lift and short jumps. Nobody has to take it. Roofs, rocks and trees are solid, and the cliffs go all the way round. A kick in the air (Q) carries you much further than a jump alone, most of all when you press both in the same moment. Ice is fast. A fall costs little, and every hole has a way out.

Somebody still lives here. There are fights in the chapel, on the way up the tower, beside the great bell, in the cave and between the houses. Visitor has three monsters, Warrior twenty and Dominator thirty. Guns, ammunition and food lie on the way.

The lift starts when you stand on it. It stays at the top as long as you do, and comes back down when you leave it.

If you die without a save, you start again at the beginning. So save after every bell. The game reminds you.

A clock runs in the corner. It starts when you leave the tunnel and stops at the great bell. A game that you load from a save has no clock. Your best time stands under it and stays when you close the game or choose **New**.

The last page also names two rounds, one along the rim and one over the roofs. They are for people who like to jump, and the mod remembers them once you have done them.

To forget the best time and the rounds, close the game and delete the folder `modsaves/vesper` in the game folder.

## With a friend

It works together, as every campaign: both need the same version of Nextural and of Vesper. A bell that one of you rings counts for all. Each game moves its own lift and its own clockwork, so a friend on the lift can look as if he stood in the air.

## Make your own from it

In Nextural's repository, `examples/vesper` holds the plan of the level instead of the built level:

| File | What it is |
| --- | --- |
| `mod.txt` | The campaign, and title, music and sky of the level |
| `plans/vesper.json` | The plan |
| `mapskin/` | The pictures on walls, roofs and trees |
| `sky/dusk/` | The six pictures of the sky |
| `assets/data3/sound_dyn/` | Bells, chime, wind and the tick of the clock |
| `scripts/main.luau` | The names of the bells, the clock and the best time |

`tools/pack-vesper` builds the level and writes the archive.

## Made by

Atmosphere Studios. The level, its pictures and its sounds were made by an AI agent with Nextural's level tools, and built and tested in the game. Snow, ice, ladders, one metal, the music, the monsters and the things to pick up are the game's own. They are used by name and come from your own copy.

You may use, change and share it under the [PolyForm Noncommercial License 1.0.0](https://polyformproject.org/licenses/noncommercial/1.0.0), as the rest of Nextural.

Required Notice: Copyright (c) 2026 Atmosphere Studios
