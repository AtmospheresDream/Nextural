# Mod discovery and load order

## Integration

`rust/src/mods/` implements manifest and selection-file parsing, selection-file encoding, discovery, dependency and conflict resolution, per-mod issues, index construction and mod-set hashing. The parser uses the safe `crate::vfs` path rules and the hash uses `crate::crypto`. `nx_mods.h` defines the C ABI.

`platform.c` supplies folder enumeration, file reads and atomic output. Its startup constructor registers the platform and C VFS operations with `nxparse`, so executables using only the net or VFS parser can link independently. Link the platform object into executables using mods I/O. `maps.c` tells which files, music, sky and wall pictures a map lacks, for the log and for `nextural-check`. `conflicts.c` formats VFS paths and supplied gameplay conflict rows, updates the corresponding menu counts and writes `conflicts.log`.

The `sun` parser retains the first 18 significant decimal digits. The original C evaluates the scale factor and product in `long double` before rounding to `double`. Direct binary64 parsing can change the last bit, for example with `466596778230536788e-140` on x86-64 Linux. Stable Rust has no x87 extended-precision ABI type. Two scalar call adapters in `ffi.rs` pass the scale to the platform's `powl` on x86-64 Linux and i686 MinGW. They take only a validated integer mantissa and exponent. The C test compares the exported value with the platform expression.

The exported manifest arrays and each episode's map array retain exactly their entry counts. The x86-64 fixture measures retained heap for 256 one-map episodes.

No loader entry point, campaign registration, gameplay-data resolver, or runtime menu is implemented here. The public header supplies their integration points. Windows objects are compile-tested. Windows runtime and Wine reparse-point behaviour are still to qualify with the VFS audit.

## API and ownership

At startup step 7, `nx_mod_discover` takes the existing mods directory, running build and optional log callback. It reads both selection files and resolves the set without writing files.

- `mods` sorts by folder ID. `order[0..enabled_count)` indexes records in ascending priority. Each record holds requested and enabled flags, a manifest, an issue and a build warning. Indexing and conflict reporting add a VFS slot, conflict count and `replaces_base_map`.
- Discovery lists malformed mods even when disabled. It logs and skips missing manifests.
- A bad line in `active.txt` normally gives a warning. A missing format also warns. An unsupported format or unreadable file selects no mods. An invalid order file falls back to ID order.
- Unrequested records and those with discovery issues lose their campaign, episode and map arrays. They keep scalar fields, `scope`, `requires`, `load_after` and `conflicts`. Discovery sets `trimmed` to `NX_MOD_TRIMMED_CAMPAIGN` if a campaign was present.
- Discover again after changing selection. If asked to enable a trimmed record, `nx_mod_resolve` disables it with an `NX_MOD_IO` issue ("discover again").

At step 11, the caller runs `nx_mod_build_index`, `nx_mod_set_hash`, then `nx_mod_conflicts_write`:

```
e = nx_mod_build_index(set, &idx, vfs_log, ctx);
while (!e && (e = nx_mod_set_hash(set, idx, hash)) == NX_MOD_IO) {
    nx_vfs_index_free(idx);
    e = nx_mod_build_index(set, &idx, vfs_log, ctx);
}
if (!e) e = nx_mod_conflicts_write(set, idx, active_slot, mods_dir, base_has, base_ctx);
```

- `nx_mod_build_index` adds the enabled mods in ascending slot order. On failure it records an issue, resolves dependencies again and rebuilds. File or directory count and total size limits give `NX_MOD_LIMIT`. Other scan errors give `NX_MOD_IO`. A missing `script` or `gamedata` entry gives `NX_MOD_REFERENCE`. Only out-of-memory fails the whole call. On success, `manifest.script` and `manifest.gamedata[]` hold the index entry's on-disk `src`, so a consumer opens exactly the file the index kept and the hash covered. Open them through the mod root with the index size, never from the raw manifest text.
- `nx_mod_set_hash` hashes every enabled mod. A file that cannot be read, or a `mod.txt` that changed since discovery, disables that mod with an issue naming the path, and the call returns `NX_MOD_IO` with an empty hash after checking the other mods. Free the index and build again. The rebuild re-resolves. Hashing a set whose disabled mods still hold slots returns `NX_MOD_VALUE`. The loader must not use an empty hash.
- The issues recorded at step 11 are not passed to a mod log callback (the functions take only the VFS one, which gets scan errors and a `NX_VFS_E_NOTFOUND` line for a missing manifest file). The loader logs the issue text of each mod disabled here.
- `nx_mod_conflicts_write` takes `-1` for no active campaign, or the active campaign owner's slot, and a base-presence callback. For each game-visible virtual path, the callback returns `NX_MOD_BASE_FILE` if the game itself provides the path (its loose files, or its archives through the game's own file-exists check). The loader never parses archives. The callback returns `NX_MOD_BASE_MAP` if the path belongs to a base-game map, whether or not the file exists yet. `NX_MOD_BASE_KEPT` marks a base file the game read before the loader started and will not read again. A path with two or more sources (mods, or one mod and the game) gets a line with `_game` as the last loser, or as the winner when the base file is kept. `_game` cannot be a mod id because ids never start with `_`. Every mod providing a `NX_MOD_BASE_MAP` path gets `replaces_base_map`. A NULL callback means the game provides nothing, which only suits tests.
- `nx_mod_conflicts_write_full` additionally accepts gameplay conflict rows with the winner slot first. The gameplay resolver decides these rows.
- The caller owns the VFS index and must free it with `nx_vfs_index_free` before freeing the set. Menu code can call `nx_mod_text_ascii` for author and description rendering.

