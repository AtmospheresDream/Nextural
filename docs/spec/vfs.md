# VFS layering and path rules

The VFS decides, for each file the game asks for, whether a mod provides it. If one does, the loader reads the mod file, checks it, and hands the game one validated in-memory copy. If none does, the request falls through to the game's own file and archive code unchanged.

## Virtual paths

A virtual path is the path the game asks for, normalised:

- lower-case (ASCII folding only);
- `/` as the separator;
- relative, with no leading `/`;
- `//` collapsed to `/`.

The game asks for packed files with an archive prefix (`data/`, `data3/`, `data5/`) and for loose files by their folder (`custom/...`). **(confirm)** the exact path forms from the file-open hook.

## Mapping mod files to virtual paths

At start-up the loader walks each enabled mod's read folders and builds an index from virtual path to source file.

| Mod path | Virtual path |
|-|-|
| `assets/data/<p>` | `data/<p>` |
| `assets/data3/<p>` | `data3/<p>` |
| `assets/data5/<p>` | `data5/<p>` |
| `maps/map_<name>/<f>` (or a manifest `dir`) | `custom/map_<mod_id>__<name>/<f>` |
| `music/<name>.ogg` | `custom/<mod_id>__<name>.ogg` **(confirm)** the loose music path |
| `sky/<name>/<f>` | `custom/sky/<mod_id>__<name>/<f>` |
| `mapskin/<f>` | `custom/mapskin/<f>` |
| `scripts/<p>.luau`, `gamedata/<p>.gd` | not in the game's view; read only by the loader |

`@music/<name>` and `@sky/<name>` in a manifest resolve to the namespaced names in this table.

## Resolution order

For a virtual path `P`:

1. The mod that owns the active campaign, if it has `P`.
2. Other enabled mods, highest load order first.
3. The game's loose files.
4. The game's packed archives, through the game's own reader.

Steps 3 and 4 are the game's normal behaviour. The loader never parses or inflates the game's archives. A mod file can never stand in for a whole archive: requests for `data*.dat` themselves are never served from a mod.

## Path rules

These apply to every path built from mod input: files found while walking a mod, manifest paths, `assets.read_text` and `require` arguments, and every name that becomes part of a path (map, music and sky names).

Reject a path, with a log line, if it:

- is empty, or longer than 240 bytes after normalisation;
- has a component `..` or `.`;
- starts with `/` or `\`, or has a drive letter, or is a UNC or device path (`\\`, `\\?\`, `\\.\`);
- contains `:` anywhere (this blocks alternate data streams such as `file::$DATA`);
- contains NUL, a control character (0x01-0x1F, 0x7F), or a byte outside printable ASCII;
- contains any of `<>"|?*`;
- has a component that ends in `.` or a space;
- has a component that looks like an 8.3 short name (`~` followed by a digit);
- has a component whose base name, before any `.`, is a device name: `con`, `prn`, `aux`, `nul`, `com0`-`com9`, `lpt0`-`lpt9`, `conin$`, `conout$`;
- has an extension not on the allowlist (below).

