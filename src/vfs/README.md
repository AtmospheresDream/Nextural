# VFS: path validator, mod index and loose-file resolver

This module implements the path rules, the mod-path mapping and the layering in [docs/spec/vfs.md](../../docs/spec/vfs.md), plus the "Opening files" rules for reading a mod file safely. The path rules and mapping live in the dependency-free Rust `nxparse` crate; the index and filesystem back ends remain C99.

Not in this module: the content checks per extension (PNG, Ogg, WAV, XML and so on), the script command filter, the mod-set hash, and writing `conflicts.log`. Those are built on the index and the read buffer this module provides.

## Files

| File | Contents |
|-|-|
| `nx_vfs.h` | Public API and the VFS limits |
| `vfs_int.h` | Helpers shared by the index and the two filesystem back ends |
| `rust/src/vfs/mod.rs` | Path normalisation, name rules, mod-path to virtual-path mapping, error and log text |
| `rust/src/vfs/ffi.rs` | C ABI exported by `nxparse`, with existing headers unchanged |
| `index.c` | The index: mods in load order, files, duplicate removal, resolution |
| `fs_posix.c` | Root, read and scan for Linux (used by the native tests and tools) |
| `fs_win32.c` | Root, read and scan for Windows and Wine (the loader DLL) |

Build one of `fs_posix.c` or `fs_win32.c` with `index.c` and link against `nxparse`. The build rules are in `mk/vfs.mk`. From the repository root, `make test-vfs` runs the native C tests against Rust under ASan and UBSan, `make test-rust` runs the Rust checks, and `make win32` builds `build/win32/libnxvfs.a` (index.o and fs_win32.o) and the Windows test program. The loader links `build/win32/libnxvfs.a` followed by `$(RUST_WIN32_LDLIBS)` from `mk/rust.mk`. `make test-wine` runs the Windows test program under Wine against a fixture made by the native test program; `make test-wine WINE=<proton>/files/bin/wine` runs it under the game's Proton runtime.

## Limits

`nx_vfs.h` holds the VFS rows of [limits.md](../../docs/spec/limits.md): path 240 bytes, folder depth 16, 10,000 files per mod, 128 MiB per file, 1 GiB per mod. They move into the loader's single limits header when it exists. Size arithmetic uses 64-bit integers or checked operations.

## Path rules

`nx_vfs_path_normalize(in, len, flags, out)` checks one path and writes its normalised form to `out` (241 bytes). The length is explicit, so an embedded NUL is seen and rejected, never used to truncate. On any error `out` is the empty string.

Checks, in order. The first failure is returned.

