# VFS layering and path rules

For each game request, the VFS finds the first usable mod file, checks it and gives the game one validated copy in memory. If no mod supplies it, the game uses its normal file and archive readers.

## Virtual paths

A virtual path is the game's relative path with ASCII letters folded to lower case. Replace runs of `/` and `\` with one `/`. Reject leading and trailing separators.

Build 17658549 requests archive members under `data/`, `data3/` or `data5/`. Map readers try `custom/map_<name>/<file>` or `custom/map/map_<name>/<file>` before falling back to disk. Loose directory enumeration bypasses the hook.

## Mapping mod files to virtual paths

At start-up the loader walks each enabled mod's read folders and builds an index from virtual path to source file.

| Mod path | Virtual path |
|-|-|
| `assets/data/<p>` | `data/<p>` |
| `assets/data3/<p>` | `data3/<p>` |
| `assets/data5/<p>` | `data5/<p>` |
| `maps/map_<name>/<f>` (or a manifest `dir`) | `custom/map_<mod_id>__<name>/<f>` |
| `music/<name>.ogg` | `custom/<mod_id>__<name>.ogg` |
| `sky/<name>/<f>` | `custom/sky/<mod_id>__<name>/<f>` |
| `mapskin/<f>` | `data/custom/mapskin/<f>` |
| `scripts/<p>.luau`, `gamedata/<p>.gd`, `ui/<p>.png`, `ui/<p>.txt` | Loader only. The game cannot see these files. |

`@music/<name>` and `@sky/<name>` in a manifest resolve to the namespaced names in this table. For music the game tries `data5/bgm/<name>.ogg` in the archive and on disk before `custom/<name>.ogg`.

## Resolution order

Check generated content first (`nxep.script` and generated floors). For an indexed path `P`, try each source in order.

1. The active campaign's mod, if it supplies `P`.
2. Other enabled mods, highest load order first.
3. The game's original reader. For normal PNG loads the game checks the archive first and tries a loose file on a miss.

The loader never parses or inflates game archives. It cannot replace a whole archive. Requests for `data*.dat` never resolve to a mod.

## Path rules

Check paths found during scans, manifest paths, `assets.read_text` and `require` arguments, and names used in paths, including map, music and sky names.

Reject the following paths. The index logs rejected files.

