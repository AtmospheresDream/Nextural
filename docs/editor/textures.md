# Textures, models and light

Quarry reads the textures, models and skies from the installed game. It never copies any of them into a mod.

## Find a texture

Click **Texture** in the Toolbox (Shift+A). The window **Textures** opens where Properties was, and the two tabs below it change between them. In Classic the pictures are below the page Selected.

- The left field picks the list: this map, this campaign, the game, your own pictures, or the favourites.
- The right field finds textures by name or by what they show: `rust`, `lamp yellow`, `grate`, `brown rock`. The ones that the map uses come first.
- A click takes a texture into the hand. If a side is chosen, a wall for example, the texture is on it at once. In Classic that needs two clicks.
- The right mouse button on a picture makes it a favourite, chooses everything that has it, or replaces it.

In Replace a texture everywhere, type a name or a word such as `rust` and click a picture in each list.

For a picture of your own, drop a PNG on the window or take Tools, Add your own pictures. It goes into the folder `mapskin` of the mod. The game reads PNG files with 8 bits a colour.

## Put it on

For **one wall** you do not need the tool. Choose the wall with the Pointer, click the row **Texture** in Properties, then **Browse...** and a picture. The wall has it, and Properties comes back. [One wall alone](building.md#one-wall-alone) says how to choose a wall, and **Ctrl+Shift+W** chooses all walls of the room. **Walls**, **Floor** and **Ceiling** in the properties of a room change the texture for all walls that have none of their own.

The rest of this happens in the 3D view with the tool Texture. When the sides have different sizes, the strip says mixed. Type a size to set it on all the chosen sides.

| Mouse | What it does |
| --- | --- |
| Click | takes the texture from there and chooses the thing or the side |
| Right click | puts the texture in hand there, and chooses that side if One wall is on. The numbers in the strip then change this one |
| Alt and right click | runs the picture on from the chosen side round the corner |
| Drag on a chosen side | shifts the picture. With Alt by single units |

The two buttons at the left of the strip say whether a click means the whole thing or one side. For a room, the whole thing is all walls, or the floor, or the ceiling.

The strip has numbers for shift, size and turn, and buttons that fit the picture to the side or line it up with an edge. In the flat views, dashed lines show where the picture repeats.

To paint a row of recesses, select the blocks or rooms, then choose Tools, Paint walls that match (Ctrl+Shift+A). Click a face to give the direction. If you selected individual sides, the last one gives the direction and only those sides count. Choose a texture on the right. Check the green outlines and the count. Apply paints all matches in one undo step. Esc cancels.

Tools, Replace a texture changes one texture into another in the map, in what is chosen, or in all maps. Undo takes it back in one step.

View, Textures move along (Shift+K) keeps the pictures on the walls while things are moved. It is also the button with the bricks in the tool bar. Without it they stay where they are and the wall slides over them.

## Models and sky

Enemies, pick-ups, switches and scenery are drawn as in the game, standing still. A click on the model chooses the thing. Things that are invisible in the game have a grey body or a box.

An open room shows the sky of the map as it stands in the game. With `plane` behind the name in `mod.txt` the clouds are there too, but they do not move. A sky of your own is a folder `sky/NAME` with six pictures, and `sky = @sky/NAME` for the map.

## Light

**Lighting** in the list **Show** under the map, in Classic a box to tick at the upper right, shows the 3D view with the light of the lamps. After each change Quarry works out a quick light in the background. With the lighting **Zortch** or **Game** it is the real one. With **Quarry** it has fewer rays, so shadows are rougher and corners a little darker or brighter.

A room without a lamp is black in the game. With the lighting **Quarry** the quick light shows it plainly, so that you can work in it. Without the box Lighting everything is shown that way.

Map, Light as in the game works out the light that the finished mod gets, black corners included. It takes seconds to about half a minute. The bar at the bottom shows how far it is, and Stop ends it. You can go on working. The light stays until the next change, and playing or packing the map uses it without doing the work again.
