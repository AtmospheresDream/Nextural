# Nextural loader specification

These pages describe the loader and the SDK. To make a mod, start with the [author guide](../sdk/README.md). To edit these pages, see the [style guide](https://github.com/AtmospheresDream/Nextural/blob/main/docs/style.md). The [security review](../../SECURITY.md) is still open and may tighten these limits.

## Documents

| File | Covers |
|-|-|
| [overview.md](overview.md) | What Nextural is, how it starts, components, threat assumptions, failure policy |
| [manifest.md](manifest.md) | `mod.txt` syntax, keys, sections and a full example |
| [layout-and-load-order.md](layout-and-load-order.md) | The `mods/` folder, `active.txt`, `loadorder.txt`, load order, conflicts, mod-set hash |
| [vfs.md](vfs.md) | Virtual file system layering, path rules, content checks, the script command allowlist |
| [campaigns.md](campaigns.md) | Campaigns, episodes, levels, map namespacing, branching |
| [saves-and-menu.md](saves-and-menu.md) | Save redirection, sidecars, the store file, the MODS menu, safe mode |
| [gamedata.md](gamedata.md) | `.gd` gameplay-data override files and `schema.txt` |
| [luau-api.md](luau-api.md) | Events, entities, world, player, game, UI, storage, assets, log, with type declarations |
| [sandbox.md](sandbox.md) | Luau build, removed libraries, CPU, memory and call limits, strikes |
| [net.md](net.md) | The `net` API, sync helpers, UDP transport, framing, handshake, rate limits |
| [get-mods.md](get-mods.md) | Installing mods from the mod service: the signed list, the archive, moving a folder in, recovery, the page, the connection |
| [update.md](update.md) | Updates of Nextural and the mods: the starter, versions in the game's folder, the job, the pages, Foehn, publishing |
| [open-list.md](open-list.md) | Mods that anybody can publish, once uploads are open: the second list, what the game checks and remembers, what a break-in can do |
| [film.md](film.md) | The film of a test run: the pieces that the loader writes and the packed file |
| [online.md](online.md) | Playing without a forwarded port: the code, opening the way, linked games and signed statements, the web client, pages |
| [ways.md](ways.md) | The ways between two games: Steam, the relay at Cloudflare, a direct connection; who learns which address, costs, tests |
| [achievements.md](achievements.md) | Taint, the `wsteam.dll` proxy, achievement and stat blocking |
| [hook-points.md](hook-points.md) | Game hooks and calls by behaviour, and the address table format |
| [level-sides.md](level-sides.md) | The sides of the things in a level plan: names, placed pictures, running on round a corner, cutting a solid in two |
| [limits.md](limits.md) | Limits and where they are checked |

## Conventions

- "Must" and "never" are requirements. "Should" is a default that can change with a reason written down.
- Paths in this spec use `/`. "Game folder" means the folder that holds the game executable. `mods/` means `<game folder>/mods/`.
- Sizes: KiB = 1,024 bytes, MiB = 1,024 KiB. All size arithmetic in the loader is done in 64 bits.
- Language: the parsers of untrusted input (manifests, load order files, content checks, gameplay data, store and sidecar files, network packets) are Rust, in the `nxparse` crate under `rust/`, with no third-party crate except `ed25519-compact` for one signature ([get-mods.md](get-mods.md)) and `panic = "abort"`, behind the C headers the loader calls. Everything else is C99, plus the vendored Luau (C++17).
- "Tainted" means the process started with at least one mod active (see [achievements.md](achievements.md)).
- Byte order on the wire and in binary files is little-endian.
- Text files the loader reads are UTF-8, with an optional BOM that is skipped, and LF or CRLF line ends.
- Values that the game must confirm are marked **(confirm)**. They depend on behaviour notes for a hook and are filled in before the feature ships.

## Clean-room rule for this repository

- The loader is written from scratch against behaviour descriptions: what a game function does, its inputs and outputs. No code, files or longer texts of the game enter this repository.
- Hook addresses live only in the per-build address table ([hook-points.md](hook-points.md)). Code and docs name hooks by behaviour.
- Docs never quote long game strings. Command names such as `ADDMAP` are fine. The release scan enforces this.
- Runtime class names used to match spawned actors can collide with game function names. `tools/scan-exceptions.txt` lists the documented class names the release scan accepts.

## Conformance checklist

The v1 acceptance tests map to these sections:

| Test | Section |
|-|-|
| Empty `mods/` plays exactly like the unmodified game | overview.md "Modes" and "Failure policy", achievements.md "No mods" |
| A campaign mod shows in the menu, its maps play in order and end with `ending`, saves land in its own folder | campaigns.md, saves-and-menu.md |
| A loose PNG replaces the packed one and is logged in `conflicts.log` | vfs.md, layout-and-load-order.md |
| Hostile manifests and paths are rejected with a log line and no crash | manifest.md "Errors", vfs.md "Path rules" |
| An infinite loop, a 1 GB allocation or a catastrophic pattern disables the mod and the game keeps running | sandbox.md |
| `os`, `io`, `debug`, `load` and bytecode loading are unavailable | sandbox.md "Environment" |
| Two instances host and join over UDP with the same mod set; a different mod set is rejected | net.md "Handshake" |
| Fuzzed packets never crash the loader; floods are dropped or kicked | net.md "Receive path", "Rate limits" |
| With any mod, no achievement call reaches Steam; with none, all five exports pass through | achievements.md |
| `-nomods` and crash safe mode start the game vanilla | saves-and-menu.md "Safe mode" |