- Empty paths, trailing separators or more than 240 bytes after normalisation.
- Components equal to `..` or `.`, or ending in a dot or space.
- Leading `/` or `\`, drive letters, UNC or device paths (`\\`, `\\?\`, `\\.\`).
- Any `:`, including alternate data streams such as `file::$DATA`.
- NUL, controls (0x01 to 0x1F and 0x7F), bytes outside printable ASCII or any of `<>"|?*`.
- An 8.3 short-name pattern (`~` followed by a digit).
- Device names before the first dot, ignoring case and trailing spaces. These are `con`, `prn`, `aux`, `nul`, `com0` to `com9`, `lpt0` to `lpt9`, `conin$` and `conout$`.
- For files, an empty stem or an extension outside the [allowlist](#extension-allowlist).

Check components before folding either separator to `/`. Each mod tree allows 16 levels, 10,000 files and 10,000 directories.

## Opening files

- The loader resolves each mod's root folder once at start-up, through a handle, to its final path.
- Files are opened read-only, sharing read only, without following reparse points (`FILE_FLAG_OPEN_REPARSE_POINT`).
- After opening, the loader rejects the handle if it is not a regular file, if it is a reparse point, if it has more than one hard link, or if its final path does not start with the mod root's final path plus a separator.
- The files below `modsaves/` may have more than one hard link, because backups are made that way (`cp -al`). The loader reads them as they are. Before it or the game writes into one, the loader puts a copy in its place, so the backup keeps the old content. `make test-loader-links` tests it.
- From then on the loader uses the handle, never the path. It reads the whole file into one buffer, checks it, and closes the handle.
- Directory walking skips reparse points and does not descend into them.
- For game opens through `save.path`, check the original 240-byte limit too. Allow any extension and substitute `_` for bytes above 0x7F during validation. Unsafe names and paths into `mods/`, `modsaves/` or `online/` count as missing. Log the first 20 refusals. Maps can supply such names even though the game itself does not. The loader opens mod files separately.
- Under Wine, Unix symlinks to files inside a mod folder show no reparse point and no other final path. The loader therefore also resolves the Unix path and refuses the file when it differs (see [VFS implementation](https://github.com/AtmospheresDream/Nextural/blob/main/src/vfs/README.md)). `make test-wine` and `make test-loader-links` test it.

## Extension allowlist

`png`, `ogg`, `wav`, `mdx4`, `xskb`, `xska`, `xms`, `xfnt`, `script`, `surf`, `zone`, `mdv4`, `pbin`, `nxr`, `luau`, `gd`, `txt`.

Extensions are matched after folding to lower case.

Exported map folders also hold files that only the game's own map editor and its light generator read: `xtmap`, `xca` and `xcm`. The loader skips them without a log line or a warning. The game never asks for them, and they are never served.

Warn in the menu and log once per folder for misplaced files. Outside the read folders, ignore `.txt`, top-level PNGs, hidden folders and `save/`. WAV belongs in `assets/data3/`, Ogg in `assets/data5/` and other archive members in `assets/data/`. WAV and Ogg in map folders also trigger this warning.

## Size caps

- Allow 128 MiB per file and 1 GiB per mod. At indexing, a size violation disables the mod. So do reported escapes, hard links, reparse points and dot components. Rebuild the index without it.
- Compare size with the index before reading. Reject a short read or extra byte at the end.
- Skip damaged game assets until restart. Track the indexed file so `Wall`, `wall` and `WALL` share the result. Skip pictures and sounds that exceed the map budget until the next map.

## Content checks

Check each buffer by extension before the game receives it. Start-up checks have a default budget of 3 s. Defer unfinished checks until use. Log failures and try the next source. Failures caught at start-up also give a menu warning.

| Extension | Check |
|-|-|
| `png` | Require the PNG signature and a 13-byte `IHDR` first. Each dimension is 1 to 8,192. Width × height × 4 must fit 256 MiB. Allow at most 8 bits per channel because the game displays 16-bit images as white. All chunks must fit. The compressed stream must be complete and produce exactly the required bytes. [Block limits](limits.md) prevent thousands of empty blocks delaying the game for minutes. The image decoder receives only PNG. |
| `ogg` | One Vorbis stream starting with `OggS`. Require identification, comment and setup packets, 1 or 2 channels, 8,000 to 192,000 Hz and at most 256 MiB of decoded 16-bit samples. Check every setup code table for completeness, every index against its table and every range against the block size. Read each audio packet's mode and volume curve because the game trusts these values. |
| `wav` | Require `RIFF` … `WAVE`, bounded chunks, `fmt` and `data`. Accept plain PCM or extensible PCM with equal valid and stored bits. Allow 1 or 2 channels, 8, 16 or 24 bits and 8,000 to 192,000 Hz. |
| `mdv4` | The `mdx4vec` tag with its NUL. Every mesh name ends inside its 32 bytes. Each mesh has ordered, finite bounds within ±65,536, every triangle index below its vertex count and every vertex inside the bounds. The last mesh ends exactly at the end of the file. Totals stay within the caps in limits.md, including the collision grid the game builds from the bounds. Texture coordinates are not checked, because stock files hold non-finite ones that the game never uses. |
| `map.nxr` | Optional room reflections and [directional light](#directional-light). Eight-byte header with `NXR3`, `NXR2` or `NXR1`, quality (1 Old style, 2 Normal, 3 High), group count and two zero bytes. Old style has no groups. Each group holds roughness (0–100), a zero byte, a little-endian nonzero 16-bit triangle count, then in `NXR2` and `NXR3` the room minimum, maximum and capture point (three XYZ triples of little-endian finite floats within ±65,536, point strictly inside the box). All versions continue with six RGBA cube faces in OpenGL order (16×16 Normal or 32×32 High), then its triangles. Each triangle has nine little-endian finite floats for positions, strength (1–100), transparency flag (0 or 1) and two zero bytes. Only `NXR3` follows the groups with grids. See limits.md for totals. Reject trailing bytes. |
| `pbin` | The `vecpath3` (64 bytes per frame) or `vecpath` (28 bytes per frame) tag with its NUL. Every path name ends inside its 32 bytes. Each path has 1-4,096 frames with a finite position within ±65,536 and a finite rotation. The last path ends exactly at the end of the file. |
| `xskb` | Tag, exact length for the bone and vertex counts, and every unused header byte zero. 1–256 bones, each with its parent earlier in the file and a depth one more than its parent's (0 for a bone without one). 1–4,095 vertices, each tied to 1–4 bones that exist, with weights of 0–1.01 that add up to 1 within 0.01. Every number is finite, positions stay within ±32,768 and rotations have unit length within 1%. Table entries a vertex does not use are not checked, because stock files leave junk there. |
| `xska` | Tag, exact length for the bone and frame counts, and every unused header byte zero. 1–256 bones, 1–4,096 frames and at most 65,536 poses in all. Every number is finite, positions stay within ±32,768 and rotations have unit length within 1%. |
| `mdx4` | Exact length for the triangle and vertex counts, with separate limits for the world and other meshes in limits.md. Every triangle index is below the vertex count and every position is finite and within ±65,536. A level's `map.mdx4` must also have ordered bounds that hold every vertex. The game sorts its triangles into columns of 128 units, so the columns under each triangle's box, added up over all triangles, stay within the cap in limits.md: 2,000 triangles across the whole coordinate range took 3.6 GB. Other models are not held to that, because 86 stock ones do not meet it and the game draws them. |
| `surf`, `zone`, `xfnt`, `xms` | UTF-8 XML with optional BOM and whitespace before `<`. Reject NUL, `<!DOCTYPE` and `<!ENTITY`. Require one root, at most 64 levels, 128 attributes per element and 1,000,000 elements. An `xfnt` file must also have the shape of the game's own fonts: one `xfont` element with `image`, `w`, `h`, `size`, `ascent`, `descent` and `linegap`, holding `char` elements with `c`, `x`, `y`, `w`, `h`, `ox`, `oy` and `addx`. `c` is 0-255, because the font table has 256 entries. The picture size is 1-8,192 and every other number is within ±8,192. |
| `surf` | As XML above. Reject any attribute with a `..` path component. In every row, `start` and `num` are plain decimal digits or absent, the range ends within the triangle cap of `mdx4`, and no two ranges share a triangle. The game stops at the last triangle of the mesh by itself, but it reads before the first one, and it does the collision work again for every row. All stock maps cover their mesh once. |
| `script` | Text checks below, then the command filter. |
| `txt`, `gd`, `luau` | Valid UTF-8, no NUL. Limit `.gd` to 256 KiB. |

Use 64-bit or checked arithmetic for counts and strides. Keep the per-format audit.

**Map memory**

The game is a 32-bit program. It keeps decoded pictures and 16-bit samples, sometimes once per spelling. Charge the larger of file size and decoded size. Reading a large file again under another spelling also costs time. Refuse anything over budget as missing and name it in `loader.log`.

- Pictures share 1 GiB per map. Check dimensions before unpacking at request time. Four 8,192 × 8,192 pictures fill the budget. On Intel graphics in Foehn, earlier measurements including driver memory were about 4 GB and briefly 5 GB.
- Sounds under `data3/sound` share 512 MiB. Charges outside `data3/sound_dyn/` carry over to the next map.

## Script command filter

All script text from a mod passes this filter before it reaches the game's script interpreter. That includes mod `.script` files under any path (map mover scripts, animation scripts, talk scripts, tile data, overrides of base scripts) and the text the loader generates for campaigns.

Reject a script over 1 MiB or 20,000 lines, or a line over 512 bytes. Allow printable ASCII, tab, CR and LF only. Reject nested or unpaired `func` and `endfunc` markers.

Split at LF and every `;`, even in quotes or comments, as the game does. CR counts as whitespace. Replace statements starting with `#` or `//` with an empty line. Elsewhere, close every `"` in the same statement. Emit `rem` without arguments.

Allow up to eight non-empty tokens including the command. A quoted token must end at whitespace or statement end. Reject backslashes, CR or quotes inside token values. Match unquoted commands without regard to case.

`ADDCUSTOMEP`, `ADDMAP`, `SETMAPBGM`, `SETMAPSKY`, `SETMAPSUN`, `SETMSKIN`, `func`, `endfunc`, `SETANIM`, `SETMUZZLEID`, `SETMUZZLE2ID`, `SETMUZZLE3ID`, `SETRIBID`, `SETGUNID`, `SETGUN2ID`, `SETBODYFRAME`, `IMAGE`, `CHUT`, `APP`, `ADDTILE`, `RENTILE`, `TSCROLL`, `SETMANENTRY`, `ADDMANSTR`, `rem`.

- Drop unlisted or malformed statements. During start-up checks, log each removal. This includes every console command, every command that writes files, exits, restarts, saves, records, dumps, changes the screen or window, runs another script, gives cheats, deletes enemies or resets Steam data.
- Blank lines stay. The filter hands the game a new buffer with the removed lines left out.
- Map names in `ADDCUSTOMEP`, `ADDMAP`, `SETMAPBGM`, `SETMAPSKY` and `SETMAPSUN` from mod files must be the mod's own namespaced maps or `ending`. Other names remove the statement. See [campaign command arguments](https://github.com/AtmospheresDream/Nextural/blob/main/src/content/README.md).
- `func` and `endfunc` are written out in lower case, because the game looks for exactly that spelling.
- Adding a command to the allowlist needs a behaviour review of that command and a note in this file.

### Mover scripts

A file named `mover.script` follows stricter rules. The game reads one function from it, `setMover`, and runs it twice for each map load.

- At most one block, `func "setMover"` to `endfunc`. Anything else that opens or closes a block rejects the file.
- Apart from blanks, comments and `rem`, allow only `SETMSKIN <mesh> <skin> <slot> <first triangle> <triangle count>` inside the block. Other statements are removed and logged.
- Use 1 to 31 bytes for mesh names and 1 to 64 for skin names. Both allow `A-Z a-z 0-9 _ -`. Neither may contain lower-case `func`. Each number takes up to nine unquoted decimal digits. The slot is below 32.
- When the game asks for the script, the loader fetches the `moverData.mdv4` the game will use for the same folder, from a mod or from the game's archives. It removes every line that names a mesh missing from that file, reaches past the mesh's triangles or skips a slot. The log gives the count. Without mesh data no line survives.
- A mod may supply only the mesh file. The game's own mover script is then checked against it in the same way.

### Rows of `map.zone`

To skip a dangerous row without losing the level, replace each byte of its `spec` and `type` with `_` in the copy sent to the game. Log the count and reason. `nextural-check` reports individual lines. Compare types without regard to case.

- Skip any row with a `..` path component in an attribute.
- For types containing `zonedebris`, require decimal digits in `value` (missing means zero). Skip a row if it would take the running total above 1,000.

- **`conveyor`** needs an exact mesh name without `&`. The game reads through a null pointer without a mesh. The loader looks the name up in the `moverData.mdv4` that the game will use for the folder, as it does for a mover script. Every other mover type starts without a mesh.
- Above 1,024 `vis` rows skip them all. At 513–1,024 require finite, ordered, positive boxes inside the world with no overlapping volume and at most 15 face neighbours per box. Skip them all if this fails. The earlier test of 1,000 overlapping boxes took 36 seconds. The disjoint test is in [Large maps](../editor/large-maps.md).
- For types containing **`sandbox`**, sum box areas up to 16,384 × 16,384 square units. The coordinates `x0`, `x1`, `z0` and `z1` must be finite and within ±65,536. A box that goes over is left out. A side counts as at least 512 units, because the game works along the whole length of a box without width too. One of 40,000 × 40,000 took 29 seconds, and larger ones ended the game.

### Skeletons and animations

A model uses `name.xskb` for bones and `name_anim.xska` for animation. Extra animation bones make the game read past the skeleton. When serving either mod file, compare the effective pair, including archive counterparts. If the animation has more bones, treat both mod files as missing and fall back to the game. `nextural-check` sees only pairs within one mod.

## Request tracing

With `trace_vfs = 1` in `mods/active.txt`, the loader records the first result per path for each of `fs.open_read`, `fs.exists` and direct read-mode `save.path` image opens under `data/`. The three hooks share a budget of 2,000 distinct paths per launch. VFS paths use their normalised spelling for deduplication. The general loader log size limit still applies.

A trace identifies the mod that actually supplied the checked bytes, the generated episode script, a game archive hit, a loose file, or a miss. An archive read miss can be followed by a successful loose image open. The loader's own conflict probes are excluded. The first main-menu frame refreshes `conflicts.log` against the game's original existence check. A base member is listed even if the game never requests it during play.

## Hook contract

See [hook points](hook-points.md) for the game interface.

- **Preferred.** Intercept `fs.open_read` and return a whole-file buffer.
- **Fallback.** If a build lacks a common reader, it needs separate buffer hooks for models, images, sounds, music, scripts and map files.

For buffers the game frees, `nx_game_buffer` uses the game’s `crt.malloc`. Append a zero byte and exclude it from the returned size.

## Directional light

Only Normal and High can use `NXR3`. After the last group, read a little-endian unsigned 32-bit count of 0 to 512 grids. Each grid contains its header, then its sources, then its samples. All floats are finite, little-endian and 32 bits wide.

- The 28-byte header gives the minimum and maximum XYZ triples in map units, then four unsigned bytes for the X, Y and Z counts and the number of sources. Each minimum must be below its maximum. Positions stay within ±65,536. Each axis has 1 to 128 cells. There are 0 to 32 sources per grid and at most 65,536 cells in the file.
- Each source uses eleven floats followed by four bytes. Read the XYZ position, half-width, RGB colour, XYZ normal and half-height. Both half sizes must be positive and at most 8,192. Colour components lie in [0, 1]. A normal has length 0.99 to 1.01 or is exactly zero for an omnidirectional light. The bytes give softness (0–255), a zero-based shape index and two zeros.
- Each cell holds twelve linear RGB triples of unsigned bytes, followed by a little-endian unsigned 32-bit visibility mask. Bit zero refers to the first source. Bits beyond the source count must be clear. A component of 255 means 1. Cells are centred at the minimum plus `(index + 0.5) × size / count` on each axis. Store X fastest, then Y, then Z.

After the grids, read a little-endian unsigned 32-bit count of 0 to 256 shared shapes. Every shape index must be below this count. The file ends with exactly 16,384 bytes per shape. Each shape occupies 32 rows of 128 RGBA pixels, four 32×32 pictures side by side from sharpest to softest. Each channel uses one byte. Alpha must be 255 throughout. Each picture needs a black border one pixel wide on all four sides.

With A = 0.5257311 and B = 0.8506508, the triples follow this order of directions.

```text
(0, A, B)   (0, A,-B)   (0,-A, B)   (0,-A,-B)
(A, B, 0)   (A,-B, 0)   (-A, B, 0)  (-A,-B, 0)
(B, 0, A)   (B, 0,-A)   (-B, 0, A)  (-B, 0,-A)
```