Both `/` and `\` count as separators while checking. Folding to `/` happens only after the checks pass.

Each mod's folder tree is limited to 16 levels and 10,000 files.

## Opening files

- The loader resolves each mod's root folder once at start-up, through a handle, to its final path.
- Files are opened read-only, sharing read only, without following reparse points (`FILE_FLAG_OPEN_REPARSE_POINT`).
- After opening, the loader rejects the handle if it is not a regular file, if it is a reparse point, if it has more than one hard link, or if its final path does not start with the mod root's final path plus a separator.
- From then on the loader uses the handle, never the path. It reads the whole file into one buffer, checks it, and closes the handle.
- Directory walking skips reparse points and does not descend into them.
- **(confirm under Wine)** that Unix symlinks inside a mod folder show as reparse points or fail the final-path check. If Wine hides them, the loader must refuse symlinks another way before release. This is a release blocker, tested in the audit.

## Extension allowlist

`png`, `ogg`, `wav`, `mdx4`, `xskb`, `xska`, `xms`, `xfnt`, `script`, `surf`, `zone`, `xcm`, `xca`, `mdv4`, `pbin`, `luau`, `gd`, `txt`.

Extensions are matched after folding to lower case.

## Size caps

- 128 MiB per file. 1 GiB per mod in total. Files over the cap are rejected when indexed.
- A file's size is checked again after reading, against the size seen at index time. A change rejects the file.

## Content checks

Before any bytes reach the game, the loader checks the buffer by extension. A failed check rejects the file: the request falls through to the next source in the resolution order, and the mod gets a log line and a menu warning.

| Extension | Check |
|-|-|
| `png` | PNG signature; first chunk `IHDR` of length 13; width and height 1-8,192; width × height × 4 at most 256 MiB; chunk lengths stay inside the file. Only PNG is accepted, so the game's image decoder never sees another format from a mod. |
| `ogg` | Starts with `OggS`; identification header present; 1-2 channels; sample rate 8,000-192,000. |
| `wav` | `RIFF` … `WAVE`; every chunk size inside the file; `fmt` chunk present with PCM, 1-2 channels, 8 or 16 bits, rate 8,000-192,000; `data` chunk present. |
| `xskb`, `xska`, `mdv4`, `pbin` | Expected magic at the start; count fields at known offsets bounded so that count × stride fits the file. **(confirm)** per format. |
| `xca` | 4-byte count, then exactly count × 76 bytes. |
| `xcm` | 4-byte count, then exactly count × 36 bytes, then a 24-byte trailer. |
| `mdx4` | No magic. Size cap only until the format is described. **(confirm)** |
| `surf`, `zone`, `xfnt`, `xms` | Text XML: optional BOM and whitespace, then `<`; no NUL; nesting at most 64 deep; at most 1,000,000 elements; no `<!DOCTYPE` or `<!ENTITY`. |
| `script` | Text checks below, then the command filter. |
| `txt`, `gd`, `luau` | Valid UTF-8, no NUL. |

The audit refines these checks per format. Count × stride arithmetic is done in 64 bits.

## Script command filter

All script text from a mod passes this filter before it reaches the game's script interpreter. That includes mod `.script` files under any path (map mover scripts, animation scripts, talk scripts, tile data, overrides of base scripts) and the text the loader generates for campaigns.

Text checks first:

- at most 1 MiB and 20,000 lines; lines at most 512 bytes;
- printable ASCII, tab, CR and LF only;
- every `"` closed on the same line;
- `func` blocks do not nest and every `func` has an `endfunc`.

Then each line is split into tokens. The first token is compared, case-insensitively, against this allowlist:

`ADDCUSTOMEP`, `ADDMAP`, `SETMAPBGM`, `SETMAPSKY`, `SETMAPSUN`, `SETMSKIN`, `func`, `endfunc`, `SETANIM`, `SETMUZZLEID`, `SETMUZZLE2ID`, `SETMUZZLE3ID`, `SETRIBID`, `SETGUNID`, `SETGUN2ID`, `SETBODYFRAME`, `IMAGE`, `CHUT`, `APP`, `ADDTILE`, `RENTILE`, `TSCROLL`, `SETMANENTRY`, `ADDMANSTR`, `rem`.

- A line whose command is not on the list is removed and logged. This includes every console command, every command that writes files, exits, restarts, saves, records, dumps, changes the screen or window, runs another script, gives cheats, deletes enemies or resets Steam data.
- Blank lines stay. The filter hands the game a new buffer with the removed lines left out.
- Map names in `ADDCUSTOMEP`, `ADDMAP`, `SETMAPBGM`, `SETMAPSKY` and `SETMAPSUN` from mod files must be the mod's own namespaced maps or `ending`. Other names remove the line.
- Adding a command to the allowlist needs a behaviour review of that command and a note in this file.

## Hook contract

The VFS needs one of these in the game (hook-points.md):

- **Preferred:** a single file-open-and-read choke point that all asset loads pass through, which the loader can answer with a whole-file buffer.
- **Fallback:** the per-type loaders (models, images, sounds, music, scripts, map files), each answered with a buffer.

If the game frees the buffer it receives, the loader allocates it with the game's own allocator, never its own.
