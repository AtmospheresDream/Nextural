# Make a map

This page starts with nothing and ends with a map of your own in the game. It has two rooms, a door, a shotgun and three enemies, and the exit opens when all three are dead. You draw it in Quarry, the map editor. You write no code and no text files.

If you would rather write the map as a text file and build it in a terminal, take [Without the editor](without-the-editor.md).

## 1. Get Quarry

You need your own copy of Zortch. You do not have to install Nextural to make a map, because Quarry brings what it needs.

1. Download Quarry 0.2.0 for [Windows](https://github.com/AtmospheresDream/Nextural/releases/download/quarry-0.2.0/quarry-0.2.0-windows.zip) or for [Linux](https://github.com/AtmospheresDream/Nextural/releases/download/quarry-0.2.0/quarry-0.2.0-linux.tar.gz).
2. Unpack all of it into a folder of its own. Do not take the folder of the game, and on Linux not `/tmp`.
3. Start `quarry.exe` on Windows or `quarry` on Linux. Windows may warn about it, because the program is not signed. Choose **More info**, then **Run anyway**.

At the first start Quarry asks what it should look like. This page shows the new window. **Classic** has the same tools with the same keys. Then it offers **Show me how to make a map**: a tour that shows you the window and builds a small map with you in ten steps. It is a good start. To go on with this page instead, choose **Let me look around myself**. The tour stays under **Help**.

Quarry looks for Zortch by itself. If it says that Zortch was not found, choose **Tools, Folder of Zortch** and take the folder with `Zortch.exe` in it. In Steam you find it with a right click on Zortch, **Manage, Browse local files**. On Linux the game also needs a few 32-bit libraries. The [README](../../README.md#play-on-linux-without-wine) names them.

## 2. A new mod

A map belongs to a mod, the folder that the game loads.

1. Choose **File, New mod** (Ctrl+N).
2. Type a name, such as `My Map`.
3. Click **Empty**, then **Create**.

The plan in the middle shows your map from above. It is empty, because everything is solid rock until you cut a room out of it. Beside it is the 3D view, what the player will see. The tabs under them, **Plan**, **Split** and **3D**, show one or both. A small square of the grid is 64 units wide, as wide as the player. The wheel makes the plan larger and smaller.

The tools are in the **Toolbox** on the left. The line at the bottom of the window says what the one in your hand does. **Properties** on the right has the values of what you have chosen, and the box under them explains the row you click.

The seven other plans beside **Empty** are small maps that are ready to play. They are good to take apart later.

## 3. Draw two rooms

1. Take **Room** (Shift+R). It is in your hand already when the map is empty.
2. On the plan, near the lower edge, drag a box about 10 squares wide and 8 high. It stays when you let go, and a lamp comes with it.
3. Click **Player start** in the Toolbox. Then click in the room, near its lower wall. The player looks up from there, to the other end of the room.
4. Take **Room** again. Drag a larger box above the first one, about 20 squares wide and 16 high. Leave two squares between them. Quarry puts a door into that gap.

![The second room, with the door to the first one](pictures/map-rooms.png)

If something goes wrong, Ctrl+Z takes it back, as many steps as you like. To change a room later, take the **Pointer** (Shift+S) and click it. Drag its white squares, or press **W** to move it, **E** to turn it and **R** to scale it.

If a room is too dark for you, click its lamp. On the right, **Reaches** says how far the light goes and **Brightness** how strong it is.

## 4. Put in the exit and play

1. Click into the field on top of the Toolbox, type `exit` and press Enter.
2. On the plan, click close to the upper wall of the large room. The button hangs on that wall.
3. Click the green triangle, **Play**. In Classic, open the list beside it and choose **Play from the start of the map**.

The first time takes a little longer, because Quarry makes a copy of the game for tests, about 300 MB. Your saved games and the game in Steam stay as they are.

The game's own keys work. Walk to the door, which opens by itself, and cross the large room to the red button. Stand right in front of it until the word `EXIT` appears, and press the use key, normally E. The map ends. Press Esc and the game closes, because there is no other map. Alt+F4 closes it at any time and brings you back to Quarry.

**F9** plays too, but starts where the 3D view stands. That saves you the way when you try something at the end of a map. To move the 3D view, hold the right mouse button in it, look with the mouse and fly with W A S D.

## 5. Enemies, and an exit that opens when they are dead

1. Click into the search field of the Toolbox, type `shotgun`, press Enter and click in front of the player. Do the same with `shells` and `soda`, beside it. A click into the field marks the old word, so you can type the next one over it.
2. Do it once more with `brute`. Click three times in the upper half of the large room. Hold the button each time and pull down a little, so that they look towards the door. To turn one later, click it with the **Pointer**, press **E** and pull its yellow arrow.
3. Take the **Pointer** (Shift+S) and drag a frame around the three brutes. Now all three are chosen. If the lamp is in the frame too, that does no harm.
4. Take **Connection** (Shift+C) and click the exit.

![Three brutes unlock the exit when all of them are dead](pictures/map-exit.png)

Violet lines now lead from the brutes to the exit and say "unlocks". From now on the button does nothing until the last of the three is dead. While you play, the game says how many are left, and then `Sector secure!`.

Press F7 to see what is wrong with the map. If it says "Nothing is wrong with this map", save with Ctrl+S and play it once more from the start.

## 6. Give it to a friend

**File, Make ZIP** builds the map and checks the mod. It asks where to put the file and suggests the name `my_map-1.0.0.zip`. **Back** leads back to your map. Your friend needs Zortch and [Nextural](../../README.md#install) and does this:

1. Unpack the file into the folder `mods` in the game's folder. There is then a file `mods/my_map/mod.txt`.
2. Start the game, choose **MODS → My Map → Enable**, and start the game again.
3. Choose **MODS → Campaigns → My Map**, then **New**.

You do the same if you want the map in your own game and not only in the copy for tests. From Nextural 1.1.0-beta.6 on, the game can also install the ZIP by itself: put it into `mods/from_disk` as it is and choose **MODS → From disk**. The game says what the mod can do and asks first.

## Other goals

| The exit opens when | What to do |
| --- | --- |
| A switch is pressed | Type `lever` or `push button` into the search field of the Toolbox, press Enter and click close to a wall. Then take **Connection**, click the switch and then the exit |
| The player gets to a place | Type `trigger box` into the search field, press Enter and drag a box over the place. Then take **Connection**, click the box and then the exit |
| All enemies are dead and the player is locked in with them | Begin a new map with the plan **Locked in** |
| Something that only a script can count | The script sends the number of the exit. [Without the editor](without-the-editor.md#other-goals) shows the line |

## The files of a map

Quarry keeps your mod in the folder `nextural-mods` in your home folder. The map itself is a text file there, `maps/map_first/plan.txt`. [Make a level](levels.md) explains what is in it, but you never have to open it.

The game reads other files, which are made from this one. Play and Make ZIP make them. [Without the editor](without-the-editor.md#the-files-of-a-map) has the list, in case one is missing or your map comes from another editor.

## Next steps

- [Quarry, the map editor](editor.md): what is where, with pictures.
- [Building a map](../editor/building.md): round rooms, tunnels, stairs, lifts, windows and lamps.
- [Things, connections and problems](../editor/things.md): enemies that wait for a call, keys, and what F7 can repair.
- [One good room](../design/room.md): what makes a room fun.
- [Campaigns and episodes](campaigns.md): more maps, music, sky and a story.
