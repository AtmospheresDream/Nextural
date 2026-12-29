# A first level in Quarry

Quarry is a map editor for Zortch. You draw maps and play them with one key. You need your own copy of the game. Quarry looks in Steam and, on Windows, in places such as `C:\Games\Zortch`. It only reads the game files.

## Start it

- **Linux:** double-click `quarry`, or type `./quarry` in this folder. It needs a distribution from 2022 or later (glibc 2.34). The game runs in Foehn, which lies beside it and needs a few 32-bit libraries. If you can play Zortch with `tools/play` of Nextural, you have them. If not, the [table in the README of Nextural](https://github.com/AtmospheresDream/Nextural#play-on-linux-without-wine) names the packages.
- **Windows:** unpack the whole ZIP file first, then double-click `quarry.exe`. It needs Windows Vista with Service Pack 2, Windows 7 with Service Pack 1, or a newer Windows, 32-bit or 64-bit, and a processor with SSE2 (Pentium 4, Athlon 64 or newer). Windows may warn about a file from the internet, because the program is not signed. Choose **Run**, or from Windows 8 on **More info** and then **Run anyway**.

On both systems Quarry needs OpenGL 2.1 or later. It tries OpenGL 3.3 first. If the window looks wrong, type `quarry.exe --gl21` on Windows or `./quarry --gl21` on Linux.

Keep the files of this folder together. Do not put the folder into `/tmp` or into the folder of the game: a mod could change files there. If you start only `quarry.exe` from inside the ZIP, the other files are missing and Play does not work.

## The first start

Quarry asks two things when you start it for the first time.

1. **What should it look like?** The right half of the window shows Quarry in each look. **Sandstone** is the new window: the Toolbox at the left, your map as a plan and in 3D, and the list of your map with its properties at the right. **Olivine**, **Granite**, **Slate** and **Bluestone** are the same window in other colours. **Classic** has four views and small pictures for the tools, as Quarry 0.1 had. All of them can do the same, and View, Look changes them at any time.
2. **How do you want to begin?** Choose **Show me how to make a map**. Quarry makes an empty map, walks once round the window with you and says what is where. Then you make the map in ten small steps: a room, a lamp, a look round in 3D, a brighter lamp, Undo, the player, the exit, a shotgun, a monster, and then you play it. A red frame shows you where each thing is, you click it, and a small yellow note says what to do with it. Esc ends the tour, and Help has it again.

If Quarry does not find Zortch, it says so on this page and has a button to choose the folder. You can build without the game, but the walls have no pictures and Play cannot start.

## Your first level by hand

These are the steps of the tour and a few more. You make a room with an enemy, a second room behind a door, and the door opens when the enemy is dead. These steps are for the new window. In Classic the tools are the small pictures at the left, and the player start, the exit, weapons and enemies are in the list of the tool **Thing** (Shift+E).

1. **New mod.** Choose **File, New mod** (Ctrl+N), type a name, click **Empty**, then **Create**. You see an empty plan from above. Everything is rock until you cut something out.
2. **Draw a room.** The tool **Room** is in your hand already. Drag a box in the left half of the plan, about 12 squares wide and 10 high. It stays when you let go. A lamp comes with it.
3. **The player.** Click **Player start** in the Toolbox at the left, under **Start and exit**. Click near the left wall of the room, hold the button and pull to the right. Then he looks that way.
4. **The exit.** Click **Exit** below it, then close to the right wall. The button hangs there.
5. **A gun and an enemy.** Click the line **Weapons** in the Toolbox. The group opens. Click **Shotgun**, then in front of the player. Then open **Enemies**, click **Brute** and put him near the exit. Another click on the line of a group closes it.
6. **Play.** Click the green triangle in the tool bar. **From the start** stands beside it. In Classic, open the list beside **Play** and choose **Play from the start of the map**. The first time takes a little longer, because Quarry makes a copy of the game for tests. The game's own keys work: W A S D, the mouse, E for buttons. **Alt+F4 brings you back.** The game also closes after the last map, and with End Game in its menu. F9 plays too, but starts where the 3D view stands.
7. **A second room.** Click **Room** (Shift+R) and drag a box to the right of the first one. Leave two squares between them: the word Gap says when it is right. Quarry puts a door there.
8. **Move the exit.** Click the **Pointer** (Shift+S), then the exit, so that it is yellow. Now drag it to the right wall of the new room.
9. **The door waits.** Click **Connection** (Shift+C), then the enemy, then the door. A violet line says "opens". From now on the door is shut until the enemy is dead.
10. **A message, if you like.** Press Esc twice, click the enemy, then F4. The Toolbox now has the group **Script** at its top, in Classic it is at the lower right. Click **dies**, then **show a message**, and type what it should say. F4 closes the script again.
11. **One wall.** Click the line of a wall on the plan. Only this wall gets yellow, and Properties shows its texture. Click **Texture** to give it another one. This needs the pictures of the game.
12. **Look and play.** F7 shows what is wrong with the map. If it says "Nothing is wrong with this map", Ctrl+S saves. Then play it again.

If something goes wrong, Ctrl+Z takes back as many steps as you like. After a crash Quarry offers your work again.

**File, Make ZIP** makes one file for your friends. They need Nextural. They unpack the file into the folder `mods` of their game, start the game and choose **MODS**, your mod, **Enable** and **Start again**. Then **MODS**, **Campaigns**, your campaign and **New** start it.

## Look around

| Where | What |
| --- | --- |
| 3D view | Hold the right button: the mouse looks, W A S D moves, Shift is faster. The walls stop you, only in Classic you fly through them |
| The plan | The wheel zooms, the middle button moves the picture |
| `[` and `]` | a finer and a coarser grid |
| Shift+W | the magnet off and on. Ctrl while you drag lets go of it once |
| Shift+Z | makes the view under the pointer large, and back |
| Ctrl+E | goes to what you have chosen |
| H and U | hides what you have chosen, and shows it again |
| W, E, R | with the pointer over a view: the arrows to move, the rings to turn and the squares to scale what you have chosen |
| F1 | all keys on one page |

## More

- `docs/editor/keys.md` has every key and every use of the mouse.
- `docs/sdk/make-a-map.md` makes a small map with pictures, one step after the other, up to the ZIP for a friend.
- `docs/sdk/editor.md` is the guide with pictures: what is where, and what each part can do.
- `docs/editor/building.md`, `docs/editor/things.md`, `docs/editor/textures.md`, `docs/editor/campaign.md` and `docs/editor/scripts.md` go through one part each.
- `examples` has mods to open: drop the folder on the window, or use Open and choose its `mod.txt`. `two_rooms` is the smallest. `shapes` has every shape and mechanism. `ember_station` is a whole campaign, `outskirts` one large map with a boss. `outposts` has nine levels, but 37 of its pictures are missing here. They are in the [finished mod](https://nextural.dev/mods/outposts), without them the page Problems complains. `bottomless`, `hello_world` and `horde_coop` have scripts and no maps.

## What it cannot do

- New monsters, new weapons and achievements. No mod for Zortch can have them today.
- Slanted ceilings and hilly ground.
- Change the maps of the game itself.
- A changed map needs a new start of the game, which F9 does. Changed scripts are read while you play.

It was made and tried on Linux. The Windows program was only tried in Wine so far, also set to Vista and Windows 7, not on a real Windows computer.

The licences are in `LICENSE.md` and `THIRD_PARTY_LICENSES.md`.
