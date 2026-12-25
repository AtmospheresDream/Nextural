# Achievement blocking

Modded play must never unlock, remove or reset Steam achievements or stats. Unmodded play must keep Steam working exactly as before.

## The wrapper interface

The game loads `wsteam.dll` by name at start-up if it exists, and looks up four exports. The wrapper exports five functions, all `cdecl`, all returning `int` (1 for success, 0 for failure):

| Export | Arguments | Called by the game |
|-|-|-|
| `steamStart` | none | once, at start-up |
| `steamStop` | none | at exit |
| `steamAch` | `const char *name` | when an achievement unlocks |
| `steamDelAch` | `const char *name` | never |
| `steamResetAll` | none | from the game's reset-Steam command |

The starter and the loader of Nextural export the same five names with the same calling convention. The starter hands every call to the loader. The loader loads `wsteam_orig.dll` from the folder of the game's program (full path, never a search-path load) and resolves the same five names from it. A missing file or missing export means the matching Nextural export returns 0.

## Taint

- The process is **tainted** once at least one mod is active at start-up: any manifest-valid enabled mod, whether it has code, assets, gameplay data or a campaign (overview.md "Start-up sequence").
- Taint is set before the original `steamStart` is called, so it is in place before the game can unlock anything.
- Taint lasts until the process exits. Disabling a mod at run time (sandbox.md) does not clear it.
- Vanilla and menu-only modes are never tainted.

## No mods

In vanilla and menu-only modes, all five exports forward to `wsteam_orig.dll` unchanged, with the same arguments and return value.

## Tainted

| Export | Behaviour |
|-|-|
| `steamStart` | Runs the loader start-up first, then forwards. Steam initialises and playtime counts as normal. |
| `steamStop` | Forwards. |
| `steamAch` | Returns 0 without forwarding. Logs the name (sanitised, at most 64 bytes). |
| `steamDelAch` | Returns 0 without forwarding. Logs. |
| `steamResetAll` | Returns 0 without forwarding. Logs. |

## Game-side blocks

Blocking at the wrapper stops Steam calls. Two game-side hooks also run when tainted (hook-points.md):

- `ach.unlock`: the game's achievement-unlock routine becomes a no-op, so the game's own unlock pop-up does not appear either.
- `ach.reset_all`: the game's reset-Steam command handler becomes a no-op.

Mod script text can never reach the reset command, because the script filter drops it (vfs.md).

If either hook is missing for the running build, the wrapper block still holds. The menu then shows a note that the game may display unlock pop-ups that do nothing.

## Progress files

The game's level stats and secrets feed its achievements. When tainted, the global progress file and the `save/` folder are redirected into `modsaves/` (saves-and-menu.md), so modded progress can never be carried into an unmodded run. **(confirm)** that these files are the only place achievement progress is kept.

## Tests

With a recording stub in place of `wsteam_orig.dll`:

- A vanilla run with a scripted secret pickup records `steamStart`, `steamAch` and `steamStop`.
- A modded run doing the same, plus the reset command in a test script, records `steamStart` and `steamStop` only.
- A menu-only run records the same calls as the vanilla run.
