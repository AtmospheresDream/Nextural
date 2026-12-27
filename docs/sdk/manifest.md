# Manifest and folder layout

Ship a folder named after your mod. Extract it directly under `mods/`. The loader looks for `mods/<id>/mod.txt`. New folders start disabled. A ZIP or a second outer folder hides the manifest. The same goes for a mod whose files lie straight in `mods/`. The page **MODS → Not loaded** and `mods/loader.log` name such a file or folder and say what to do.

| Put this inside the mod | Purpose |
| --- | --- |
| `mod.txt` | Manifest, campaigns, episodes and optional map settings |
| `scripts/*.luau` | Main chunk and local modules, including subfolders |
| `gamedata/*.gd` | Gameplay overrides listed in the manifest |
| `ui/` | PNG pictures and text files that your script draws or reads |
| `maps/map_<id>/` | One complete custom map per directory |
| `assets/data/`, `assets/data3/`, `assets/data5/` | Main archive assets, sound and music respectively |
| `music/<name>.ogg`, `sky/<name>/`, `mapskin/` | Mod music, skies and map tile textures. See [where a level finds its textures](levels.md#textures) |

Nothing else is read. A picture, sound or other game file in any other folder is never used, and the page of the mod and `mods/loader.log` name it. Text files, folders whose names start with a dot, and pictures beside `mod.txt` are left alone.

The loader writes `log.txt` anew at each start. Saves and stores are in [`modsaves/`](campaigns.md#find-saves), outside the mod. Leave `log.txt`, `save/` and `store.dat` out of the distribution. Shipped copies are never read.

## Write mod.txt

Use UTF-8, with LF or CRLF. A leading BOM is optional. Stay within 64 KiB, 2,000 lines and 1,024 bytes per line. Use blank lines or whole-line comments starting with `#` after optional space. Inside a value, `#` is literal. Values are trimmed. There are no quotes or escapes. NUL and control characters other than tab are invalid within a line.

Put mod keys first. A header such as `[campaign ember]` starts a section. Keys match `[a-z][a-z0-9_]{0,31}`. Unknown keys and section kinds give warnings, which the mod's page under MODS shows with the line number while the mod is switched on. Repeat a list key or separate entries with commas. A repeated scalar is an error.

| Key | What to write |
| --- | --- |
| `format`, `id`, `title`, `version` | All required. Use `1`, the exact folder name, a menu title and `MAJOR.MINOR.PATCH`. Each part is 0–65535. |
| `author`, `description` | Optional UTF-8 text, up to 512 bytes per value. The menu replaces nonprintable or non-ASCII characters with `?`. |
| `game_build` | Optional signed 32-bit decimal integer. A mismatch gives a menu warning. |
| `requires` | List of required mod IDs. Use an ID alone, `id = 1.2.0` or `id >= 1.2.0`. Dependency versions may omit trailing zero parts. |
| `load_after` | List of IDs to put before this mod when enabled. |
| `conflicts` | List of incompatible mod IDs. The later mod is disabled. |
| `scope` | `campaign` or `global`. Defaults to campaign if a campaign is declared, otherwise global. |
| `net` | `none` (default) or `host_authority`. |
| `memory_mb` | Integer from 1 to 64. Default 32 MiB. This is a limit, not a reservation: only memory in use counts towards the 128 MiB for all mods. |
| `script` | One main source path below `scripts/`, ending in `.luau`. |
| `script_required` | `0` (default) or `1`. With `1` the whole mod is switched off when its script is stopped. Use it only when the campaign cannot be finished without the script. |
| `gamedata` | List of up to 16 paths below `gamedata/`, ending in `.gd`. Order matters. |
| `saves_from` | List of up to 16 older versions of your mod, such as `1.0.0, 1.0.1`, whose saves this version still takes. Needs Nextural 1.0.1. See [update a mod without losing saves](campaigns.md#update-a-mod-without-losing-saves). |

Mod IDs match `[a-z][a-z0-9_]{1,31}`. Local campaign, episode and map IDs match `[a-z0-9][a-z0-9_]{0,23}`. Neither can contain `__`. Reserve `ending` for the episode terminator. Titles are 1–48 bytes of printable ASCII and exclude double quotes and backslashes. Use safe relative paths for files. See [asset path rules](assets.md).

## Enable mods and set order

Use the MODS menu, then restart. For a hand edit, set `format = 1` and add one `enabled = <id>` per mod in `mods/active.txt`. A line that cannot be read is left out and shown under “Not loaded” in the MODS menu; the other lines count. The loader reads up to 256 mods: first the ones you switched on, then the other folders in alphabetical order. In `mods/loadorder.txt`, put one ID per line, lowest priority first. Blank lines and `#` comments are allowed. Unknown IDs are ignored.

A mod always comes after the ones it names in `requires` and `load_after`. Where that leaves a choice, `loadorder.txt` decides, and the mods listed there come before all others. Otherwise the ID decides, in alphabetical order. Players who play together may have different orders, unless two of the mods change the same thing ([multiplayer.md](multiplayer.md)). A mod is switched off when a mod that it requires is missing, off or in the wrong version. Mods that wait for each other in a circle are all switched off. If one of two mods names the other in `conflicts`, the earlier one stays on. After switching a mod off, the loader checks the others again.

Later mods run their handlers later and win when two mods change the same file or value. In the list on the MODS page the later mod stands lower. The mod of the campaign that is being played wins over all others, for files and for gameplay values. Campaign scope restricts events and gameplay data to the owning mod's active campaign. Its script still starts at load. Its assets are visible whenever it is enabled.
