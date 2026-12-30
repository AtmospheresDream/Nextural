# Replace a picture, a sound or another file

To replace a game file, first find the original. If you're adding wall textures, music or sounds to your own map, [Quarry](editor.md) can put them in the right folders for you. Drop a PNG on the window or click the folder beside **Files** on the [campaign page](../editor/campaign.md#files-and-numbers) (Ctrl+M).

Look in the game's `data*.dat` archives with a ZIP program, or [trace the requests](troubleshooting.md#trace-assets-and-episode-startup) while you play. Match its path and extension. For example, `assets/data/ember_station/arrival.txt` replaces `data/ember_station/arrival.txt`.

| File in your mod | Requested path |
| --- | --- |
| `assets/data/<p>` | `data/<p>` |
| `assets/data3/<p>` | `data3/<p>` (sound) |
| `assets/data5/<p>` | `data5/<p>` (music) |
| Map directory from the manifest, file `<f>` | `custom/map_<mod_id>__<map>/<f>` |
| `music/<name>.ogg` | `custom/<mod_id>__<name>.ogg` |
| `sky/<name>/<f>` | `custom/sky/<mod_id>__<name>/<f>` |
| `mapskin/<f>` | `data/custom/mapskin/<f>` |

Use `assets/data3/` for WAV files and `assets/data5/` or `music/` for Ogg files. The two archive folders take only their own format. The loader warns about misplaced files in the log and on the mod's page.

Scripts under `scripts/`, data under `gamedata/` and the script's own files under `ui/` are for the loader. Whole game archives cannot be overridden.

## Files the game loads before mods

The game reads its interface sprites, fonts, shared textures and the sounds in `data3/sound` and `data3/sound_glob` before it loads Nextural.

- **PNG files** of this kind are replaced on the first main-menu frame. `mods/loader.log` then says `<path>: 1 loaded texture replaced`. Keep the size and layout of a sprite sheet. The choice is made once, so a campaign's own copy does not take over when that campaign starts.
- **Sounds** in `data3/sound` and `data3/sound_glob` and the **font tables** in `data/font/` (`outx.xfnt`, `tfont.xfnt` and `lcdfont.xfnt`) are loaded again at the same moment. `mods/loader.log` then says `<path>: loaded again from the mod`. If that fails, for example without a sound device, it says so and `conflicts.log` puts `_game` first. The path must be the same as the game's, so replace a `.wav` with a `.wav`.
- **Sprite tables** (`xms`) cannot be replaced. The game has read them and keeps its own. `conflicts.log` puts `_game` first for such a file, and `mods/loader.log` says `the game has already read its own copy and keeps it`.
- The game keeps **most models** (`mdx4`). They include all first-person weapons, most monsters, their loose parts, the wall switches and some scenery. It loads them before mods. Look for the same log entries as for sprite tables. Doors and items are mostly read per map and can be replaced. The PNG texture of such a model can be replaced.
- Sounds in `data3/sound_dyn` and music are read when a map needs them, so they are replaced like any other file.

## Change the title picture

Open `data.dat` in the game folder as a ZIP archive. Extract `spr7.png` from the folder `data`. The main menu logo starts at (549, 8) from the top left and measures 421 × 248 pixels. Paint over that rectangle. Keep the sheet at 1,024 × 1,024 and save it under the same name in `assets/data` in your mod. The game loads the picture named after the title screen too, but never shows it.

## Read conflicts.log

The active campaign's mod gets first choice. Other enabled mods follow in descending load order. Next come loose game files and then packed game assets. If a mod file fails a content check, the loader logs a warning and tries the next source.

For example, if two mods provide the same asset or change the same key, `mods/conflicts.log` can contain:

```text
asset	data/ember_station/arrival.txt	ember_station	station_art
gamedata	beast_brute.health	harder_brutes	ember_station
```

Tabs separate the fields. The **first ID wins**. The rest also supplied the file or key.

