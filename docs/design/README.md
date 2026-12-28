# Design rules

How to make a level that plays like the ones in Zortch. The rules come from measuring the fifteen episode levels, from standing in them, and from standing in the levels that were left out.

**Making one room? Read [Make one room](room.md) and nothing else.** The other pages go deeper into one subject each.

These pages speak of plans. A plan is the text file of a map, and [Quarry](../sdk/editor.md) writes it while you draw. The finished plans here, such as [one_room.json](one_room.json), open in Quarry with **File, Open**. Copy the file into a folder of your own first.

| Page | What it covers |
| --- | --- |
| [Make one room](room.md) | Everything for one good room, on one page |
| [Kinds of map](kinds.md) | From a wish to a plan: a course against the clock, a map that frightens, one after a stock map |
| [Scale and movement](scale.md) | Doors, corridors, stairs, jumps, headroom |
| [How the player moves](movement.md) | Speeds, jumps, the kick in the air, ledges, leaning walls, falls: what he can reach and what stops him |
| [Layout and flow](layout.md) | Start, route, loops, keys, secrets, exit |
| [Combat](combat.md) | How many enemies, how strong, where |
| [Monsters](../sdk/monsters.md) | See how soon each monster hit a stationary player and how much damage it did. |
| [Pick-ups](pickups.md) | Ammunition, health, guns, armour |
| [Light and textures](light.md) | Brightness, lamps, colour, texture size |
| [Movers and scripts](movers.md) | Doors, lifts, glass, triggers, scripts |
| [Performance](performance.md) | Sizes that the stock levels use, and hard limits |
| [Multiplayer](multiplayer.md) | Rooms for more than one player |
| [Four examples](examples.md) | A corridor fight, two arenas and a secret as finished plans |
| [Ember Station](ember.md) | The plan for one campaign of three maps, as an example of settling a place before building it |
| [When a room does not work](mistakes.md) | What went wrong in the rejected levels, and the cure |
| [Learn from the stock maps](stock-maps.md) | How to look one up, and what you may copy |
| [Before you release](release.md) | The checklist |
| [The numbers](numbers.md), [The places](places.md) | The tables behind the rules |

## How to read a rule

The rule comes first, in bold. Then come the number behind it, a stock example and the reason.

- **A number is a link.** It leads to its row in [the table](numbers.md), which says what was measured. Unless a rule says otherwise, it is the middle of the fifteen levels: half of them have more, half have less.
- **A place is a link.** It leads to the list of [places](places.md) with the level, the position and the direction to look.
- **Opinion** marks advice that nobody measured. Everything else describes what the stock levels do. A rule with a place but no number was seen there and not counted. A rule with a number but no place is about a whole level, or about something that every level has.

The numbers describe good levels. They are no law. Leave a rule when you know why you leave it.

## Units

The player is [64](numbers.md#player-width) wide and [160](numbers.md#player-height) high. He walks [897](numbers.md#walk-speed) units a second and sprints [1615](numbers.md#sprint-speed). Y is up. [Make a level](../sdk/levels.md) explains the plan that `nxmap` builds a level from.

## Keep the pages true

`nxmap guide "/path/to/Zortch" docs/design` measures your own copy of the game again and fills in both tables and every number on every page. It ends with a list of mistakes: a dead link, a number typed by hand, a row that no page uses, a rule without a number, a place or the word opinion. `make test-nxmap` checks the same without the game, and builds every plan in this folder. See [the numbers](numbers.md).
