# VFS: path validator, mod index and loose-file resolver

The VFS maps game paths to files in enabled mods. It decides which mod wins and checks files before reading them. See the [VFS specification](../../docs/spec/vfs.md).

## Files

| File | Contents |
|-|-|
| `nx_vfs.h` | Public C API and limits |
| `vfs_int.h` | Helpers shared by the index and both filesystem back ends |
| [`rust/src/vfs/mod.rs`](../../rust/src/vfs/mod.rs) | Path and name checks, virtual paths, errors and log text |
| [`rust/src/vfs/ffi.rs`](../../rust/src/vfs/ffi.rs) | C ABI exported by the Rust crate `nxparse` |
| [`rust/src/vfs/trace.rs`](../../rust/src/vfs/trace.rs) | Tracks the first request for each path per hook |
| `index.c` | Load order, file index, duplicate removal and resolution |
| `fs_posix.c` | Linux root, scan and read functions for native tests and tools |
| `fs_win32.c` | The same functions for the loader DLL on Windows, Wine and Foehn |

[`mod_filter.c`](../loader/mod_filter.c) calls the content checks and script filter. [`discovery.rs`](../../rust/src/mods/discovery.rs) hashes the mod set. [`conflicts.c`](../mods/conflicts.c) writes `conflicts.log`.

### Build and test

Build `index.c` and one filesystem back end as C99. Link with `nxparse`. The Windows VFS test links `build/win32/libnxvfs.a` before `$(RUST_WIN32_LDLIBS)`. The loader DLL gets `nxparse` through `$(FLOORS_WIN32_LDLIBS)` and `libnxmap.a`. See [`mk/vfs.mk`](../../mk/vfs.mk), [`mk/rust.mk`](../../mk/rust.mk) and [`mk/loader.mk`](../../mk/loader.mk).

Run from the repository root.

| Command | What it does |
|-|-|
| `make test-vfs` | Tests the Rust interface from native C with ASan and UBSan on the C side. |
| `make test-rust` | Checks formatting, runs Clippy for Linux and Win32 and runs the native Rust tests. |
| `make win32` | Builds the Windows targets, including `build/win32/libnxvfs.a` (`index.o` and `fs_win32.o`) and `build/win32/vfs_test.exe`. |
| `make test-wine` | Runs the Windows test under Wine on a fixture the native test creates. |
| `make test-wine WINE="$PROTON/files/bin/wine"` | Runs the same test with Proton. Set `PROTON` to the game's Proton installation directory first. |
| `make test-loader-links` | Checks the loader's file writers under Wine. |

`test-wine` removes any previous `build/wineprefix` and `build/wine-fixture`. It prefers the `wineserver` beside `wine`. If it finds a server, it waits up to 60 seconds for it to exit before removing the prefix and fixture.

## Limits

[`nx_vfs.h`](nx_vfs.h) defines the [VFS limits](../../docs/spec/limits.md). The index uses 64-bit file sizes and checks the remaining space before adding a file.

| Limit | Maximum |
|-|-|
| Normalised source or virtual path | 240 bytes plus a NUL terminator |
| Folder depth below the mod root | 16 |
| Files per mod | 10,000 |
| Directories counted during the main scan | 10,000 |
| One file | 128 MiB |
| Indexed files per mod, before duplicate removal | 1 GiB |

## Path rules

Give `nx_vfs_path_normalize(in, len, flags, out)` a 241-byte buffer. It rejects embedded NULs within `len` bytes. On error it clears `out`. A null `out` gives `NX_VFS_E_ARG`.

Use `NX_VFS_FILE` for files. Pass zero for folders and bare names, including manifest `dir` values, map IDs, music and skies. Add `NX_VFS_KEEP_CASE` to preserve case. Otherwise the output folds ASCII letters to lower case.

Both `/` and `\` count as separators. The validator returns the first error.

1. Null or empty input gives `NX_VFS_E_EMPTY`.
2. An initial ASCII letter followed by `:` gives `NX_VFS_E_DRIVE`.
3. Two leading separators (`\\server`, `\\?\`, `\\.\`, `//?/`) give `NX_VFS_E_UNC`. One leading separator, as in `\??\`, gives `NX_VFS_E_ABSOLUTE`.
4. A trailing separator gives `NX_VFS_E_EMPTY`. The spec only mentions collapsing repeated separators.
5. Check and append each non-empty component, joining them with `/`. Output over 240 bytes gives `NX_VFS_E_TOO_LONG` before the next component.
6. With `NX_VFS_FILE`, the last component needs a non-empty stem and an allowed extension. Otherwise the validator returns `NX_VFS_E_EXT`.

