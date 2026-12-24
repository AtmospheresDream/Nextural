# Campaign registry and saves

## Status

The campaign registry and episode generator live in `campaign.c`. The save path
mapping, metadata, NXS1 store and snapshot codecs and publish/quarantine
callbacks live in `rust/src/store/`, behind `nx_campaign.h`.

Done: registry, strict episode text generation, active-campaign tracking,
authorized next-map resolution, save/sidecar/store paths, metadata and binary
store/snapshot codecs, and atomic-file operation sequencing through callbacks.
Snapshot validate and find take a caller block limit; find validates only the
requested block's body. Store and table keys must be unique.
`@music/ending` and `@sky/ending` register; raw music
and sky names must pass the device-name rule and contain no `__`.

Stubbed: manifest parser adapter, VFS directory adapter, game script filter and
interpreter, next-map hook, save-path hook, menu, secure filesystem backend,
Luau store replacement and event dispatch. These belong to loader integration
or other lanes. No game addresses or game memory are used.

## Registry

Pass the validated manifest as campaign definitions, episodes in manifest
order with their campaign IDs, and optional map settings. The loader retains
the manifest's campaign episode list for menu ordering and supplies map
directory overrides to the VFS separately. Register mods in load order. A
failed add leaves the previous registry intact; its caller reports the error
for that mod. The registry copies names and settings, does not retain input
pointers, and limits actual maps (excluding the episode end marker).

Generate script text into a caller buffer and submit it through the script
filter before interpreting it. All episode headers precede map sequences and
settings; only the five required allowlisted commands are emitted. The
interpreter/filter adapter must validate each generated map against the
registry owner, since the complete script includes more than one mod.
Numbers require a C numeric locale; unsafe or oversized rendered sun lines
reject registration. No script is written to the game's custom directory.

Use map_load for every map. The active mod and campaign accessors return NULL
outside campaigns; ending preserves the previous owner. next returns the
registry's predicted episode progression; next_override returns only a stored
branch choice (NULL means let the game choose). Clear on every map load.
Pass a true verified flag to set_next only after the loader has confirmed
the next-map hook and its behaviour. A branch may target any registered own
map, as specified, or ending, not another mod's map.

## Save and store contract

All path outputs are relative to the game root. Only the loader calls
redirect, using the classified game path and the current registry context.
UNCHANGED means use the original path without any extra file; REFUSED must
never fall back to vanilla while tainted. In modded mode both the save and
demo prefixes are replaced with the per-campaign target. Temp and progress
paths can be basenames or under save/. File names are normalized using VFS
rules, with no read-extension filter since save extensions are game-owned.
Paths use normalized lower-case names. IDs pass both the ID grammar and
Windows device checks. A context with both IDs NULL maps to the reserved
tainted directory; partial context is invalid. Slot sidecar numbers are
0 through INT32_MAX; the actual game slot range is a hook confirmation.

Metadata is text and checks the required format/campaign/modset/build fields
and versioned mod list. Return WARN instead of REFUSE only when the explicit
allow-hash-mismatch option is on. The non-campaign field is written as "none".
Hashes are lower-case hex. After a successful game load, call
`nx_snapshot_find` once per mod. On success with a body, import that body.
On success with NULL/zero bytes, clear that mod's store. On failure, keep
the current store and log a warning. A corrupt body fails its own lookup.
Framing errors (bad ID or length, duplicate ID, excess block count) fail
every lookup. `nx_snapshot_validate` checks all bodies for publication.
Using it as a slot-load gate would discard recoverable blocks. Store
read validates the full file before visiting any entries; string values may
contain arbitrary bytes, while top-level keys must be non-NUL UTF-8. Entry
and table-key duplicates are rejected.

Store encode and decode enforce serialized value, file, key, count and nesting
limits. Snapshot blocks have no outer header or count; a zero-byte snapshot
is valid. validate and find take a block limit: pass the number of loaded mods
with stores, at most `NX_SNAPSHOT_BLOCKS_MAX` (1,024). A snapshot larger than
that limit times `NX_SNAPSHOT_BLOCK_MAX` bytes is refused, so the loader can
refuse a larger file before reading it. The caller owns input and output
buffers. For encoding, supply output storage disjoint from the descriptors and the data they reference. The codec bounds its temporary key lists and tables by these limits.
Read entry/table views only during the visitor callback;
snapshot block views borrow the immutable input bytes.

The file callback table is supplied by the loader, not by a mod. Callbacks
must open safely under modsaves, create directories on first write, refuse
reparse points, symlinks, hard links and escaped final paths, and treat an
absent file as successful removal. write_temp creates a fresh file and
writes all bytes; replace_file closes and atomically renames it over its
target. The lane never opens filesystem paths itself. Live stores publish
through `store.dat.tmp`. A missing live file starts empty. When an existing
`store.dat` fails validation, log a warning, start the mod empty, and call
`nx_store_quarantine` to atomically replace `store.dat.bad` with the corrupt
file. If replacement fails, report it and suppress publishes for that path
until the original is preserved. A read I/O error cannot establish absence.
After a successful game save, publish the snapshot first and metadata last
after invalidating prior metadata; on failure the loader must refuse the
slot rather than trust stale metadata. A crash between the game save and
metadata invalidation needs integration-level handling. On load, invoke the
hash check before the game load, and restore stores/fire events only after
success. The loader owns warnings, backup failure handling and Luau store
replacement. Import must build a temporary store and swap it into the live
slot only after successful decoding and allocation.

## Open questions and conservative choices

- Game map-name capacity, custom episode registration timing, next-map hook,
  real save filename/slot conventions and demo path layout need behaviour
  confirmation; the current path contract strips both save/ and demo/.
- Later mods that exceed limits are rejected atomically, not partially
  registered. Episode lists must include a real map followed by ending.
  Unreferenced map settings and duplicate map names are rejected.
- Namespaced music and sky accept up to 32 lowercase ASCII letters, digits or underscores, starting with a letter or digit. The namespace delimiter `__` and device names are reserved. `@music/ending` becomes `<mod>__ending`.
- Raw music and sky names are game tracks: up to 32 of `[a-z0-9_]`, no
  Windows device name and no `__`, so a mod cannot point at another mod's
  namespaced asset.
- docs/spec/limits.md has no `.mst` size limit yet; the code uses the block
  limit times `NX_SNAPSHOT_BLOCK_MAX`.
- The save path mapping is lexical only; handle-based secure I/O is required
  before shipping. Loader-owned sidecar and store names cannot be reached via
  game-path redirection. Sidecar metadata limits are 64 KiB, 2,000 lines,
  1,024 bytes per line, and 1,024 mod records.
