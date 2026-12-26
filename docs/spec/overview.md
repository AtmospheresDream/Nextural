# Overview and threat assumptions

## What Nextural is

Nextural is a mod loader for Zortch. The game looks for `wsteam.dll` (its small Steam wrapper) in its folder and calls an exported start function. Nextural takes that file name for its starter, a small DLL that picks a version of the loader in `nextural/` and hands every call to it. The loader does its start-up inside the first call and forwards every Steam call to the original wrapper, renamed `wsteam_orig.dll`.

v1 has four features:

1. **Campaigns and levels.** Mods add campaigns, episodes and maps, with their own music and level order, picked from an in-game MODS menu. Each campaign has its own saves.
2. **Asset overrides.** Loose files in a mod replace packed game assets: textures, sounds, models, music and scripts.
3. **Gameplay data.** Plain-text files change monster health, brute damage, skill profiles and the jump speed. Weapon and item values are not supported (gamedata.md "Not supported in v1").
4. **Code mods.** Sandboxed Luau scripts react to game events and can use a `net` API for multiplayer. Mods never ship native code.

## Installed layout

```
<game folder>/
  wsteam.dll          the starter of Nextural
  wsteam_orig.dll     the game's original Steam wrapper, renamed by the installer
  nextural/
    current.txt       which version runs, and the one before it
    1.1.0/nextural.dll    the loader of that version
  mods/               created by the loader on first start
```

The installer and uninstaller act only on the player's own copy. The uninstaller restores `wsteam_orig.dll` to `wsteam.dll` and leaves `mods/` alone. [update.md](update.md) says how the starter chooses and how a new version gets into `nextural/`.

If `wsteam_orig.dll` is missing, the loader still runs, and every Steam export returns 0. That matches how the game behaves with no Steam wrapper.

## Components

| Component | Job | Spec |
|-|-|-|
| Proxy | Exports the five wrapper functions, forwards or blocks them, starts the loader | achievements.md |
| Build check | Hashes the game executable, picks the matching address table, verifies hook bytes | hook-points.md |
| Mod discovery | Lists `mods/*/`, parses manifests, resolves order, computes the mod-set hash | manifest.md, layout-and-load-order.md |
| VFS | Indexes mod files, validates paths and content, serves validated in-memory copies to the game | vfs.md |
| Script filter | Lets only allowlisted commands from mod script text reach the game's script interpreter | vfs.md |
| Campaign registry | Turns manifest campaigns into game episode commands, tracks the active campaign | campaigns.md |
| Save redirect | Moves save, progress and demo files out of the vanilla save folder when tainted | saves-and-menu.md |
| Menu | The MODS entry and its screens | saves-and-menu.md |
| Gameplay data | Parses `.gd` files, writes `schema.txt`, applies values at map load | gamedata.md |
| Luau host | One sandboxed Luau state per mod, event dispatch, the API | luau-api.md, sandbox.md |
| Net | UDP transport, sessions, message schemas, sync helpers | net.md |
| Hooks | Detours and game calls, all taken from the address table | hook-points.md |

The loader starts one thread of its own: during a multiplayer session a reader empties the UDP socket (limits.md, “Reading the socket”). It never decodes a packet, enters Luau or calls the game. All other features run on the game's main thread, except the few detours the game also calls from its own worker threads (hook-points.md "Threads"), which follow the thread rules there. Received datagrams are handled once per game frame, and sending is non-blocking.

## Start-up sequence

The game calls `steamStart` of the starter on its main thread, early in start-up and outside the loader lock. The starter loads the loader and calls its `steamStart`. The loader then runs these steps in order.