For each component, reject `.` and `..` first (`NX_VFS_E_DOT`). Then check bytes from left to right.

| Byte or sequence | Error |
|-|-|
| Below `0x20` or at least `0x7F` | `NX_VFS_E_BYTE` |
| `:`, including streams such as `file::$DATA` | `NX_VFS_E_COLON` |
| One of `<>"\|?*` | `NX_VFS_E_CHAR` |
| `~` followed by a digit | `NX_VFS_E_SHORTNAME` |

Rejecting non-ASCII bytes excludes overlong UTF-8 such as `C0 AE`, full-width dots and slashes, byte order marks, bidirectional controls and superscript digits such as `COM¹`.

A final dot or space gives `NX_VFS_E_TRAILING`. The device check then takes the part before the first dot, trims trailing spaces and ignores case. This catches `con .png`, which older Windows versions treat as a device. Reserved names give `NX_VFS_E_DEVICE`. They are `con`, `prn`, `aux`, `nul`, `com0` to `com9`, `lpt0` to `lpt9`, `conin$` and `conout$`.

Allowed extensions are `png`, `ogg`, `wav`, `mdx4`, `xskb`, `xska`, `xms`, `xfnt`, `script`, `surf`, `zone`, `mdv4`, `pbin`, `nxr`, `luau`, `gd` and `txt`. Case does not matter. This excludes whole archives such as `data.dat`. Exported maps often contain editor files with extensions `xtmap`, `xca` or `xcm`. They fail the same check, but `nx_vfs__report` suppresses their extension errors.

## Mod paths to virtual paths

Pass a normalised lower-case mod path to `nx_vfs_map_path(mod_id, dirs, ndirs, mod_path, vpath, &loader_only)`. The first matching rule wins.

| Mod path | Virtual path | Notes |
|-|-|-|
| `<dir>/<f>` from the manifest | `custom/map_<id>__<name>/<f>` | Try explicit directories in the supplied order. Match whole components without regard to case. |
| `assets/data/<p>`, `assets/data3/<p>`, `assets/data5/<p>` | `data/<p>`, `data3/<p>`, `data5/<p>` | Remove `assets/`. |
| `maps/map_<name>/<f>` | `custom/map_<id>__<name>/<f>` | Use a local name other than `ending`. |
| `music/<name>.ogg` | `custom/<id>__<name>.ogg` | No subfolders. |
| `sky/<name>/<f>` | `custom/sky/<id>__<name>/<f>` | Use a resource name. |
| `mapskin/<f>` | `data/custom/mapskin/<f>` | |
| `scripts/<p>.luau`, `gamedata/<p>.gd`, `ui/<p>.png`, `ui/<p>.txt` | The mod path itself | Sets `loader_only`. The game never sees these entries. |

[Manifest names](../../docs/spec/manifest.md) use lower-case ASCII letters, digits and underscores. None may contain `__`.

- `nx_vfs_valid_mod_id` accepts 2–32 bytes starting with a letter.
- `nx_vfs_valid_local_name` accepts 1–24 bytes starting with a letter or digit. The mapper also reserves `ending` for maps.
- Music and sky names here take 1–32 bytes starting with a letter or digit. The resource check rejects device names.

The ID helpers check spelling only. The manifest parser also normalises IDs as paths to catch device names.

- `NX_VFS_E_FOLDER` covers unmapped paths such as `mod.txt`, `log.txt`, `store.dat` and files under `save/`. In the index, `store.dat` fails the earlier extension check.
- `NX_VFS_E_NAME` indicates an invalid ID or resource name.
- `NX_VFS_E_TOO_LONG` means the mapped path exceeds 240 bytes.

## Index and layering

1. Create the index with `nx_vfs_index_new()`.
2. Call `nx_vfs_index_add_mod` for each enabled mod in load order. The returned slot gives its priority, lowest first.
3. Call `nx_vfs_index_scan` for each mod or supply individual files with `nx_vfs_index_add_file`.
4. Call `nx_vfs_index_finish` before lookups and again after adding files. Release the index with `nx_vfs_index_free` when finished.

