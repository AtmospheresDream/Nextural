# Gameplay data

Include `nx_gamedata.h` to use the v1 catalogue, parser and evaluator in `rust/src/gamedata/`. The [gameplay data spec](../../docs/spec/gamedata.md) lists keys, units, limits and hook timing.

The loader enumerates `nx_gd_v1_key`, associates each logical key with verified build entries and writes the available subset with `nx_gd_schema_write`. The vanilla column gives the value from the preset or constructor. Shared storage has a distinct logical key for each preset and placement spelling.

`rust/src/gamedata/numbers.rs` holds the numbers of weapons, items and the player, one row for each key with its limits, stock value, the count of places in the game and its text. To add one, write the row, its `num` lines in the address table (see [the loader](../loader/README.md#numbers-in-the-code)) and its line in the table of the spec. A test compares the three.

At map entry, the loader calls `nx_gd_compile` with active mods in load order and files in manifest order. It keeps the compiled operations for that map.

The loader passes `nx_gd_evaluate` a map field's baseline or a fresh actor's starting value. It checks `NX_GD_APPLIED` before writing. `NX_GD_CLAMPED` means the evaluator moved the result to the nearest limit. `NX_GD_OVERFLOW` reports an intermediate product that overflowed. The loader releases the program with `nx_gd_program_free`.

`src/loader/mod_gamedata.c` owns the map's baseline and last-write bits, slot baseline records and conflict reporting. It attaches to the campaign module's original-call slots after hook installation and releases them at shutdown. `src/loader/game_api.c` and `engine_events.inc` verify entity lifetime and capture the placement name per add invocation before calling the original.

The generic row-based parser and capture/apply functions remain available to existing callers and synthetic fixtures.
