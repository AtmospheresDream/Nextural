# Content checks and script filter

Call `nx_content_check` before passing a mod file to the game. It checks [VFS formats](../../docs/spec/vfs.md) against the [limits](../../docs/spec/limits.md). It inspects compressed data without rendering images or playing audio. Model checks cover structure. Gameplay data has a separate parser. Keep the pre-release parser audit.

## API

Include `nx_content.h` and link the `nxparse` static library. The implementation lives in [rust/src/content/](../../rust/src/content/). Only `ffi.rs` handles raw C pointers, callbacks and ownership of the returned allocation.

- `nx_content_check(path, path_len, data, len, mod_id, script, log, ctx)` validates the counted virtual path through the safe Rust VFS normaliser with the file flag, then dispatches by folded extension. It returns a specific `nx_content_err`. `nx_content_strerror` gives a static human-readable reason. The caller keeps the input buffers valid and immutable through the call, including during log callbacks.
- `nx_content_time_left(us)` limits the time of the checks that follow. A picture or a sound that takes longer gets `NX_CONTENT_E_LATE`, which says nothing about the file. `UINT64_MAX` ends the limit. The loader sets it only for the check at the start of the game, before other threads run.
- For non-script files, `script`, `mod_id` and `log` may be null. On success the caller can use the original checked buffer.
- For `.script`, the caller must provide the owning mod's NUL-terminated manifest ID and a fresh output structure. On success, only the new `script->data` (with counted `script->len` and an extra NUL) may be passed to the game. Never forward the original script buffer. A rejection leaves the output empty. Free the output through `nx_content_script_free` before reusing its structure. If the game owns the result, copy into its allocator as required by the VFS contract.
- `nx_content_filter` performs exactly the same two-pass filter for in-memory generated scripts. Campaign registration should call it with the owner of each generated line or same-owner batch, preserving registration phase and load order.
- `nx_content_mover` checks a mover script against the bytes of the mesh file the game will load with it. Pass no mesh bytes when there is no such file, and every `SETMSKIN` line is dropped. `nx_content_check` applies the same rules without the mesh comparison.
- The optional log callback receives one 1-based physical line number and fixed reason per removed statement, in order. Format each invocation as one log entry (for example, path, line and `nx_content_strerror(reason)`). No user-controlled line text is logged. Fatal whole-buffer errors return a reason instead of emitting partial output or per-line logs.

## Structural checks

Every buffer is capped at 128 MiB before inspection. Parsers consume checked slices and use checked arithmetic for declared sizes. XML uses a fixed 64-element stack. The script filter makes two bounded passes and allocates at most 1 MiB + 2 bytes.

