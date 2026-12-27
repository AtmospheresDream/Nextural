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
| `mapskin/<f>` | `data/custom/mapskin/<f>` |
| `scripts/<p>.luau`, `gamedata/<p>.gd`, `ui/<p>.png`, `ui/<p>.txt` | not in the game's view; read only by the loader |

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
- The files below `modsaves/` may have more than one hard link, because backups are made that way (`cp -al`). The loader reads them as they are. Before it or the game writes into one, the loader puts a copy in its place, so the backup keeps the old content. `make test-loader-links` tests it.
- From then on the loader uses the handle, never the path. It reads the whole file into one buffer, checks it, and closes the handle.
- Directory walking skips reparse points and does not descend into them.
- The game's own opens of loose files (`save.path`) follow the same path rules, apart from the extension and with other bytes above 0x7F allowed. A name that breaks them, or that leads into `mods/`, `modsaves/` or `online/`, counts as a missing file. The game itself never asks for such a name; it can only come from a map. The loader reads the files of mods with its own functions.
- Under Wine, Unix symlinks to files inside a mod folder show no reparse point and no other final path. The loader therefore also resolves the Unix path and refuses the file when it differs (src/vfs/README.md). `make test-wine` and `make test-loader-links` test it.

## Extension allowlist

`png`, `ogg`, `wav`, `mdx4`, `xskb`, `xska`, `xms`, `xfnt`, `script`, `surf`, `zone`, `mdv4`, `pbin`, `luau`, `gd`, `txt`.

Extensions are matched after folding to lower case.

Exported map folders also hold files that only the game's own map editor and its light generator read: `xtmap`, `xca` and `xcm`. The loader skips them without a log line or a warning. The game never asks for them, and they are never served.

A file with an allowed extension that lies in a folder the loader does not read, or under `assets/` in an archive that never holds that kind of file, gives one log line per folder and a menu warning.

## Size caps

- 128 MiB per file. 1 GiB per mod in total. Files over the cap are rejected when indexed.
- A file's size is checked again after reading, against the size seen at index time. A change rejects the file.
- A file that turns out to be damaged while the game runs is left out until the next start. The loader remembers the file, not the name it was asked for: the game asks for `Wall`, `wall` and `WALL` separately, and all three are the same file. A picture or a sound that has no room left in this map is left out in the same way until the next map.

## Content checks

Before any bytes reach the game, the loader checks the buffer by extension. A failed check rejects the file: the request falls through to the next source in the resolution order, and the mod gets a log line and a menu warning.

