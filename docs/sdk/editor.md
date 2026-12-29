# Quarry, the map editor

Quarry is a program for drawing maps, for Linux and Windows. You draw rooms on a plan, put things into them, and see the result in 3D beside it. A whole campaign can be made in it, scripts included, and F9 starts the map in the game.

![The window of Quarry with a level of Ember Station](pictures/window.png)

These pictures were made without the game, so the walls are plain and monsters are boxes. Quarry looks in Steam and, on Windows, in places such as `C:\Games\Zortch`. If it cannot find the game, it says so on its first page and has a button to choose the folder.

## How do I do this?

This list is for the new window. [In Classic](#the-same-places-in-classic) says where the same things are in the old one. The program has a list like this too: open a map and choose **Help, Where do I find ...?** Click a line there, and a red frame shows you the place.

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

Quarry is a download of its own on the [releases page](https://github.com/AtmospheresDream/Nextural/releases): `quarry-0.2.1-linux.tar.gz` for Linux, `quarry-0.2.1-windows.zip` for Windows. Unpack it into a folder of its own and start `quarry` or `quarry.exe`. The Nextural that belongs to it lies beside it, so you do not have to install anything into the game. If you would rather build it yourself, see [Build Nextural from source](../building.md#the-map-editor).

On Windows it needs Vista with Service Pack 2 or newer. On every system it needs OpenGL 2.1 or later. If the driver has trouble with OpenGL 3.3, start Quarry with `--gl21`. The Windows program was only tried in Wine so far.

## The first start

Quarry asks what it should look like, and shows itself in each look. All of them can do the same, with the same keys and the same files. View, Look changes them at any time.

![The page of the first start, with Sandstone marked](pictures/looks.png)

| Look | What you see |
| --- | --- |
| **Sandstone** | The new window. Every tool and every part has its name, and the map is there as a plan and in 3D |
| **Olivine** | The same window in olive green with light words |
| **Granite** | The same window in middle grey with dark fields |
| **Slate** | The same window in silver with dark bars |
| **Bluestone** | The same window in bright blue, with orange for what is chosen |
| **Classic** | The window of Quarry 0.1: four views, and small pictures for the tools |

Then choose **Show me how to make a map**. Quarry makes an empty map, walks once round the window with you and says what is where. Then you make the map in ten small steps: a room, a lamp, a look round in 3D, a brighter lamp, Undo, the player, the exit, a shotgun, a monster, and then you play it.

Each step first shows you where the thing is. There is a red frame round it, and you click it.

![The tour shows where Room is in the Toolbox](pictures/tour.png)

Then the note says what to do with it, and the red frame is in the map.

![The tour shows where to drag the first room](pictures/room.png)

**Skip** leaves a step out, **Back** goes to the one before, Esc ends the tour. **Help, Make your first map** has it again, and **Help, Chapters of the tour** begins where you like. After the game there is more: a second room behind a locked door, walls and light, and the ZIP for a friend.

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

The field on top of the Toolbox finds a thing by its name: type `brute` and press Enter, and it is in your hand. The list then shows only what fits. To see all groups again, click into the field and press Del.

A window that you do not need closes with its cross. The menu **View** brings it back, and **View, Reset the window** puts all windows back in their places.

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
| The green triangle | **Play** starts where the 3D view stands. The list beside it has **Play from the start of the map** |

The keys are the same in both.

## Move, turn, scale

Click a thing and it gets handles, on the plan and in 3D. **Move** (W) has an arrow for each direction, **Turn** (E) has rings, **Scale** (R) has squares. They are three pictures in the tool bar. In Classic they have their names beside them, in the strip over the views.

![Turn with an enemy: a ring, and a yellow arrow that he looks along](pictures/handles.png)

What has a front, such as an enemy or the player start, also has a yellow arrow with Turn. Pull its tip to where he should look. While you drag, **Shift** and an arrow make a copy, **Shift** keeps the shape with Scale, **Alt** scales from the middle, **Ctrl** lets go of the magnet and turns by any angle, and **Esc** drops the drag. A box room and what is chosen together with it turn by 90 degrees only. [Building a map](../editor/building.md#move-turn-and-scale) has the rest.

## One wall alone

Each wall of a room, its floor and its ceiling can be chosen by itself.

![One wall is chosen: yellow on the plan and in 3D, and alone in Properties](pictures/wall.png)

- **On the plan** click the line of the wall. A click inside the room takes the whole room.
- **In 3D** click the wall twice. The first click takes the room, the second one the wall.
- **In the Map Explorer** open the room with its plus sign and click the line of the wall.
- **Ctrl** and a click takes more walls, also of other rooms. Ctrl+Shift+W takes all walls of the room.

Properties then has the texture of this wall, how it is shifted, how large it is and how it is turned. Click **Texture**, then **Browse...**, and the next picture you click is on the wall. The arrow pushes the wall out and in. Ctrl+C on one wall and Ctrl+V on another copies the look. [Building a map](../editor/building.md#one-wall-alone) says the rest. It works in the same way in Classic.

## The magnet

What you drag follows the mouse and clicks when it comes close to a side, a corner, a wall, the floor or the middle of something else. A pink line shows the place and a word names it.

![The shotgun clicks at the side of a block, exactly in its middle](pictures/magnet.png)

Hold **Ctrl** while you drag to let go of it once. **Shift+W**, or the button with the magnet, turns it off and on. It does not keep to the grid at first. If you want that, choose **To parts and grid** in the list beside the magnet. `[` and `]` change the size of the grid. [Building a map](../editor/building.md#the-magnet) says more.

## Light

A new room comes with a lamp. **Light** in the Toolbox makes more: click where one should hang. Properties has its colour, its brightness and how far it reaches.

![A lamp, with its values on the right](pictures/light.png)

How a map is lit is a choice of its own. Take the **Pointer** and click into the empty rock, or in Classic on **Map** at the right. Properties then has the row **Lighting**. New maps have **Zortch**, the light of the game's own maps. It follows zlightmap by Mutantleg, who made the game, and is used with his permission. **Game** and **Quarry** are the two older settings, and a map keeps the one it has until you change it. The lamps you see while you work are close to it. **Map, Light as in the game** works it out in full. [Building a map](../editor/building.md#draw-something-new) says how lamps add up.

## Connect things

Nobody has to know numbers and signals. Click **Connection** in the Toolbox (Shift+C), then what sets something off, then what should happen.

![A Brute opens the door to the second room when it dies](pictures/connect.png)

Switches, dead enemies, trigger boxes, pick-ups and timers can open doors, start lifts, wake enemies, unlock the exit and more. [Things, connections and problems](../editor/things.md) tells the rest, also how F7 finds what is wrong with a map and repairs some of it.

## Scripts

F4 opens the script beside the map. You do not have to write code. Choose a thing, and the Toolbox has the group **Script** at its top. Click when it should happen and then what: here a message when the Brute dies. In Classic these pieces are at the lower right. What comes out is an ordinary [script](scripting.md) that you can go on writing.

![The script window with a message and the ready pieces](pictures/script.png)

It completes names while you type, underlines mistakes, knows the things of the map by their names, and shows what the script said in the last run. A script that you save while the game runs is read again at once. [Scripts in Quarry](../editor/scripts.md) has the details.

## A whole campaign

Ctrl+M shows all maps of the mod in the order of play, with a line from each exit to the next start. Here you make new maps, change their order, and set music, sky, story texts, files and the numbers of the enemies, the player and the difficulties. The small pictures beside **Maps** and **Files** say what they do when the mouse is over them.

![The campaign page with the three levels of Ember Station](pictures/campaign.png)

[A whole mod](../editor/campaign.md) describes this page, playing, ZIP files and publishing.

## Play it

The green triangle starts the map from its start, or from the camera if you choose that in the list beside it. **F9** always starts where the 3D view stands. In Classic the button Play does what F9 does. Nothing has to be saved first. The list beside Play has the difficulty, weapons and keys to begin with, endless health and the whole campaign. Alt+F4 brings you back from the game. After the last map it closes when you press Esc, and End Game in its menu closes it too.

The game runs in a copy that belongs to Quarry, about 300 MB. Your saved games, your settings and the folder in Steam stay as they are. If your mod needs another one, Quarry takes it from the `mods` folder of your game.

## The same files as by hand

Quarry works on the files of the mod itself: `mod.txt`, the [plans](levels.md) and the scripts. [Without the editor](without-the-editor.md) shows how to write them yourself. It keeps everything in them that it does not know. You can go on in a text editor or with [an agent](agents.md) at the same time. A change from outside shows up at once, and if both sides have changed the same file, Quarry asks. Before each save the old file is put aside, and after a crash your work is offered again.

A plan made by hand or by `nextural-mcp` opens in Quarry, and `nxmap` builds what Quarry has saved.

## What it cannot do

New monsters, new weapons and achievements are not possible in any mod. Slanted ceilings and hilly ground are not in the editor. It does not open the maps of the game. A changed map needs a new start of the game, which F9 does by itself.
