# Campaign registry and saves

Use `nx_campaign.h` for the registry in `campaign.c` and the save paths, metadata, NXS1 stores and snapshots in `rust/src/store/`. Neither implementation reads game memory or uses game addresses. `src/loader/mod_campaign.c` connects the manifest, VFS and script filter to the game hooks and menu. `src/loader/mod_saves.c` handles file operations, Luau stores and save events.

## Registry

The loader calls `nx_registry_add` in load order. It passes campaign definitions, episodes in manifest order with campaign IDs and optional map settings. The registry copies names and settings. The loader keeps campaign episode lists for menu order and passes directory overrides to the VFS separately.

- The registry takes at most 64 campaigns, 256 episodes and 1,024 actual maps in total. Each episode needs 1–64 maps followed by `ending`. The registry rejects duplicate map names and unused settings. A failed add leaves the registry intact. The loader reports the error against that mod.
- Music and sky names take 1–32 characters from `[a-z0-9_]`. The registry reserves device names and `__` so raw game names cannot refer to another mod's assets. Custom names must start with a letter or digit. Both `@music/ending` and `@sky/ending` give `<mod>__ending`.
- Use the C numeric locale. Unsafe or oversized sun lines fail registration.

`nx_registry_script` writes text into the caller's buffer. The loader filters each mod separately with its owner's ID before combining scripts in load order. The loader puts all `ADDCUSTOMEP` headers before `ADDMAP` sequences, then appends `SETMAPBGM`, `SETMAPSKY` and `SETMAPSUN` settings. The loader registers episodes at `script.custom_episodes_loaded` or the first main menu. It writes nothing to the game's custom directory.

The loader calls `nx_registry_map_load` on every load to clear pending branches. The active mod and campaign accessors return NULL outside campaigns. `ending` keeps the previous owner.

- `nx_registry_set_next` needs a verified hook and the active owner. It accepts any registered map of that mod or `ending`.
- `nx_registry_next` predicts progression including branches and endless floors.
- `nx_registry_next_override` returns a branch or the next endless floor. NULL leaves the choice to the game.

## Save and store contract

Only the loader calls `nx_save_redirect`. It passes the classified game path and registry context. `NX_SAVE_UNCHANGED` uses the original path without sidecars. Never fall back to vanilla on `NX_SAVE_REFUSED` while tainted.

- Paths are relative to the game root. `nx_save_redirect` strips `save/` for slots and thumbnails or `demo/` for demos. Temp and progress files accept basenames or paths under `save/`.
- It uses lower-case VFS normalisation without the read-extension filter. The game owns these extensions. Redirection blocks loader store and sidecar names.
- The path mapper checks ID syntax and Windows device names. Two NULL IDs select `modsaves/_tainted`. The mapper rejects partial contexts.
- Sidecars accept slot numbers 0 through INT32_MAX. The loader lists nine slots.

Text metadata requires format, campaign, modset and build fields and checks the versioned mod list. The metadata writer uses `none` outside campaigns and lower-case hex hashes. Limits are 64 KiB, 2,000 lines, 1,024 bytes per line and 1,024 mod records.

On mismatch, `nx_save_metadata_check` returns `NX_SIDECAR_WARN` only with `allow_hash_mismatch`. Otherwise it returns `NX_SIDECAR_REFUSE`. The loader separately accepts compatible version changes through `saves_from` or the active endless campaign's owner when the remaining list matches.

After a successful game load, the loader calls `nx_snapshot_find` once per mod.
On success it imports the body or clears that mod's store if the result is NULL with zero bytes.
On failure it keeps the current store and logs a warning. A corrupt body fails its own lookup.
Framing errors (bad ID or length, duplicate ID, excess block count) fail
every lookup. `nx_snapshot_validate` checks all bodies for publication.
Using it as a slot-load gate would discard recoverable blocks. Store
read validates the full file before visiting any entries. String values may
contain arbitrary bytes, while top-level keys must be non-NUL UTF-8. Entry
and table-key duplicates are rejected.

Store encode and decode enforce serialised value, file, key, count and nesting
limits. Snapshot blocks have no outer header or count. A zero-byte snapshot
is valid. Pass the maximum number of mods with stores to `nx_snapshot_validate` and `nx_snapshot_find`. The loader uses 256. The codec accepts at most `NX_SNAPSHOT_BLOCKS_MAX` (1,024). A snapshot larger than
that limit times `NX_SNAPSHOT_BLOCK_MAX` bytes is refused, so the loader can
refuse a larger file before reading it. The caller owns input and output
buffers. For encoding, supply output storage disjoint from the descriptors and the data they reference. The codec bounds its temporary key lists and tables by these limits.
Read entry and table views only during the visitor callback.
Snapshot block views borrow the immutable input bytes.

The loader supplies the file callback table. Never accept callbacks from a mod. Callbacks
must open safely under modsaves, create directories on first write, refuse
reparse points, symlinks, hard links and escaped final paths, and treat an
absent file as successful removal. `write_temp` creates a fresh file and
writes all bytes. `replace_file` closes and atomically renames it over its
target. The codec never opens filesystem paths itself. Live stores publish
through `store.dat.tmp`. A missing live file starts empty. When an existing
`store.dat` fails validation, the loader logs a warning, starts the mod empty and calls
`nx_store_quarantine` to atomically replace `store.dat.bad` with the corrupt
file. If replacement fails, the loader reports it and suppresses publishes for that path
until the original is preserved. A read I/O error cannot establish absence.

After a successful game save, the loader invalidates prior metadata.
It publishes the snapshot first and metadata last. On failure the loader must refuse the
slot rather than trust stale metadata. A crash between the game save and
metadata invalidation needs integration-level handling. The loader checks the hash before the game loads a save.
It restores stores and dispatches events only after a successful load. The loader owns warnings, backup failure handling and Luau store
replacement. Import must build a temporary store and swap it into the live
slot only after successful decoding and allocation.

## Integration checks

Path mapping is lexical. Use secure handle-based I/O. Check map-name capacity, episode timing, branching, slot conventions and demo paths on each game build. The [limits table](../../docs/spec/limits.md) has no separate `.mst` size limit. The codec applies the snapshot bound above.
