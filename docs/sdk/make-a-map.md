# Make a map

Build two rooms with a door between them. You'll start with a shotgun nearby and three enemies waiting in the next room. Kill all three to unlock the exit. Then give one wall its own texture.

You can do all of this in Quarry without writing code or editing text files.

If you would rather write the map as a text file and build it in a terminal, see [Without the editor](without-the-editor.md).

## 1. Get Quarry

You need your own copy of Zortch. Quarry comes with everything else you need, so you can make a map without installing Nextural.

1. Download Quarry 0.3.0 for [Windows](https://github.com/AtmospheresDream/Nextural/releases/download/quarry-0.3.0/quarry-0.3.0-windows.zip) or for [Linux](https://github.com/AtmospheresDream/Nextural/releases/download/quarry-0.3.0/quarry-0.3.0-linux.tar.gz).
2. Unpack the whole archive into a new folder outside the game folder. On Linux, keep it out of `/tmp` too.
3. Start `quarry.exe` on Windows or `quarry` on Linux. Windows may warn about it, because the program is not signed. Choose **More info**, then **Run anyway**.

Choose **Sandstone** when you first open Quarry to match the pictures here. The other colour schemes use the same layout. In **Classic**, tools are icons on the left. Click **Thing** (Shift+E) for enemies, weapons, the player start and the exit. See [The same places in Classic](editor.md#the-same-places-in-classic) for the full list.

Choose **Let me look around myself** to follow this guide. If you'd like a tour first, **Show me how to make a map** takes you round the window and helps you build a small map in ten steps. You can also start the tour later under **Help**.

If Quarry can't find Zortch, choose **Tools, Folder of Zortch** and select the folder containing `Zortch.exe`. To find it in Steam, right-click Zortch and choose **Manage, Browse local files**. On Linux you'll also need the 32-bit libraries listed in the [README](../../README.md#play-on-linux-without-wine).

## 2. A new mod

A map belongs to a mod, the folder that the game loads.

1. Choose **File, New mod** (Ctrl+N).
2. Type a name, such as `My Map`.
3. Click **Empty**, then **Create**.

| Where | What |
| --- | --- |
| Middle | The plan shows your map from above. It's empty because everything is solid rock until you cut a room out of it. The 3D view beside it shows what the player will see. Use **Plan**, **Split** and **3D** underneath to see one view or both |
| Left | The **Toolbox** with everything you can put into a map |
| Right | **Map Explorer** lists what's in the map. **Properties** below it shows the settings for your selection. Click a row for an explanation at the bottom |
| Bottom | **Problems** lists three errors in red. Each disappears as you add the missing room, player start or exit. In a small window, click **Problems** to see the list |
| Lowest line | What the current tool does |

A small square of the grid is 64 units wide, as wide as the player. Scroll to zoom. Hold the middle button and drag to move the plan.

The seven other plans beside **Empty** are small maps that are ready to play. They are good to take apart later.

## 3. Draw two rooms

1. On an empty map, Quarry selects **Room** for you. If you've picked another tool, click **Room** under **Build** in the Toolbox or press Shift+R.
2. On the plan, near the lower edge, drag a box about 10 squares wide and 8 high. Let go to finish the room. Quarry adds a lamp.
3. Click **Player start** in the Toolbox, under **Start and exit**. Then click in the room, near its lower wall. The player looks up from there, to the other end of the room.
4. Click **Room** again. Drag a larger box above the first one, about 20 squares wide and 16 high. Leave two squares between them. Quarry puts a door into that gap.

![The second room, with the door to the first one](pictures/map-rooms.png)

Press Ctrl+Z or click the **Undo** arrow on the toolbar to go back as many steps as you like.

To change a room later, click the **Pointer** (Shift+S), the first line of the Toolbox, and then the room. Drag its white squares, or press **W** to move it, **E** to turn it and **R** to scale it.

If a room is too dark for you, click its lamp with the Pointer. In Properties, **Reaches** says how far the light goes and **Brightness** how strong it is.

## 4. Put in the exit and play

1. Click **Exit** in the Toolbox, below **Player start**.
2. On the plan, click close to the upper wall of the large room. The button hangs on that wall.
3. Check the list beside the green triangle on the toolbar. Choose **From the start** and click the triangle to begin at the player start. In Classic, open the list beside **Play** and choose **Play from the start of the map**.

Allow a little extra time the first time you play. Quarry makes a test copy of the game (about 300 MB). It leaves your saves and the game in Steam alone.

If the game opens inside Quarry, click it to play. Walk up to the door and it'll open. Cross the large room and stand in front of the red button. When `EXIT` appears, press the use key (normally E) to finish the map. On the results screen, press fire. When you see `Custom episode complete!`, press Esc to return to Quarry. To stop early inside Quarry, press **F10** and click **Stop**. In a separate game window, press Alt+F4.

To test something at the far end of a map, move the 3D camera there and press **F9**. You'll start right there. Hold the right button in the 3D view to look round with the mouse and move with W A S D.

## 5. Enemies, and an exit that opens when they are dead

1. In the Toolbox, open **Weapons**. Click **Shotgun**, then click in front of the player.
2. Open **Ammunition and health**. Put **Shells** and **Soda** beside the shotgun in the same way. Scroll in the Toolbox if you need to. Click a group name again to close it.
3. Choose **Enemies**, then **Brute**. Place three brutes in the upper half of the large room. Drag down a little as you place each one so it faces the door. To turn one later, click it with the **Pointer**, press **E** and pull its yellow arrow.
4. Click the **Pointer** and drag a frame around the three brutes. It's fine if you catch the lamp in the selection too.
5. Click **Connection** (Shift+C) in the Toolbox, then the exit.

![Three brutes unlock the exit when all of them are dead](pictures/map-exit.png)

Violet lines now lead from the brutes to the exit and say "unlocks". From now on the button does nothing until the last of the three is dead. While you play, the game says how many are left, and then `Sector secure!`.

To find a tool by name, type `brute` in the field at the top of the Toolbox and press Enter. You're ready to place a brute. The list only shows matches until you click in the field and press Del.

Press F7 to see what is wrong with the map. If it says "Nothing is wrong with this map", save with Ctrl+S and play it once more from the start.

## 6. Give one wall a texture of its own

1. With the **Pointer**, click the line of the left wall of the large room on the plan. Only that wall turns yellow. Clicking inside the room selects the whole room.
2. In Properties, click the row **Texture**. Choose **Browse...** in the list that opens.
3. **Textures** now shows the game's textures. Type `brick` in the field on the right and click a picture to apply it. Quarry takes you back to Properties.
4. Press Ctrl+E to see the wall in 3D.

![The left wall of the large room is chosen alone](pictures/map-wall.png)

Drag the red arrow to make the room wider or narrower. Press Ctrl+Z to undo the change. [One wall alone](../editor/building.md#one-wall-alone) says how to choose several walls and how to copy the look of one.

## 7. Give it to a friend

**File, Make ZIP** builds the map and checks the mod. It asks where to put the file and suggests the name `my_map-1.0.0.zip`. Choose **Back** to return to your map. Send the ZIP and these steps to a friend who has Zortch and [Nextural](../../README.md#install).

1. Unpack the file into the folder `mods` in the game's folder. There is then a file `mods/my_map/mod.txt`.
2. Start the game, choose **MODS → My Map → Enable**, and start the game again.
3. Choose **MODS → Campaigns → My Map**, then **New**.

Follow the same steps to play outside Quarry. With Nextural 1.1.0-beta.6 or later, you can also put the ZIP in `mods/from_disk` as it is and choose **MODS → From disk**. The game says what the mod can do and asks first.

## Other goals

| The exit opens when | What to do |
| --- | --- |
| A switch is pressed | Open **Switches** in the Toolbox, click **Lever** or **Push button** and then close to a wall. Then click **Connection**, the switch and the exit |
| The player gets to a place | Open **Triggers** in the Toolbox, click **Trigger box** and drag a box over the place. Then click **Connection**, the box and the exit |
| All enemies are dead and the player is locked in with them | Begin a new map with the plan **Locked in** |
| Something that only a script can count | The script sends the number of the exit. [Without the editor](without-the-editor.md#other-goals) shows the line |

## The files of a map

Quarry keeps your mod in the folder `nextural-mods` in your home folder. The map itself is a text file there, `maps/map_first/plan.txt`. [Make a level](levels.md) explains what is in it, but you never have to open it.

Play and Make ZIP turn the plan into the files the game reads. [Without the editor](without-the-editor.md#the-files-of-a-map) has the list, in case one is missing or your map comes from another editor.

## Next steps

- [Quarry, the map editor](editor.md): what is where, with pictures.
- [Building a map](../editor/building.md): round rooms, tunnels, stairs, lifts, windows and lamps.
- [Things, connections and problems](../editor/things.md): enemies that wait for a call, keys, and what F7 can repair.
- [One good room](../design/room.md): what makes a room fun.
- [Campaigns and episodes](campaigns.md): more maps, music, sky and a story.