Use `nx_mod_active_write` and `nx_mod_order_write` for menu selection changes. These functions write an exclusive temporary file in the mods directory and replace the destination, rather than opening an existing destination for writing. The platform layer rejects directory links before discovery and uses VFS handles for all file reads. Before handing a small text file to VFS, it checks size and requests that exact size, avoiding a 128 MiB allocation for an oversized manifest. `nx_mod_manifest_parse`, `nx_mod_active_parse`, `nx_mod_order_parse`, and `nx_mod_discover` take fresh output objects. Each corresponding free function releases all owned arrays and roots. The caller must free old output before reusing it.

## Spec choices and integration notes

- Dependency version comparisons accept one to three components and fill omitted trailing components with zero. The mod version requires three components. Hash version fields are canonical unsigned decimal components without padding. The raw manifest bytes are also hashed and checked against the discovery digest.
- Episode `maps` takes 1–64 real maps followed by `ending`, as in [Limits](../../docs/spec/limits.md). `ending` is a marker, not an entry. An episode must contain at least one real map, because registration needs a first map. Absent map sections are materialised with defaults. Discovery checks their directories, including explicit `dir` overrides, except for generated endless entrances. An explicit map section may describe a map outside an episode. The campaign registry rejects unused settings. No map can occur twice in episode sequences.
- Unknown keys and unknown section kinds are warned about and skipped before any duplicate check, so a later format may repeat them. An unknown section header still needs the `[<kind> <id>]` shape with a key-shaped kind and one ID word. The ID is not checked further.
- Campaign, episode and map IDs must pass VFS folder checks. The parser rejects `con`, `nul`, `com1` and similar names. It checks both IDs in `last_campaign = <mod>:<campaign>`. Campaign IDs become save folder names.
- Directory paths use VFS directory checks (no extension required) and cannot overlap each other or loader-reserved read/write roots. File paths preserve source case with separator normalisation, while hashing uses folded paths. The scanner opens explicit roots with their on-disk spelling. Music and sky names allow up to 32 characters and must pass the device-name check. The manifest, VFS, registry and script filter reserve `__` for namespaces and require custom names to start with a letter or digit.
- `loadorder.txt` is capped by the manifest text bounds. The loader ignores invalid and unknown IDs. Duplicate names use their first occurrence. The resolver disables every mod in a cycle. Unrelated mods waiting only on a `load_after` hint stay enabled. Conflict declarations in either direction disable the later mod, then dependency resolution repeats.
- A defensive cap of 256 mod folders with a `mod.txt` bounds the menu and the O(n²) order graph. Over the cap, discovery keeps the folders listed in `active.txt` first, then the rest by folder id in byte order, whatever order the filesystem lists them in. Each folder left out is logged and counted in `over_limit`. Discovery still succeeds. The parser accepts at most 64 campaigns, 256 episodes and 1,024 maps per manifest, including implicit maps. The campaign registry applies the same limits across enabled mods. Discovery bounds the cost by trimming unrequested records. The manifest caps bound other lists and arrays. Gameplay-data manifest entries are capped at 16.
- The hash includes `mod.txt` and all retained VFS entries, even loader-only entries and files from a custom map directory. It excludes save/store/log and disallowed files. Records sort by id and folded relative path, so reordering an unchanged enabled set does not change the hash (the spec explicitly sorts by id). A change to a file, path, manifest, or enabled set does. The VFS handles the read and size checks. Same-size asset edits after startup are outside this once-at-startup hash contract.
- A concurrent local actor modifying the mods directory between discovery and VFS root acquisition is outside the specified attacker model. Discovery checks `<mods>/<id>` without following links, then reopens it by name with `nx_vfs_root_open`, which follows links on POSIX. Closing that gap needs a VFS call that opens a root from an already-checked handle. Root and child reparse-point handling on Windows/Wine still needs the VFS release audit. Keep the full release scanner out of these tests because it reads inputs outside the clean room.

## Tests

The native fixtures use `build/mods/` relative to the working directory even when `BUILD` points elsewhere.

```
nice -n 10 make test-rust test-mods win32-mods
```
