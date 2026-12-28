# Ember Station

A campaign of three levels for Zortch. The reactor of a power station in a canyon wall has lost its cooling. Go in from the landing deck, open the coolant valve below the tower, and shut the reactor down from the hall beneath it.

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

Guns and ammunition stay with you until the end. Save with the game's own menu or quick save: the saves of this campaign have a list of their own. Saves that you made with Ember Station 1.0.0 still load if your Nextural is 1.0.1 or newer. Brutes have half as much health again as in the game.

## Make your own from it

In Nextural's download, `examples/ember_station` holds the same campaign as an example for authors, with the plans of the levels instead of the built levels:

| File | What it is |
| --- | --- |
| `mod.txt` | The campaign, its episode, and title, music and sky of each level |
| `ember_a.json`, `ember_b.json`, `ember_boss.json` | The plans. `nxmap build ember_a.json maps/map_ember_a` builds the first level |
| `scripts/main.luau` | Shows the arrival text for eight seconds and counts visits in the campaign store. Loading a save shows the text again |
| `assets/data/ember_station/arrival.txt` | The text. Another mod can replace it under the path `data/ember_station/arrival.txt` |
| `gamedata/ember.gd` | More health for brutes |

Build all three before you choose **New** with this folder. To use your own levels, put the files of each directly into `maps/map_ember_a/`, `maps/map_ember_b/` and `maps/map_ember_boss/`. The last entry of the episode, `ending`, needs no folder. For your own boss music add `music/ember_boss.ogg` and set `bgm = @music/ember_boss` under `[map ember_boss]`.

The guides for authors are in `docs/sdk` of the download: `make-a-map.md`, `campaigns.md` and `assets.md`. [Quarry](../../docs/sdk/editor.md), the map editor, opens this folder: choose **File, Open** and take `mod.txt`. The page `docs/design/ember.md` tells why the levels are the way they are.

## Made by

Atmosphere Studios. The levels were planned by AI agents with Nextural's level tools, and built and tested in the game. Every level file, picture and script in this folder was made for it. The textures, sounds, music and monsters of the game are used by name and come from your own copy.

You may use, change and share it under the [PolyForm Noncommercial License 1.0.0](https://polyformproject.org/licenses/noncommercial/1.0.0), as the rest of Nextural.

Required Notice: Copyright (c) 2026 Atmosphere Studios
