# A first level in Quarry

Quarry is a map editor for Zortch. You draw maps and play them with one key. You need your own copy of the game. Quarry looks in Steam and, on Windows, in places such as `C:\Games\Zortch`. It only reads the game files.

## Start it

- **Linux:** double-click `quarry`, or type `./quarry` in this folder. It needs a distribution from 2022 or later (glibc 2.34). The game runs in Foehn, which lies beside it and needs a few 32-bit libraries. If you can play Zortch with `tools/play` of Nextural, you have them. If not, the [table in the README of Nextural](https://github.com/AtmospheresDream/Nextural#play-on-linux-without-wine) names the packages.
- **Windows:** unpack the whole ZIP file first, then double-click `quarry.exe`. It needs Windows Vista with Service Pack 2, Windows 7 with Service Pack 1, or a newer Windows, 32-bit or 64-bit, and a processor with SSE2 (Pentium 4, Athlon 64 or newer). Windows may warn about a file from the internet, because the program is not signed. Choose **Run**, or from Windows 8 on **More info** and then **Run anyway**.

On both systems Quarry needs OpenGL 2.1 or later. It tries OpenGL 3.3 first. If the window looks wrong, type `quarry.exe --gl21` on Windows or `./quarry --gl21` on Linux.

Keep the files of this folder together. Do not put the folder into `/tmp` or into the folder of the game: a mod could change files there. If Quarry says that it did not find Zortch, choose **Tools, Folder of Zortch**.

## Your first level in ten minutes

You make a room with an enemy, a second room behind a door, and the door opens when the enemy is dead.

1. **New mod.** Type a name, click **Empty**, then **Create**. The black pictures are your map from above (Top), from the front and from the side. The fourth one is the view in 3D. On the right stands a short guide.
2. **Draw a room.** Drag a box in the view Top, about 20 squares wide and 12 high. Enter keeps it. A lamp comes with it.
3. **The player.** Click near the lower wall. He looks up, to the other end of the room. Hold the button and pull if he should look elsewhere.
4. **The exit.** Click close to the upper wall. The button hangs there.
5. **An enemy.** The Gunbot is in the hand already, or pick another one in the list on the right. Click to the right in the room, not in front of the player.
6. **Play.** Press F9. The first time takes a little longer, because Quarry makes a copy of the game for tests. You start where the 3D view looks. The game's own keys work: W A S D, the mouse, E for buttons. When you have seen enough, press Alt+F4. You can also press Esc while you play, which frees the mouse, and close the window of the game.
7. **A second room.** Shift+R, then drag a box above the first one. Leave two squares between them. Quarry offers a door. Enter keeps both.
8. **Move the exit.** Shift+E, click into the field with the glass, type `exit`, Enter. Click close to the upper wall of the new room.
9. **A gun.** Click into the same field, type `shotgun`, Enter, and click beside the player.
10. **The door waits.** Shift+C, click the enemy, then the door. A violet line says "opens". From now on the door is shut until the enemy is dead.
11. **A message, if you like.** Esc twice, click the enemy, F4. On the right click **dies**, then **show a message**, and type what it should say. F4 closes the script again.
12. **Look and play.** F7 shows what is wrong with the map. If the list is empty, Ctrl+S saves. The arrow beside Play has **Play from the start of the map**.

If something goes wrong, Ctrl+Z takes back as many steps as you like. After a crash Quarry offers your work again.

**File, Make ZIP** makes one file for your friends. They need Nextural. They unpack the file into the folder `mods` of their game, start the game and choose **MODS**, your mod, **Enable** and **Start again**. Then **MODS**, **Campaigns**, your campaign and **New** start it.

## Look around

| Where | What |
| --- | --- |
| 3D view | Hold the right button: the mouse looks, W A S D flies, Shift is faster |
| The other views | The wheel zooms, the middle button moves the picture |
| `[` and `]` | a finer and a coarser grid |
| Shift+Z | one view large, and back |
| F1 | all keys on one page |

## More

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