1. Empty input: `NX_VFS_E_EMPTY`.
2. A letter followed by `:` at the start: `NX_VFS_E_DRIVE`.
3. Two separators at the start (`\\server`, `\\?\`, `\\.\`, `//?/`): `NX_VFS_E_UNC`. One separator at the start, including `\??\`: `NX_VFS_E_ABSOLUTE`.
4. A separator at the end: `NX_VFS_E_EMPTY`. This is a tightening; the spec only says to collapse `//`.
5. Each component, with both `/` and `\` as separators and empty components (from `//`) skipped:
   - `.` or `..`: `NX_VFS_E_DOT`;
   - a byte below 0x20, 0x7F or above: `NX_VFS_E_BYTE`. Every non-ASCII byte is refused, so overlong UTF-8 (`C0 AE`), full-width dots and slashes, BOMs, bidi controls and superscript digits (`COM¹`) never reach a filesystem;
   - `:`: `NX_VFS_E_COLON` (alternate data streams such as `file::$DATA`);
   - any of `<>"|?*`: `NX_VFS_E_CHAR`;
   - `~` followed by a digit: `NX_VFS_E_SHORTNAME`;
   - ends in `.` or space: `NX_VFS_E_TRAILING`;
   - the part before the first `.`, with trailing spaces removed, is `con`, `prn`, `aux`, `nul`, `com0`-`com9`, `lpt0`-`lpt9`, `conin$` or `conout$`, in any case: `NX_VFS_E_DEVICE`. Removing trailing spaces catches `con .png`, which older Windows versions treat as the device.
6. Output longer than 240 bytes: `NX_VFS_E_TOO_LONG`.
7. With `NX_VFS_FILE`: the last component must have a non-empty stem and an extension on the allowlist (`png`, `ogg`, `wav`, `mdx4`, `xskb`, `xska`, `xms`, `xfnt`, `script`, `surf`, `zone`, `mdv4`, `pbin`, `luau`, `gd`, `txt`), compared case-insensitively: `NX_VFS_E_EXT`. `data.dat` and friends fail here, so a mod can never stand in for an archive. `xtmap`, `xca` and `xcm` fail with the same code, but the report function drops them, since every exported map folder contains some.

The output uses `/`, has no empty components and is lower-case, unless `NX_VFS_KEEP_CASE` is given. Folding is ASCII only.

Use `NX_VFS_FILE` for file paths and no flag for folder paths and bare names (map, music and sky names, manifest `dir` values).

`nx_vfs_valid_mod_id` and `nx_vfs_valid_local_name` check the id rules from [manifest.md](../../docs/spec/manifest.md). They are here because namespaced virtual paths depend on them.

## Mod paths to virtual paths

`nx_vfs_map_path(mod_id, dirs, ndirs, mod_path, vpath, &loader_only)` takes a normalised (lower-case) mod path and applies the table in vfs.md "Mapping mod files to virtual paths":

| Mod path | Virtual path | Notes |
|-|-|-|
| manifest map `dir`/`<f>` | `custom/map_<id>__<name>/<f>` | checked first, in the order given |
| `assets/data/<p>`, `assets/data3/<p>`, `assets/data5/<p>` | `data/<p>`, `data3/<p>`, `data5/<p>` | |
| `maps/map_<name>/<f>` | `custom/map_<id>__<name>/<f>` | `<name>` must be a local name and not `ending` |
| `music/<name>.ogg` | `custom/<id>__<name>.ogg` | no subfolders, resource name up to 32 bytes |
| `sky/<name>/<f>` | `custom/sky/<id>__<name>/<f>` | resource name up to 32 bytes |
| `mapskin/<f>` | `data/custom/mapskin/<f>` | |
| `scripts/<p>.luau`, `gamedata/<p>.gd`, `ui/<p>.png`, `ui/<p>.txt` | the mod path itself, `loader_only` set | never visible to the game |

Anything else, including `mod.txt`, `log.txt`, `store.dat` and `save/`, returns `NX_VFS_E_FOLDER` and is not indexed. A namespaced result longer than 240 bytes returns `NX_VFS_E_TOO_LONG`. Map names use the 24-byte local-name grammar. Music and sky accept 1–32 lowercase ASCII letters, digits or underscores. The first character must be a letter or digit. Device names and `__` are reserved.

## Index and layering

1. `nx_vfs_index_new`.
2. `nx_vfs_index_add_mod` for each enabled mod in load order, lowest priority first. The returned slot is the mod's priority: a higher slot wins. Each manifest map `dir` is normalised; it may not be empty, start with `assets`, `music`, `sky`, `mapskin`, `scripts`, `gamedata`, `ui`, `save`, `store.dat`, `mod.txt` or `log.txt`, or have a name that is not a local name or is `ending`.
3. `nx_vfs_index_scan` for each mod, or `nx_vfs_index_add_file` for each file found another way. A file is checked with `NX_VFS_FILE`, then for depth (at most 16 folders), mapping, size (128 MiB), the per-mod file count (10,000) and the per-mod total (1 GiB). The index keeps the on-disk case of the mod path in `src` for opening, and the lower-case virtual path in `vpath`. The normalised mod path for the mod-set hash is `src` folded to lower case.
4. `nx_vfs_index_finish` sorts the index and removes duplicates within one mod: two files of a mod that map to the same virtual path (`TEX/A.PNG` and `tex/a.png` on a case-sensitive disk, or a manifest `dir` overlapping `maps/`). The one with the smallest `src` in byte order stays, whatever order the files were found in, and the others are logged as `NX_VFS_E_DUP`.
5. `nx_vfs_resolve(idx, game_path, len, active_slot)` normalises the path the game asked for, as a file path. If it does not validate, or no mod has it, the result is `NULL` and the request falls through to the game's loose files and archives. Otherwise the entry from the active campaign's mod wins, then the highest slot. Loader-only entries are never returned.
6. `nx_vfs_each_vpath(idx, active_slot, fn, ctx)` calls `fn` once per game-visible virtual path with the providing slots, winner first, in resolution order. That is the input for `conflicts.log`. Paths the game also provides from its archives need the game's file list, which this module does not have.

`nx_vfs_index_count` and `nx_vfs_index_at` list every entry, game-visible ones first, each group sorted by virtual path.

The log callback gets the slot, the path and the reason. The path is already made safe for a log: bytes outside printable ASCII become `?`, and paths over 240 bytes are cut and end in `...`.

## Reading a file

`nx_vfs_root_open(path)` opens a mod folder once and keeps its resolved location. On Linux that is a directory file descriptor; on Windows it is the folder's final path from `GetFinalPathNameByHandleW`, following any link in the root path itself, as the spec says.

`nx_vfs_read(root, src, expect_size, &buf, &len)` validates `src` again as a file path, opens it, checks it and reads the whole file into one `malloc` buffer that the caller frees. Pass the index entry's size as `expect_size`, or `NX_VFS_SIZE_ANY` for reads that were not indexed (`require`, `assets.read_text`). Callers that hold a counted string must reject embedded NUL before calling, because `src` is a C string.

Linux:

- every component is opened with `openat` from the root's descriptor and `O_NOFOLLOW`, so a symlink anywhere in the path is refused (`NX_VFS_E_REPARSE`);
- the last component is checked with `fstatat` before it is opened, and opened with `O_NONBLOCK`, so a FIFO or device is refused without blocking (`NX_VFS_E_NOT_REGULAR`);
- after opening: a regular file, exactly one hard link (`NX_VFS_E_LINKS`), at most 128 MiB, and the size the index saw (`NX_VFS_E_CHANGED`);
- the read must return exactly that many bytes, then end of file.

Windows and Wine (`fs_win32.c`). Every file is opened once and all checks run on that handle, then the bytes are read from the same handle, so nothing is checked on one object and read from another. Any check that cannot run (a call fails, a path cannot be resolved) refuses the file.

- Every folder in the path is first checked with `GetFileAttributesW`. This only gives a clear early error (`NX_VFS_E_REPARSE`) for folder links; the handle checks below do not depend on it.
- The file is opened with `GENERIC_READ`, `FILE_SHARE_READ` and `FILE_FLAG_OPEN_REPARSE_POINT` through the root's `\\?\` path, so Win32 name rewriting never applies, writers are locked out while it is read, and on Windows a link is opened as itself instead of being followed.
- On the handle, in this order:

| Check | Refuses | Defends against |
|-|-|-|
| `GetFileType` is `FILE_TYPE_DISK` | `NX_VFS_E_NOT_REGULAR` | pipes, consoles and FIFOs (Wine lists a FIFO as a file) |
| `GetFileInformationByHandle` and `FileAttributeTagInfo` show no `FILE_ATTRIBUTE_REPARSE_POINT` and a zero reparse tag | `NX_VFS_E_REPARSE` | NTFS symlinks, junctions, mount points and other reparse points. Two independent queries, so one wrong field does not let a link through |
| not a directory or device | `NX_VFS_E_NOT_REGULAR` | a folder or device that took the file's name |
| `nNumberOfLinks` is 1 | `NX_VFS_E_LINKS` | hard links to files outside the mod, on Windows and under Wine |
| `GetFinalPathNameByHandleW` (normalised, DOS form) equals the root's final path, `\` and the expected relative path, compared case-insensitively with `CompareStringOrdinal` after removing `\\?\` and `\\?\UNC\` prefixes | `NX_VFS_E_ESCAPE` | on Windows the kernel resolves every link in the folder chain, so a junction or mount point swapped into a parent folder after the path check, or a short-name or case trick, gives a different path. The whole path must match, so the prefix is separator-bounded by construction, and an in-mod link to another mod file is refused too. A final path that cannot be determined refuses the file |
| Wine only: the Unix path check below | `NX_VFS_E_REPARSE`, `NX_VFS_E_CHANGED` | Unix symlinks to files, which Wine does not show to any handle query |

- Then the same size and read checks as Linux.

Unix path check (Wine and Proton). `nx_vfs_root_open` detects Wine by the `wine_get_version` export of `ntdll` or by `\\?\unix\` being a valid path, and looks up `wine_get_unix_file_name` in `kernel32`. That function resolves every symlink in a path to the real Unix path. The root's Unix path is resolved once and bound to the root folder: `\\?\unix` plus that path is opened and its volume serial and file index must equal the root handle's. If Wine is detected but the function is missing (for example a Wine build that hides its exports), or the root does not bind, `nx_vfs_root_open` fails with `NX_VFS_E_IO`, so nothing in that mod is scanned or read. For each file, after the handle checks:

1. the path that was opened is resolved; it must be exactly the root's Unix path, `/` and the relative path (ASCII case-insensitive, because Wine looks names up that way). A symlink anywhere in the path, including one that points at another file of the same mod, resolves elsewhere and is refused with `NX_VFS_E_REPARSE`;
2. `\\?\unix` plus the resolved path is opened again and its volume serial and file index must equal those of the handle being read (`NX_VFS_E_CHANGED` otherwise). That ties the bytes read to the one inode that sits at the checked path inside the mod; with the link count of 1, that inode has no other name.

Choices considered and not used:

- File ID from the directory scan, compared at read time: under Wine the scan already reports the symlink target's ID, so it catches nothing there, and on Windows the reparse and final-path checks already cover it. It would also need a field in `nx_vfs_entry` and could not cover reads that were never indexed (`require`, `mod.txt`).
- `FSCTL_GET_REPARSE_POINT`, `FileStatLxInformation`, `FileNormalizedNameInformation`, `NtQueryObject` names: fail or describe the link path under Wine 11.0 and Proton 11.
- `wine_server_handle_to_fd` with `/proc/self/fd/N`: Wine 11 no longer exports `wine_server_release_fd`, so every read would leak a Unix descriptor, and `\\?\unix\proc\self` paths are opened by `wineserver`, so `self` names the server, not the game.
- Mapping the file and reading `/proc/self/maps`: the same `self` problem, and empty files cannot be mapped.

## Scanning a mod

`nx_vfs_index_scan` walks only the read folders: `assets/data`, `assets/data3`, `assets/data5`, `maps`, `music`, `sky`, `mapskin`, `scripts`, `gamedata`, `ui`, and manifest map `dir` folders that are not inside one of those. `save/`, `mod.txt` and every other top-level entry are never visited.

- A read folder that is missing is skipped silently. One that is a symlink or reparse point, or has one in its path, is logged and skipped.
- Symlinks and reparse points inside are logged and never followed. Folders with names that fail the path rules, or deeper than 16, are logged and not entered.
- The scanner counts files and directories separately. More than 10,000 of either returns `NX_VFS_E_COUNT`. More than 1 GiB of indexable files returns `NX_VFS_E_MOD_SIZE`. Discovery disables the affected mod and discards the partial index.
- Links, hard links, FIFOs and devices are refused while scanning and never reach the index. On Linux each entry is checked with `fstatat` and `AT_SYMLINK_NOFOLLOW`. On Windows and Wine each file that passes the path rules is opened with `FILE_READ_ATTRIBUTES` and gets every handle check from "Reading a file", including the Unix path check under Wine; names that fail the path rules (devices, streams, short names) are never opened.
- Every refused entry is passed to the log callback with its reason.

## Wine findings (2026-12-08, Wine 11.0 and Proton 11)

Probed with Win32 programs under the system Wine 11.0 and the game's Proton 11 runtime (`wine-11.0`); both behave the same. `make test-wine` checks every row.

| Unix object in a mod | What Win32 sees under Wine | Result |
|-|-|-|
| Symlink to a folder | `GetFileAttributesW` and `FindFirstFile` report `FILE_ATTRIBUTE_REPARSE_POINT` (tag `0xA000001D`). Handle queries do not. | Refused by the scan, the folder check and the Unix path check. |
| Symlink to a file, relative, absolute or through a chain of links, inside or outside the mod | Nothing: attributes, reparse tag, link count, file ID, size, `GetFinalPathNameByHandleW`, `FileNameInformation` and `NtQueryObject` all describe the target or the link path; `FSCTL_GET_REPARSE_POINT` fails. `wine_get_unix_file_name` returns the resolved target. | Refused by the Unix path check, at scan and at read. |
| Hard link | `nNumberOfLinks` is the real count. | Refused at scan and at read. |
| FIFO | Listed as a file; `GetFileType` is not a disk file; opening does not block. | Refused at scan and at read. |
| Symlink at the mod root | Followed, as the spec says; the root's Unix path is the resolved one. | Files below it read normally. |

To run the test under the game's runtime, pass its Wine: `make test-wine WINE=<proton>/files/bin/wine`. The rule uses a throwaway prefix in `build/wineprefix`, uses the `wineserver` next to that `wine` when there is one, waits for the server to exit, then deletes the prefix and the fixture.

Writers: the files that the loader writes (`log.txt`, the saves and stores in `modsaves/`, its own lists in `mods/`) are outside this module, but a shipped symlink could redirect them just the same. `nx_vfs_unlinked(dir, path)` is their check: under Wine it resolves both names and is true only when `path` is exactly `dir` and the names behind it, so any link below `dir` makes it false. It is also false when Wine hides the function. On Windows it is true, and the writers look at the reparse attribute of their own handles. A link to nothing resolves to its own name, so a writer creates a missing file only with `CREATE_NEW`, which fails on such a link. `make test-loader-links` tries all of this under Wine.

## Status

Done: path rules, mapping, index, Linux and Windows back ends, and the file-symlink fix for Wine and Proton. Native tests pass under ASan and UBSan; the Windows test program passes under Wine 11.0 and Proton 11.

Not enforced, and why:

- Under Wine the Unix path is resolved by path, not from the open descriptor; the descriptor route leaks or points at `wineserver` (see above). The volume serial and file index binding closes the gap for files at rest. A process racing renames during the few microseconds between the checks could still win, but such a process already runs as the player and can read the files itself.
- On Windows, files that are reparse points for storage reasons (OneDrive placeholders, deduplication, `compact /exe` WOF compression) are refused too. Decompress or download such mod folders first.
- `nx_vfs_root_open` follows a link at the mod root itself, as the spec says. A mod archive whose top folder is a symlink would make its target the mod folder. Consider refusing a mod root that is itself a reparse point.
- The scan enumerates folders by path, so a folder swapped for a junction during the scan can list outside names; every listed file is still opened and checked as above before it is indexed.
- The game-path forms from the `fs.open_read` hook are still **(confirm)**. `nx_vfs_resolve` accepts relative paths only, so an absolute game path falls through to the game's own loader.