| Extension | Behaviour |
|-|-|
| png | Signature, exact initial IHDR, dimensions and RGBA-size cap, permitted bit depth/colour combinations, compression/filter/interlace fields, chunk framing, palette bounds, consecutive IDAT, terminal IEND. The compressed stream passes through `inflate.rs` without storing the output. It checks blocks and code sets, rejects references before the start and requires the stream to end within the data. Output length must match dimensions, format and interlacing. Building the code tables of a block takes as long as unpacking a few hundred bytes, so there may be one block with tables for every 120 bytes, and 64 more. zlib never writes more, not even with its smallest buffer of 127 symbols. |
| ogg | Every page framed by its lacing table and body, Vorbis identification packet, 1–2 channels and specified rate range, consistent serial/sequence and continuation, final EOS. `vorbis.rs` checks all three headers for complete codebook trees, table sizes that the packet really holds, books, floors, residues, mappings and modes in range for the block sizes. It reads each audio packet through its floor curves. The mode exists, each height is below the floor's range, no point lies past the half block. Page positions rise by no more than the samples of their packets. `vorbis.rs` allows at most 256 MiB of 16-bit samples. |
| wav | Exact RIFF size, WAVE, bounded even-padded chunks, PCM `fmt` (16 bytes, 18 with zero extension or 40 for extensible PCM with a 22-byte extension, matching valid bits and PCM GUID), consistent audio rate, channels, bits, block alignment, byte rate, data present and frame-aligned. |
| mdv4 | Tag, terminated names, per-mesh counts, ordered bounds, index range, vertices inside the bounds, collision-grid budget, exact end of file. |
| pbin | Tag for either frame layout, terminated names, 1–4,096 frames per path, finite transforms, exact end of file. |
| map.nxr | Bounded cube pictures, triangles and directional light grids. See docs/spec/vfs.md. |
| surf, zone, xfnt, xms | UTF-8, XML structure, balanced named tags, quoted attributes, one root, optional BOM, limited XML declaration, comments and CDATA, depth 64 and 1,000,000 elements. `xfnt` also requires the game font layout and character indices 0–255. |
| surf | `start` and `num` in plain digits. No surface past the triangle cap. No shared triangles or names with a component `..` (`map.rs`). |
| txt, gd, luau | Strict UTF-8, no NUL. `gd` also limited to 256 KiB. Format-specific gameplay and Luau parsing remain separate. |
| mdx4 | Exact length, index range, finite positions. `map.mdx4` also needs ordered bounds that hold every vertex, and its triangles stay within the collision work budget. |
| xskb | Tag, exact length, parents before children, bone numbers and weights of each skin vertex, finite numbers, unit rotations. |
| xska | Tag, exact length, pose budget, finite numbers, unit rotations. |

- PNG skips checksums and row filter bytes. The PNG checker verifies the length first because the game's decoder reads zeros past damaged compressed data and can unpack them indefinitely.
- Ogg skips page checksums and audio residue. The game trusts the setup packet. A damaged packet once redirected execution to an address from the file. The Ogg checker requires one logical Vorbis stream, a separate initial identification packet and an EOS page. Code trees must be complete or contain one entry of length 1.
- `vorbis.rs` refuses floor type 0, floor multiplier 3 and stereo residue type 2 without coupling. No known encoder writes them. The game lacks storage for a silent channel beside a sounding one in that residue.
- XML accepts ASCII markup names, five predefined entity references, up to 128 distinct attributes per element and XML 1.0 in UTF-8. `xml.rs` rejects numeric references, arbitrary processing instructions, other encodings and illegal XML control bytes. It rejects DTD and entity declaration markers even in comments. These checks err on the side of caution where parser behaviour is unclear.

## Script grammar

The filter rejects the whole script for any of these errors.

- More than 1 MiB, 20,000 physical lines or 512 bytes per line excluding LF or CRLF.
- Bytes outside printable ASCII, tab, CR and LF. This excludes NUL and the UTF-8 BOM.
- An open quote at the end of a non-comment statement.
- Unmatched or nested function markers, or a `func` or `endfunc` that fails tokenisation. This keeps the emitted markers paired.

Physical lines split on LF and statements on `;`, inside quotes too, as in the game. Log entries carry the physical line number. A statement that begins with `#` or `//` is a comment and becomes an empty line. A CR that is not part of a CRLF terminator is treated as token whitespace, so `\r\r\n` endings and a trailing lone CR are accepted, while CR-only line endings join into one physical line that is then filtered as such. A CR inside a quoted token removes the statement, so no CR ever reaches the output.

Accepted statements use ASCII spaces, tabs or CRs between at most eight non-empty tokens, without escapes or concatenated quoted/unquoted tokens. A statement that fails tokenisation is removed. Output normalises command casing and whitespace, LF-terminates retained lines and preserves blank lines. `rem` is emitted without its original payload. The five campaign commands have fixed argument types and counts:

| Command | Accepted arguments |
|-|-|
| ADDCUSTOMEP | Quoted title (1–48 bytes), quoted map |
| ADDMAP | Bare map |
| SETMAPBGM | Bare map, quoted music name |
| SETMAPSKY | Bare map, quoted sky name, optional literal `plane` |
| SETMAPSUN | Bare map, four finite signed decimal numbers fitting a float. At most 64 bytes each. No exponent notation (campaign generation writes fixed decimal) |
| rem | Original payload discarded |

