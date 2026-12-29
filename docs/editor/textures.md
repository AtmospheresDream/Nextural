# Textures, models and light

Quarry reads the textures, models and skies from the installed game. It never copies any of them into a mod.

## Find a texture

Click **Texture** in the Toolbox (Shift+A). **Textures** replaces Properties. Use the tabs underneath to switch between them. In Classic the pictures are below the page Selected.

- The left field picks the list: this map, this campaign, the game, your own pictures, or the favourites.
- The right field finds textures by name or by what they show: `rust`, `lamp yellow`, `grate`, `brown rock`. The ones that the map uses come first.
- Click a texture to pick it up. If you've selected a surface, such as a wall, the texture goes straight onto it. Double-click in Classic.
- Right-click a picture to mark it as a favourite, select everything that uses it or replace it.

In Replace a texture everywhere, type a name or a word such as `rust` and click a picture in each list.

Drop a PNG on the window or choose Tools, Add your own pictures. Quarry puts it in the mod's `mapskin` folder. Use PNG files with 8 bits per colour channel.

## Put it on

For **one wall**, select it with the Pointer. Click **Texture** in Properties, then **Browse...** and pick a picture. Quarry applies it and returns to Properties. See [One wall alone](building.md#one-wall-alone) for how to select the wall. **Ctrl+Shift+W** selects all the walls in that room. Use the room's **Walls**, **Floor** and **Ceiling** settings for surfaces without a texture of their own.

For the other controls, switch to the 3D view and choose Texture. When the sides have different sizes, the strip says mixed. Type a size to set it on all the chosen sides.

| Mouse | What it does |
| --- | --- |
| Click | Pick up the texture and select the object or side |
| Right click | Apply the current texture. With One wall on, this also selects the side so you can adjust it in the strip |
| Alt and right click | Continue the selected texture round the corner |
| Drag on a chosen side | Shift the picture. Hold Alt to move one unit at a time |

Use the two buttons on the left of the strip to switch between a single side and the whole object. For a room, you can paint all the walls together. The floor and ceiling are separate.

The strip has numbers for shift, size and turn, and buttons that fit the picture to the side or line it up with an edge. In the flat views, dashed lines show where the picture repeats.

To paint a row of recesses, select the blocks or rooms, then choose Tools, Paint walls that match (Ctrl+Shift+A). Click a face to give the direction. If you selected individual sides, the last one gives the direction and only those sides count. Choose a texture on the right. Check the green outlines and the count. Apply paints all matches in one undo step. Esc cancels.

Use Tools, Replace a texture to swap one texture for another. Apply it to your selection, the current map or all maps. Undo reverses the whole change in one step.

Turn on View, Textures move along (Shift+K) to keep textures in place on a wall as you move it. You can also click the bricks on the toolbar. With this off, the wall slides across the texture.

## Models and sky

Enemies, pick-ups, switches and scenery look as they do in the game, only frozen in place. Click a model to select it. A grey shape or box marks something invisible in the game.

Open rooms show the same sky as in the game. If you put `plane` after the name in `mod.txt`, you'll see the clouds too. They don't move in the editor. To use your own sky, put six pictures in `sky/NAME` and set `sky = @sky/NAME` for the map.

## Light

Tick **Lighting** under **Show** below the map to see the lamps at work in 3D. In Classic, tick the box at the top right. Quarry recalculates the preview in the background after each change. With **Zortch** or **Game** lighting you see the final result. With **Quarry** lighting the preview uses fewer rays, so shadows are rougher and corners may look a little darker or brighter.

A room without a lamp is black in the game. The Quarry preview lights it so you can still work. Untick Lighting to see the whole map that way.

Choose Map, Light as in the game to see the final lighting, black corners included. It takes a few seconds to about half a minute. Watch the progress bar at the bottom or click Stop to cancel. You can keep working. Until the next edit, Quarry reuses this lighting when you play or pack the map.
