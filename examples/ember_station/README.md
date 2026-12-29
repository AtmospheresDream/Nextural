# Ember Station

Three levels for Zortch. The reactor's cooling has failed at a power station built into a canyon wall. From the landing deck, make your way to the coolant valve below the tower. Open it, then shut the reactor down from the hall beneath it.

You need [Nextural](https://github.com/AtmospheresDream/Nextural) 1.0.0 or newer and your own copy of the game.

## Install

1. Unpack the archive `nextural-1.0.1-ember.zip` into the game's `mods` folder, so that `mods/ember_station/mod.txt` exists.
2. Start the game and choose **MODS**, then **Ember Station**, then **Enable**. Close the game and start it again.
3. Choose **MODS → Campaigns → Ember Station**. Pick a skill, then **New**.

| Level | What waits there |
| --- | --- |
| Landing Deck | The way down from the deck, and the canyon floor at the foot of the tower. Drop the bridge. |
| Heat Exchange | The coolant works. Two ways lead to the valve, one cold and one hot. |
| Reactor Core | One machine guards the reactor. Rockets hurt: keep moving. |

You keep your guns and ammo to the end. Use the game's save menu or quick save. Ember Station has its own save list. With Nextural 1.0.1 or newer you can still load saves from Ember Station 1.0.0.

Watch out for brutes. They have one and a half times their usual health.

## Make your own from it

The Nextural download includes the plans for all three levels in `examples/ember_station`. Open the plans to see how the levels fit together.

| File | What it is |
| --- | --- |
| `mod.txt` | The campaign, its episode, and title, music and sky of each level |
| `ember_a.json`, `ember_b.json`, `ember_boss.json` | The plans. `nxmap build ember_a.json maps/map_ember_a` builds the first level |
| `scripts/main.luau` | Shows the arrival text for eight seconds and counts visits in the campaign store. Loading a save shows the text again |
| `assets/data/ember_station/arrival.txt` | The text. Another mod can replace it under the path `data/ember_station/arrival.txt` |
| `gamedata/ember.gd` | More health for brutes |

Build all three before you choose **New** with this folder. To use your own levels, put the files of each directly into `maps/map_ember_a/`, `maps/map_ember_b/` and `maps/map_ember_boss/`. The last entry of the episode, `ending`, needs no folder. For your own boss music add `music/ember_boss.ogg` and set `bgm = @music/ember_boss` under `[map ember_boss]`.

Look in `docs/sdk` in the download for `campaigns.md`, `make-a-map.md` and `assets.md`. For the thinking behind the levels, see `docs/design/ember.md`.

## Made by

Atmosphere Studios. The levels were planned by AI agents with Nextural's level tools, and built and tested in the game. Every level file, picture and script in this folder was made for it. The textures, sounds, music and monsters of the game are used by name and come from your own copy.

You may use, change and share it under the [PolyForm Noncommercial License 1.0.0](https://polyformproject.org/licenses/noncommercial/1.0.0), as the rest of Nextural.

Required Notice: Copyright (c) 2026 Atmosphere Studios