Each manifest `dir` needs a non-empty, valid folder path and a local map name other than `ending`. Its first component cannot be `assets`, `music`, `sky`, `mapskin`, `scripts`, `gamedata`, `ui`, `save`, `store.dat`, `mod.txt` or `log.txt`.

`nx_vfs_index_add_file` checks the file path, depth, mapping, file size, file count and total size in that order. The index keeps the original case in `src` for opening and a lower-case virtual path in `vpath`. The mod-set hash uses lower-case `src`.

`nx_vfs_index_finish` sorts game-visible entries before loader-only entries. Within each group it sorts by virtual path, slot and then `src`. Use `nx_vfs_index_count` and `nx_vfs_index_at` to list them.

Two files in one mod can map to the same path. Examples include `TEX/A.PNG` and `tex/a.png` on a case-sensitive disk, or a manifest directory overlapping `maps/`. The first `src` in byte order stays regardless of scan order. The callback gets `NX_VFS_E_DUP` for each discarded file.

`nx_vfs_index_finish` reports misplaced files with `NX_VFS_E_PLACE` but keeps them. Only WAV belongs under `data3/` and only Ogg under `data5/`. Neither belongs under `data/` or `custom/map_…`.

### Look up a game file

`nx_vfs_resolve(idx, game_path, len, active_slot)` checks the path with `NX_VFS_FILE`. The active campaign's mod wins if present. Otherwise the highest slot wins. It never returns loader-only entries. An unfinished index, invalid path or missing entry gives `NULL`.

The loader's [`read_asset`](../loader/mod_vfs.c) tries usable files in that order. If none succeeds, `fs.open_read` falls back to the game's archive reader. On a miss the caller can try a loose file.

`nx_vfs_each_vpath(idx, active_slot, fn, ctx)` calls `fn` once per game-visible path with the providing slots in resolution order, winner first. The conflict writer uses this list and a separate callback for files the game provides.

The log callback gets the slot, path and reason. `nx_vfs__report` replaces non-printable and non-ASCII bytes with `?` and truncates long paths to 240 bytes plus `...`.

## Reading a file

Call `nx_vfs_root_open(path, &root)` once per mod folder. Linux keeps a directory descriptor. Windows keeps the final path from `GetFinalPathNameByHandleW`. Call `nx_vfs_root_close(root)` when finished.

**Root links.** `nx_vfs_root_open` follows links in the root path. A linked mod folder makes its target the root. [Mod discovery](../../rust/src/mods/ffi.rs) skips folders that [the platform code](../mods/platform.c) identifies as links. Direct callers must check for themselves.

`nx_vfs_read(root, src, expect_size, &buf, &len)` rechecks the file path and preserves its case. Reject embedded NULs before passing a counted string as `src`. Pass the indexed size, including for `require` and `assets.read_text`. Use `NX_VFS_SIZE_ANY` for unknown sizes.

Both readers refuse files over 128 MiB (`NX_VFS_E_SIZE`). A size mismatch, early EOF or extra byte gives `NX_VFS_E_CHANGED`. Read errors give `NX_VFS_E_IO`. Use exactly `len` bytes from the `malloc` buffer, then `free(buf)`. There may be no NUL terminator.

### Linux

- `open_rel` opens each component with `openat` and `O_NOFOLLOW`, starting at the root descriptor. A symlink below the root gives `NX_VFS_E_REPARSE`.
- Before opening the file, `fstatat` with `AT_SYMLINK_NOFOLLOW` rejects FIFOs, devices and other non-regular files (`NX_VFS_E_NOT_REGULAR`). The open also uses `O_NONBLOCK` so a FIFO cannot stall the reader.
- After opening, `fstat` checks again for a regular file. It must have exactly one hard link (`NX_VFS_E_LINKS`). The reader then checks the size and reads from that descriptor.

### Windows and Wine

`dir_chain` checks each parent folder with `GetFileAttributesW`. A missing folder or failed query gives `NX_VFS_E_NOTFOUND`. A reparse point gives `NX_VFS_E_REPARSE`. The handle checks do not rely on this test.

