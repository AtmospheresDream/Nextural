# A first level in Quarry

Quarry is a map editor for Zortch. Draw a map, then press F9 to play it. You need your own copy of the game. Quarry looks in Steam and, on Windows, in places such as `C:\Games\Zortch`. It only reads the game files.

## Start it

- **Linux:** double-click `quarry`, or type `./quarry` in this folder. It needs a distribution from 2022 or later (glibc 2.34). Quarry runs the game in Foehn, included in the same folder. Foehn needs a few 32-bit libraries. If Nextural's `tools/play` works, you already have them. If not, the [table in the README of Nextural](https://github.com/AtmospheresDream/Nextural#play-on-linux-without-wine) names the packages.
- **Windows:** unpack the whole ZIP file first, then double-click `quarry.exe`. It needs Windows Vista with Service Pack 2, Windows 7 with Service Pack 1, or a later version of Windows (32-bit or 64-bit). Your processor needs SSE2 (Pentium 4, Athlon 64 or newer). Windows may warn you because the program is unsigned and came from the internet. Choose **Run**, or on Windows 8 and later choose **More info** and then **Run anyway**.

On both systems Quarry needs OpenGL 2.1 or later. It tries OpenGL 3.3 first. If the window looks wrong, type `quarry.exe --gl21` on Windows or `./quarry --gl21` on Linux.

Keep these files together. Keep the folder out of `/tmp` and the game folder, where a mod could change the files. If you start only `quarry.exe` from inside the ZIP, the other files are missing and Play does not work.

## The first start

The first time you open Quarry, pick a look and a starting point.

1. **What should it look like?** The right half of the window previews each look. **Sandstone** puts the Toolbox on the left, the plan and 3D view in the middle, and the map list and properties on the right. **Olivine**, **Granite**, **Slate** and **Bluestone** use the same layout in different colours. **Classic** has four views and tool icons like Quarry 0.1. You get the same tools in every look. Switch at any time with View, Look.
2. **How do you want to begin?** Choose **Show me how to make a map**. Quarry opens an empty map and shows you round the window. Follow the red frame and the yellow notes. In ten steps you'll draw a room, add a lamp and look round in 3D. Try turning up the light and using Undo. Then put in a player start, an exit, a shotgun and a monster, and play the map. Press Esc to leave the tour. You can start it again from Help.

If Quarry can't find Zortch, use the button on this page to choose the game folder. You can build without the game, but the walls will be bare and Play won't work.

## Your first level by hand

This time you'll go a bit further than the tour. Kill the enemy in the first room to open the door to the second. Follow these steps in the new window. In Classic the tools are the small pictures at the left, and the player start, the exit, weapons and enemies are in the list for the **Thing** tool (Shift+E).

1. **New mod.** Choose **File, New mod** (Ctrl+N), type a name, click **Empty**, then **Create**. You see an empty plan from above. Everything is rock until you cut something out.
2. **Draw a room.** **Room** is already selected. Drag a box in the left half of the plan, about 12 squares wide and 10 high. Release the mouse to finish the room. It comes with a lamp.
3. **The player.** Click **Player start** in the Toolbox at the left, under **Start and exit**. Drag from near the left wall towards the right. That's the way you'll face when you start.
4. **The exit.** Click **Exit** below Player start, then click near the right wall to hang the exit button there.
5. **A gun and an enemy.** Click **Weapons** in the Toolbox to open the group. Click **Shotgun**, then in front of the player. Then open **Enemies**, click **Brute** and put him near the exit. Click the group name again to close it.
6. **Play.** Click the green triangle beside **From the start** on the toolbar. In Classic, open the list beside **Play** and choose **Play from the start of the map**. Quarry makes a test copy of the game the first time. When playing inside Quarry, the bar in the game view shows how far the light has got. Click **Stop** below it to cancel. Click the game, move with W A S D, look round with the mouse and press E to use a button. Inside Quarry, press **F10** to release the mouse and click **Stop**. The game also closes when you finish the last map or choose End Game. F9 starts you at the 3D camera instead.
7. **A second room.** Click **Room** (Shift+R) and drag a box to the right of the first one. Leave two squares between them. Look for the word Gap. Quarry puts a door there.
8. **Move the exit.** Click the **Pointer** (Shift+S), then the exit, so that it is yellow. Now drag it to the right wall of the new room.
9. **The door waits.** Click **Connection** (Shift+C), then the enemy, then the door. A violet line says "opens". The door now stays shut until you kill the enemy.
10. **A message, if you like.** Press Esc twice, click the enemy, then F4. Look for **Script** at the top of the Toolbox or at the bottom right in Classic. Click **dies**, then **show a message**, and type what it should say. F4 closes the script again.
11. **One wall.** Click the line of a wall on the plan. Only that wall turns yellow. Click **Texture** in Properties to change its texture. You'll need the game files.
12. **Look and play.** F7 shows what is wrong with the map. If it says "Nothing is wrong with this map", Ctrl+S saves. Then play it again.

If something goes wrong, Ctrl+Z takes back as many steps as you like. After a crash Quarry offers your work again.

Choose **File, Make ZIP** to pack your mod for friends. They'll need Nextural. Have them unpack the ZIP into their game's `mods` folder, start the game and choose **MODS**, your mod, **Enable** and **Start again**. To play, choose **MODS**, **Campaigns**, your campaign and **New**.

## Look around

| Where | What |
| --- | --- |
| 3D view | Hold the right mouse button to look round. Move with W A S D and hold Shift to go faster. Only Classic lets you fly through walls |
| The plan | The wheel zooms, the middle button moves the picture |
| `[` and `]` | a finer and a coarser grid |
| Shift+W | toggle the magnet. Hold Ctrl during a drag to ignore it for that drag |
| Shift+Z | maximise or restore the view under the pointer |
| Ctrl+E | go to the selection |
| H and U | hide the selection or show everything again |
| W, E, R | with the pointer over a view: the arrows to move, the rings to turn and the squares to scale what you have chosen |
| F1 | all keys on one page |

## More

- `docs/editor/keys.md` lists the keyboard and mouse controls.
- `docs/sdk/make-a-map.md` takes you from an empty map to a ZIP you can send to a friend, with pictures at each step.
- `docs/sdk/editor.md` shows where to find each tool and what it does.
- `docs/editor/building.md`, `docs/editor/things.md`, `docs/editor/textures.md`, `docs/editor/campaign.md` and `docs/editor/scripts.md` go through one part each.
- To try one of the mods in `examples`, drop its folder on the window or choose Open and select its `mod.txt`. Start with `two_rooms` for the smallest example or `shapes` for every shape and mechanism. `ember_station` is a whole campaign. `outskirts` is a timed course. `outposts` comes with nine level plans and 37 pictures, also in the [finished mod](https://nextural.dev/mods/outposts). `horde_coop` includes the plan for Bite Club. For scripts without maps, try `bottomless` or `hello_world`.

## What it cannot do

- New monsters, new weapons and achievements. No mod for Zortch can have them today.
- Slanted ceilings and hilly ground.
- Change the maps of the game itself.
- Update a running map. Press F9 to restart after changing the map. Script changes take effect while you play.

We built and tested Quarry on Linux. So far we've only tested the Windows build in Wine, including the Vista and Windows 7 settings. We haven't tried it on a real Windows machine.

The licences are in `LICENSE.md` and `THIRD_PARTY_LICENSES.md`.
