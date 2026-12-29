**Quarry has a new window, and you can choose each wall of a room by itself.** The window is built like the programs of twenty years ago: every tool has its name, everything about a thing stands in one list, and a tour shows you where things are.

Maps open as before. If you use Classic, it is still there and looks as it did.

## New

- **One wall alone.** Click a wall twice in 3D, or click its line on the plan, and you have this wall and not the whole room. Give it a texture of its own, shift the picture, or push the wall with its arrow. Ctrl and a click takes more walls, Ctrl+Shift+W takes all walls of the room. Floors, ceilings and the sides of blocks can be chosen in the same way. This works in Classic too. [How to choose one wall](https://github.com/AtmospheresDream/Nextural/blob/main/docs/editor/building.md#one-wall-alone)
- **A new window.** At the left is the Toolbox with every tool, enemy, weapon and switch, in groups that open with a click. In the middle is your map, as a plan and in 3D. At the right is the Map Explorer with all maps, rooms and walls, and below it are the Properties of what you have chosen. At the bottom are Problems and the Log.
- **Five colours for it.** Sandstone is light stone, Olivine is green, Granite is grey, Slate is silver and Bluestone is blue. Choose one at the first start or later under View, Look.
- **A tour that shows where things are.** It first walks once round the window with you. Then you make your first map in ten small steps, and at the end you play it. A red frame shows where each button is, you click it, and a yellow note says what to do with it. It is under Help, Make your first map.
- **Help, Where do I find ...?** is a list of twenty things. Click one, and the red frame shows you its place.
- A box below the Properties says what the line you clicked is for.
- The [guide](https://github.com/AtmospheresDream/Nextural/blob/main/docs/sdk/editor.md) says how to do what, where it is and which key it has, with new pictures. [Make a map](https://github.com/AtmospheresDream/Nextural/blob/main/docs/sdk/make-a-map.md) goes from the download to a map for a friend.

## Different

- **Above and Inside, the two looks of 0.2.0, are gone.** They looked like a website and not like a tool, and things were hard to find in them. If you used one of them, Quarry now starts with Sandstone.
- In the new window, one click on a picture puts the texture on the wall you have chosen. In Classic it is still a double click.
- The green triangle plays the map from its start. The list beside it changes that to the place of the camera. F9 always starts at the camera.

All keys are the same as in 0.2.0, and there is one new one: Ctrl+Shift+W.

## Repaired

- If you pushed a wall of a round room too far, the room turned inside out. Now the wall stops before that.

## How to start it

- **Linux:** unpack `quarry-0.2.1-linux.tar.gz` into a folder of its own and start `quarry`. It needs a distribution from 2022 or later (glibc 2.34). To play a map it also needs a few 32-bit libraries. The [table in the README](https://github.com/AtmospheresDream/Nextural#play-on-linux-without-wine) names the packages.
- **Windows:** unpack the whole `quarry-0.2.1-windows.zip` into a folder of its own and start `quarry.exe`. It needs Vista with Service Pack 2 or a newer Windows. Windows may warn about it, because the program is not signed. Choose **More info**, then **Run anyway**.

Do not put the folder into the folder of the game.

It was not tried on a real Windows computer.
