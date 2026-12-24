# Gameplay data

The v1 catalog, parser and operation evaluator live in `rust/src/gamedata/`. The C interface is `nx_gamedata.h`. The [gameplay-data spec](../../docs/spec/gamedata.md) lists keys, units, limits and hook timing.

The loader enumerates `nx_gd_v1_key`, associates each logical key with verified build entries and writes the available subset with `nx_gd_schema_write`. The vanilla column describes the preset or constructor. Shared storage has a distinct logical key for each preset and placement spelling.

At map entry, pass active mods in load order and their files in manifest order to `nx_gd_compile`. The program keeps numeric operations for the map. `nx_gd_evaluate` accepts a map-field baseline or a fresh actor's starting value. Its result flags indicate whether a write is available, a value was clamped or an intermediate product overflowed. Release the program with `nx_gd_program_free`.

`src/loader/mod_gamedata.c` owns the map's baseline and last-write bits, slot baseline records and conflict reporting. It attaches to the campaign module's original-call slots after hook installation and releases them at shutdown. `src/loader/game_api.c` and `engine_events.inc` verify entity lifetime and capture the placement name per add invocation before calling the original.

The generic row-based parser and capture/apply functions remain available to existing callers and synthetic fixtures.
