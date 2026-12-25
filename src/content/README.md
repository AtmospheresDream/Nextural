# Content checks and script filter

This lane implements the structural checks in [VFS](../../docs/spec/vfs.md), using the authoritative limits in [Limits](../../docs/spec/limits.md). It does not decode images, audio, game models or gameplay data. Passing these checks is not a substitute for the pre-release parser audit.

## API

Include `nx_content.h` and link the `nxparse` static library. The implementation lives in [rust/src/content/](../../rust/src/content/). Only `ffi.rs` handles raw C pointers, callbacks and ownership of the returned allocation.

- `nx_content_check(path, path_len, data, len, mod_id, script, log, ctx)` validates the counted virtual path through the safe Rust VFS normalizer with the file flag, then dispatches by folded extension. It returns a specific `nx_content_err`. `nx_content_strerror` gives a static human-readable reason. The caller keeps the input buffers valid and immutable through the call, including during log callbacks.
- `nx_content_time_left(us)` limits the time of the checks that follow. A picture or a sound that takes longer gets `NX_CONTENT_E_LATE`, which says nothing about the file. `UINT64_MAX` ends the limit. The loader sets it only for the check at the start of the game, before other threads run.
- For non-script files, `script`, `mod_id` and `log` may be null. On success the caller can use the original checked buffer.
- For `.script`, the caller must provide the owning mod's NUL-terminated manifest ID and a fresh output structure. On success, only the new `script->data` (with counted `script->len` and an extra NUL) may be passed to the game. Never forward the original script buffer. A rejection leaves the output empty. Free the output through `nx_content_script_free` before reusing its structure. If the game owns the result, copy into its allocator as required by the VFS contract.
- `nx_content_filter` performs exactly the same two-pass filter for in-memory generated scripts. Campaign registration should call it with the owner of each generated line or same-owner batch, preserving registration phase and load order.
- `nx_content_mover` checks a mover script against the bytes of the mesh file the game will load with it. Pass no mesh bytes when there is no such file, and every `SETMSKIN` line is dropped. `nx_content_check` applies the same rules without the mesh comparison.
- The optional log callback receives one 1-based physical line number and fixed reason per removed statement, in order. Format each invocation as one log entry (for example, path, line and `nx_content_strerror(reason)`). No user-controlled line text is logged. Fatal whole-buffer errors return a reason instead of emitting partial output or per-line logs.

## Structural checks

Every buffer is capped at 128 MiB before inspection. Parsers consume checked slices and use checked arithmetic for declared sizes. XML uses a fixed 64-element stack. The script filter makes two bounded passes and allocates at most 1 MiB + 2 bytes.

| Extension | Behavior |
|-|-|
| png | Signature, exact initial IHDR, dimensions and RGBA-size cap, permitted bit depth/color combinations, compression/filter/interlace fields, chunk framing, palette bounds, consecutive IDAT, terminal IEND. The compressed stream is walked without being stored (`inflate.rs`): valid blocks and code sets, no reference before the start, an end inside the data and exactly the number of bytes that the size, format and interlacing call for. Building the code tables of a block takes as long as unpacking a few hundred bytes, so there may be one block with tables for every 120 bytes, and 64 more. zlib never writes more, not even with its smallest buffer of 127 symbols. |
| ogg | Every page framed by its lacing table and body, Vorbis identification packet, 1–2 channels and specified rate range, consistent serial/sequence and continuation, final EOS. All three Vorbis headers in full (`vorbis.rs`): complete codebook trees, table sizes that the packet really holds, books, floors, residues, mappings and modes in range for the block sizes. Every audio packet up to the end of its floor curves: the mode exists, each height is below the floor's range, no point lies past the half block. Page positions rise by no more than the samples of their packets; at most 256 MiB of 16-bit samples. |
| wav | Exact RIFF size, WAVE, bounded even-padded chunks, PCM fmt (16 bytes, or 18 with zero extension), consistent audio rate, channels, bits, block alignment, byte rate, data present and frame-aligned. |
| mdv4 | Tag, terminated names, per-mesh counts, ordered bounds, index range, vertices inside the bounds, collision-grid budget, exact end of file. |
| pbin | Tag for either frame layout, terminated names, 1–4,096 frames per path, finite transforms, exact end of file. |
| surf, zone, xfnt, xms | UTF-8, XML structure, balanced named tags, quoted attributes, one root, optional BOM, limited XML declaration, comments and CDATA, depth/element limits. |
| surf | `start` and `num` in plain digits; no surface past the triangle cap; no two surfaces share a triangle; no name with a component `..` (`map.rs`). |
| txt, gd, luau | Strict UTF-8, no NUL; gd also limited to 256 KiB. Format-specific gameplay and Luau parsing remain in their own lanes. |
| mdx4 | Exact length, index range, finite positions. `map.mdx4` also needs ordered bounds that hold every vertex, and its triangles stay within the collision work budget. |
| xskb | Tag, exact length, parents before children, bone numbers and weights of each skin vertex, finite numbers, unit rotations. |
| xska | Tag, exact length, pose budget, finite numbers, unit rotations. |

The PNG check does not read checksums or row filter bytes. The game's decoder reads zeros past the end of damaged compressed data and can unpack them for ever, so the length is checked first. The Ogg check does not read page checksums or the residue of an audio packet. The game's decoder trusts the setup packet: a damaged one made it jump to addresses that the file chose. The Ogg check is conservative: only a single logical Vorbis stream with a standalone first identification packet and an EOS page is accepted, code trees must be complete (or hold one entry of length 1), and floor type 0, floor multiplier 3 and a residue of type 2 for two channels without coupling are refused, because no known encoder writes them. The game's decoder has no memory for a silent channel beside a sounding one in such a residue. XML accepts ASCII markup names, the five predefined entity references, at most 128 distinct attributes per element and XML 1.0 with UTF-8 encoding; numeric references, arbitrary processing instructions, DTDs, entity declarations (even their literal markers in comments) and other encodings are refused. XML also rejects illegal XML control bytes. These are deliberate conservative interpretations of underspecified parser behavior.

