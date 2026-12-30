# Use Quarry from a script

```bash
editor/tests/stage 1280x720 build/editor/quarry --drive steps.txt
```

`stage` runs the command on a private display with its own home folder. `--drive FILE` runs one line at a time. Use `--drive -` to read from standard input so another program can wait for a picture before sending the next line.

By default Quarry ignores the real mouse and keyboard in this mode. It neither reads nor writes settings. At the end of the file it exits with code 0. On the first failure it prints the line number and reason and exits with code 1.

Each step waits for the window to finish updating and all views to show the current map. `--sample` fills the panes with sample content.

| Line | What it does |
| --- | --- |
| `size 1280 720` | size of the window |
| `scale 2` | text size for high-resolution screens |
| `colours dark` | `dark` or `light` |
| `look sandstone` | `sandstone`, `olivine`, `granite`, `slate`, `bluestone` or `classic`. A script always starts in Classic |
| `hands` | from here on the real mouse and keyboard work too, for tests that press them through the system |
| `first` | opens the welcome screen with the current look selected. `first old` shows the version for returning users |
| `move PLACE` | moves the mouse there |
| `click PLACE` | also `click PLACE right`, `twice PLACE`, `press PLACE middle`, `release` |
| `drag PLACE PLACE` | 12 steps, one in each frame. `drag PLACE by:40,0 middle` goes by a distance |
| `wheel 3 PLACE` | turns the wheel |
| `key Ctrl+Z` | one or more keys: `key Down Down Enter`. A letter is also typed |
| `hold Shift`, `let Shift` | keeps a key down, for clicks and drags too |
| `type TEXT` | types the rest of the line |
| `do view.grid` | a command by its word, the second column of the table in `commands.rs` |
| `open PATH` | like a file that is dropped on the window |
| `open-near PATH` | opens a large plan and lets the next commands run while only nearby rooms are drawn |
| `whole` | waits for the full view again after `open-near` |
| `answer PATH` | supplies a path for the next file prompt. `answer none` cancels. Without an answer the system dialog opens |
| `see TEXT`, `miss TEXT` | `see` requires the text on screen. `miss` requires it to be absent |
| `until TEXT` | waits up to 5 seconds for the text |
| `wait 200` | waits, in milliseconds |
| `picture FILE` | writes the window as a PNG |
| `list view` | prints the names and places of all parts whose name starts like this |
| `words` | prints all visible text |
| `say TEXT` | prints the text |
| `eye` | prints the 3D camera position and direction |
| `eye 0 141 336 0 0` | sets the camera at x, y, z with yaw and pitch in degrees, then prints the result |
| `textures` | checks requested full textures, things, sky and OpenGL after a 3D view settles. Supply `--game` |
| `report` | prints how long the frames since the last report took |
| `quit` | ends at once |

`PLACE` is `x,y` from the upper left corner, `@name` for the middle of a part, or `@name+x,y` from its corner. The name is the one the code gives to the button, field or view: `@tool.room`, `@view.2`, `@values.size.0`, `@menu.file`. A line in an open list is `@popup.` and its words in small letters with hyphens: `@popup.hide-the-rest`. A line that is a command also has the word of the command, `@popup.view.hide-rest`, which stays the same when the words change. The names that menu lines had in 0.1.2 still work, such as `@popup.full-light` for Light as in the game. A wrong name prints the ones that are close.

In 0.2.0, [the tour](tour.md#names-for---drive) replaced the "A first room" list and its `@guide.*` names.

Lines that start with `#` are left out.

For the texture checks, run on a private display in a scratch copy of the examples folder. Give both scripts the path to Quarry and a private copy of the game. Keep the Play helpers beside Quarry.

- `editor/tests/texture-retry` denies read access to a mod picture shared by walls and floor. It checks for one warning and log entry, restores access and waits for the picture to return. Run as an ordinary Linux user.
- `editor/tests/texture-cycle` opens the first map in each of five mods in turn. It waits for an actual player report, stops Play, changes a texture and undoes the edit. It checks the pictures after each step. Pass `5` as the third argument for one round of all five mods. The default is 50 openings. The first lighting build of a large map may take several minutes.
