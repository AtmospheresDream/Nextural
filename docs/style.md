# Writing documents here

Ask who reads the page and what they want to do. Put that first.

| Page | Reader |
| --- | --- |
| `docs/sdk` | Somebody who has never made a mod |
| `docs/spec`, `src/*/README.md`, `tests/*/README.md` | Somebody who changes the loader |
| `docs/design` | Somebody who designs a level, or an agent doing so |
| `docs/releases` | Somebody who wants to know what changed in that version |

Write short sentences with one idea each, and say who does what. Keep every number, limit, warning, exception and reason. Leave a clear sentence alone.

An imperative is only for something the reader has to do. For what the code does, say who does it: "The registry takes at most 64 campaigns", not "Allow 64 campaigns".

Do not announce, praise or group things in threes for the sound. Do not glue sentences with dashes or semicolons. In `docs/sdk`, leave out words only a programmer of the loader needs.

## Examples

| Instead of | Write |
| --- | --- |
| A campaign never played has an empty slot list. **New** starts with an empty campaign store and leaves the saves alone, and so does a start from the game's own Custom Map list. | A list with one line each for **New**, **Slots** and **Continue**. |
| This module implements the path rules, the mod-path mapping and the layering in the spec, plus the "Opening files" rules for reading a mod file safely. | The VFS maps game paths to files in enabled mods. It decides which mod wins and checks files before reading them. |
| Four finite numbers in the single-precision range. (in a guide for beginners) | Four numbers. |
| It is only a picture and lights nothing, so it is seen only where the map shows the sky. | The sun casts no light. You can only see it where the map shows the sky. |

Run `make test-docs` after a change. It checks links, anchors and the files that pages name.
