# The sides of a level

How the level kit (`rust/nxmap`) names the sides of the things in a plan, how it lays a picture on one of them, how a picture runs on round a corner, and how a solid is cut in two. The keys for authors are in [Make a level](../sdk/levels.md).

## The key

`faces` is an object in a row of `rooms`, `pits`, `blocks`, `stairs`, `ramps`, `pillars`, `walls`, `hulls` or `props`. Each key names a side, each value is an object:

| Key | Values | Without it |
|-|-|-|
| `texture` | A texture name | The texture the side had anyway |
| `shift` | `[right, up]`, each from -65,536 to 65,536 units | `[0, 0]` |
| `scale` | A number or `[across, up]`, each from 0.001 to 10,000,000 units | `scales` and `scale` of the plan |
| `turn` | -360 to 360 degrees, against the clock | 0 |
| `fit` | A number or `[across, up]`, each from 0.01 to 1,000 pictures | Not fitted |
| `glows` | `true` or `false` | What the thing does: only a lamp glows |

- `fit` together with `scale` is refused, because both say how large the picture is.
- A name has 1 to 200 small letters, digits or `-`. A thing has at most 256 entries.
- A name the thing does not have is a mistake. A side that has no area at present, such as `start` of a ramp without `thickness`, is not.
- Pieces of a mover refuse `faces`.
- A plan without `faces` gives the same files as before the key existed, byte for byte. `scale` and `scales` of the plan and `scale` in `surfaces` still count whole units only.

## Names

The names are in the table of [Make a level](../sdk/levels.md). They are bound to the way a thing is written, never to where it lies or how large it is:

- Box: the side that looks north before the block's own `turn` is `north`.
- `corners`: `wall0` belongs to the edge from corner 0 to corner 1. Two such sides may lie in one plane; each keeps its own look.
- Ramp and stairs: left and right as seen from `from` to `to`, also when `to` is the lower end.
- Pillar: `side0` is the first side against the clock from +Z, seen from above, before its `turn`.
- Hull: the point numbers of the side, smallest first, joined with `-`. When a side folds because one of its points moved, both halves keep the look: a side takes an entry when its points are part of the name, or the name is part of its points.

## Where a picture lies

Without `shift`, `scale`, `turn` and `fit` a side shows its picture as every other one does, and a slope shows it a little stretched. With one of them the picture lies on the side in its true size:

1. Take the axes *right* and *up* of the side. On a wall right is level and up climbs the wall. On a floor and a ceiling right is +X, and up is −Z on a floor and +Z on a ceiling. A gentle slope has the same ones, tilted by the shortest way. The axes turn along with the `turn` of a block or a pillar.
2. The origin is the one the picture has anyway: the corner of the map sideways, the foot of the thing upwards. So a picture stays where it is when the thing grows.
3. Turn the picture by `turn` about the origin, then move it by `shift`. The shift goes along right and up of the side at every turn. With `fit` it moves the picture away from the place where it fits.
4. Divide by `scale`, or for `fit` by the extent of the side along the turned axes, divided by the number of pictures. The upper left corner of the extent is the start of a picture.

`fit` measures the whole side: a wall with its openings, one step of a stair, and for a prop the box around all of it.

For flat floors and upright walls `shift` `[0, 0]` alone changes nothing.

`surfaces` comes after `faces`. A box with a texture or a scale of its own ends the placement inside it, a box with a `spec` alone keeps it. The sky wins over the sides of a room above the height `sky`.

The baked light does not depend on `faces`: the light map and the place of every corner on it stay the same. Only `glows` and a texture that is always bright or black, such as `fullwhite`, change it, because such a side takes no light. It gives none either, as with `"spec": "unlit"`.

## Functions of the kit

All of them take the plan as JSON and the `Place` of a row, such as `blocks[3]`. They change nothing and give back values.

| Function | What it gives |
|-|-|
| `geometry(plan)` | `flanks`: every named side with its place, name, normal and outline. A name comes several times when a side has several pieces. `flank(triangle, at)` finds the side under a point of the mesh. |
| `wrap(plan, (place, side), (place, side))` | The value for `faces` of the second side, so that the picture of the first one runs on over the edge between them. |
| `cut(plan, place, at, normal, grid)` | The two rows that take the place of a block, ramp or hull, each with its list. First the part behind the plane, then the part on the side the normal points to. |

### Round a corner

`wrap` folds the plane of the second side about the line where both planes meet, until they are one plane, and reads the picture there. So it also works between two things, over an outer and an inner corner, and between two sides in one plane. It takes what is seen on the first side: the texture may come from the room or from the plan. The answer holds `texture`, keeps `glows` of the second side, and holds only the placement keys that are needed. Two sides that look away from each other are refused.

A gentle slope without values of its own shows a stretched picture that no `scale` and `turn` can repeat exactly on another plane. Then the picture still meets along the edge, in one even size.

### A cut

- Only a block, a ramp or a hull can be cut, also as a piece of a mover. A block with a corner that bends inwards is refused.
- With a `grid` above 0 each new corner moves along its edge to the next grid line of the axis that edge follows most. That happens only if every new corner stays on its edge and the new side stays flat. Otherwise the cut stays where it was asked for. Old corners never move.
- A part thinner than 1 unit is refused, measured from each of its sides. So is a cut that misses.
- A part is written as a box, else as `corners`, else as a hull. The numbers have at most three decimals. A hull with such decimals gets `"flat": true`. A turned block becomes `corners`, because each part would turn about another middle.
- Every other key of the row, such as `texture` and `editor`, goes to both parts. `faces` gets the new names, and values where the picture would jump without them: the upper part of a block has a higher foot, so its walls get a `shift`. A side that was cut and had a `fit` gets the `scale` and `shift` it showed before.
- The new side has no entry, so it wears the texture of the thing.
- Two sides in one plane that look different cannot become one side of a part. The message names both.
- The kit builds both parts again and compares their volume with the old one before it answers.
- The top of a ramp that runs neither along X nor along Z, without values of its own, is the one picture that a cut may stretch a little differently.