Map arguments must be exactly `ending` or the owning mod ID, `__` and a valid local name, excluding reserved `ending`. Music and sky names must be base names matching the manifest's lower-case character grammar and 32-byte cap, or namespaced resources belonging to the owner. The resource part has the same 32-byte cap, starts with a letter or digit and excludes `__`. All these arguments also pass the shared VFS path validator. A namespaced music or sky name is recognised by the owner's exact prefix before any `__` scan, so mod IDs ending in `_` (for example `demo_` with `demo___track`) work. The title follows the manifest grammar: 1–48 bytes of printable ASCII (0x20–0x7E) without `"` or `\`. Tab is refused.

The remaining allowlisted commands (`SETMSKIN`, `SETANIM`, `SETMUZZLEID`, `SETMUZZLE2ID`, `SETMUZZLE3ID`, `SETRIBID`, `SETGUNID`, `SETGUN2ID`, `SETBODYFRAME`, `IMAGE`, `CHUT`, `APP`, `ADDTILE`, `RENTILE`, `TSCROLL`, `SETMANENTRY`, `ADDMANSTR`, `func` and `endfunc`) have no argument contract in the spec. Outside mover scripts these commands accept any arguments that tokenise. Map namespaces apply only to the five campaign commands. The filter emits function markers in lower case because the game recognises only that spelling. It filters every statement inside a block as at top level, including blank lines. It removes and logs unknown commands.

`mover.script` is the exception. It allows at most one `func "setMover"` block. Apart from blanks, comments and `rem`, only five-argument `SETMSKIN` statements inside that block survive. See [VFS](../../docs/spec/vfs.md#mover-scripts) for name, slot and triangle checks.

Call `nx_content_zone` on a writable copy of `map.zone`. Rejecting the whole file could leave the player without a start. Instead, `map.rs` logs each rejected row and overwrites its `spec` and `type` bytes with underscores. The length stays the same. Both fields matter because the game counts `vis` by type alone.

- `map.rs` rejects rows with a `..` path component in any value.
- It rejects a `conveyor` whose name contains `&` or fails to match a mover mesh.
- It drops every remaining `vis` row if more than 1,024 remain. With 513 to 1,024 rows, it drops them all if any box has zero or negative volume, overlaps another box or has more than 15 face neighbours.
- It skips invalid `sandbox` areas and rows that would take their total above 16,384 × 16,384 units. It counts each side as at least 512 units.
- It skips invalid `zonedebris` counts and rows that would take the total above 1,000 pieces.

The filter checks the map namespace. The campaign registry checks that the map exists.

## Status

- The native C tests and the Win32 test executable both link the Rust content implementation through the public header.
- `nx_content_bones` compares a skeleton with its animation. The game follows the animation past the end of a shorter skeleton. If mesh and skeleton vertex counts differ, the game safely takes the smaller count.
- Non-campaign commands outside mover scripts reach the interpreter with arbitrary tokenised arguments. Refine per-parser checks during the security audit. No assertion is made about the safety of the downstream decoder or interpreter beyond the documented checks.

The C and Rust tests cover cap boundaries, every strict fixture prefix and 20,000 seeded mutations per extension. The Rust suite checks the ordered return codes against per-extension fingerprints, using the xorshift seed 123456789. Text and size-only formats may accept valid truncated prefixes. The native C test uses the linker's malloc wrapper to exercise allocation failure.

```sh
nice -n 10 make test-rust test-content win32-content
```

To run the filter over maps and mods on disk without the game, pass their folders to the batch checker. It prints totals and one line per refused file or removed statement. It checks `mover.script` and `map.zone` against the adjacent `moverData.mdv4`. Run it over the game's `custom` folder after any change here. On the reference maps, expect only foreign map names in the five campaign scripts.

```sh
make check-files DIRS="path/to/custom examples"
```
