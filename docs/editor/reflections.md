# Reflections

Open **Map → Light and map properties**. Under **Light**, choose **Normal** or **High** for **Quality**. **Reflections** below it controls all solid floors, walls and ceilings. New maps start at 25% for a slight sheen. At 0% they reflect nothing. Water and glass keep their reflections at every setting.

## One wet floor

1. Open the `examples/two_rooms` folder in Quarry. Choose **Map → Light and map properties** and set **Quality** to **High**. Double-click **Reflections**, press Ctrl+A, type `100` and press Enter.
2. Click **3D**. In Map Explorer, expand **landing** under **Rooms** and select **Floor**. Under **Properties → Texture**, set **Reflection** to **100%** and **Roughness** to **0%**.
3. Open **Map → Light and map properties** again. Hold the right mouse button in 3D and look down between you and the shotgun. When the light settles, look for the blue lamp in the tiles.
4. Change **Reflections** to `0`. The reflection disappears but the lamp still lights the floor. Press Ctrl+Z to bring the reflection back.

For a softer reflection, increase the floor’s **Roughness**. Set **Reflection** to **0%** on any floor you want to keep dry. Choose **like its texture** to remove an override.

The map setting also weakens finishes you set by hand. At 100% you get the full finish. By default tile reflects 39%, metal 32% and polished stone 42%. Fixed glass reflects 36% and water 46%. Tile and metal walls stay dry unless you give them a finish. Rock, dirt, wood, cloth and grates start dry. Sky, cut-outs, moving objects and breakable windows do not carry reflections.

## In the game

Choose **MODS → Lighting**. The choice stays on this computer. Play in Quarry uses the map’s own quality by default. It does not change which map your friends can join. The map sets the highest available quality. Original game levels and older maps keep their own drawing.

| Choice | What the player sees on a High map |
| --- | --- |
| Off | No reflections. The level draws without its baked light on solid surfaces. |
| Old style | Sharp lightmap pixels. No reflections. |
| Normal | Broad, soft reflections. The default. |
| High | Brighter reflections with sharper outlines of lamps, windows and signs. |

The player keeps the light already baked by the maker. Choosing **Off** hides the beams. Changing quality does not work out new shadows.

## Light beams

Open `examples/outposts` and choose **Dead Stock**. In 3D, go into the hall beyond the first room. Walk under a skylight and look up between the bars. Press **F9** to play from the camera.

Set **Shaft** to **On** on a skylight, window or lamp and tick **Show → Light beams**. Walk across the beam in the 3D view, then look up from inside it. Bars across an opening separate the streaks. A crate can cut them short. Thin objects may fall between samples.

A lamp’s cone widens towards the floor. Each part stops at the first solid surface or the top of the water, up to 4,096 units below the lamp. The lamp can light a smaller area than the cone covers. Change its reach to light more of the room.

Old style gives the beam a hard edge. Normal and High add soft streaks and drifting dust. High takes more samples through the beam. Rebuild after moving a crate or changing the opening so the game sees the same shadows.

## What gets built

On Normal and High, Quarry samples the light from twelve directions at points throughout each room. The first preview uses a wider spacing. Build, Play and Make ZIP finish the bake. The optional file `map.nxr` holds the samples, the room pictures and the positions, sizes and colours of nearby lamps and bright surfaces.

The game and the 3D view blend nearby samples as you move. They reflect the eye across the floor or wall to place each lamp. A hanging sign can throw light under its lower edge even when you see its unlit back. High also shows a faint picture of the room. Moving objects and the player do not appear in the reflection.

Quarry takes the shape and colour of a reflection from the glowing parts of the picture. This works with your own signs too. Turn, shift or repeat the picture and the reflection follows. A separate glow layer takes priority. A lamp without a panel makes a soft round spot.

Things and enemies take their colour from the same samples. The weapon also uses the direction of the light. The game animates water and lava. Quarry shows a still view.

If a highlight ends in a straight line at a doorway, check the finish on both sides. Give adjoining tiles the same reflection and roughness for a continuous wet floor.

A map can hold 64 groups of reflective surfaces and 8,192 reflective triangles. Quarry gives your overrides first choice, then glass and water. There are up to 65,536 light samples per map and 32 bright sources per grid. Extra sources still contribute to the lightmap. A map can use 256 distinct glowing pictures. Identical pictures share a slot. See [file limits](../spec/limits.md) and [the file layout](../spec/vfs.md).