1. Open `mods/loader.log` (create `mods/` if needed). A plain `loader.log` that is already there is renamed to `loader-YYYYMMDD-HHMMSSZ.log` after its last write time (UTC), and only the nine newest of these stay. Links and folders are neither renamed, counted nor deleted. Log the Nextural version. Where a folder with files in it or a link has that name, take `loader-2.log`, up to `loader-4.log`. If the folder cannot be written or all four names are taken, go on in **menu-only mode** with a message (saves-and-menu.md "Safe mode").
2. Read the command line. If it contains `-nomods`: **vanilla mode**.
3. Hash the game executable with SHA-256 and look it up in the built-in address tables. No match: vanilla mode, with a log line naming the hash.
4. Verify every entry of the build's address table (hook-points.md "Verification"). If the menu hooks fail: vanilla mode.
5. If `mods/startup.lock` exists, the last start crashed during mod start-up: delete it and enter **menu-only mode** with the safe-mode message (saves-and-menu.md "Safe mode").
6. If a core hook failed verification: menu-only mode with the message from hook-points.md "Missing hooks".
7. Read `mods/active.txt` and `mods/loadorder.txt`. Parse the manifest of every mod folder (the menu lists them all). Resolve load order and conflicts for the enabled ones. Mods with errors are disabled and keep their error for the menu.
8. If no enabled mod is left: menu-only mode.
9. Write `mods/startup.lock`.
10. Mark the process tainted. From here on it stays tainted until exit.
11. Build the VFS index, compute the mod-set hash, write `mods/conflicts.log` and `mods/schema.txt`.
12. Install every verified hook. Features whose hooks failed verification stay off (hook-points.md "Missing hooks").
13. Create one Luau state per enabled mod with a `script` and run its main chunk.
14. Forward `steamStart` to `wsteam_orig.dll`.

`mods/startup.lock` is deleted once the main menu has drawn its first frame with all main chunks finished. If the game crashes before that, the next start enters safe mode.

## Modes

| Mode | When | Hooks | Mod files read | Taint |
|-|-|-|-|-|
| Vanilla | `-nomods`, unknown game build, or a loader error before any hook is installed | none | none | no |
| Menu-only | Known build and no mod active: none enabled, all failed, or safe mode | menu hooks only (`menu.*`, the draw and input calls they use) | manifests only | no |
| Modded | Known build and at least one mod active | all available | yes | yes |

## Failure policy

- Vanilla and menu-only modes must play exactly like the game without Nextural: no save redirect, no file overrides, no gameplay changes, every Steam export forwarded. Menu-only mode adds only the MODS menu entry, so the player can enable mods, and refuses a save that cannot be written, where the game alone would crash (saves-and-menu.md).
- A loader error in menu-only mode removes the menu hooks and falls back to vanilla mode.
- **After taint**, a loader error never clears taint. A failing feature turns itself off and logs; a failing mod is disabled and shown in the menu; the game keeps running where it safely can.
- The loader never writes outside `mods/`, apart from the files the game itself writes (which may be redirected into `mods/`, never out of it).
- The loader never modifies game files.

## Threat assumptions

### Who attacks

1. **A malicious mod author.** Wants code execution, files outside the mod, damage to the Steam account, persistence, or a crash. Controls every byte in the mod folder.
2. **A malicious multiplayer host or peer.** Sends any bytes the protocol allows. A host also decides which map the clients load.
3. **A network bystander.** Spoofs source addresses, replays packets, or tries to use a host to reflect traffic.
4. **A shared-file attacker.** Passes around save, demo or config files.
5. **The supply chain.** The vendored Luau source and anything else built into the loader.

Out of scope: anyone who can already run local code as the player, and unmodded play.

### What is protected

The player's files and Steam account; process integrity; other mods' saves; the vanilla saves and progress file; settings; availability (the game keeps running); the player's IP address (scripts never see addresses).

### Working assumptions

- The game executable has no ASLR, no DEP flags and no relocations. Any parser crash reached from mod content is treated as possible code execution, not "just a crash".
- The game's own parsers were written for trusted data. Mod content therefore passes loader checks before any byte reaches a game parser, and the game only ever receives one validated in-memory copy (never a path it reopens).
- Packed game archives are trusted. Only mod loose files and network input are untrusted.
- Mods never supply or redirect a packed archive, so the game's archive reader is out of reach.
- No mod can run native code. Luau is source-only and runs under the limits in sandbox.md.
- Scripts never get sockets, DNS, HTTP, addresses, file writes (beyond `store` and `log`), or process control.
- Multiplayer integrity comes from a keyed tag over every packet. v1 has no encryption, so traffic is readable on the path. That is accepted for v1.
- The security review (sweeps and fuzzing of every surface above) is not finished. Until it is, players should only use mods from people they trust and play with people they trust.
