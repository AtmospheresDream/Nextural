# Quarry, the map editor

In Quarry, draw a room on the plan and watch it take shape in 3D beside you. Press F9 to play it in Zortch. You can build a whole campaign here, scripts included, on Linux or Windows.

![The window of Quarry with a level of Ember Station](pictures/window.png)

These pictures were made without the game, so the walls are plain and monsters are boxes. Quarry looks in Steam and, on Windows, in places such as `C:\Games\Zortch`. If it cannot find the game, it says so on its first page and has a button to choose the folder.

## How do I do this?

The table shows the new layout. For the old window, see [In Classic](#the-same-places-in-classic). To find a tool while editing, open a map and choose **Help, Where do I find ...?** Click an entry to see a red frame round the tool.

| I want to | How | Key |
| --- | --- | --- |
| make my first map | **Help, Make your first map**. It goes through all of it with you | |
| draw a room | Click **Room** in the Toolbox and drag a box on the plan | Shift+R |
| get a door | Draw the next room beside the first, and a door comes with it. Or click **Door** and then the wall between two rooms | Shift+D |
| choose one wall | Click its line on the plan, or click the wall twice in 3D. See [One wall alone](#one-wall-alone) | |
| choose all walls of a room | Click the room, then **Edit, Choose all walls** | Ctrl+Shift+W |
| give a wall another texture | Choose the wall and click **Texture** in Properties. See [One wall alone](#one-wall-alone) | |
| put in a monster | Open **Enemies** in the Toolbox and click one. Press in the room and pull to where he should look | |
| put in a gun, food or a key | They are in the Toolbox too: **Weapons**, **Ammunition and health**, **Keys** | |
| hang up a lamp | Click **Light** in the Toolbox, then into the room | Shift+L |
| make the whole map brighter | Take the **Pointer**, click into the empty rock and type a larger number at **Base light** in Properties | |
| move something | Click it and drag it, or one of its arrows | W |
| turn something | Click it, press E and drag the ring | E |
| make something larger | Click it, press R and drag a square | R |
| change its name, colour or size | Click it. All about it stands in **Properties** | |
| copy something | Hold Shift while you drag it | Ctrl+C, Ctrl+V |
| take something back | Click the arrow **Undo** in the tool bar, as often as you like | Ctrl+Z |
| put something exactly beside another part | Drag it close and it clicks there. Hold Ctrl to let go. See [The magnet](#the-magnet) | |
| use the grid | Choose **To parts and grid** in the list beside the magnet | `[` and `]` |
| let a door wait for something | Click **Connection** in the Toolbox, then what has to happen first, then the door. See [Connect things](#connect-things) | Shift+C |
| write a script | **View, Script**. See [Scripts](#scripts) | F4 |
| find a thing by its name | **Edit, Find by name** | Ctrl+F |
| see what is wrong with the map | Click **Problems** at the bottom | F7 |
| play the map | Click the green triangle. F9 starts where the 3D view stands | F9 |
| make another map, or put them in order | **Map, All maps of this mod**. See [A whole campaign](#a-whole-campaign) | Ctrl+M |
| give it to a friend | **File, Make ZIP**. See [Make a map](make-a-map.md#7-give-it-to-a-friend) | |
| bring back a window that I closed | Click its name in the menu **View** | |
| change the look | **View, Look** | |
| see all keys | **Help, Keys on one page**, or [Keys and mouse](../editor/keys.md) | F1 |

## Get it

Download Quarry separately from the [releases page](https://github.com/AtmospheresDream/Nextural/releases): `quarry-0.3.0-linux.tar.gz` for Linux, `quarry-0.3.0-windows.zip` for Windows. Unpack it into a folder of its own and start `quarry` or `quarry.exe`. It comes with its own copy of Nextural. You don't have to install anything in the game folder. If you would rather build it yourself, see [Build Nextural from source](../building.md#the-map-editor).

On Windows it needs Vista with Service Pack 2 or newer. On every system it needs OpenGL 2.1 or later. If the driver has trouble with OpenGL 3.3, start Quarry with `--gl21`. So far we've only tested the Windows build in Wine.

## The first start

Quarry previews each look when you first open it. The same keys and files work in all of them. Switch at any time with View, Look.

![The page of the first start, with Sandstone marked](pictures/looks.png)

| Look | What you see |
| --- | --- |
| **Sandstone** | The new window. Every tool and every part has its name, and the map is there as a plan and in 3D |
| **Olivine** | The same window in olive green with light words |
| **Granite** | The same window in middle grey with dark fields |
| **Slate** | The same window in silver with dark bars |
| **Bluestone** | The same window in bright blue, with orange for what is chosen |
| **Classic** | The window of Quarry 0.1: four views, and small pictures for the tools |

Choose **Show me how to make a map**. Quarry opens an empty map and shows you round. The ten steps take you from drawing a room to playing it. You'll add a lamp, look round in 3D and try Undo after turning up the light. Then put in the player start and exit, a shotgun and a monster.

At the start of each step, click the tool in the red frame.

![The tour shows where Room is in the Toolbox](pictures/tour.png)

The frame moves to the map and the note tells you what to do there.

![The tour shows where to drag the first room](pictures/room.png)

Use **Skip** to miss a step or **Back** to repeat one. Esc ends the tour. Resume with **Help, Make your first map** or jump to any chapter with **Help, Chapters of the tour**. After the game you can add a second room behind a locked door, work on walls and lighting, or pack a ZIP for a friend.

[A first level](../editor/first-level.md) has the same steps by hand and goes a little further: two rooms, a door that opens when the enemy is dead, and a message. [Make a map](make-a-map.md) makes another small map with every step, from the download to the ZIP for a friend.

## What is where

| Place | What it is for |
| --- | --- |
| Top | The menus and the tool bars: new, open, save, undo, copy, the grid and the magnet, Move, Turn and Scale, and the green triangle that plays the map. Below them are the options of the tool in your hand |
| Left, **Toolbox** | The tools and everything that can stand in a map, in groups. A click on the line of a group opens and closes it. Click a thing and then the map, or drag it onto the map |
| Middle | The pages as tabs: the Start Page, the map, its script (F4) and all maps (Ctrl+M). Under the map are **Plan**, **Split** and **3D**, and **Show** hides and shows parts of it |
| Right, **Map Explorer** | The maps of your mod, and in the open map every room with its walls and what stands in it. A click chooses, a double click goes there. A right click on **Maps** has **New map** |
| Right, **Properties** | The values of what you have chosen. The box at the bottom says what the row you clicked is for. If nothing is chosen, it has the title, music, sky and light of the map |
| Bottom | **Problems** (F7), the **Log** of the last run (F8) and what the scripts said. A double click goes to the place |
| Lowest line | What the tool in your hand does, and where the mouse is |

Type `brute` at the top of the Toolbox and press Enter to start placing brutes. The list only shows matches. Click in the field and press Del to see all the groups again.

Click the cross to close a window. Reopen it from **View** or choose **View, Reset the window** to put everything back where it started.

F1 shows the mouse and all keys on one page. [Keys and mouse](../editor/keys.md) has them all, with what Ctrl, Shift, Alt and Esc do while you drag. **Tools, Keys** changes them.

Rooms are cut out of solid rock, so a map has no leaks. Drag a box on the plan and let go: the room stays, and its white squares change it. If another room is near, a door comes with the new one. [Building a map](../editor/building.md) has rooms with corners, round rooms, tunnels, pits, blocks, stairs, lifts and lamps.

### The same places in Classic

| New window | Classic |
| --- | --- |
| The tools in the Toolbox | The small pictures at the left. Hold the mouse over one to see its name. **Pointer** is called Select there, and **Connection** is called Connect |
| Enemies, weapons and all other things in the Toolbox | Behind the picture **Thing** (Shift+E), as a list at the lower right. Its left field picks a group, the right one finds a name |
| Plan, Split and 3D | Four views: 3D, Top, Front and Side. Shift+Z makes the one under the mouse large |
| Properties | The page **Selected** at the right. The values of the whole map are on the page **Map** beside it |
| Map Explorer | The flag at the top (Ctrl+M) has all maps, Ctrl+F lists what is in the open one |
| Show | The boxes to tick at the upper right |
| Problems, Log | The words at the lower left |
| The green triangle | **Play** starts at the camera. Choose the map start from the list beside it |

The keys are the same in both.

## Move, turn, scale

Click a thing and it gets handles, on the plan and in 3D. **Move** (W) has an arrow for each direction, **Turn** (E) has rings, **Scale** (R) has squares. They are three pictures in the tool bar. In Classic they have their names beside them, in the strip over the views.

![Turn with an enemy: a ring, and a yellow arrow that he looks along](pictures/handles.png)

When you choose Turn, anything that faces a particular way has a yellow arrow. Drag the tip to turn an enemy or set the way the player faces at the start.

Hold **Shift** while dragging a Move arrow to make a copy. With Scale, **Shift** keeps the proportions and **Alt** scales from the centre. **Ctrl** releases the magnet and lets you turn freely. Box rooms and anything selected with them still turn in 90 degree steps. Press **Esc** to cancel the drag. See [Building a map](../editor/building.md#move-turn-and-scale) for the other controls.

## One wall alone

Each wall of a room, its floor and its ceiling can be chosen by itself.

![One wall is chosen: yellow on the plan and in 3D, and alone in Properties](pictures/wall.png)

- **On the plan** click the line of the wall. A click inside the room takes the whole room.
- **In 3D** click the wall twice. The first click takes the room, the second one the wall.
- **In the Map Explorer** open the room with its plus sign and click the line of the wall.
- **Ctrl** and a click takes more walls, also of other rooms. Ctrl+Shift+W takes all walls of the room.

Properties then has the texture of this wall, how it is shifted, how large it is and how it is turned. Click **Texture**, then **Browse...**, and the next picture you click is on the wall. The arrow pushes the wall out and in. Ctrl+C on one wall and Ctrl+V on another copies the look. [Building a map](../editor/building.md#one-wall-alone) says the rest. It works in the same way in Classic.

## The magnet

Drag near a wall or corner and the selection snaps into place. The magnet also picks up sides, floors and centres. A pink line and a label show what you've snapped to.

![The shotgun clicks at the side of a block, exactly in its middle](pictures/magnet.png)

Hold **Ctrl** during a drag to ignore the magnet for that drag. **Shift+W**, or the button with the magnet, turns it off and on. To snap to the grid too, choose **To parts and grid** in the list beside the magnet. `[` and `]` change the size of the grid. [Building a map](../editor/building.md#the-magnet) says more.

## Light

A new room comes with a lamp. **Light** in the Toolbox makes more: click where one should hang. Properties has its colour, its brightness and how far it reaches.

![A lamp, with its values on the right](pictures/light.png)

Choose **Map → Light and map properties** and look for **Quality**. New maps start at **Normal**. Move a lamp and Quarry updates the shadows while you work. **High** takes longer. **Old style** gives hard shadows and **Off** lights the map evenly. In Classic, choose **Lighting** on the **Map** tab. Older maps keep their settings. See [building a map](../editor/building.md#draw-something-new) and [reflections](../editor/reflections.md).

## Connect things

Click **Connection** in the Toolbox (Shift+C), then the trigger and its target. Quarry handles the signal numbers for you.

![A Brute opens the door to the second room when it dies](pictures/connect.png)

Switches, dead enemies, trigger boxes, pick-ups and timers can open doors, start lifts, wake enemies, unlock the exit and more. [Things, connections and problems](../editor/things.md) tells the rest, also how F7 finds what is wrong with a map and repairs some of it.

## Scripts

Choose **View → Rules**. Click **Examples** to start with a rule and change the underlined words. For a guided try, choose **Help → Chapters of the tour → Your first rule**.

![In Two Rooms the vault door opens the first time Hollow 2 dies. Two seconds later the player sees Go!](pictures/rule.png)

Press F4 to open the script beside the map. Select a thing and look for **Script** at the top of the Toolbox (bottom right in Classic). Choose an event and an action. Here the Brute's death triggers a message. Quarry writes a [script](scripting.md) you can edit yourself.

![The script window with a message and the ready pieces](pictures/script.png)

Quarry knows the names of things on your map. It suggests names as you type and underlines mistakes. You can see the output from the last run below the script. Save while playing and the game reloads the script straight away. See [Scripts in Quarry](../editor/scripts.md) for details.

## A whole campaign

Ctrl+M shows all maps of the mod in the order of play, with a line from each exit to the next start. Here you make new maps, change their order, and set music, sky, story texts, files and the numbers of the enemies, the player and the difficulties. The small pictures beside **Maps** and **Files** say what they do when the mouse is over them.

![The campaign page with the three levels of Ember Station](pictures/campaign.png)

[A whole mod](../editor/campaign.md) describes this page, playing, ZIP files and publishing.

## Play it

Click the green triangle to try the map, including unsaved changes. Classic offers the camera and the map start. In the new window, while a single map runs inside Quarry, you can also choose **From the player** to restart where you stood. **F9** starts at the camera unless you chose **From the player**.

Click the game in the map area to play. **F10** releases the mouse. Click **Stop** to return to your map. **Game and plan** shows where you are. After the last map, press Fire on the results screen, then Esc on the next screen.

Use the list beside Play to choose a difficulty, starting weapons and keys, endless health or a full campaign run. Choose **In a window of its own** for a separate game window. Classic and the guided first map use a separate window too.

The game runs in a copy that belongs to Quarry, about 300 MB. Your saved games, your settings and the folder in Steam stay as they are. If your mod needs another one, Quarry takes it from the `mods` folder of your game.

## The same files as by hand

Quarry edits `mod.txt`, the [plans](levels.md) and scripts directly. It preserves fields it doesn't recognise. See [Without the editor](without-the-editor.md) to write the files yourself.

You can keep a text editor open or work with [an agent](agents.md) at the same time. Outside changes appear immediately. If both sides edited the same file, Quarry asks which version to keep. It backs up the old file before saving and offers to recover your work after a crash.

A plan made by hand or by `nextural-mcp` opens in Quarry, and `nxmap` builds what Quarry has saved.

## What it cannot do

New monsters, new weapons and achievements are not possible in any mod. Slanted ceilings and hilly ground are not in the editor. It does not open the maps of the game. A changed map needs a new start of the game, which F9 does by itself.
