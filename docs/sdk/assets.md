# Replace a picture, a sound or another file

Your file needs the same path as the game's own, with the same extension. For example, `assets/data/ember_station/arrival.txt` takes the place of `data/ember_station/arrival.txt`. Two ways lead to the right path: open the game's `data*.dat` files with any ZIP program and read the names, or [trace the requests](troubleshooting.md#trace-assets-and-episode-startup) while you play.

| File in your mod | Requested path |
| --- | --- |
| `assets/data/<p>` | `data/<p>` |
| `assets/data3/<p>` | `data3/<p>` (sound) |
| `assets/data5/<p>` | `data5/<p>` (music) |
| Map directory from the manifest, file `<f>` | `custom/map_<mod_id>__<map>/<f>` |
| `music/<name>.ogg` | `custom/<mod_id>__<name>.ogg` |
| `sky/<name>/<f>` | `custom/sky/<mod_id>__<name>/<f>` |
| `mapskin/<f>` | `data/custom/mapskin/<f>` |

A `.wav` is found only under `assets/data3/` and an `.ogg` only under `assets/data5/` or `music/`. The loader names files that lie anywhere else in the log and on the page of the mod.

Scripts under `scripts/`, data under `gamedata/` and the script's own files under `ui/` are for the loader. Whole game archives cannot be overridden.

## Files the game loads before mods

The game reads its interface sprites, fonts, shared textures and the sounds in the `sound` folder of `data3` before it loads Nextural.

- **PNG files** of this kind are replaced on the first main-menu frame. `mods/loader.log` then says `<path>: 1 loaded texture replaced`. Keep the size and layout of a sprite sheet. The choice is made once, so a campaign's own copy does not take over when that campaign starts.
- **Sounds** in `data3/sound` and `data3/sound_glob` and the **font tables** `outx.xfnt`, `tfont.xfnt` and `lcdfont.xfnt` are loaded again at the same moment. `mods/loader.log` then says `<path>: loaded again from the mod`. If that fails, for example without a sound device, it says so and `conflicts.log` puts `_game` first. The path must be the same as the game's, so replace a `.wav` with a `.wav`.
- **Sprite tables** (`xms`) cannot be replaced. The game has read them and keeps its own. `conflicts.log` puts `_game` first for such a file, and `mods/loader.log` says `the game has already read its own copy and keeps it`.
- **Most models** (`mdx4`) of the game cannot be replaced: all first-person weapons, most monsters, their loose parts, the wall switches and some scenery. The game loads them before mods and keeps them. The two lines named under sprite tables tell you when your file is one of them. Doors and items are mostly read per map and can be replaced. The PNG texture of such a model can be replaced.
- Sounds in `data3/sound_dyn` and music are read when a map needs them, so they are replaced like any other file.

## Change the title picture

The logo on the main menu is a part of the sprite sheet `spr7.png` in the folder `data`: 421 × 248 pixels, with its top left corner at (549, 8). The file `data.dat` in the game folder is a ZIP archive. Take the sheet out of it, paint over this rectangle, keep the size of 1,024 × 1,024 and put the result under the same name into `assets/data/` of your mod. The archive also holds a picture that is named after the title screen. The game loads it but does not show it.

## Read conflicts.log

The active campaign's mod gets first choice. Other enabled mods follow in descending load order. Next come loose game files and then packed game assets. If a mod file fails a content check, the loader logs a warning and tries the next source.

For example, if two mods provide the same asset or change the same key, `mods/conflicts.log` can contain:

```text
asset	data/ember_station/arrival.txt	ember_station	station_art
gamedata	beast_brute.health	harder_brutes	ember_station
```

A tab stands between two fields. After the path or key, the **first ID wins**. The rest also supplied it. Here Ember Station supplies the text and Harder Brutes wrote the last change of the health. While you play a campaign of Ember Station, its mod comes first in both. Numeric multipliers can still include earlier contributions. A final `_game` means the base game also supplies the file and yours is used. `_game` in first place means the game read its own copy before mods started, and your file has no effect. A mod overriding a base file can appear here even if it is the only enabled mod. The **Conflicts** button on the mod's page shows the same list in words. A mod that replaces a map of the game says “Replaces a map of the game” on its page.

The first main-menu frame refreshes the conflict list against the game's open archives. A row such as `asset data/<path> title_art _game` records both providers even if the title screen never requests that path. To check which file the game opened, use [request tracing](troubleshooting.md#trace-assets-and-episode-startup).

## Choose paths and formats

Capital letters do not matter, and `\` counts as `/`. A path has at most 240 characters, all of them printable ASCII. It starts inside your mod, so absolute paths, drive letters, network paths, `.` and `..` are refused, and so are the characters `< > : " | ? *`. No name in it may end in a dot or a space, or contain `~` followed by a digit. Windows keeps some names for itself, so these are refused: `con`, `prn`, `aux`, `nul`, `conin$`, `conout$`, `com0`–`com9` and `lpt0`–`lpt9`, even with an extension.

Ship ordinary files. Links are refused, and so are files with more than one hard link. Stay within 16 levels, 10,000 files, 128 MiB per file and 1 GiB per mod.

| Extensions | Checks to account for |
| --- | --- |
| `png` | PNG with IHDR. Each dimension is 1–8,192. Decoded RGBA fits 256 MiB, and all pictures of mods in one map together 1 GiB, which is 64 pictures of 2,048 × 2,048. Further ones are missing in the game. Use 8 bits per channel or a palette. A file with 16 bits per channel is refused, because the game would show it as white. |
| `ogg`, `wav` | One or two channels at 8,000–192,000 Hz. Use valid Ogg headers or RIFF/WAVE PCM with 8-, 16- or 24-bit samples. All sounds of mods in one map together take at most 512 MiB as 16-bit samples, which is 50 minutes of stereo at 44,100 Hz. Music does not count. |
| `surf`, `zone`, `xfnt`, `xms` | XML with no NUL, DOCTYPE or ENTITY declaration. Depth at most 64 and at most 1,000,000 elements. An `xfnt` file needs the same elements and attributes as the game's fonts, with character numbers from 0 to 255. |
| `mdv4`, `pbin` | Mover meshes and mover paths as `nxmap` and the game's own map editor write them. See the [content checks](../spec/vfs.md#content-checks). |
| `mdx4` | A mesh whose length, counts and indices agree. At most 131,072 triangles and 262,144 vertices. |
| `xskb`, `xska` | A skeleton with its skin, or an animation. At most 256 bones, 4,095 skin vertices, 4,096 frames and 65,536 poses (bones times frames). Bones that belong together must match in number. The loader leaves both files out, and the game takes its own, when an animation moves more bones than its skeleton has. The game picks animations by frame number, so a replacement keeps the bone order, the frame count and what happens on each frame. |
| `txt`, `gd`, `luau` | UTF-8 text without NUL. |
| `script` | Game command text. Use printable ASCII, tab, CR and LF. Limit 1 MiB, 20,000 lines and 512 bytes per line. |

These are the allowed extensions. You can leave the editor's own files (`xtmap`, `xca`, `xcm`) in a map folder. The loader skips them quietly.

In a game `.script`, start a comment line with `#` or `//`. A `;` ends a command, even inside quotes. Close quotes on the same line and pair each `func` with `endfunc` without nesting. The loader removes unlisted commands and logs them. Map arguments in campaign commands must name this mod's namespaced maps or `ending`. Check the [exact command allowlist](../spec/vfs.md#script-command-filter) before writing one. A map's `mover.script` has [its own rules](../spec/vfs.md#mover-scripts). What `nxmap` and the game's own map editor write already meets them.
