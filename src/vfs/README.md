# VFS: path validator, mod index and loose-file resolver

This module implements the path rules, the mod-path mapping and the layering in [docs/spec/vfs.md](../../docs/spec/vfs.md), plus the "Opening files" rules for reading a mod file safely. It is plain C99 with no dependencies beyond the C library and, on Windows, `kernel32`.

Not in this module: the content checks per extension (PNG, Ogg, WAV, XML and so on), the script command filter, the mod-set hash, and writing `conflicts.log`. Those are built on the index and the read buffer this module provides.

## Files

| File | Contents |
|-|-|
| `nx_vfs.h` | Public API and the VFS limits |
| `vfs_int.h` | Helpers shared by the index and the two filesystem back ends |
| `path.c` | Path normalisation, name rules, mod-path to virtual-path mapping, error text |
| `index.c` | The index: mods in load order, files, duplicate removal, resolution |
| `fs_posix.c` | Root, read and scan for Linux (used by the native tests and tools) |
| `fs_win32.c` | Root, read and scan for Windows and Wine (the loader DLL) |

Build one of `fs_posix.c` or `fs_win32.c` with `path.c` and `index.c`. From the repository root, `make test` builds and runs the native tests, `make win32` builds `build/win32/libnxvfs.a` and the Windows test program, and `make test-wine` runs the Windows test program under Wine against a fixture made by the native test program.

## Limits

`nx_vfs.h` holds the VFS rows of [limits.md](../../docs/spec/limits.md): path 240 bytes, folder depth 16, 10,000 files per mod, 128 MiB per file, 1 GiB per mod. They move into the loader's single limits header when it exists. All size arithmetic is 64-bit.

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
7. With `NX_VFS_FILE`: the last component must have a non-empty stem and an extension on the allowlist (`png`, `ogg`, `wav`, `mdx4`, `xskb`, `xska`, `xms`, `xfnt`, `script`, `surf`, `zone`, `xcm`, `xca`, `mdv4`, `pbin`, `luau`, `gd`, `txt`), compared case-insensitively: `NX_VFS_E_EXT`. `data.dat` and friends fail here, so a mod can never stand in for an archive.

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
| `music/<name>.ogg` | `custom/<id>__<name>.ogg` | no subfolders; `<name>` must be a local name |
| `sky/<name>/<f>` | `custom/sky/<id>__<name>/<f>` | `<name>` must be a local name |
| `mapskin/<f>` | `custom/mapskin/<f>` | |
| `scripts/<p>.luau`, `gamedata/<p>.gd` | the mod path itself, `loader_only` set | never visible to the game |

Anything else, including `mod.txt`, `log.txt`, `store.dat` and `save/`, returns `NX_VFS_E_FOLDER` and is not indexed. A namespaced result longer than 240 bytes returns `NX_VFS_E_TOO_LONG`. Map, music and sky names that fail the local-name rule return `NX_VFS_E_NAME`, so every namespaced name splits back into one mod and one local name.

## Index and layering

1. `nx_vfs_index_new`.
2. `nx_vfs_index_add_mod` for each enabled mod in load order, lowest priority first. The returned slot is the mod's priority: a higher slot wins. Each manifest map `dir` is normalised; it may not be empty, start with `assets`, `music`, `sky`, `mapskin`, `scripts`, `gamedata` or `save`, or have a name that is not a local name or is `ending`.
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

Windows:

- every folder in the path, and then the file, is checked with `GetFileAttributesW`: a reparse point anywhere is refused;
- the file is opened with `GENERIC_READ`, `FILE_SHARE_READ` and `FILE_FLAG_OPEN_REPARSE_POINT` through the root's `\\?\` path, so Win32 name rewriting never applies;
- after opening: disk file type, not a reparse point, directory or device, exactly one hard link, and a final path equal to the root's final path, a `\`, and the expected relative path (case-insensitive past the root, exact for the root). That also refuses junctions that point back inside the mod;
- the same size and read checks as Linux.

## Scanning a mod

`nx_vfs_index_scan` walks only the read folders: `assets/data`, `assets/data3`, `assets/data5`, `maps`, `music`, `sky`, `mapskin`, `scripts`, `gamedata`, and manifest map `dir` folders that are not inside one of those. `save/`, `mod.txt` and every other top-level entry are never visited.

- A read folder that is missing is skipped silently. One that is a symlink or reparse point, or has one in its path, is logged and skipped.
- Symlinks and reparse points inside are logged and never followed. Folders with names that fail the path rules, or deeper than 16, are logged and not entered.
- At most 10,000 directory entries are visited per mod, counting folders and refused entries as well as files, so a mod cannot slow start-up with millions of empty folders. Reaching the cap stops the scan with `NX_VFS_E_COUNT`; the caller decides whether to disable the mod.
- On Linux, files with more than one hard link are refused while scanning. On Windows the link count is checked when the file is read.
- Every refused entry is passed to the log callback with its reason.

## Wine findings (2026-12-07, Wine 11.0)

The spec asks to confirm how Unix symlinks inside a mod folder look under Wine. `make test-wine` checks this. A probe of the Win32 calls gave:

| Unix object in a mod | What Win32 sees under Wine | Result |
|-|-|-|
| Symlink to a folder | `GetFileAttributesW` and `FindFirstFile` report `FILE_ATTRIBUTE_REPARSE_POINT` (tag `0xA000001D`). Handle queries do not. | Refused by the scan and by the per-component check in `nx_vfs_read`. |
| Symlink to a file | Nothing. Attributes, link count, file ID, size and final path all describe the target or the link path; `FSCTL_GET_REPARSE_POINT` fails. | **Not refused.** The read returns the target's bytes. |
| Hard link | `nNumberOfLinks` is the real count. | Refused at read time. |
| FIFO | Listed as a file; `GetFileType` is not a disk file. | Refused at read time, without blocking. |

**Release blocker:** under Wine a file symlink in a mod folder, for example `scripts/x.txt` pointing at a file in the player's home folder, is read like a mod file. A mod could pass that text to Luau through `assets.read_text` and send it over `net`. The Win32 calls tested cannot tell file symlinks apart. Candidate fixes for the security run:

1. Under Wine (detected by `wine_get_version` in `ntdll`), map each indexed file read-only and look up its mapping in `/proc/self/maps` (through `\\?\unix\proc\self\maps`). The kernel shows the resolved path there. Compare it with the mod root's resolved path, found the same way from a file the loader creates in the root, such as `log.txt` after deleting any existing one. Record the file ID at scan time and compare it on each read.
2. A native Linux check run before launch that refuses mods containing symlinks.

The same blocker applies to every file the loader writes inside a mod (`log.txt`, `store.dat`, `save/`): a shipped symlink would redirect the write out of the mod. Writers should delete the name and create it with `CREATE_NEW`, or write a temporary file and rename it over the name, never open an existing name for writing. Folder symlinks such as a shipped `save` link are visible through `GetFileAttributesW` and must be refused the same way as here.

## Open items for the audit

- The file-symlink blocker above.
- `nx_vfs_root_open` follows a link at the mod root itself, as the spec says. A mod archive whose top folder is a symlink would make its target the mod folder. Consider refusing a mod root that is itself a reparse point.
- The scan uses paths on Windows, so a folder swapped for a junction during the scan can add names to the index. The read checks still refuse those files. Only an attacker who already runs local code can do this.
- The game-path forms from the `fs.open_read` hook are still **(confirm)**. `nx_vfs_resolve` accepts relative paths only, so an absolute game path falls through to the game's own loader.