| Extension | Check |
|-|-|
| `png` | PNG signature; first chunk `IHDR` of length 13; width and height 1-8,192; width × height × 4 at most 256 MiB; at most 8 bits per channel, because the game shows 16 as white; chunk lengths stay inside the file; the compressed data is whole, unpacks to exactly the bytes the picture needs and has no more blocks than such a picture can use, because thousands of empty blocks hold up the game for minutes. Only PNG is accepted, so the game's image decoder never sees another format from a mod. The game is a 32-bit program and keeps the unpacked pictures of a map, so the pictures that mods bring to one map may take 1 GiB unpacked. A picture whose file is larger than that counts with the size of the file, because reading it again under another spelling takes that long. A picture beyond the limit is not served, as if it were missing, and `loader.log` names it. Its header says how large it is, so it is refused before it is unpacked. Four pictures of 8,192 × 8,192 fill the limit; in Foehn on Intel graphics the game then takes about 4 GB with everything the driver keeps, and 5 GB for a moment. |
| `ogg` | One Vorbis stream that starts with `OggS`; identification, comment and setup packet present; 1-2 channels; sample rate 8,000-192,000; at most 256 MiB of 16-bit samples when decoded. The setup packet is read in full: every code table is complete, every index names a table that exists, and every range fits the block size. In every audio packet the mode and the volume curve are read too, because the game's decoder trusts all of these. |
| `wav` | `RIFF` … `WAVE`; every chunk size inside the file; `fmt` chunk present with PCM (plain, or the extensible header naming PCM with as many valid bits as stored bits), 1-2 channels, 8, 16 or 24 bits, rate 8,000-192,000; `data` chunk present. The game keeps every sound of a map as 16-bit samples, once for each spelling of its name that the map uses. So the sounds that mods bring to one map may take 512 MiB. A sound beyond that is not served, as if it were missing, and `loader.log` names it. |
| `mdv4` | The `mdx4vec` tag with its NUL. Every mesh name ends inside its 32 bytes. Each mesh has ordered, finite bounds within ±65,536, every triangle index below its vertex count and every vertex inside the bounds. The last mesh ends exactly at the end of the file. Totals stay within the caps in limits.md, including the collision grid the game builds from the bounds. Texture coordinates are not checked, because stock files hold non-finite ones that the game never uses. |
| `pbin` | The `vecpath3` (64 bytes per frame) or `vecpath` (28 bytes per frame) tag with its NUL. Every path name ends inside its 32 bytes. Each path has 1-4,096 frames with a finite position within ±65,536 and a finite rotation. The last path ends exactly at the end of the file. |
| `xskb` | Tag, exact length for the bone and vertex counts, and every unused header byte zero. 1–256 bones, each with its parent earlier in the file and a depth one more than its parent's (0 for a bone without one). 1–4,095 vertices, each tied to 1–4 bones that exist, with weights of 0–1.01 that add up to 1 within 0.01. Every number is finite, positions stay within ±32,768 and rotations have unit length within 1%. Table entries a vertex does not use are not checked, because stock files leave junk there. |
| `xska` | Tag, exact length for the bone and frame counts, and every unused header byte zero. 1–256 bones, 1–4,096 frames and at most 65,536 poses in all. Every number is finite, positions stay within ±32,768 and rotations have unit length within 1%. |
| `mdx4` | Exact length for the triangle and vertex counts, which stay within the mover totals in limits.md. Every triangle index is below the vertex count and every position is finite and within ±65,536. A level's `map.mdx4` must also have ordered bounds that hold every vertex. The game sorts its triangles into columns of 128 units, so the columns under each triangle's box, added up over all triangles, stay within the cap in limits.md: 2,000 triangles across the whole coordinate range took 3.6 GB. Other models are not held to that, because 86 stock ones do not meet it and the game draws them. |
| `surf`, `zone`, `xfnt`, `xms` | Text XML: optional BOM and whitespace, then `<`; no NUL; nesting at most 64 deep; at most 1,000,000 elements; no `<!DOCTYPE` or `<!ENTITY`. An `xfnt` file must also have the shape of the game's own fonts: one `xfont` element with `image`, `w`, `h`, `size`, `ascent`, `descent` and `linegap`, holding `char` elements with `c`, `x`, `y`, `w`, `h`, `ox`, `oy` and `addx`. `c` is 0-255, because the font table has 256 entries. The picture size is 1-8,192 and every other number is within ±8,192. |
| `surf` | As XML above. In every row, `start` and `num` are plain decimal digits or absent, the range ends within the triangle cap of `mdx4`, and no two ranges share a triangle. The game stops at the last triangle of the mesh by itself, but it reads before the first one, and it does the collision work again for every row. All stock maps cover their mesh once. |
| `script` | Text checks below, then the command filter. |
| `txt`, `gd`, `luau` | Valid UTF-8, no NUL. |

The audit refines these checks per format. Count × stride arithmetic is done in 64 bits.

## Script command filter

All script text from a mod passes this filter before it reaches the game's script interpreter. That includes mod `.script` files under any path (map mover scripts, animation scripts, talk scripts, tile data, overrides of base scripts) and the text the loader generates for campaigns.

Text checks first:

- at most 1 MiB and 20,000 lines; lines at most 512 bytes;
- printable ASCII, tab, CR and LF only;
- every `"` closed in the same statement;
- `func` blocks do not nest and every `func` has an `endfunc`.

The game ends a statement at a line break and at every `;`, even inside quotes. The filter splits at the same places, so each statement is checked on its own. A statement that starts with `#` or `//` is a comment. The filter hands the game an empty line in its place.

Then each statement is split into tokens. The first token is compared, case-insensitively, against this allowlist:

`ADDCUSTOMEP`, `ADDMAP`, `SETMAPBGM`, `SETMAPSKY`, `SETMAPSUN`, `SETMSKIN`, `func`, `endfunc`, `SETANIM`, `SETMUZZLEID`, `SETMUZZLE2ID`, `SETMUZZLE3ID`, `SETRIBID`, `SETGUNID`, `SETGUN2ID`, `SETBODYFRAME`, `IMAGE`, `CHUT`, `APP`, `ADDTILE`, `RENTILE`, `TSCROLL`, `SETMANENTRY`, `ADDMANSTR`, `rem`.

