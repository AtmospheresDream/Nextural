# Horde Co-op

Fight ten waves alone or with friends, with a boss at the end. Play on Bite Club, the level that comes with the mod, or on any level with enough room where you stand.

You need [Nextural](https://github.com/AtmospheresDream/Nextural) 1.1.0-beta.5 or newer and your own copy of Zortch.

## Install and play

1. Unpack the archive into the game's `mods` folder so that `mods/horde_coop/mod.txt` exists.
2. Choose **MODS → Horde Co-op → Enable**. Close the game and start it again.

**Alone**, choose **MODS → Campaigns → Horde Co-op → Bite Club**, pick a skill and choose **New**. Or start another level as usual.

**With friends**, everyone needs the same versions of Zortch, Nextural and the mods. The order can differ unless two mods change the same thing. See [Play with a friend](https://github.com/AtmospheresDream/Nextural#play-with-a-friend). The host chooses the level.

The level's own monsters stay, so clear the area where you want to fight first.

When you see **Hold USE to start**, hold **USE** for a second. In a team the host does this. If you see **Too little room here**, walk out into a wider space.

## Stay alive

You get a shotgun and shells. More players bring more monsters, and more can attack at once. The last few stragglers get amber marks to help you find them.

If you see **They cannot reach you here**, the wave waits. Walk on until the monsters can reach you.

In each break, wait a second, then choose once for yourself. Press **USE** for the supply on the left. You get it once. Press **KICK** for the bonus on the right. Bonuses last for this run, except **Second wind**, which gets you up once. If you leave the session and join again, your bonuses and your extra weapon are gone. If you let the clock run out, you get the supply.

Stand beside a fallen friend until the bar fills. You can keep shooting. Alone, you start with one **Second wind** and get up after three seconds. Everyone gets up when the wave ends. If everyone falls and nobody has a second wind left, the run ends.

If the host dies outright, the run ends and the level restarts for everyone, even with **Second wind**.

A kill earns the monster's starting health in points. Each time anyone on the team kills again within five seconds, the multiplier rises by 0.25, up to double points on the fifth kill. Five seconds without a kill or the end of the wave breaks the combo.

Each computer keeps a best result for each team size, counting the most players together during the run. The team that clears more waves ranks higher. Points break a tie.

A saved game does not keep the run. When you load it, you can start a new one.

Hold **USE** to try again. If you see **This map is full of bodies**, restart the level. Bodies and uncollected supplies take up places the next run needs.

## Changes

**2.0.2** A run needs at least one kill to set a record. Messages put quotation marks around names that read like sentences.

## Change the mod

| File in `scripts` | What it does |
| --- | --- |
| `main.luau` | Handles game events and shares the run over the network. |
| `state.luau` | Sends the run and player rows and puts them back together on each guest. |
| `waves.luau` | Lists the groups in each wave and the offers between waves. |
| `run.luau` | Starts and ends waves, counts points and handles rescues. |
| `life.luau` | Decides when a hit brings you down and keeps you in place. |
| `ground.luau` | Finds places where monsters can appear and reach you. |
| `hud.luau` | Draws the counters, offers and results. |

Horde works out whether a hit would kill you from the game's own difficulty. With another mod that raises `playerHurt`, a hard hit can kill you where you would otherwise go down.

In `waves.luau`, each letter in a group stands for one monster in `kinds`. After the name and hint come two letters to add for each player beyond two, then the delay before the second group. Write each group twice, solo first and two players second. For example, `"BB", "BBB"` gives two brutes alone or three together. Replace either string with a pair such as `{"BB", "BD"}` to pick one at random.

The plan of Bite Club is not in the download. It is in the folder `examples/horde_coop` that comes with Nextural. Build it there with the SDK's map tool.

```sh
nxmap build plans/biteclub.json maps/map_biteclub
```

## Made by

Atmosphere Studios. AI agents planned and wrote the mod. It was tested in the game. The game's textures, sounds, music and monsters come from your own copy.

You may use, change and share it under the [PolyForm Noncommercial License 1.0.0](https://polyformproject.org/licenses/noncommercial/1.0.0), as the rest of Nextural.

Required Notice: Copyright (c) 2026 Atmosphere Studios
