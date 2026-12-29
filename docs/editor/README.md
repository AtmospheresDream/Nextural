# Quarry, the map editor

Quarry is a program of its own in `editor/`, in Rust, for Linux and Windows. It draws its window itself with OpenGL. SDL 3 opens the window and, on Linux, the file dialogs, and the reader and builder of maps is the crate `rust/nxmap`.

Quarry opens a mod, shows its maps from above, from the sides and in 3D, and checks them while you work. Its window has a Toolbox at the left, the map in the middle as a plan and in 3D, and the Map Explorer and Properties at the right. The older window with four views is still there and is called Classic. Rooms, doors, blocks, lifts and lights are drawn and changed in these views. The 3D view shows the textures, models and light of the game, scripts have a window of their own, and F9 starts the map in the game. The campaign page has the whole mod: the order of the maps, episodes, story and numbers. File, Make ZIP packs it for others.

The guide for authors, with pictures, is [docs/sdk/editor.md](../sdk/editor.md). Their first map is [docs/sdk/make-a-map.md](../sdk/make-a-map.md).

- [first-level.md](first-level.md): the first start, the tour, and a first level by hand. It is also the README of the download
- [keys.md](keys.md): every key and every use of the mouse. A test compares it with the program
- [building.md](building.md): how to draw and change rooms, doors, blocks, lifts and lights
- [things.md](things.md): put things into a map, change them, connect them, find them, and repair what is wrong
- [textures.md](textures.md): textures, your own pictures, models, sky and light
- [campaign.md](campaign.md): begin a mod, put its maps in order, story and numbers, play, make a ZIP, publish
- [scripts.md](scripts.md): the script window, with and without writing code
- [frame.md](frame.md): how the program is put together and where a new part goes
- [looks.md](looks.md): the window, its themes and the page of the first start, for people who work on them
- [tour.md](tour.md): every word of the tour and how it works, for people who work on it
- [drive.md](drive.md): how to use the program from a script, without a mouse
- [Working on Quarry](https://github.com/AtmospheresDream/Nextural/blob/main/editor/README.md): the modules, and how to add a command, a tool, a panel or a change

## Open and save

`quarry FOLDER` opens a mod, as do File, Open and dropping a file on the window. `mod.txt` and a single plan work too. The plan of a map is `plan.txt` in the folder of the map. If there is none, `plans/MAP.json` or `MAP.json` beside `mod.txt` is taken, and last `plan.json`. If the plan is moved to one of these places while it is open, Quarry goes on there. If a map gets a second plan, Quarry goes on with the one it would open at the next start, asks whose changes stay, and leaves the other file alone. The campaign page (Ctrl+M) lists the maps.

- Saving writes only the files that have changed, and in a plan only the lines that have changed. Quarry keeps the last 20 copies of each file in `copies`. If that disk is full, it tries to keep the old files in a new `.quarry-copies-…` folder beside the mod. The status bar gives its path. If the mod folder has moved, click Find folder and choose it where it is now. Quarry checks that it is the same folder. You can also put it back and save again.
- Save follows a plan link inside the mod. If two plans you changed lead to the same file, Quarry stops before writing either. Undo one edit or give the plans separate files and save again.
- If another program changes a file that has no unsaved changes, Quarry shows the new state at once. Undo takes it back. Like any new change, it clears Redo. If both have changed it, Quarry asks whose changes stay, but never while you type. The question waits until your hands rest, and Enter and Space answer it only after Tab. It asks for each file on its own, and keeps a copy of the other ones when it saves. If another program gives a map a new id or folder, your unsaved work goes along with the map.
- Work that is not saved is written to `rescue` a quarter of a second after each change. After a crash Quarry offers it at the next start, one mod after the other. Esc on that question changes nothing: Quarry asks again at the next start. If somebody else has changed the same file in the meantime, saving asks whose changes stay. This also works when the plan on the disk is broken. If the folder has moved, click Go on and choose its new location. If `mod.txt` has gone, Save restores it from the rescue file. For a loose plan that has moved, Go on brings back the edits and Save writes the plan under its old name.
- A file that you remove, from a map or from the list of files, stays on the disk until you save. Then it goes to `copies`.
- Groups are kept in the plan, as `"editor": {"group": 1}` in each row. What is hidden is not kept.

Quarry looks for Zortch in the Steam libraries and only reads from it. If it finds none, the first window says so and has a button to choose the folder. Tools, Folder of Zortch does the same later, and so does `--game FOLDER`. The folder above or below the right one is good enough. Without the game Quarry works too, with plain walls.

Quarry tries OpenGL 3.3 first. If the driver fails a start-up check or cannot show the first picture, Quarry tries 2.1. Use `--gl21` to go straight to OpenGL 2.1.

## Build

```bash
editor/sdl3/build
make editor
make editor-windows
```

The first line fetches SDL 3.4.22, checks its sum and builds it for linking into the program, for Linux and for 32-bit Windows. It needs `curl`, `cmake`, `ninja` and the headers of X11, Wayland, xkbcommon, D-Bus and IBus. It is needed once. The results are in `build/sdl3`. `SDL3_DIR` names another place. The programs are then `build/editor/quarry` and `build/editor/quarry.exe`.

`make editor` also builds the parts of Luau that read scripts, look for mistakes and know the names. They are in `third_party/luau` and need `g++`, or `i686-w64-mingw32-g++` for Windows.

To test the graphics fallback on Linux, run `cd editor && cargo build && tests/graphics target/debug`. The test uses Mesa on Xvfb and ImageMagick's `convert`. It hides OpenGL functions and interrupts the display while Quarry opens Two Rooms.

`make test-editor` runs the checks without a window. `make test-editor-window` opens Quarry on a display of its own (Xvfb) and uses it with the scripts in `editor/tests`. `JOBS=2` in front of it runs two at a time instead of all at once. Its pictures are then in `build/editor/pictures`. Each release build for Linux goes through `editor/tests/links`, which stops when the program needs a library that a player may not have, or a newer Linux than glibc 2.34. The one for Windows goes through `tools/windows/check`, which stops when it needs a newer Windows than Vista. [Windows Vista and 7](../old-windows.md) has more. Three functions would ask for a newer one: `build.rs` leaves out `pidfd_spawnp` and `pidfd_getpid`, which Rust can do without, and `src/older.rs` takes the older version of `hypot`.

## The download

```bash
tools/pack-quarry
```

This builds all of it, SDL too if it is missing, and writes to `build/quarry`: a folder and a `.tar.gz` for Linux, a `.zip` for Windows, and `SHA256SUMS`. Beside the program lie `nextural.dll`, the loader that F9 uses, `nextural-check` for the ZIP and the page Publish, and Foehn for Linux, together with the documents and the examples. This loader is newer than the published one with the number in `VERSION`, so it and Foehn get a name of their own, such as `1.1.0-beta.7-quarry.0.2.1`. A loader with such a name does not look for updates of itself. It can play together with the version at the front of its name, except on floors that the game builds by itself.

The pictures in `docs/sdk/pictures` come from three tests:

| Test | Pictures |
| --- | --- |
| `map-guide-pictures` | `looks`, `tour`, `room`, `window`, `campaign`, `magnet`, `handles`, `light`, `wall` |
| `map-first-hand` | `connect`, `script`. It does what [first-level.md](first-level.md) says |
| `map-make-a-map` | `map-rooms`, `map-exit`, `map-wall`. It does what [make-a-map.md](../sdk/make-a-map.md) says |

`editor/tests/run build/editor/quarry build/editor/pictures map-guide-pictures map-first-hand map-make-a-map` runs only these three. If one of the two guides changes, its test has to change with it. After a change of the look copy them from `build/editor/pictures`, reduce them to 256 colours with `convert -quantize Lab +dither -colors 256`, which keeps the thin pink line of the magnet, and write their sums into `tools/scan-binaries.txt`. They are made without the game, because nothing of the game may stand in this repository.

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
