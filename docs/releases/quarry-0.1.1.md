**Quarry is a map editor for Zortch: you draw rooms, put doors, enemies and lifts into them, and play the map with one key.** This version is the first one for Windows. It also brings fights that start when you want them to, and light that fades like in the game.

Maps from 0.1.0 open as before and look the same until you change them.

## New

- **Quarry for Windows**, for Vista with Service Pack 2 and every Windows after it, 32-bit or 64-bit.
- **Enemies that wait.** Connect a button, a pane or a door to an enemy. Under Starts choose "Not there until called" or "Asleep until called". The death of one group can call the next.
- **Problems knows about calls.** It says when nobody can call an enemy, on each difficulty, and when a key or a gate leaves a level that cannot be finished.
- **Light like in the game.** Lamps in new maps fade to the edge of their reach, and a doorway is lit on both sides up to the leaf. Older maps keep their light. To change that, open Map and choose Lighting.
- **A hint for maps that are too bright.** If almost no floor is dark, Problems says so once. You can dismiss it for a map.
- **Jumping enemies.** Add jump nodes in the menu Map puts landings at ledges. You move them with Select.
- **Drop** (Ctrl+D) puts things on the floor or ledge below them. **Repeat** (Ctrl+Shift+D) makes a row. A fight that is repeated or copied gets its own counter.
- **Find a tag** (Ctrl+Shift+F) shows who calls and who answers.
- **A door with its frame** in one step (Ctrl+Shift+B), and paint for all faces that point the same way (Ctrl+Shift+A).
- Y takes a height from a surface, K locks what is selected, Ctrl+K locks its kind, Shift+T picks things through a wall.
- **Quarry for Windows.** This is the first version with a download for Windows, 32-bit or 64-bit.
- Quarry also runs where the graphics driver offers only OpenGL 2.1, and looks nearly the same there. If the window looks wrong, start it with `--gl21`.
- On Windows, Quarry looks for Zortch in Steam and in the usual folders, such as `C:\Games\Zortch`. If it finds no game, on any system, the walls are grey and the line at the bottom says so. Click it to choose the folder.

## Repaired

- Copying a map keeps its music. Renaming a map that another one leads to keeps its script and its name.
- Quarry finds its rescued work again after the folder was moved.
- Quarry writes the whole level before it replaces the older one.

## How to start it

- **Linux:** unpack `quarry-0.1.1-linux.tar.gz` into a folder of its own and start `quarry`. It needs a distribution from 2022 or later (glibc 2.34). To play a map it also needs a few 32-bit libraries. The [table in the README](https://github.com/AtmospheresDream/Nextural#play-on-linux-without-wine) names the packages.
- **Windows Vista with Service Pack 2, Windows 7 with Service Pack 1, or newer:** unpack the whole `quarry-0.1.1-windows.zip` into a folder of its own and start `quarry.exe`. Windows may warn about it, because the program is not signed. Choose **More info**, then **Run anyway**.

Do not put the folder into the folder of the game.

## Known problems

- In the 3D view the red arrow for moving can cover part of the word at a connection.
- Problems cannot follow every script and every chain of switches. If it calls a way closed that you can walk, play the map and trust the game.
- The [known problems of 0.1.0](https://github.com/AtmospheresDream/Nextural/releases/tag/quarry-0.1.0) that are not named above are still there.

It was not tried on a real Windows computer.
