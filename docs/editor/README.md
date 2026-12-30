# Quarry, the map editor

Open a mod in Quarry to see its maps from above, from the sides and in 3D. Quarry checks your work as you go. Press **F9** to play from the camera. While playing inside Quarry, choose **From the player** to restart where you stand instead. Click the game to play, press **F10** to release the mouse and click **Stop** to return to the map.

The Toolbox sits on the left. In the middle you can draw a room on the plan and see its textures, models and lighting in 3D. Map Explorer and Properties sit on the right. If you prefer the old four views, choose Classic.

Choose **Map → Light and map properties** to change the light for the whole map, even with a wall or a lamp selected. To hide the light while you work, untick **Show → Light preview** below the views. This leaves the map unchanged. In Classic, use the **Map** tab and the **Lighting** tick at the top right.

Try **View → Rules** to open a door when an enemy dies. Press **F4** to see the script. On the campaign page you can put maps in order, arrange episodes and edit the story and numbers. Choose File, Make ZIP to share your mod.

For a look round the editor with pictures, see [docs/sdk/editor.md](../sdk/editor.md). To build your first map, follow [docs/sdk/make-a-map.md](../sdk/make-a-map.md).

- [first-level.md](first-level.md): getting started with or without the tour. This is also the README in the download
- [keys.md](keys.md): keyboard and mouse controls, checked against Quarry by a test
- [building.md](building.md): how to draw and change rooms, doors, blocks, lifts and lights
- [things.md](things.md): how to place and connect things, then track down problems
- [textures.md](textures.md): textures, your own pictures, models, sky and light
- [Reflections](reflections.md) on floors, glass and water
- [Models and signs](thing-coverage.md) for each kind of object
- [Measuring large maps](large-maps.md) and the [results](large-map-results.md)
- [campaign.md](campaign.md): begin a mod, put its maps in order, story and numbers, play, make a ZIP, publish
- [scripts.md](scripts.md): how to add a rule or write a script
- [frame.md](frame.md): how the program is put together and where a new part goes
- [looks.md](looks.md): how the window, themes and welcome screen work
- [tour.md](tour.md): the tour script and how it works
- [drive.md](drive.md): how to use the program from a script, without a mouse
- [Working on Quarry](https://github.com/AtmospheresDream/Nextural/blob/main/editor/README.md): the modules, and how to add a command, a tool, a panel or a change

## Open and save

Run `quarry FOLDER`, choose File, Open or drop a file on the window. You can open `mod.txt` or a single plan. Ctrl+M lists the maps on the campaign page.

Quarry looks first for `plan.txt` in the map folder, then for `plans/MAP.json` or `MAP.json` beside `mod.txt` and finally for `plan.json`. If you move an open plan to one of these locations, Quarry follows it. If a map ends up with two plans, Quarry uses the one it would open next time, asks which changes to keep and leaves the other file alone.

- Quarry saves only changed files. In a plan it writes only the lines you changed. Quarry keeps the last 20 copies of each file in `copies`. If that disk is full, it tries to keep the old files in a new `.quarry-copies-…` folder beside the mod. The status bar gives its path. If the mod folder has moved, click Find folder and choose its new location. Quarry checks that it is the same folder. You can also put it back and save again.
- Save follows a plan link inside the mod. If two plans you changed lead to the same file, Quarry stops before writing either. Undo one edit or give the plans separate files and save again.
- If another program changes a file you haven't edited, Quarry shows the change straight away. You can undo it. Like any new edit, it clears Redo. If you've both edited the file, Quarry waits until you stop typing before asking which changes to keep. You have to press Tab before Enter or Space will answer. Quarry asks separately for each file and keeps a copy of the other version when you save. If another program changes a map's id or folder, your unsaved edits follow the map.
- Quarry writes unsaved work to `rescue` a quarter of a second after each change. When you reopen Quarry after a crash, it offers to recover one mod at a time. Press Esc to leave the decision until next time. If somebody else has changed the same file in the meantime, Quarry asks which changes to keep when you save. This also works when the plan on the disk is broken. If the folder has moved, click Go on and choose its new location. If `mod.txt` has gone, Save restores it from the rescue file. For a loose plan that has moved, Go on brings back the edits and Save writes the plan under its old name.
- If you remove a file from a map or the file list, it stays on disk until you save. Then it goes to `copies`.
- Groups are kept in the plan, as `"editor": {"group": 1}` in each row. Quarry forgets which things you hid.

Quarry looks for Zortch in your Steam libraries. It only reads the game files. If it can't find Zortch, choose the game folder on the welcome screen or later with Tools, Folder of Zortch. You can also use `--game FOLDER`. One folder above or below is close enough. You can work without the game if you don't mind plain walls.

Quarry tries OpenGL 3.3 first. If the driver fails a start-up check or cannot show the first picture, Quarry tries 2.1. Use `--gl21` to go straight to OpenGL 2.1.

## Build

Quarry is a standalone Rust program for Linux and Windows in `editor/`. SDL 3 opens the window and, on Linux, the file dialogs. Quarry draws the interface with OpenGL and uses the `rust/nxmap` crate to read and build maps.

```bash
editor/sdl3/build
make editor
make editor-windows
```

The first line fetches SDL 3.4.22, verifies the checksum and builds it for Linux and 32-bit Windows. It needs `curl`, `cmake`, `ninja` and the headers for X11, Wayland, xkbcommon, D-Bus and IBus. Rebuild SDL once if you built it before sound previews were added. On Linux, install the development headers for ALSA or PulseAudio before building SDL for playback. The files go in `build/sdl3` unless you set `SDL3_DIR`. The two make commands produce `build/editor/quarry` and `build/editor/quarry.exe`.

`make editor` also builds the parts of Luau that parse scripts, check for errors and resolve names. They are in `third_party/luau` and need `g++`, or `i686-w64-mingw32-g++` for Windows.

To test the graphics fallback on Linux, run `cd editor && cargo build && tests/graphics target/debug`. The test uses Mesa on Xvfb and ImageMagick's `convert`. It hides OpenGL functions and interrupts the display while Quarry opens Two Rooms.

`make test-editor` runs the checks without a window. `make test-editor-window` opens Quarry on a display of its own (Xvfb) and uses it with the scripts in `editor/tests`. `JOBS=2` in front of it runs two at a time instead of all at once. Its pictures are then in `build/editor/pictures`. Each release build for Linux goes through `editor/tests/links`, which stops when the program needs a library that a player may not have, or a newer Linux than glibc 2.34. The one for Windows goes through `tools/windows/check`, which stops when it needs a newer Windows than Vista. [Windows Vista and 7](../old-windows.md) has more. Three functions would ask for a newer one: `build.rs` leaves out `pidfd_spawnp` and `pidfd_getpid`, which Rust can do without, and `src/older.rs` takes the older version of `hypot`.

## The download

```bash
tools/pack-quarry
```

This builds all of it, SDL too if it is missing, and writes to `build/quarry`: a folder and a `.tar.gz` for Linux, a `.zip` for Windows, and `SHA256SUMS`. Alongside Quarry you'll find `nextural.dll`, the loader that F9 uses, `nextural-check` for the ZIP and the page Publish, and Foehn for Linux, together with the documents and the examples. This loader is newer than the published one with the number in `VERSION`, so it and Foehn get a name of their own, such as `1.1.0-beta.11-quarry.0.3.0`. Loaders with these version names don't check for updates. It can play together with the version at the front of its name, except on floors that the game builds by itself.

The pictures in `docs/sdk/pictures` come from four tests:

| Test | Pictures |
| --- | --- |
| `map-guide-pictures` | `looks`, `tour`, `room`, `window`, `campaign`, `magnet`, `handles`, `light`, `wall` |
| `map-rules-edit` | `rule`, a door that opens when a Hollow dies |
| `map-first-hand` | `connect`, `script`. It does what [first-level.md](first-level.md) says |
| `map-make-a-map` | `map-rooms`, `map-exit`, `map-wall`. It does what [make-a-map.md](../sdk/make-a-map.md) says |

`editor/tests/run build/editor/quarry build/editor/pictures map-guide-pictures map-rules-edit map-first-hand map-make-a-map` runs just these four. If one of the two guides changes, its test has to change with it. After a change of the look copy them from `build/editor/pictures`, reduce them to 256 colours with `convert -quantize Lab +dither -colors 256`, which keeps the thin pink line of the magnet, and write their sums into `tools/scan-binaries.txt`. Take these pictures without the game. This repository must stay free of game content.

## Where it keeps things

| What | Linux | Windows |
| --- | --- | --- |
| `settings.txt`: look, colours, size, keys, the last ten files, the author, the folder of Zortch | `~/.config/quarry` | `%APPDATA%\Quarry` |
| `copies`: what a file was before it was saved | `~/.local/share/quarry` | `%LOCALAPPDATA%\Quarry` |
| `rescue`: work that was not saved | `~/.local/share/quarry` | `%LOCALAPPDATA%\Quarry` |
| `made`: maps that are built already, can be deleted | `~/.local/share/quarry` | `%LOCALAPPDATA%\Quarry` |
| `game`: the copy of Zortch for tests, can be deleted | `~/.local/share/quarry` | `%LOCALAPPDATA%\Quarry` |
| `last`: a picture and the name of the map you last worked on in each of the last ten mods, for the first window. Can be deleted | `~/.local/share/quarry` | `%LOCALAPPDATA%\Quarry` |
| `crash.txt`: the last crash | `~/.local/share/quarry` | `%LOCALAPPDATA%\Quarry` |

`settings.txt` has one setting in each line. `grey_letters yes` turns off the coloured edges of small letters.
