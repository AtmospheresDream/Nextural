# nxmap

Reads, measures, checks and writes Zortch levels without the map editor. A library and a command with the same calls.

| Call | Command | What it does |
| --- | --- | --- |
| `stock_maps(game_dir)` | `nxmap list <game folder>` | Every level in the player's own copy: loose folders in `custom` and the ones in the archives. |
| `read_map(dir)` | `nxmap read <level folder>` | A `Map`: geometry, surfaces, placed things, movers, paths, lightmap and a summary of the editor source. The command prints everything but the geometry (`describe`). |
| `measure(&map)` | `nxmap measure <level folder>` | A JSON object of numbers. |
| `check(&map)` | `nxmap check <level folder>` | A list of `Problem`s, each an error or a warning with a code, a message and a place. The command exits with 1 if there is an error. |
| `check_told(&map, &told)` | | The same, when scripts set off the numbers in `told`. `told_in(&[(file, text)], map)` finds them in the scripts of a mod: numbers in `world.trigger`, and things that a script opens or starts by their name. |
| `write_map(&plan, out_dir)` | `nxmap build <plan.json> <level folder>` | Writes a level folder from a `Plan` and returns the file names. The command also prints what `geometry` finds. |

`Plan::from_json(&value)` reads the plan and names the parts and the keys that are wrong. `stock_textures(game_dir)` lists the texture names a level can use without shipping them.

A level folder can sit inside an archive: `read_map` accepts a path such as `<game>/data.dat/data/map/map_e1m1`, which is what `stock_maps` returns. Only a level mesh that cannot be read is an error of `read_map`. Anything wrong with another file is kept in `Map::faults`, and `check` reports it.

## For a program that shows and changes a plan

The document of such a program is the text of the plan and the `serde_json::Value` read from it. These calls take the value. None of them needs a finished level, and none stops at a mistake.

| Call | What it does |
| --- | --- |
| `geometry(&value)` | The level without its light, as a `Geometry`. Made to be called again after every change, also while somebody drags. |
| `lit(&value, quick, &watch)` | The same faces with their light: `mesh` with `light_uv`, and `image`. `quick` takes the coarse light. `watch` gets the part that is done, from 0 to 1, and stops the work when it returns `false`. |
| `inspect(&value, &textures)` | Every fault of the plan. If there is none, everything `check` finds in the level that would come out. `textures` are the names from `stock_textures`, or an empty list to leave them out. Slower than `geometry`: call it a moment after the last change. |
| `rewrite(&text, &value)` | The text of a plan, changed so that it holds `value`. |
| `map_files_watched(&plan, &watch)` | The files of the level in memory, with light. `watch` is called from several threads with the part of the light that is done, 0 to 1. When it returns `false` the work ends within a moment and the result is the error `STOPPED`. |
| `named(map, &plan)` | A level read from disk, with the link from its things back to the plan it was built from. `check` then names the rows of the plan. |
| `painted(&value)` | The pictures that the plan describes itself, as images. |
| `Stock::open(game_dir)` | The archives of the installed game: `names()` lists the files, `read(name)` gives one. |
| `wrap(&value, (place, side), (place, side))` | The value for `faces` of the second side, so that the picture of the first one runs on round the corner. |
| `cut(&value, place, at, normal, grid)` | A block, ramp or hull cut in two along a plane: two rows, each with the list it goes into. First the part behind the plane. They take the place of the old row. |

**`Place`** names an object of the plan: `list`, `index`, and for a piece of a mover `part`. It prints as `blocks[3]`, `movers[0].parts.blocks[1]` or `start`, reads the same words back with `parse`, and `pointer()` gives the JSON pointer of the row. The index is the one in the file, also when rows before it are wrong and left out. The plan as a whole is `Place::PLAN`.

**`Geometry`** holds:

- `mesh`: corners, triangles and the place of each corner on its texture, as in the finished level. `light_uv` is 0.
- `faces`: flat pieces of the mesh in the order of its triangles, each with `place`, `side` (`Floor`, `Wall` or `Ceiling`), `normal`, `texture`, `spec`, and the range `first`, `count`. `geometry.face(triangle)` finds the piece for a triangle that was clicked. A wall of a room belongs to the room, and the side of a block to the block. When the plan has no fault the finished level has the same triangles in the same order.
- `flanks`: every side that has a name in the plan, with `place`, `name`, `normal` and `ring`, its outline before anything is cut. `geometry.flank(triangle, at)` finds the one below a point that was clicked; its `name` is the key for `faces`. [The sides of a level](../../docs/spec/level-sides.md) has all rules.
- `solids`: each convex piece before anything is cut, with `place`, `stuff` (`Air`, `Solid` or `Mover`), `min`, `max` and its outlines. Use them for the frame around a selection, for boxes that are buried or outside, and as a quick stand-in while dragging. Pieces of a mover lie where the mover starts. A mover has one texture, its own `texture`: one written on a piece of it is not used.
- `movers`: `zone` (name, kind, place, position and turn) and `mesh` around that position.
- `things`: start, exit, lights, actors and triggers as `Zone`s, each with its `place`.
- `problems`: the faults and the two warnings `unknown-kind` and `solid-outside`.

**`Problem`** has `weight`, `code`, `message`, `at` (a position in the level, if one can be told), `place` and `key`. Faults of the plan have the code `plan`. `key` is the path of the setting inside the row, such as `openings[0].at`. A row with a fault is left out as far as it has to be, and the rest of the level still comes out. A fault that only follows from another one is not told: a door to a room that is itself wrong says nothing.

**`rewrite`** keeps every line, gap, order of keys and form of a number that did not change, so a plan edited by a program, a person and an agent stays readable and its history shows the real changes. A new row takes the line breaks of its neighbours, and new keys stand at the end of theirs. Numbers count as equal by value, so `512.0` stays when the value is 512.

[Make a level](../../docs/sdk/levels.md) describes the plan, the problems and the numbers.

Build it with `make nxmap`, which leaves the command in `build/tools/nxmap`. `make test-nxmap` runs its tests. The crate depends on `nxparse` (the loader's own parsers and content filter) and `serde_json`.
