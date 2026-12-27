# How the player moves

What a player can reach, and what stops him. Every number was measured in the running game by a test player that presses the real keys, on build `17658549`. The lists of keys are in `foehn/tests/stunts`, and [the last section](#measure-it-yourself) says how to play them again. A second has `60` steps. Heights are floor to floor.

## The short version

- **The kick lifts.** Opinion: this is the one fact to remember. A jump with a kick reaches `402` high, not `145`. Further kicks in the air carry the player `3000` units and more.
- **A wall that leans is a way up.** Opinion: decide for every rock and roof whether it is one. Up to `75` degrees he gets up by pressing jump again and again.
- **A railing stops nobody.** Opinion: the edge of the map needs a wall, a fall that ends well, or something worth finding.

## On the floor

| Move | Units a second | Notes |
| --- | --- | --- |
| Walk | `897` | |
| Sprint | `1615` | Nearly full speed after `35` steps and `700` units. Stops within `280` units |
| Sprint and a side key | `1800` | The fastest way to run. Look `45` degrees past the goal |
| Duck | `435` | |
| Duck and sprint | `783` | |

Ducking at full speed is no boost. The `1615` of a sprint fall to `1000` within `18` steps and to `790` within a second. If he lets go of the direction as well, he stops after the same `280` units as standing.

The stock texture `ice` is slippery. A sprint reaches `1800` on it, and he glides `980` units after he lets go. On ice that falls `20` degrees or more he slides down at `1860` to `1980` units a second and cannot walk up, but he still gets up slowly by jumping again and again. `snow` is like stone. Give ice a wall at the end, or a way out on both sides, and leave nothing on it that hurts.

## Jumps

| Jump | Highest point | Length on level ground |
| --- | --- | --- |
| Standing | `145` | `0` |
| Walking | `145` | `860` |
| Sprinting | `145` | `1220` |
| Standing, with a kick | `402` | `0` |
| Walking, with a kick | `402` | `1580` |
| Sprinting, with a kick | `402` | `2045` |
| Sprinting, with two kicks | `523` | `2600` |
| Sprinting, with a kick whenever one is ready | `523` | `3070`, or `4100` when the last kick comes just above the floor |

- The kick (Q) pushes `9` units a step upwards, whenever it comes. In the same step as the jump it is worth the most. At the highest point of a plain jump it still adds `70`.
- The next kick is ready after `30` steps. From the third one on, kicks no longer win height. They only slow the fall.
- A kick on the floor without a jump is a hop of `64`.
- Holding jump does not jump again on landing. He has to press it again.
- He keeps his speed in the air and gains some: a walking jump lands at `1267`, a sprinting one at `1638`.

## Ledges

He walks up a step of `96` without a jump, and that step also works in the air, at the lip of a ledge.

| Way | Highest ledge |
| --- | --- |
| One jump at a sprint | `240` |
| A second press of jump at the lip | `272`, but only one try in five made more than `240` |
| Jump with a kick | `480` |
| Jump with a kick and a second kick | `608` |
| Ducking in the air | `176`, higher only by luck |

- The step at the lip needs speed towards the wall. From a standstill in front of it, count on `208` for one jump and `240` with the second press.
- Opinion: a ledge on the plain way stays at `128`. A ledge of `240` is a trick, one of `400` to `480` is a secret for people who kick, and only `620` is a wall.

## Slopes and leaning walls

The angle is counted from flat ground, so `90` is an upright wall.

| Slope | Running at it | Jump, again and again | The same with kicks |
| --- | --- | --- | --- |
| up to `50` | full speed | full speed | full speed |
| `52` to `55` | `1400` a second | gets up | gets up |
| `60` to `75` | slides back | gets up, `600` to `900` high in three seconds | gets up `1000` in two to three seconds |
| `80` and more | nothing | nothing | nothing |

- On `60` to `75` degrees he slides down, but every touch counts as floor, so he may jump at once. A touch and a jump gain height, waiting loses it. Pressing jump about every fourth step is enough.
- Along such a wall he can travel as far as it goes: sprint, hold the key towards the wall and keep jumping. On `60` and on `65` degrees he covered `7000` units like that and was near the top of the wall at the end, `1000` high.
- Ducking on a slope helps nothing. It takes the speed and, from `60` degrees on, the hold.
- Along an upright wall he keeps his speed and falls as usual.
- To close a slope, make it `80` or steeper, or let it end below an overhang. To open one, make it `60` to `70`.
- So a ring of leaning rocks round a yard is a path. In one of our own levels the test player jumped from the floor over the railing onto the first rock, went once round the whole map on the rocks and came back to the floor after `37` seconds. The first rocks also went without a kick. Check your own rocks: a `hull` that gets narrower towards the top leans.
- A gap between two rocks is no end either. He crosses `1000` units with one kick.

## Falls

| Drop | Health lost |
| --- | --- |
| up to `2500` | `0` |
| `2700`, `3000`, `6500` | `10` |
| `4000`, `5000` | `0` |

So a fall costs at most `10` and never kills. With kicks on the way down a drop of `2700` cost nothing. A pit that should end a run needs a `telezone` or a hurting floor, see [Make a level](../sdk/levels.md).

## What this means for a map

- Opinion: count with the kick when you close a map. Outside the walls everything within `620` of height and `4100` of distance can be reached, and further where he starts higher.
- Opinion: then go there yourself. He can stand on every lamp, pipe, roof and rock within that range, so give each a floor, a way back or a reward.
- Opinion: put a `telezone` under everything open to the sky, wide enough for a flight of `4100` from the highest place.
- Opinion: build the plain way for a jump without a kick, `128` high and `600` wide, and let the kick be what makes a player faster.

## Measure it yourself

`foehn/tools/stuntman` starts the game on a hidden display and plays lists of keys. It needs a checkout, a copy of the game and `make -C foehn build/foehn-test`. [Its page](https://github.com/AtmospheresDream/Nextural/blob/main/foehn/README.md) explains the lists.

```sh
make nxmap
build/tools/nxmap build foehn/tests/stunts/hall.json build/hall
foehn/tools/stuntman /path/to/copy/of/Zortch build/hall build/stunts foehn/tests/stunts/*.txt
```