`open_checked` uses the root's `\\?\` path to avoid Win32 name rewriting. Reads use `GENERIC_READ` and `FILE_SHARE_READ` to exclude writers. On Windows, `FILE_FLAG_OPEN_REPARSE_POINT` opens a link itself. The reader checks and reads the same handle. Failed handle queries give `NX_VFS_E_IO`.

`check_handle` runs these checks in order, before the size and read checks.

| Check | Refuses | Defends against |
|-|-|-|
| `GetFileType` must return `FILE_TYPE_DISK` | `NX_VFS_E_NOT_REGULAR` | Pipes, consoles and FIFOs. Wine lists a FIFO as a file. |
| Neither `GetFileInformationByHandle` nor `GetFileInformationByHandleEx` with `FileAttributeTagInfo` may show `FILE_ATTRIBUTE_REPARSE_POINT`. The reparse tag must be zero. | `NX_VFS_E_REPARSE` | NTFS symlinks, junctions, mount points and other reparse points. Either query can catch one. |
| Neither set of attributes may show a directory or device. | `NX_VFS_E_NOT_REGULAR` | A folder or device that took the file's name |
| `nNumberOfLinks` must be 1. | `NX_VFS_E_LINKS` | Hard links, including links outside the mod, on Windows and Wine |
| The normalised DOS path from `GetFinalPathNameByHandleW` must match the full expected path. | `NX_VFS_E_ESCAPE` | A different final path after a parent junction or mount point changes, or a short name resolves elsewhere |
| Under Wine, check the Unix path and file identity as below. | `NX_VFS_E_REPARSE` or `NX_VFS_E_CHANGED` | Unix file symlinks that Wine's handle queries miss |

`check_final` compares the root's final path, a `\` and the relative path against the entire result. It strips `\\?\` and `\\?\UNC\` prefixes, distinguishes UNC from local paths and uses `CompareStringOrdinal` without regard to case. A matching prefix alone cannot pass. A link to a different path inside the mod also fails.

### Unix paths under Wine and Proton

