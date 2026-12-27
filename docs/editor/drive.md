# Use Quarry from a script

```bash
editor/tests/stage 1280x720 build/editor/quarry --drive steps.txt
```

`stage` starts the command on a private display with a home folder of its own. `--drive FILE` does what the file says, one line after the other. `--drive -` reads the lines from standard input, so another program can wait for a picture and go on. The real mouse and keyboard do nothing in this mode, and no settings are read or written. The program ends at the end of the file with code 0, or at the first line that does not work with code 1, the number of the line and the reason.

A step starts when the window has nothing left to do and the views show the map as it is. `--sample` fills the panes with made-up content.

| Line | What it does |
| --- | --- |
| `size 1280 720` | size of the window |
| `scale 2` | size of the letters, for screens with fine dots |
| `colours dark` | `dark` or `light` |
| `move PLACE` | moves the mouse there |
| `click PLACE` | also `click PLACE right`, `twice PLACE`, `press PLACE middle`, `release` |
| `drag PLACE PLACE` | 12 steps, one in each frame. `drag PLACE by:40,0 middle` goes by a distance |
| `wheel 3 PLACE` | turns the wheel |
| `key Ctrl+Z` | one or more keys: `key Down Down Enter`. A letter is also typed |
| `hold Shift`, `let Shift` | keeps a key down, for clicks and drags too |
| `type TEXT` | types the rest of the line |
| `do view.grid` | a command by its word, the second column of the table in `commands.rs` |
| `open PATH` | like a file that is dropped on the window |
| `answer PATH` | the answer to the next question for a file. `answer none` drops it. Without it the dialog of the system opens |
| `see TEXT`, `miss TEXT` | fails if the text is not, or is, on the screen |
| `until TEXT` | waits up to 5 seconds for the text |
| `wait 200` | waits, in milliseconds |
| `picture FILE` | writes the window as a PNG |
| `list view` | prints the names and places of all parts whose name starts like this |
| `words` | prints every text on the screen |
| `say TEXT` | prints the text |
| `eye` | prints where the 3D view stands and where it looks |
| `report` | prints how long the frames since the last report took |
| `quit` | ends at once |

`PLACE` is `x,y` from the upper left corner, `@name` for the middle of a part, or `@name+x,y` from its corner. The name is the one the code gives to the button, field or view: `@tool.room`, `@view.2`, `@values.size.0`, `@menu.file`. A line in an open list is `@popup.` and its words in small letters with hyphens: `@popup.hide-the-rest`. A wrong name prints the ones that are close.

Lines that start with `#` are left out.
