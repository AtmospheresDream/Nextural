# Performance

How large a level can be. The first numbers show what the game is known to run, because it does so in its own levels. The limits are where a level breaks. [Speed](../sdk/levels.md#speed) has the few frame times that were measured.

## Sizes that work

| What | A stock level | The largest | Limit |
| --- | --- | --- | --- |
| Triangles | [19,510](numbers.md#triangles) | [30,804](numbers.md#triangles-most) | [131,072](numbers.md#limit-triangles) |
| Surfaces | [576](numbers.md#surfaces) | [847](numbers.md#surfaces-most) | [8191](numbers.md#limit-surfaces) |
| Rows: things, lights, movers, zones | [823](numbers.md#rows) | [1278](numbers.md#rows-most) | [4095](numbers.md#limit-rows) |
| Vis boxes | [154](numbers.md#vis) | | [2047](numbers.md#limit-vis) |

**Stay at or below the largest stock level, [30,804](numbers.md#triangles-most) triangles.** That is e1m3, the level with [the lagoon](places.md#lagoon). Two larger test levels ran without trouble, one of them with more than three times as many. They were rows of plain rooms, without enemies, so they say little about a full level.

**Keep everything within [32,000](numbers.md#limit-distance) of the middle, on each axis.** `nxmap check` reports the rest as `limit`.

## Draw less

**Do not let the player see the whole level at once.** The stock levels have [154](numbers.md#vis) vis boxes that hide rooms he cannot see. Their large views, such as [the lagoon](places.md#lagoon), end at a wall of rock all round. `nxmap` cuts a level made from a plan into such boxes by itself, one for each room and doorway or more. You only have to give it something to hide: rooms behind doors and round corners instead of one long view.

**Do not wake every enemy at once.** The fullest tenth of the stock rooms starts at [11](numbers.md#room-enemies-large) enemies. Opinion: when you want many more, let them come in waves.

**Keep moving parts few.** A stock level has [33](numbers.md#movers), panes of glass included.

## See your own numbers

`nxmap measure` prints `counts.triangles`, `counts.surfaces`, `counts.rows` and `counts.vis_boxes`. Then stand in the largest room and look along its longest side: that is the slowest picture in your level.