`find_unix_name` looks up `wine_get_unix_file_name` in `kernel32`. If it is absent, the code checks for `wine_get_version` in `ntdll` or a valid `\\?\unix\` path. Either identifies Wine. If Wine hides the required function, opening the root fails with `NX_VFS_E_IO`. Nothing in that mod can be scanned or read.

`wine_get_unix_file_name` resolves Unix symlinks. At root open, `root_unix` saves the resolved name. `same_unix_file` opens that name through `\\?\unix` and compares the volume serial number and file index with the original handle's values. A failed match gives `NX_VFS_E_IO`.

For each file, `check_unix` repeats the checks.

1. Resolve the opened path. It must match the root's Unix path byte for byte, then `/`, then the relative path. Only the relative part ignores ASCII case, as Wine does for lookups. A different path gives `NX_VFS_E_REPARSE`, even if the target is in the same mod.
2. Reopen the resolved path through `\\?\unix` for attributes. Its volume serial number and file index must match the handle used for reading. A failed match gives `NX_VFS_E_CHANGED`. Together with the single-link check, this ties the read to the file at the checked path.

## Scanning a mod

`nx_vfs_index_scan` makes two passes. Only the first adds files to the index.

### Index files

The main scan starts at `assets/data`, `assets/data3`, `assets/data5`, `maps`, `music`, `sky`, `mapskin`, `scripts`, `gamedata` and `ui`. It also walks explicit map directories that another root does not cover. It skips missing roots silently. It reports and skips links in the path to a read folder below the mod root.

- The scanner reports and skips invalid folders and folders deeper than 16. It rejects symlinks, reparse points, hard links, FIFOs and devices.
- Linux checks each entry with `fstatat` and `AT_SYMLINK_NOFOLLOW`. A literal backslash in a disk name gives `NX_VFS_E_CHAR`.
- Windows and Wine validate file names before opening them. Devices, streams and short names fail before the open. For valid names the scanner requests `FILE_READ_ATTRIBUTES` and runs the same handle checks as the reader, including the Unix path check on Wine.
- Files and folders count separately, even when the scanner rejects an entry. More than 10,000 of either gives `NX_VFS_E_COUNT`. More than 1 GiB of indexable files gives `NX_VFS_E_MOD_SIZE`. Discovery disables the affected mod and discards the partial index.
- The loader also disables a mod when the callback reports `NX_VFS_E_SIZE`, `NX_VFS_E_MOD_SIZE`, `NX_VFS_E_ESCAPE`, `NX_VFS_E_LINKS`, `NX_VFS_E_REPARSE` or `NX_VFS_E_DOT`. See [`index_error`](../loader/mod_vfs.c).

### Report unused files

After a successful scan the walker resets both counters and starts at the mod root. It skips read folders, `save/` and folders starting with a dot. It ignores `.txt` files throughout this pass and `.png` files at the root.

Other files that pass path and extension checks give `NX_VFS_E_FOLDER`. Below the root, the walker stops listing a folder after the first such file. Errors here do not change the scan result.

## Wine findings (2026-12-08, Wine 11.0 and Proton 11)

Win32 probes gave the same results on system Wine 11.0 and the game's Proton 11 runtime (`wine-11.0`). `make test-wine` checks the scan and read outcomes.

| Unix object in a mod | What Win32 sees under Wine | Result |
|-|-|-|
| Symlink to a folder | `GetFileAttributesW` and directory enumeration reported `FILE_ATTRIBUTE_REPARSE_POINT` (tag `0xA000001D`). Handle queries missed it. | The scan, folder check and Unix path check reject it. |
| Relative, absolute or chained symlink to a file inside or outside the mod | Attributes, reparse tag, link count, file ID, size, `GetFinalPathNameByHandleW`, `FileNameInformation` and `NtQueryObject` described the target or link path. `FSCTL_GET_REPARSE_POINT` failed. `wine_get_unix_file_name` returned the resolved target. | The Unix path check rejects it at scan and read time. |
| Hard link | `nNumberOfLinks` gave the real count. | Both scan and read reject it. |
| FIFO | Wine listed a file. Opening it did not block. `GetFileType` ruled out a disk file. | Both scan and read reject it. |
| Symlink at the mod root | Opening the root directly resolved its Unix path. | Files below it read normally. |

### Why the reader checks the Unix path

- Saving a file ID in `nx_vfs_entry` would cost a field per file. Wine already reports the target's ID during the scan. Windows has reparse and final-path checks. A saved ID would not cover reads before indexing, such as `mod.txt`.
- On the tested runtimes, `FSCTL_GET_REPARSE_POINT`, `FileStatLxInformation`, `FileNormalizedNameInformation` and `NtQueryObject` failed or described the link path.
- Wine 11 no longer exported `wine_server_release_fd`. Using `wine_server_handle_to_fd` with `/proc/self/fd/N` would leak a descriptor per read. Also, `wineserver` opens `\\?\unix\proc\self` paths, so `self` refers to the server.
- Mapping the file and reading `/proc/self/maps` has the same problem. Empty files cannot be mapped either.

### Files the loader writes

A shipped link could redirect writes to `log.txt`, saves and stores in `modsaves/` or lists in `mods/`. The writers call `nx_vfs_unlinked(dir, path)`. On Wine it resolves both paths and checks that the target is the resolved directory plus the expected relative name. A different path or a hidden resolver gives false. On Windows it returns true and the writers check reparse attributes themselves.

A dangling link can resolve to its own name. The writer uses `CREATE_NEW` for a missing file so creation fails on that link. [`mod_files.c`](../loader/mod_files.c) allows hard-linked backups under `modsaves/`. It reads the shared file and makes a private copy before writing to it. `make test-loader-links` covers these cases.

## Status

The original native tests passed under ASan and UBSan. The Windows tests passed on Wine 11.0 and Proton 11.

- Wine resolves the Unix name by path. The identity check covers files at rest. A concurrent rename between checks can still race the reader. That requires a process already running as the player with its own access to the files.
- Windows rejects storage reparse points too. These can include OneDrive placeholders, deduplicated files and files compressed with `compact /exe` using WOF. Download or decompress affected mod folders first.
- The Windows scanner lists directories by path. If a junction replaces a folder during the scan, the listing can include outside names. Each file still has to pass the handle checks before indexing.
- `fs.open_read` can receive mixed-case paths under `data/`, `data3/`, `data5/` and `custom/`. The VFS accepts only relative paths. Absolute paths fall back to the game's reader. To check requests, set `trace_vfs = 1` in `mods/active.txt` and look in `mods/loader.log`. Tracing records the first request per hook for up to 2,000 distinct paths.