- A line whose command is not on the list is removed and logged. This includes every console command, every command that writes files, exits, restarts, saves, records, dumps, changes the screen or window, runs another script, gives cheats, deletes enemies or resets Steam data.
- Blank lines stay. The filter hands the game a new buffer with the removed lines left out.
- Map names in `ADDCUSTOMEP`, `ADDMAP`, `SETMAPBGM`, `SETMAPSKY` and `SETMAPSUN` from mod files must be the mod's own namespaced maps or `ending`. Other names remove the line.
- `func` and `endfunc` are written out in lower case, because the game looks for exactly that spelling.
- Adding a command to the allowlist needs a behaviour review of that command and a note in this file.

### Mover scripts

A file named `mover.script` follows stricter rules. The game reads one function from it, `setMover`, and runs it twice for each map load.

- At most one block, `func "setMover"` to `endfunc`. Anything else that opens or closes a block rejects the file.
- Only `SETMSKIN <mesh> <skin> <slot> <first triangle> <triangle count>` inside the block. Other statements are removed and logged.
- The mesh name has 1-31 bytes and the skin name 1-64 bytes of `A-Z a-z 0-9 _ -`. Neither contains `func`. The three numbers are plain decimal digits. The slot is below 32.
- When the game asks for the script, the loader fetches the `moverData.mdv4` the game will use for the same folder, from a mod or from the game's archives. It removes every line that names a mesh missing from that file, reaches past the mesh's triangles or skips a slot. The log gives the count. Without mesh data no line survives.
- A mod may supply only the mesh file. The game's own mover script is then checked against it in the same way.

### Rows of `map.zone`

Some rows of a level's `map.zone` stop the game. When the game asks for the file, the loader hands it a copy in which such a row has `_` in place of every letter of its `spec` and `type`, so the game skips it. The rest of the level plays. The log gives the count and a reason, and `nextural-check` names each line.

- **`conveyor`** needs its mesh: the game reads through a null pointer without one. The loader looks the name up in the `moverData.mdv4` that the game will use for the folder, as it does for a mover script. Every other mover type starts without a mesh.
- **`vis`**: at most 512 rows. The time to link them grows with the third power of their number where they overlap: 1,000 took 36 seconds and 4,000 did not end. Stock maps have at most 292. With more, all of them are left out, and the game draws the whole level.
- **`sandbox`**: the boxes together cover at most 16,384 × 16,384 units, and `x0`, `x1`, `z0` and `z1` are finite and within ±65,536. A box that goes over is left out. A side counts as at least 512 units, because the game works along the whole length of a box without width too. One of 40,000 × 40,000 took 29 seconds, and larger ones ended the game.

### Skeletons and animations

A model `name` has its bones in `name.xskb` and moves them with `name_anim.xska`. An animation with more bones than the skeleton makes the game read past the skeleton. When the game asks for either file and a mod brings one of them, the loader compares the two that the game would get, from mods or from the game's archives. If the animation has more bones, both files of the mods count as missing and the game falls back to its own. `nextural-check` compares the two files of one mod. It cannot see the game's own.

## Request tracing

With `trace_vfs = 1` in `mods/active.txt`, the loader records the first result per path for each of `fs.open_read`, `fs.exists` and direct read-mode `save.path` image opens under `data/`. The three hooks share a budget of 2,000 distinct paths per launch. VFS paths use their normalised spelling for deduplication. The general loader log size limit still applies.

A trace identifies the mod that actually supplied the checked bytes, the generated episode script, a game archive hit, a loose file, or a miss. An archive read miss can be followed by a successful loose image open. The loader's own conflict probes are excluded. The first main-menu frame refreshes `conflicts.log` against the game's original existence check. A base member is listed even if the game never requests it during play.

## Hook contract

The VFS needs one of these in the game (hook-points.md):

- **Preferred:** a single file-open-and-read choke point that all asset loads pass through, which the loader can answer with a whole-file buffer.
- **Fallback:** the per-type loaders (models, images, sounds, music, scripts, map files), each answered with a buffer.

If the game frees the buffer it receives, the loader allocates it with the game's own allocator, never its own.
