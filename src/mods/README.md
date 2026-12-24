# Mods lane

## Status

`rust/src/mods/` implements manifest and selection-file parsing, selection-file encoding, discovery, dependency and conflict resolution, per-mod issues, index construction and mod-set hashing. The parser uses the safe `crate::vfs` path rules and the hash uses `crate::crypto`. `nx_mods.h` defines the C ABI.

`platform.c` supplies folder enumeration, file reads and atomic output. Its startup constructor registers the platform and C VFS operations with `nxparse`, so executables using only the net or VFS parser can link independently. Link the platform object into executables using mods I/O. `maps.c` tells which files, music, sky and wall pictures a map lacks, for the log and for `nextural-check`. `conflicts.c` formats VFS paths and supplied gameplay conflict rows, updates the corresponding menu counts and writes `conflicts.log`.

The `sun` parser retains the first 18 significant decimal digits. The original C evaluates the scale factor and product in `long double` before rounding to `double`. Direct binary64 parsing can change the last bit, for example with `466596778230536788e-140` on x86-64 Linux. Stable Rust has no x87 extended-precision ABI type. Two scalar call adapters in `ffi.rs` pass the scale to the platform's `powl` on x86-64 Linux and i686 MinGW. They take only a validated integer mantissa and exponent. The C test compares the exported value with the platform expression.

Review round 1 changed behaviour:

- `conflicts.log` records mods that override a base-game file, with the reserved loser token `_game`; records carry a `replaces_base_map` flag. Both need a base-presence callback from the integration (below).
- More than 256 mod folders no longer fails discovery. The set keeps the best 256 (enabled first, then folder id) and counts the rest in `over_limit`.
- Episode `maps` accepts 1-64 real maps plus the final `ending`.
- `requires` versions accept one to three parts; missing parts are 0. The mod's own `version` stays three parts.
- A mod whose index scan fails, whose `script`/`gamedata` file is not in the index, or whose file cannot be hashed is disabled with an issue, and only that mod (plus its dependents) is lost.
- Unknown section kinds take any single-word id and may repeat; unknown keys may repeat. Local names (campaign, episode, map ids) refuse Windows device names, as mod ids already did.

Review round 2 changed behaviour:

- An episode's `maps` array and the exported manifest arrays retain exactly their entry counts. The native fixture checks the retained heap for 660 one-map episodes on x86_64.
- Discovery keeps only the header of a record that `active.txt` does not request or that already has a discovery issue: `campaigns`, `episodes` and `maps` are freed and `trimmed` is set, to `NX_MOD_TRIMMED_CAMPAIGN` if there was a campaign. Scalar fields, `scope`, `requires`, `load_after` and `conflicts` stay. If a later `nx_mod_resolve` finds a trimmed record requested, it disables it with an `NX_MOD_IO` issue ("discover again") rather than enable a mod without its campaign data. A selection change therefore needs a new `nx_mod_discover`.

No loader entry point, campaign registration, gameplay-data resolver, or runtime menu is implemented by this lane. The public header supplies their integration points. Windows objects are compile-tested; Windows runtime and Wine reparse-point behaviour are still to qualify with the VFS audit.

## API and ownership

At step 7, call `nx_mod_discover` with the existing mods directory, the running game build and an optional log callback. It loads both selection files and resolves the set. `mods` is sorted by folder id, while `order[0..enabled_count)` indexes records in ascending priority order. Each record retains its requested/enabled flags, manifest, issue, build warning and, later, VFS slot, conflict count and `replaces_base_map`. Records not requested at discovery, or with a discovery issue, keep only the manifest header (`trimmed`); campaigns, episodes and maps are kept only for records that can be enabled. A disabled but malformed mod is still listed. An absent manifest is logged and skipped. An invalid active file fails closed to no mods; an invalid order file falls back to id order. Folders over the cap are logged and counted in `over_limit` so the menu can say how many were left out. No files are written by discovery.

At step 11, call `nx_mod_build_index`, `nx_mod_set_hash`, then `nx_mod_conflicts_write`:

```
e = nx_mod_build_index(set, &idx, vfs_log, ctx);
while (!e && (e = nx_mod_set_hash(set, idx, hash)) == NX_MOD_IO) {
    nx_vfs_index_free(idx);
    e = nx_mod_build_index(set, &idx, vfs_log, ctx);
}
if (!e) e = nx_mod_conflicts_write(set, idx, active_slot, mods_dir, base_has, base_ctx);
```

