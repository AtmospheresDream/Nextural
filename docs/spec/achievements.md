# Achievement blocking

Block Steam achievement and stat changes during modded play. Preserve normal Steam behaviour otherwise.

## The wrapper interface

At start-up, build 17658549 needs readable `wsteam.dll` and `steam_api.dll` files in the game folder. It loads `wsteam.dll` by name and looks up four exports. The wrapper exports five functions, all `cdecl`, all returning `int` (1 for success, 0 for failure):

| Export | Arguments | Called by the game |
|-|-|-|
| `steamStart` | none | once, at start-up |
| `steamStop` | none | at exit |
| `steamAch` | `const char *name` | when an achievement unlocks |
| `steamDelAch` | `const char *name` | never |
| `steamResetAll` | none | from the game's reset-Steam command |

The starter and loader export the same five names with the same calling convention. The starter forwards calls to the selected loader. If no version loads, it tries `wsteam_orig.dll` directly.

The loader resolves all five exports from `wsteam_orig.dll` beside the game executable. It uses the full path without searching. A missing file or export makes the affected calls return 0. In test mode the loader returns 0 without calling Steam.

## Taint

- The loader **taints** the process when it enters modded mode. This requires an enabled mod and working core hooks. Any content counts, including assets alone.
- Taint is set before the original `steamStart` is called, so it is in place before the game can unlock anything.
- Taint lasts until the process exits. Disabling a mod at run time (see [Stopping a script](sandbox.md#stopping-a-script)) does not clear it.
- Vanilla and menu-only modes are never tainted.

## No mods

In vanilla and menu-only modes, all five exports forward to `wsteam_orig.dll` unchanged, with the same arguments and return value.

## Tainted

| Export | Behaviour |
|-|-|
| `steamStart` | Runs the loader start-up first, then forwards. Steam initialises and playtime counts as normal. |
| `steamStop` | Shuts down the loader, then forwards. |
| `steamAch` | Returns 0 without forwarding. Logs the name (sanitised, at most 64 bytes). |
| `steamDelAch` | Returns 0 and logs the sanitised name (up to 64 bytes) without forwarding. |
| `steamResetAll` | Returns 0 without forwarding. Logs. |

## Game-side blocks

Taint also enables two [game hooks](hook-points.md).

- `ach.unlock`: the game's achievement-unlock routine becomes a no-op, so the game's own unlock pop-up does not appear either.
- `ach.reset_all`: the game’s `RESETSTEAM` handler becomes a no-op.

Mod script text can never reach the reset command, because the script filter drops it (see [script command filter](vfs.md#script-command-filter)).

If either hook is missing for the running build, the wrapper block still holds. The menu then shows a note that the game may display unlock pop-ups that do nothing.

## Progress files

The game's level stats and secrets feed its achievements. The game reads vanilla progress before the loader starts. When tainted, the loader merges in better records from `modsaves/_tainted/globsave.save`. It redirects progress writes and the `save/` folder into [modsaves/](saves-and-menu.md). Modded records stay out of the vanilla file.

Steam keeps unlocked achievements. The game keeps map progress and statistics in `globsave.save`.

## Tests

Use a recording stub for `wsteam_orig.dll` with loader test mode off. Check these calls.

- A vanilla run with a scripted secret pickup records `steamStart`, `steamAch` and `steamStop`.
- A modded run doing the same, plus the reset command in a test script, records `steamStart` and `steamStop` only.
- A menu-only run records the same calls as the vanilla run.
