# Manifest format (`mod.txt`)

Every mod has a manifest at `mods/<mod_id>/mod.txt`. A folder without one is ignored, with a log line.

## Syntax

- UTF-8 text, optional BOM, LF or CRLF.
- At most 64 KiB and 2,000 lines. Lines are at most 1,024 bytes.
- Each line is blank, a comment, a section header (`[<kind> <id>]`) or a pair (`<key> = <value>`). A comment starts with `#` after any spaces or tabs.
- Keys match `[a-z][a-z0-9_]{0,31}`. Space around `=` is ignored. The value runs to the end of the line, with leading and trailing space trimmed. There is no quoting and no escaping. A `#` inside a value is part of the value.
- Control characters other than tab are an error anywhere in the file. A NUL byte is an error.
- Pairs before the first section belong to the mod. Pairs after a header belong to that section.
- A key repeated in one place makes a list, but only for keys marked "list" below. Repeating any other known key is an error.
- Unknown keys and unknown section kinds give a warning and are ignored.

## Mod keys

| Key | Required | Type | Default | Meaning |
|-|-|-|-|-|
| `format` | yes | integer | | Use `1` for ordinary mods. Use `2` for features that require Nextural 1.1.0-beta.11 or later. Older loaders report that the mod needs a newer Nextural. |
| `id` | yes | id | | Must equal the folder name. |
| `title` | yes | title | | Shown in the menu. |
| `version` | yes | version | | `MAJOR.MINOR.PATCH`, each 0-65535. |
| `author` | no | text | empty | Shown in the menu. |
| `description` | no | text | empty | Shown in the detail pane. |
| `game_build` | no | integer | none | The game build the mod was made for. A mismatch with the running build gives a warning in the menu. |
| `requires` | no | list of dependency | none | Each entry is `<mod_id>` or `<mod_id> >= <version>` or `<mod_id> = <version>`. |
| `load_after` | no | list of id | none | Order hint. Ignored when the named mod is not enabled. |
| `conflicts` | no | list of id | none | If a listed mod is also enabled, the later of the two in load order is disabled. |
| `scope` | no | `campaign` or `global` | `campaign` if the mod has a campaign section, else `global` | When the mod's Luau and gameplay data are active (layout-and-load-order.md "Scope"). |
| `net` | no | `none` or `host_authority` | `none` | Whether the mod's scripts may use the `net` API. |
| `players` | no | integer 2-25 | 25 | Maximum players including the host. The lowest limit among enabled mods applies. |
| `memory_mb` | no | integer 1-64 | 32 | Luau memory cap for this mod. |
| `script` | no | mod path | none | Main Luau file, under `scripts/`, ending `.luau`. |
| `script_required` | no | `0` or `1` | `0` | `1` disables the whole mod when its script is stopped. `0` keeps the campaign, files and gameplay data (sandbox.md "Stopping a script"). |
| `gamedata` | no | list of mod path | none | Up to 16 `.gd` files under `gamedata/`, applied in the order listed. |
| `saves_from` | no | list of version | none | Accept saves from up to 16 other versions of this mod, each `MAJOR.MINOR.PATCH`. See [sidecar files](saves-and-menu.md#sidecar-files). Nextural 1.0.0 warns about the key and ignores it. |

Separate list items with commas, as in `requires = aa, bb >= 1.2`. Repeat the key to extend the list.

## Value types

Mod IDs and local names must also pass [VFS path checks](vfs.md#path-rules), including the ban on device names.

- **id**: `[a-z][a-z0-9_]{1,31}` with no `__` anywhere. A mod id cannot start with `_`, so loader names such as `_tainted` never clash.
- **local name** (campaign, episode and map ids): `[a-z0-9][a-z0-9_]{0,23}` with no `__`. `ending` is reserved and cannot be a map id.
- **title**: 1-48 bytes, printable ASCII (0x20-0x7E) without `"` and `\`. Titles are passed to the game's script interpreter inside quotes, so these two characters are refused. Any other byte is an error. The game also ends a command at `;`, so the loader writes a `,` in its place in episode titles.
- **text**: up to 512 bytes of UTF-8. The menu shows it with characters outside printable ASCII replaced by `?`.
- **integer**: decimal, optional leading `-`, fits in 32 bits.
- **number**: decimal with optional fraction and exponent, finite.
- **version**: the mod's own version has exactly three unsigned decimal components in the range 0–65535. A `requires` comparison accepts one, two or three components in the same range. Omitted trailing components compare as zero, so `1` and `1.2` compare as `1.0.0` and `1.2.0` respectively.
- **mod path**: a relative path inside the mod folder that passes every rule in vfs.md "Path rules".

## Sections

Headers and required keys count towards the 2,000-line manifest limit. The parser refuses more than 64 campaigns, 256 episodes, or 1,024 explicit and implicit maps together in one manifest. The campaign registry applies the same numbers across all enabled mods during registration.

### `[campaign <id>]`

| Key | Required | Type | Meaning |
|-|-|-|-|
| `title` | yes | title | Shown in the campaign list. |
| `description` | no | text | Shown under the title. |
| `endless` | no | `0` or `1` | Default `0`. With `1`, the first map is the entrance to an [endless campaign](campaigns.md#endless-campaigns). |
| `episode` | yes | list of local name | Episodes in this campaign, in menu order. Each must have an `[episode]` section. |

### `[episode <id>]`

| Key | Required | Type | Meaning |
|-|-|-|-|
| `title` | yes | title | The episode name the game shows. |
| `maps` | yes | space-separated local names | Level order. Give 1–64 real map names followed by the final `ending` marker. |

An episode belongs to exactly one campaign. List each map at most once across all episodes.

### `[map <id>]`

A map needs a section only to set values other than the defaults.

| Key | Required | Type | Default | Meaning |
|-|-|-|-|-|
| `dir` | no | mod path | `maps/map_<id>` | Folder with the map's files. |
| `bgm` | no | music name | game default | `<name>` is a game music track. `@music/<name>` is the mod's own `music/<name>.ogg`. |
| `sky` | no | `<sky> [plane]` | game default | `<sky>` is a game sky. `@sky/<name>` is the mod's own `sky/<name>/`. The optional word `plane` is passed through. |
| `sun` | no | four numbers | game default | Sun vector and strength, passed through. |
| `title` | no | title | the id | Sets the map title on load and the title saved with a slot. |

Music and sky names match `[a-z0-9_]{1,32}`. They cannot contain `__` or be device names. Custom names cannot start with `_`.

Map folders cannot coincide or contain each other, even with different case. A `dir` has at most 16 components. Its first component cannot be `assets`, `music`, `sky`, `mapskin`, `scripts`, `gamedata`, `ui`, `save`, `store.dat`, `log.txt` or `mod.txt`. Script and gameplay file paths allow up to 16 folders.

## Errors

The loader disables the mod for any of these errors. The menu gives the file, line where available and a short reason. Other mods can still load.

- Invalid syntax, a missing required key, a bad value or a repeated non-list key.
- Missing, repeated or unlisted episodes, or a repeated map. A map without a section gets the defaults.
- A duplicate section ID of the same known kind or a mod ID that differs from the folder name.

The loader never shows manifest text in the log or menu without first replacing control and non-ASCII bytes.

A manifest over 64 KiB or 2,000 lines is rejected before parsing.

## Example

```
# mods/ember_station/mod.txt
format = 1
id = ember_station
title = Ember Station
version = 1.0.0
author = Example Author
description = Three maps and a boss on a burning station.
game_build = 2008
requires = base_tweaks >= 1.0
load_after = base_tweaks
conflicts = old_ember
scope = campaign
net = none
memory_mb = 24
script = scripts/main.luau
gamedata = gamedata/ember.gd

[campaign ember]
title = Ember Station
episode = ember1

[episode ember1]
title = Ember Station 1
maps = ember_a ember_b ember_boss ending

[map ember_a]
dir = maps/map_ember_a
bgm = zortch63
sky = canyon plane
sun = 350.0 400.0 -33.0 1.0

[map ember_boss]
bgm = @music/ember_boss
```

The example build `2008` gives a warning on build `17658549`. Here `ember_b` has no section, so it uses `maps/map_ember_b` and the game's default music and sky. `ember_boss` uses the default folder `maps/map_ember_boss`.
