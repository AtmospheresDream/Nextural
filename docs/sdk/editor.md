# Quarry, the map editor

Quarry is a program for drawing maps, for Linux and Windows. You draw rooms on a plan, put things into them, and see the result in 3D beside it. A whole campaign can be made in it, scripts included, and F9 starts the map in the game.

![The window of Quarry with a level of Ember Station](pictures/window.png)

These pictures were made without the game, so the walls are plain and monsters are boxes. Quarry looks in Steam and, on Windows, in places such as `C:\Games\Zortch`. If it cannot find the game, it says so on its first page and has a button to choose the folder.

## How do I do this?

| I want to | Do this |
| --- | --- |
| begin | Click **Show me how to make a map** at the first start, see [The first start](#the-first-start) |
| start the tour again | **Help, Make your first map**, see [The first start](#the-first-start) |
| change the look | **View, Look**, see [The first start](#the-first-start) |
| draw a room | Take **Room** and drag a box, see [Draw something new](../editor/building.md#draw-something-new) |
| get a door | Draw the next room beside the first, or take **Door** and click a wall between two rooms, see [Draw something new](../editor/building.md#draw-something-new) |
| move something | Click it and drag it, or one of its arrows, see [Move, turn, scale](#move-turn-scale) |
| turn something | Click it, press **E** and drag the ring, see [Move, turn, scale](#move-turn-scale) |
| make something larger | Click it, press **R** and drag a square, see [Move, turn, scale](#move-turn-scale) |
| copy something | Hold **Shift** while you drag it, or Ctrl+C and Ctrl+V, see [Change something](../editor/building.md#change-something) |
| put something exactly beside another part | Drag it close and it clicks there, see [The magnet](#the-magnet) |
| let go of the magnet | Hold **Ctrl** while you drag, see [The magnet](#the-magnet) |
| use the grid | **View, Snap to parts and grid**. `[` and `]` change its size, see [The magnet](#the-magnet) |
| choose the light | The row **Lighting** on the Map page, see [Light](#light) |
| put in an enemy that looks somewhere | Take **Thing**, choose the enemy, press in the room and pull to where he should look, see [Put a thing into the map](../editor/things.md#put-a-thing-into-the-map) |
| connect things | Take **Connect**, click what sets it off, then what should happen, see [Connect things](#connect-things) |
| write a script | **F4**, see [Scripts](#scripts) |
| play from here | **F9** starts where the 3D view stands, see [Play it](#play-it) |
| make a campaign | **Ctrl+M**, see [A whole campaign](#a-whole-campaign) |
| make a ZIP | **File, Make ZIP**, see [Make a map](make-a-map.md#6-give-it-to-a-friend) |
| find a key | **F1**, or [Keys and mouse](../editor/keys.md) |

## Get it

Quarry is a download of its own on the [releases page](https://github.com/AtmospheresDream/Nextural/releases): `quarry-0.2.0-linux.tar.gz` for Linux, `quarry-0.2.0-windows.zip` for Windows. Unpack it into a folder of its own and start `quarry` or `quarry.exe`. The Nextural that belongs to it lies beside it, so you do not have to install anything into the game. If you would rather build it yourself, see [Build Nextural from source](../building.md#the-map-editor).

On Windows it needs Vista with Service Pack 2 or newer. On every system it needs OpenGL 2.1 or later. If the driver has trouble with OpenGL 3.3, start Quarry with `--gl21`. The Windows program was only tried in Wine so far.

## The first start

Quarry asks what it should look like, and shows itself in each look. They can all do the same, with the same keys and the same files. View, Look changes them at any time.

![The page of the first start, with Above marked](pictures/looks.png)

| Look | What you see |
| --- | --- |
| **Above** | One large plan from above. What is dark is where you walk. The 3D view is small, Shift+Z makes it the large one |
| **Inside** | You stand in the map. The plan opens beside the 3D view while you draw |
| **Classic** | Four views and all values at once, as before |

Then choose **Show me how to make a map**. Quarry makes an empty map and goes through it with you in eight steps: a room, a lamp, a look round in 3D, the player, the exit, a shotgun, an enemy, and then you play it. It marks the place, takes the right tool and waits until you have done it. **Skip** leaves a step out, **Back** goes to the one before, Esc ends the tour. Help, Make your first map has it again. After the game it offers more: a second room behind a locked door, walls and light, and the ZIP for a friend.

![The first step of the tour](pictures/room.png)

[A first level](../editor/first-level.md) has the same steps by hand and goes a little further: two rooms, a door that opens when the enemy is dead, and a message. [Make a map](make-a-map.md) makes another small map with every step, from the download to the ZIP for a friend.

## What is where

This is Above. Inside has the same things in other places, and [Classic](#the-first-start) has four views and small pictures for the tools.

| Place | What it is for |
| --- | --- |
| Top | The menus, the name of the map, Undo, Save, and the number of problems |
| Left | The tools: Select, Room, Door, Block, Lift, Thing, Light, Connect, Texture, Cut. Below them the campaign page (Ctrl+M), Script (F4), Problems (F7) and the log of the last run (F8) |
| Over the plan | What the tool in hand does, and its options |
| Under the plan | Top, Front, Side and 3D change what the large view shows. Beside them the grid, the magnet, and Show, which hides and shows parts of the map |
| Right | Play, the 3D view, and the values of what you have chosen. If nothing is chosen, the title, music, sky and light of the map |

F1 shows the mouse and all keys on one page. [Keys and mouse](../editor/keys.md) has them all, with what Ctrl, Shift, Alt and Esc do while you drag. Tools, Keys changes them.

![The same level in the look Inside, with the tool Room](pictures/inside.png)

Rooms are cut out of solid rock, so a map has no leaks. Drag a box on the plan and let go: the room stays, and its white squares change it. If another room is near, a door comes with the new one. A room that nobody can get into is paler and says "No way in yet". [Building a map](../editor/building.md) has rooms with corners, round rooms, tunnels, pits, blocks, stairs, lifts and lamps.

## Move, turn, scale

Click a thing and it gets handles, on the plan and in 3D. **Move** (W) has an arrow for each direction, **Turn** (E) has rings, **Scale** (R) has squares. The three words stand over the plan in Above, under the tools in Inside, and in the strip over the views in Classic.

![Turn with an enemy: a ring, and a yellow arrow that he looks along](pictures/handles.png)

What has a front, such as an enemy or the player start, also has a yellow arrow with Turn. Pull its tip to where he should look. While you drag, **Shift** and an arrow make a copy, **Shift** keeps the shape with Scale, **Alt** scales from the middle, **Ctrl** lets go of the magnet and turns by any angle, and **Esc** drops the drag. A box room and what is chosen together with it turn by 90 degrees only. [Building a map](../editor/building.md#move-turn-and-scale) has the rest.

## The magnet

What you drag follows the mouse and clicks when it comes close to a side, a corner, a wall, the floor or the middle of something else. A pink line shows the place and a word names it.

![The shotgun clicks at the side of a block and in the middle of the room](pictures/magnet.png)

Hold **Ctrl** while you drag to let go of it once. **Shift+W**, or the tick **Snap** under the views, turns it off and on. In Classic it is the button with the magnet. It does not keep to the grid at first. If you want that, choose **View, Snap to parts and grid**, or the same in the list beside the magnet in Classic. `[` and `]` change the size of the grid. [Building a map](../editor/building.md#the-magnet) says more.

## Light

A new room comes with a lamp. More lamps are under the tool **Light**: click where one should hang. On the right are its colour, its brightness and how far it reaches.

![A lamp in Classic, with its values on the right](pictures/light.png)

How a map is lit is a choice of its own. Click into the empty rock, or on **Map** at the right, and look at the row **Lighting**. New maps have **Zortch**, the light of the game's own maps. It follows zlightmap by Mutantleg, who made the game, and is used with his permission. **Game** and **Quarry** are the two older settings, and a map keeps the one it has until you change it. The lamps you see while you work are close to it. **Map, Light as in the game** works it out in full. [Building a map](../editor/building.md#draw-something-new) says how lamps add up.

## Connect things

Nobody has to know numbers and signals. Take the tool Connect, click what sets something off, then what should happen.

![A Brute opens the door to the second room when it dies](pictures/connect.png)

Switches, dead enemies, trigger boxes, pick-ups and timers can open doors, start lifts, wake enemies, unlock the exit and more. [Things, connections and problems](../editor/things.md) tells the rest, also how F7 finds what is wrong with a map and repairs some of it.

## Scripts

F4 opens the script window. Without writing code, choose a thing, click when it should happen and then what: here a message when the Brute dies. What comes out is an ordinary [script](scripting.md) that you can go on writing.

![The script window with a message and the ready pieces](pictures/script.png)

It completes names while you type, underlines mistakes, knows the things of the map by their names, and shows what the script said in the last run. A script that you save while the game runs is read again at once. [Scripts in Quarry](../editor/scripts.md) has the details.

## A whole campaign

Ctrl+M shows all maps of the mod in the order of play, with a line from each exit to the next start. Here you make new maps, change their order, and set music, sky, story texts, files and the numbers of the enemies, the player and the difficulties.

![The campaign page with the three levels of Ember Station](pictures/campaign.png)

[A whole mod](../editor/campaign.md) describes this page, playing, ZIP files and publishing.

## Play it

The block **Play** starts the map from its start, **F9** where the 3D view stands. In Classic the button Play does what F9 does. Nothing has to be saved first. The list beside Play has the difficulty, weapons and keys to begin with, endless health and the whole campaign. Alt+F4 brings you back from the game. After the last map it closes when you press Esc, and End Game in its menu closes it too.

The game runs in a copy that belongs to Quarry, about 300 MB. Your saved games, your settings and the folder in Steam stay as they are. If your mod needs another one, Quarry takes it from the `mods` folder of your game.

## The same files as by hand

Quarry works on the files of the mod itself: `mod.txt`, the [plans](levels.md) and the scripts. [Without the editor](without-the-editor.md) shows how to write them yourself. It keeps everything in them that it does not know. You can go on in a text editor or with [an agent](agents.md) at the same time. A change from outside shows up at once, and if both sides have changed the same file, Quarry asks. Before each save the old file is put aside, and after a crash your work is offered again.

A plan made by hand or by `nextural-mcp` opens in Quarry, and `nxmap` builds what Quarry has saved.

## What it cannot do

New monsters, new weapons and achievements are not possible in any mod. Slanted ceilings and hilly ground are not in the editor. It does not open the maps of the game. A changed map needs a new start of the game, which F9 does by itself.
