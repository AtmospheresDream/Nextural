# Quarry, the map editor

Quarry is a program for drawing maps, for Linux and Windows. It has four views, tools on the left, and the values of the chosen thing on the right. A whole campaign can be made in it, scripts included, and F9 starts the map in the game.

![The window of Quarry with a level of Ember Station](pictures/window.png)

These pictures were made without the game, so the walls are plain and monsters are boxes. Quarry looks in Steam and, on Windows, in places such as `C:\Games\Zortch`. If it cannot find the game, click the message at the bottom or choose **Tools, Folder of Zortch**.

## Get it

Quarry is a download of its own on the [releases page](https://github.com/AtmospheresDream/Nextural/releases): `quarry-0.1.2-linux.tar.gz` for Linux, `quarry-0.1.2-windows.zip` for Windows. Unpack it into a folder of its own and start `quarry` or `quarry.exe`. The Nextural that belongs to it lies beside it, so you do not have to install anything into the game. If you would rather build it yourself, see [Build Nextural from source](../building.md#the-map-editor).

On Windows it needs Vista with Service Pack 2 or newer. On every system it needs OpenGL 2.1 or later. If the driver has trouble with OpenGL 3.3, start Quarry with `--gl21`. The Windows program was only tried in Wine so far.

## What is where

| Place | What it is for |
| --- | --- |
| Bar at the top | Grid, snapping, undo, hide and show. On the right the campaign page, Save, the number of problems, and Play |
| Left | The tools: Select, Room, Door, Block, Lift, Thing, Light, Connect, Texture, Cut |
| Strip above the views | What belongs to the tool in hand |
| Views | 3D, Top, Front and Side. A click on the name changes what a view shows, Shift+Z makes one large |
| Right | The texture in hand, what the views show, and the page Selected with all values of the chosen thing. The page Map has music, sky and light |
| Below | Script (F4), Problems (F7) and the log of the last run (F8) |

F1 shows the mouse and all keys on one page. Tools, Keys changes them.

## A first level

A new mod begins with one of eight maps. If you take the empty one, a short guide leads you through the first room. [A first level](../editor/first-level.md) goes on from there: two rooms, a door that opens when the enemy is dead, and a message. It takes about ten minutes. [Make a map](make-a-map.md) goes through another small map with every step, from the download to the ZIP for a friend.

Rooms are cut out of solid rock, so a map has no leaks. Drag a box in any flat view, correct it with the white squares in every view, and keep it with Enter.

![A new room in all four views, before Enter](pictures/room.png)

If another room is near, a door comes with the new one. [Building a map](../editor/building.md) has rooms with corners, round rooms, tunnels, pits, blocks, stairs, lifts and lamps.

## Connect things

Nobody has to know numbers and signals. Take the tool Connect, click what sets something off, then what should happen.

![A Gunbot opens the door to the second room when it dies](pictures/connect.png)

Switches, dead enemies, trigger boxes, pick-ups and timers can open doors, start lifts, wake enemies, unlock the exit and more. [Things, connections and problems](../editor/things.md) tells the rest, also how F7 finds what is wrong with a map and repairs some of it.

## Scripts

F4 opens the script window. Without writing code, choose a thing, click when it should happen and then what: here a message when the Gunbot dies. What comes out is an ordinary [script](scripting.md) that you can go on writing.

![The script window with a message and the ready pieces](pictures/script.png)

It completes names while you type, underlines mistakes, knows the things of the map by their names, and shows what the script said in the last run. A script that you save while the game runs is read again at once. [Scripts in Quarry](../editor/scripts.md) has the details.

## A whole campaign

Ctrl+M shows all maps of the mod in the order of play, with a line from each exit to the next start. Here you make new maps, change their order, and set music, sky, story texts, files and the numbers of the enemies, the player and the difficulties.

![The campaign page with the three levels of Ember Station](pictures/campaign.png)

[A whole mod](../editor/campaign.md) describes this page, playing, ZIP files and publishing.

## Play it

F9 starts the game where the 3D view looks. Nothing has to be saved first. The arrow beside Play has the difficulty, weapons and keys to begin with, endless health, the start of the map and the whole campaign.

The game runs in a copy that belongs to Quarry, about 300 MB. Your saved games, your settings and the folder in Steam stay as they are. If your mod needs another one, Quarry takes it from the `mods` folder of your game.

## The same files as by hand

Quarry works on the files of the mod itself: `mod.txt`, the [plans](levels.md) and the scripts. [Without the editor](without-the-editor.md) shows how to write them yourself. It keeps everything in them that it does not know. You can go on in a text editor or with [an agent](agents.md) at the same time. A change from outside shows up at once, and if both sides have changed the same file, Quarry asks. Before each save the old file is put aside, and after a crash your work is offered again.

A plan made by hand or by `nextural-mcp` opens in Quarry, and `nxmap` builds what Quarry has saved.

## What it cannot do

New monsters, new weapons and achievements are not possible in any mod. Slanted ceilings and hilly ground are not in the editor. It does not open the maps of the game. A changed map needs a new start of the game, which F9 does by itself.