- Ember Station supplies the text. Harder Brutes changed health last. Earlier multipliers can still affect the result.
- During an Ember Station campaign, its mod comes first in both rows.
- `_game` last means your file replaces a game file. This can happen with just one mod enabled.
- `_game` first means the game kept the copy it read before mods started. Your file has no effect.

Choose **Conflicts** on the mod's page to read the list in words. The page says “Replaces a map of the game” if the mod does so.

The first main-menu frame refreshes the conflict list against the game's open archives. A row such as `asset data/<path> title_art _game` records both providers even if the title screen never requests that path. To check which file the game opened, use [request tracing](troubleshooting.md#trace-assets-and-episode-startup).

## Choose paths and formats

Paths ignore case and treat `\` as `/`. Use at most 240 printable ASCII characters.

- Start inside your mod. Avoid absolute paths, drive letters, network paths, `.` and `..`.
- Leave out `< > : " | ? *` and `~` followed by a digit. No name may end in a dot or space.
- Windows reserves `con`, `prn`, `aux`, `nul`, `conin$`, `conout$`, `com0`–`com9` and `lpt0`–`lpt9`. The loader refuses them even with an extension.

Ship ordinary files. Links are refused, and so are files with more than one hard link. Stay within 16 levels, 10,000 files, 128 MiB per file and 1 GiB per mod.

| Extensions | Checks to account for |
| --- | --- |
| `png` | PNG with IHDR. Each dimension is 1–8,192. Each decoded RGBA image must fit in 256 MiB. All mod images on a map share a 1 GiB limit, enough for 64 images at 2,048 × 2,048. Any more won't appear in the game. Use 8 bits per channel or a palette. A file with 16 bits per channel is refused, because the game would show it as white. |
| `ogg`, `wav` | One or two channels at 8,000–192,000 Hz. Use Ogg Vorbis or RIFF/WAVE PCM with 8-, 16- or 24-bit samples. Mod sounds on a map share a limit of 512 MiB as 16-bit samples, about 50 minutes of stereo at 44,100 Hz. Music does not count. |
| `surf`, `zone`, `xfnt`, `xms` | XML with no NUL, DOCTYPE or ENTITY declaration. Depth at most 64 and at most 1,000,000 elements. An `xfnt` file needs the same elements and attributes as the game's fonts, with character numbers from 0 to 255. |
| `mdv4`, `pbin` | Mover meshes and mover paths as `nxmap` and the game's own map editor write them. See the [content checks](../spec/vfs.md#content-checks). |
| `mdx4` | A mesh whose length, counts and indices agree. Models take up to 131,072 triangles and 262,144 vertices. The world mesh takes 393,216 and 786,432. |
| `xskb`, `xska` | A skeleton with its skin, or an animation. At most 256 bones, 4,095 skin vertices, 4,096 frames and 65,536 poses (bones times frames). Match the bone counts. The loader skips both files and the game uses its own pair if an animation moves more bones than its skeleton has. The game picks animations by frame number, so a replacement keeps the bone order, the frame count and what happens on each frame. |
| `txt`, `gd`, `luau` | UTF-8 text without NUL. |
| `script` | Game command text. Use printable ASCII, tab, CR and LF. Limit 1 MiB, 20,000 lines and 512 bytes per line. |

These are the allowed extensions. You can leave the editor's own files (`xtmap`, `xca`, `xcm`) in a map folder. The loader skips them quietly.

In a game `.script`, start a comment line with `#` or `//`. A `;` ends a command, even inside quotes or a comment. Close quotes on the same line and pair each `func` with `endfunc` without nesting. The loader removes unlisted commands and logs them. Map arguments in campaign commands must name this mod's namespaced maps or `ending`. Check the [exact command allowlist](../spec/vfs.md#script-command-filter) before writing one. A map's `mover.script` has [its own rules](../spec/vfs.md#mover-scripts). What `nxmap` and the game's own map editor write already meets them.