- `nx_mod_build_index` adds the enabled mods in ascending slot order. When one mod fails (exceeding the file count, directory count or total byte limit gives `NX_MOD_LIMIT`, any other scan error `NX_MOD_IO`, a `script` or `gamedata` path with no index entry `NX_MOD_REFERENCE`), it records the issue on that mod, re-resolves the set so dependents are disabled too, and builds again. Only out-of-memory fails the whole call. On success, `manifest.script` and `manifest.gamedata[]` hold the index entry's on-disk `src`, so a consumer opens exactly the file the index kept and the hash covered. Open them through the mod root with the index size, never from the raw manifest text.
- `nx_mod_set_hash` hashes every enabled mod. A file that cannot be read, or a `mod.txt` that changed since discovery, disables that mod with an issue naming the path, and the call returns `NX_MOD_IO` with an empty hash after checking the other mods. Free the index and build again; the rebuild re-resolves. Hashing a set whose disabled mods still hold slots returns `NX_MOD_VALUE`. The loader must not use an empty hash.
- The issues recorded at step 11 are not passed to a mod log callback (the functions take only the VFS one, which gets scan errors and a `NX_VFS_E_NOTFOUND` line for a missing manifest file). The loader logs the issue text of each mod disabled here.
- `nx_mod_conflicts_write` takes `-1` for no active campaign, or the active campaign owner's slot, and a base-presence callback. For each game-visible virtual path, the callback returns `NX_MOD_BASE_FILE` if the game itself provides the path (its loose files, or its archives through the game's own file-exists check; the loader never parses archives) and `NX_MOD_BASE_MAP` if the path belongs to a base-game map, whether or not the file exists yet. `NX_MOD_BASE_KEPT` marks a base file the game read before the loader started and will not read again. A path with two or more sources (mods, or one mod and the game) gets a line with `_game` as the last loser, or as the winner when the base file is kept. `_game` cannot be a mod id because ids never start with `_`. Every mod providing a `NX_MOD_BASE_MAP` path gets `replaces_base_map`. A NULL callback means the game provides nothing, which only suits tests.
- `nx_mod_conflicts_write_full` additionally accepts gameplay conflict rows with the winner slot first; the gameplay lane decides these rows.
- The caller owns the VFS index and must free it with `nx_vfs_index_free` before freeing the set. Menu code can call `nx_mod_text_ascii` for author and description rendering.

Use `nx_mod_active_write` and `nx_mod_order_write` for menu selection changes. These functions write an exclusive temporary file in the mods directory and replace the destination, rather than opening an existing destination for writing. The platform layer rejects directory links before discovery and uses VFS handles for all file reads. Before handing a small text file to VFS, it checks size and requests that exact size, avoiding a 128 MiB allocation for an oversized manifest. `nx_mod_manifest_parse`, `nx_mod_active_parse`, `nx_mod_order_parse`, and `nx_mod_discover` take fresh output objects; each corresponding free function releases all owned arrays and roots. The caller must free old output before reusing it.

## Spec choices and integration notes

- Dependency version comparisons accept one to three components and fill omitted trailing components with zero. The mod version requires three components. Hash version fields are canonical unsigned decimal components without padding. The raw manifest bytes are also hashed and checked against the discovery digest.
- Episode `maps` takes 1-64 real maps followed by `ending`, matching `limits.md` "Maps per episode 64"; `ending` is a marker, not an entry. An episode must contain at least one real map, because registration needs a first map. Absent map sections are materialised with defaults; discovery checks their directories, including explicit `dir` overrides. An explicit map section may describe a map not in an episode. No map can occur twice in episode sequences.
- Unknown keys and unknown section kinds are warned about and skipped before any duplicate check, so a later format may repeat them. An unknown section header still needs the `[<kind> <id>]` shape with a key-shaped kind and one id word; the id is not checked further.
- Local names (campaign, episode and map ids, and `last_campaign`) also pass the VFS folder-path rules, so `con`, `nul`, `com1` and the like are refused. Campaign ids become save folder names.
- The base-game loser token in `conflicts.log` is `_game`.
- Directory paths use VFS directory checks (no extension required) and cannot overlap each other or loader-reserved read/write roots. File paths preserve source case with separator normalisation, while hashing uses folded paths. The scanner opens explicit roots with their on-disk spelling. Music and sky names allow up to 32 characters and must pass the device-name check. The manifest, VFS, registry and script filter reserve `__` for namespaces and require custom names to start with a letter or digit.
- `loadorder.txt` is capped by the manifest text bounds; invalid and unknown ids are ignored, duplicate names use their first occurrence. Cyclic strongly connected groups are disabled, not unrelated mods blocked only by a `load_after` hint. Conflict declarations in either direction disable the later mod, then dependency resolution repeats.
- A defensive cap of 256 mod folders with a `mod.txt` bounds the menu and the O(n²) order graph. Over the cap, discovery keeps the folders listed in `active.txt` first, then the rest by folder id in byte order, whatever order the filesystem lists them in. Each folder left out is logged and counted in `over_limit`; discovery still succeeds. The parser caps materialised maps at 1,024 per manifest. Aggregate campaign/episode/map registration limits remain the campaign registry's job, so one manifest may still parse up to about 660 episodes; discovery bounds the cost by trimming unrequested records. The manifest caps bound other lists and arrays; gameplay-data manifest entries are capped at 16.
- The hash includes `mod.txt` and all retained VFS entries, even loader-only entries and files from a custom map directory. It excludes save/store/log and disallowed files. Records sort by id and folded relative path, so reordering an unchanged enabled set does not change the hash (the spec explicitly sorts by id). A change to a file, path, manifest, or enabled set does. The VFS handles the read and size checks; same-size asset edits after startup are outside this once-at-startup hash contract.
- A concurrent local actor modifying the mods directory between discovery and VFS root acquisition is outside the specified attacker model. Discovery checks `<mods>/<id>` without following links, then reopens it by name with `nx_vfs_root_open`, which follows links; closing that gap needs a VFS call that opens a root from an already-checked handle. Root and child reparse-point handling on Windows/Wine still needs the VFS release audit. The full release scanner is intentionally not invoked here because it reads prohibited clean-room inputs.

## Tests

```
nice -n 10 make test-rust test-mods win32-mods
```
