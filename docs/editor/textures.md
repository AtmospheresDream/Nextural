# Textures, models and light

Quarry reads the textures, models and skies from the installed game. It never copies any of them into a mod.

In the 3D view a surface can briefly show the average colour of its preview. A pink and purple chequered pattern means Quarry could not load the picture. Look in **Problems** for its name and location and **Log** for the reason. Quarry tries again automatically. You can put the file back without closing the map.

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

Turn on the light preview under **Show** below the map to see lamps at work in 3D. In Classic, tick the box at the top right. Turning off the preview lets you work in dark rooms without changing the light in the game.

Quarry shows a quick preview after an edit. Watch the line at the foot of the window while it finishes the shadows. An edit stops the old calculation. Moving a lamp keeps the work outside its reach. Play and Build can use the finished light.

With **Normal** or **High** quality, select a wall, floor or ceiling and set **Gives light**. **Texture** takes the strength from the picture. **None** stops it lighting nearby surfaces. **Glows** controls how bright the surface itself looks. In `examples/two_rooms`, expand **landing** under **Rooms** and select **North wall** to find these settings.

Use **Reflection** and **Roughness** in the same panel to give one side a different finish. See [Reflections](reflections.md).
