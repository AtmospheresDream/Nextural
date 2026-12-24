# nxmap

Reads, measures, checks and writes Zortch levels without the map editor. A library and a command with the same calls.

| Call | Command | What it does |
| --- | --- | --- |
| `stock_maps(game_dir)` | `nxmap list <game folder>` | Every level in the player's own copy: loose folders in `custom` and the ones in the archives. |
| `read_map(dir)` | `nxmap read <level folder>` | A `Map`: geometry, surfaces, placed things, movers, paths, lightmap and a summary of the editor source. The command prints everything but the geometry (`describe`). |
| `measure(&map)` | `nxmap measure <level folder>` | A JSON object of numbers. |
| `check(&map)` | `nxmap check <level folder>` | A list of `Problem`s, each an error or a warning with a code, a message and a place. The command exits with 1 if there is an error. |
| `write_map(&plan, out_dir)` | `nxmap build <plan.json> <level folder>` | Writes a level folder from a `Plan` and returns the file names. |

`Plan::from_json(&value)` reads the plan and names the part and the key that is wrong. `stock_textures(game_dir)` lists the texture names a level can use without shipping them.

A level folder can sit inside an archive: `read_map` accepts a path such as `<game>/data.dat/data/map/map_e1m1`, which is what `stock_maps` returns. Only a level mesh that cannot be read is an error of `read_map`. Anything wrong with another file is kept in `Map::faults`, and `check` reports it.

[Make a level](../../docs/sdk/levels.md) describes the plan, the problems and the numbers.

Build it with `make nxmap`, which leaves the command in `build/tools/nxmap`. `make test-nxmap` runs its tests. The crate depends on `nxparse` (the loader's own parsers and content filter) and `serde_json`.
