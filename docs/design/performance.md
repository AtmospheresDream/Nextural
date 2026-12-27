# Performance

Compare your level with the fifteen episode maps. The stock figures show what has run in the game. The limits tell you what the loader or game accepts. See [Speed](../sdk/levels.md#speed) for measured frame times.

## Sizes that work

| What | Stock median | Stock maximum | Limit |
| --- | --- | --- | --- |
| Triangles | [19,510](numbers.md#triangles) | [30,804](numbers.md#triangles-most) | [131,072](numbers.md#limit-triangles) |
| Surfaces | [576](numbers.md#surfaces) | [847](numbers.md#surfaces-most) | [8191](numbers.md#limit-surfaces) |
| Rows (things, lights, movers and zones) | [823](numbers.md#rows) | [1278](numbers.md#rows-most) | [4095](numbers.md#limit-rows) |
| Vis boxes | [154](numbers.md#vis) | | `512` in the loader, [2047](numbers.md#limit-vis) in the game |

Above `512` vis boxes the loader drops **all** of them.

**Stay at or below the largest stock level, [30,804](numbers.md#triangles-most) triangles.** That is e1m3, the level with [the lagoon](places.md#lagoon). Two larger test levels ran without trouble, one of them with more than three times as many. They were rows of plain rooms, without enemies, so they say little about a full level.

**Keep everything within [32,000](numbers.md#limit-distance) units of the origin on each axis.** `nxmap check` reports the rest as `limit`.

## Draw less

**Do not let the player see the whole level at once.** The stock levels have [154](numbers.md#vis) vis boxes that hide rooms he cannot see. Their large views, such as [the lagoon](places.md#lagoon), end at a wall of rock all round. By default `nxmap` splits rooms and doorways into boxes. It uses one box for the whole level if you turn `sectors` off or the split would produce `512` or more. Put rooms behind doors and round corners so the game can hide them.

**Do not wake every enemy at once.** The fullest tenth of the stock rooms starts at [11](numbers.md#room-enemies-large) enemies. Opinion: when you want many more, let them come in waves.

**Keep moving parts few.** A stock level has [33](numbers.md#movers), panes of glass included.

## See your own numbers

`nxmap measure <level folder>` prints `counts.triangles`, `counts.surfaces`, `counts.rows` and `counts.vis_boxes`. Check the view down the longest side of the largest room. It can be one of the slowest to draw.
