**Play your map inside Quarry.** Click the green triangle, then click the game. **F10** gives you the mouse back. **Game and plan** shows where you are. While a single map is running, choose **From the player** to try an edit where you stood. Tick **Follow my changes** to reload when you finish an edit. The level starts again, including the enemies.

Click **Stop** to get the map back, then **Go to player** to look at the spot where you stopped.

Play uses the light from the 3D view. If it is still being worked out, the game view shows how far it has got. Click **Stop** to cancel. The Outposts examples come with the light already worked out.

## Try it

- Choose **Help → Chapters of the tour → Your first rule** to show a message when the map starts. Then try [opening a door when an enemy dies](../editor/scripts.md#make-a-rule) in `examples/two_rooms`. Quarry writes the rule into the map’s script.
- Open **View → Rules** before Play. During Play, press **F10**, open the **Script** tab and click **Try it** beside a rule. Click the game to continue. It runs the steps once, even if the condition is false. New controls such as **Lock** need Nextural 1.1.0-beta.11. Quarry asks before changing the mod to format 2.
- Under **Map → Light and map properties**, set **Quality** to **Normal** or **High**. Move a lamp and watch the shadows follow. New maps start at Normal. Old maps keep their lighting until you change it.
- Point at a lamp in 3D to see its diamond. **Show → Lamp marks** brings them all back. **Show → Light beams** lets you look up through the light from a window, skylight or high lamp. Build, Play and Make ZIP finish the lighting even if the preview is still catching up.
- Search the Toolbox for `beach`, choose **Beach ball** and click inside a room on the plan. Set **Glows** to **On** in Properties. The light moves with the ball. Name a lamp to switch it on or off with a rule.
- **Reflections** under **Map → Light and map properties** starts at 25% for a slight sheen. At 0%, dry floors, walls and ceilings reflect nothing. Water and glass stay the same. Try [a wet floor in Two Rooms](../editor/reflections.md#one-wet-floor).
- Search the Toolbox for `health`. The Toolbox shows pictures from your game and mods. Press **Ctrl+M** and choose **Numbers** to compare a weapon's damage with the value before your mod. **Make ZIP** lists other mods the player needs.
- Open `examples/outskirts` in the Sandstone look. In **Split**, click **Most detail in canyon. Go there** to see the room with the most triangles. **Optimise** groups surfaces for the game. **Load in parts** sends surfaces to the graphics card as they come into view. New maps start with both on.

## Fixed

Closing Quarry while it was still working could make it hang or crash. This is fixed.

The tour explains automatic lighting and where Classic opens the game. It points to **Add rule** when Quarry asks about the script. **Back** stays in view after **Make ZIP**, even at 1280 × 720.

Energy gates now show their pattern in 3D. If a picture is missing, **Problems** tells you which file to put back. Quarry tries again without closing the map. A green flare in Low Water no longer reports a missing model.

## How to start it

Unpack the whole archive into a new folder outside Zortch. Copy any examples you changed out of the old Quarry first.

- On Linux, unpack `quarry-0.3.0-linux.tar.gz` and start `quarry`. You need glibc 2.34 or newer and the [32-bit libraries for Play](https://github.com/AtmospheresDream/Nextural#play-on-linux-without-wine).
- On Windows, unpack `quarry-0.3.0-windows.zip` and start `quarry.exe`. You need Vista with Service Pack 2 or later. Windows may warn you because Quarry isn't signed.

## Limits

Classic and the guided first map use a separate game window. You can choose **In a window of its own** beside Play too. Inside Play on Linux needs X11 or XWayland.

Reflections show the room and lamps. Moving things don't appear in them. Some effects have a sign in the editor. Press Play to see them move.

On a computer without any sound device the game itself can close when a sound is played. That is an old fault of its sound library.

We tested Play on Linux and the Windows editor under Wine. We did not test on a Windows PC or in a live co-op game.