## Script grammar

Whole-buffer errors are fatal: size above 1 MiB, more than 20,000 physical lines, more than 512 bytes per line (excluding LF/CRLF), NUL, any byte other than printable ASCII, tab, CR and LF (so a UTF-8 BOM is refused, as the spec allows no BOM for scripts), quotes left open at the end of a statement, unmatched or nested function markers, and `func`/`endfunc` lines that do not tokenize. The last rule keeps every emitted `func` paired with its `endfunc`.

Physical lines split on LF and statements on `;`, inside quotes too, as in the game. Log entries carry the physical line number. A statement that begins with `#` or `//` is a comment and becomes an empty line. A CR that is not part of a CRLF terminator is treated as token whitespace, so `\r\r\n` endings and a trailing lone CR are accepted, while CR-only line endings join into one physical line that is then filtered as such. A CR inside a quoted token removes the line, so no CR ever reaches the output.

Accepted statements use ASCII spaces, tabs or CRs between at most eight complete tokens, without escapes or concatenated quoted/unquoted tokens; a line that does not tokenize is removed. Output normalizes command casing and whitespace, LF-terminates retained lines and preserves blank lines. `rem` is emitted without its original payload. The five campaign commands have fixed argument types and counts:

| Command | Accepted arguments |
|-|-|
| ADDCUSTOMEP | Quoted title (1–48 bytes), quoted map |
| ADDMAP | Bare map |
| SETMAPBGM | Bare map, quoted music name |
| SETMAPSKY | Bare map, quoted sky name, optional literal `plane` |
| SETMAPSUN | Bare map, four finite signed decimal numbers fitting a float; no exponent notation (campaign generation writes fixed decimal) |
| rem | Original payload discarded |

Map arguments must be exactly `ending` or the owning mod ID, `__` and a valid local name, excluding reserved `ending`. Music and sky names must be base names matching the manifest's lower-case character grammar and 32-byte cap, or namespaced resources belonging to the owner. The resource part has the same 32-byte cap, starts with a letter or digit and excludes `__`. All these arguments also pass the shared VFS path validator. A namespaced music or sky name is recognized by the owner's exact prefix before any `__` scan, so mod IDs ending in `_` (for example `demo_` with `demo___track`) work. The title follows the manifest grammar: 1–48 bytes of printable ASCII (0x20–0x7E) without `"` or `\`; tab is refused.

The remaining allowlisted commands (`SETMSKIN`, `SETANIM`, `SETMUZZLEID`, `SETMUZZLE2ID`, `SETMUZZLE3ID`, `SETRIBID`, `SETGUNID`, `SETGUN2ID`, `SETBODYFRAME`, `IMAGE`, `CHUT`, `APP`, `ADDTILE`, `RENTILE`, `TSCROLL`, `SETMANENTRY`, `ADDMANSTR`, `func` and `endfunc`) have no argument contract in the spec. The spec removes a line only for an unlisted command or a foreign map in the five campaign commands, so these pass with whatever arguments tokenize, and no map-namespace rule applies to them. Function blocks are kept: the markers are emitted in lower case, which is the only spelling the game recognises, and every line inside a block, blank lines included, goes through the same per-line filter as top-level lines. Commands outside the allowlist are removed and logged as unknown commands.

`mover.script` is the exception. It takes one `func "setMover"` block, and in it only five-argument `SETMSKIN` lines whose names, slot and triangle range are checked as described in [VFS](../../docs/spec/vfs.md#mover-scripts).

`nx_content_zone` is the same kind of filter for `map.zone` (`map.rs`). It edits the caller's copy: a row that the game cannot take gets `_` for every letter of its `spec` and `type`, and the game skips it. Both are needed: the game counts `vis` rows by their `type` alone. The length does not change and each such row is logged. These are a `conveyor` whose name is not a mesh of the mover file, every `vis` row of a file with over 512 of them, each `sandbox` row that takes their total area above 16,384 × 16,384 units, and every row with a component `..` in one of its values. A refused file would leave the player in a level without a start.

The filter checks the map's namespace, not its actual registry membership; the campaign registry is responsible for validating declared map existence.

## Status

- The native C tests and the Win32 test executable both link the Rust content implementation through the public header.
- `nx_content_bones` compares a skeleton with its animation: the game follows the animation past the end of a shorter skeleton. A mesh with another number of vertices than its skeleton is harmless, the game takes the smaller number.
- Open: non-campaign commands outside mover scripts reach the interpreter with arbitrary tokenized arguments. Refine per-parser checks during the security audit. No assertion is made about the safety of the downstream decoder or interpreter beyond the documented checks.

The C and Rust tests cover cap boundaries, every strict fixture prefix and 20,000 seeded mutations per extension. The Rust suite checks the ordered return codes against per-extension fingerprints, using the xorshift seed 123456789. Text and size-only formats may accept valid truncated prefixes. The native C test uses the linker's malloc wrapper to exercise allocation failure.

```sh
nice -n 10 make test-rust test-content win32-content
```

To run the filter over maps and mods on disk without the game, pass their folders to the batch checker. It prints one line per refused file and per removed script statement, and checks each mover script against the mesh file beside it. Run it over the game's `custom` folder after any change here. The only lines it should print there are the foreign map names in the five campaign scripts.

```sh
make check-files DIRS="path/to/custom examples"
```
