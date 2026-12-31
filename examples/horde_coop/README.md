# Horde Co-op

Survive ten waves and face the boss alone or with friends. Try Bite Club, the level included with the mod, or find an open space on another map.

You need [Nextural](https://github.com/AtmospheresDream/Nextural) 1.5.0 or later and your own copy of Zortch.

## Install and play

1. Unpack the archive into the game's `mods` folder so that `mods/horde_coop/mod.txt` exists.
2. Choose **MODS → Horde Co-op → Enable**. Close the game and start it again.

**Alone**, choose **MODS → Campaigns → Horde Co-op → Bite Club**, pick a skill and choose **New**. Or start another level as usual.

**With friends**, use the same versions of Zortch and Nextural. The host enables Horde Co-op. Guests can choose **Join with these mods** to use the host's set for this game. See [Play with a friend](https://github.com/AtmospheresDream/Nextural#play-with-a-friend). The host chooses the level. With Nextural 1.5.0 or later you can play with up to 25 people, including the host.

The level's own monsters stay, so clear the area where you want to fight first.

When you see **Hold USE to start**, hold **USE** for a second. In a team the host does this. If you see **Too little room here**, walk out into a wider space.

## Stay alive

You get a shotgun and shells. With up to four players, more players bring more monsters. Above four, monsters get tougher and the gaps between groups shrink. A wave has at most 14 monsters alive at once. The last few stragglers get amber marks to help you find them.

If you see **They cannot reach you here**, the wave waits. Walk on until the monsters can reach you.

Between two waves, wait a second, then pick your reward. Each player gets one choice.

- Press **USE** for the supplies on the left. You get them once. If time runs out, this is what you get.
- Press **KICK** for the bonus on the right. It lasts for the run, except **Second wind**, which gets you up once.

If more than eight people play, the results turn a page every four seconds.

If you leave and rejoin, you lose your bonuses and extra weapon.

Stand beside a fallen friend until the bar fills. You can keep shooting. Alone, you start with one **Second wind** and get up after three seconds. Everyone gets up when the wave ends. If everyone falls and nobody has a second wind left, the run ends.

If the host dies outright, the run ends and the level restarts for everyone, even with **Second wind**.

A kill earns the monster's starting health in points. Each time anyone on the team kills again within five seconds, the multiplier rises by 0.25, up to double points on the fifth kill. Five seconds without a kill or the end of the wave breaks the combo.

Each computer keeps a record for each team size. Your team size is the most players you had together at any point in the run. Clearing more waves beats a higher score. Points break a tie.

A saved game does not keep the run. When you load it, you can start a new one.

Hold **USE** to try again. If you see **This map is full of bodies**, restart the level. Bodies and uncollected supplies take up places the next run needs.

## Changes

**2.1.1** The host checks spawn sites and monsters over several ticks to keep large games running. If you have 2.1.0, choose **Join with these mods** to play the host's version or update Horde Co-op under **Get mods**.

**2.1.0** Up to 25 people can fight together with Nextural 1.5.0. Above four players the monsters get tougher and the next group arrives sooner.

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

To edit Bite Club, look in `examples/horde_coop` in the Nextural download. The separate mod download leaves out the plan. Run the SDK's map tool from that folder.

```sh
nxmap build plans/biteclub.json maps/map_biteclub
```

## Made by

Atmosphere Studios. AI agents planned and wrote the mod. It was tested in the game. The game's textures, sounds, music and monsters come from your own copy.

You may use, change and share it under the [PolyForm Noncommercial License 1.0.0](https://polyformproject.org/licenses/noncommercial/1.0.0), as the rest of Nextural.

Required Notice: Copyright (c) 2026 Atmosphere Studios
