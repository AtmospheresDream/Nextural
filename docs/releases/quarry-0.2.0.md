**Quarry has two new looks and makes the first map with you.** Maps open as before, and whoever likes Quarry as it was keeps it with one click.

A map that you begin with 0.2.0 has the light of the game. Quarry 0.1.2 and older can open it, but not play it or make a ZIP of it. They say "Plan: lighting must be quarry or game". Your older maps keep their light and work in both.

## New

- **Two looks, Above and Inside.** Above has one large plan from above: what is dark is where you walk. Inside puts you into the map, and the plan opens beside it while you draw. The old window is still there as Classic, in light and dark. All three can do the same, with the same keys and the same files.
- **A page at the first start** where Quarry shows itself in each look. Later you change it under View, Look. If you have used Quarry before, the page comes once, Classic is marked, and Enter goes on as before.
- **A tour that makes your first map with you**, in eight steps, and at the end you play it. After that it offers a second room behind a locked door, walls and light, and a ZIP for your friends. It is also under Help.
- **Handles to move, turn and scale**, on the plan and in 3D, with W, E and R. Shift copies or keeps the shape, Alt scales from the middle, Ctrl turns by any angle. An enemy has an arrow that you pull to where he should look.
- **A magnet.** What you drag clicks at the sides, corners and middles of other parts, and a pink line shows where. Ctrl lets go of it. View, Snap to parts and grid brings back the grid.
- **New maps have the light of the game's own maps.** It follows zlightmap, the light program by Mutantleg, who made Zortch, and is used with his permission. To change an older map, choose Zortch in the row Lighting on the Map page.
- **A start page** in Above and Inside with your last mods as you left them, and eight plans to begin with.
- **[All keys and what the mouse does](https://github.com/AtmospheresDream/Nextural/blob/main/docs/editor/keys.md)** on one page, and [how to do what](https://github.com/AtmospheresDream/Nextural/blob/main/docs/sdk/editor.md#how-do-i-do-this) as a list.
- Two more enemies in the list: Bomb spider and Falling spider.

## Different

- **Letting go keeps a room.** Before, you had to press Enter, and drawing the next room threw the last one away. Ctrl+Z takes it back.
- **The game closes by itself** after the last map of a test, and with End Game in its menu. Before, only Alt+F4 brought you back.
- In Above and Inside, Play starts the map from its start. F9 still starts where the 3D view stands. In Classic nothing has changed.
- If a map has no start or no exit, Play opens Problems, where one click puts it in.
- New rooms are brighter, also in their corners.
- In Above and Inside, walls stop the camera. Alt and a click chooses what lies behind.
- The tour takes the place of the list "A first room".
- Many names are plainer, for example Snap to the grid is now Snapping. The keys are the same. [All names that changed](https://github.com/AtmospheresDream/Nextural/blob/main/docs/editor/keys.md#names-that-changed-in-020)

## Repaired

- Whoever started `quarry.exe` from inside the ZIP was told to install Nextural when he clicked Play. Now Quarry says at the start that the whole ZIP has to be unpacked.
- If saving fails, for example because the disk is full, a red sign says so.
- A click into a number marks the old one, so the new one does not end up in the middle of it.
- A ZIP no longer gets `.zip` twice, and never lands in the folder of the mod itself.
- The first right click on a thing opened a menu in which every line was grey.

## How to start it

- **Linux:** unpack `quarry-0.2.0-linux.tar.gz` into a folder of its own and start `quarry`. It needs a distribution from 2022 or later (glibc 2.34). To play a map it also needs a few 32-bit libraries. The [table in the README](https://github.com/AtmospheresDream/Nextural#play-on-linux-without-wine) names the packages.
- **Windows:** unpack the whole `quarry-0.2.0-windows.zip` into a folder of its own and start `quarry.exe`. It needs Vista with Service Pack 2 or a newer Windows. Windows may warn about it, because the program is not signed. Choose **More info**, then **Run anyway**.

Do not put the folder into the folder of the game.

It was not tried on a real Windows computer.
