# Manifest and folder layout

When you create a mod, [Quarry](editor.md) sets up the folder and writes `mod.txt`. It fills in the title, author, version and description, along with the campaigns and maps. Add other keys such as `requires` or `net` in a text editor. Quarry preserves them.

Put `mod.txt` in `mods/<id>/`. Ship the folder named `<id>` so players can extract it directly into `mods/`. New mods start disabled.

The loader misses a manifest inside a ZIP or an extra folder. It also skips mod files loose in `mods/`. Check **MODS → Not loaded** or `mods/loader.log` for the name and how to fix it.

| Put this inside the mod | Purpose |
| --- | --- |
| `mod.txt` | Manifest, campaigns, episodes and optional map settings |
| `scripts/*.luau` | Main chunk and local modules, including subfolders |
| `gamedata/*.gd` | Gameplay overrides listed in the manifest |
| `ui/` | PNG pictures and text files that your script draws or reads |
| `maps/map_<id>/` | One complete custom map per directory |
| `assets/data/`, `assets/data3/`, `assets/data5/` | Main archive assets, sound and music respectively |
| `music/<name>.ogg`, `sky/<name>/`, `mapskin/` | Mod music, skies and map tile textures. See [where a level finds its textures](levels.md#textures) |

The loader warns about misplaced game files on the mod's page and in `mods/loader.log`. It ignores text files outside the listed folders, folders starting with a dot and pictures beside `mod.txt`.

The first script log entry of each session replaces `log.txt`. Saves and stores are in [`modsaves/`](campaigns.md#find-saves), outside the mod. Leave `log.txt`, `save/` and `store.dat` out of the distribution. Shipped copies are never read.

## Write mod.txt

Use UTF-8, with LF or CRLF. A leading BOM is optional. Stay within 64 KiB, 2,000 lines and 1,024 bytes per line. Use blank lines or whole-line comments starting with `#` after optional space. Inside a value, `#` is literal. Values are trimmed. There are no quotes or escapes. NUL and control characters other than tab are invalid within a line.

Put mod keys first. A header such as `[campaign ember]` starts a section. Keys match `[a-z][a-z0-9_]{0,31}`. Unknown keys and section kinds give warnings, which the mod's page under MODS shows with the line number while the mod is switched on. Repeat list keys or separate entries with commas. Write `maps` once, with spaces between names. Repeating a single-value key is an error.

| Key | What to write |
| --- | --- |
| `format`, `id`, `title`, `version` | All required. Use `1` (or `2` for features requiring 1.1.0-beta.11), the exact folder name, a menu title and `MAJOR.MINOR.PATCH`. Each part is 0–65535. |
| `author`, `description` | Optional UTF-8 text, up to 512 bytes per value. The menu replaces nonprintable or non-ASCII characters with `?`. |
| `game_build` | Optional signed 32-bit decimal integer. A mismatch gives a menu warning. |
| `requires` | List of required mod IDs. Use an ID alone, `id = 1.2.0` or `id >= 1.2.0`. Dependency versions may omit trailing zero parts. |
| `load_after` | List of IDs to put before this mod when enabled. |
| `conflicts` | List of incompatible mod IDs. The later mod is disabled. |
| `scope` | `campaign` or `global`. Defaults to campaign if a campaign is declared, otherwise global. |
| `net` | `none` (default) or `host_authority`. |
| `players` | Maximum players including the host, from 2 to 25. Defaults to 25. The lowest limit among the host and enabled mods applies. |
| `memory_mb` | Integer from 1 to 64. Default 32 MiB. Only memory in use counts towards the shared 128 MiB limit. |
| `script` | One main source path below `scripts/`, ending in `.luau`. |
| `script_required` | `0` (default) or `1`. With `1` the whole mod is switched off when its script is stopped. Use it only when the campaign cannot be finished without the script. |
| `gamedata` | List of up to 16 paths below `gamedata/`, ending in `.gd`. Order matters. |
| `saves_from` | List of up to 16 older versions of your mod, such as `1.0.0, 1.0.1`, whose saves this version still takes. Needs Nextural 1.0.1. See [update a mod without losing saves](campaigns.md#update-a-mod-without-losing-saves). |

Mod IDs match `[a-z][a-z0-9_]{1,31}`. Local campaign, episode and map IDs match `[a-z0-9][a-z0-9_]{0,23}`. Neither can contain `__` or use a [reserved device name](assets.md#choose-paths-and-formats). Reserve `ending` for the episode terminator. Titles are 1–48 bytes of printable ASCII and exclude double quotes and backslashes. Use safe relative paths for files. See [asset path rules](assets.md).

## Enable mods and set order

Enable mods in **MODS**, then restart. The loader reads up to 256 mods. It takes enabled folders first, then other folders in alphabetical order.

To edit the list by hand, use these files.

- `mods/active.txt` needs `format = 1` and one `enabled = <id>` per mod. The loader skips unreadable lines and shows them under **Not loaded**.
- `mods/loadorder.txt` takes one ID per line, lowest priority first. Blank lines and `#` comments are fine. The loader ignores unknown IDs.

The loader puts each mod after the mods in `requires` and `load_after`. It breaks ties using `loadorder.txt`, listed mods first, then by ID in alphabetical order. Players who play together may have different orders, unless two of the mods [change the same thing](multiplayer.md).

The loader switches off a mod if a requirement is missing, disabled or the wrong version. It also switches off every mod in an ordering cycle. If either mod declares a conflict, the earlier one stays on. The loader checks again after each removal.

Mods lower in **MODS** run their handlers later and take priority for files and values. The active campaign's mod takes priority over all others for files and gameplay values. Campaign scope restricts events and gameplay data to the owning mod's active campaign. Its script still starts at load. Its assets are visible whenever it is enabled.
