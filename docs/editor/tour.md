# The tour

This page has every word of the tour, and is for people who work on it. The tour shows a person who has never opened a map editor where things are in the window, and makes a first map with him.

It never takes a tool for him. Each step has two halves. The first says where something is, with a red frame round the real place in the window. When he has clicked it, the second says what to do with it, with a red frame in the map. If he loses the tool on the way, the first half comes back.

The code is `parts/tour.rs` and the folder `parts/tour`:

| File | What is in it |
| --- | --- |
| `tour.rs` | the chapters and their steps, how the tour goes on, the answers to a wrong click |
| `places.rs` | the table: for each half of a step the places and the words, one column for the new window and one for Classic |
| `steps.rs` | when a step is done, and where in the map its frame is |
| `show.rs` | the frame, the note and its arrow |
| `lists.rs` | the two small windows, The tour and Where do I find ...? |

`steps.rs` only looks at the map and never at the way it got there, so a menu, a key and Paste are as good as the mouse. A step that is done already is passed over.

## How a place is found

An entry of the table names its places from the outside to the inside, for example the group Enemies in the Toolbox and then the line Brute. The tour frames the last one that is on the screen. If the group is folded, the frame is round the line of the group, and when it is open, round Brute. If the group is open and Brute is not in sight, the frame is round the list.

Before the tour or Where do I find ...? points at a place in the Toolbox, it empties the search there and scrolls the list to the place, once. If somebody turns the wheel after that, the list stays where he put it, and the note says that the place is out of sight.

The names are those of `--drive`, see [drive.md](drive.md). `a+b` is one frame round both. `list|a` is a place in a list, and counts only while that list is shown. `here` is the place in the map that `steps.rs` gives. `top` and `3d` are the views.

These sentences come when a part is closed or out of sight:

- `menu.view`: The Toolbox is closed. Open the menu View, and click Toolbox there.
- `popup.view.toolbox`: Click Toolbox.
- `menu.view`: Properties is closed. Open the menu View, and click Properties there.
- `popup.view.properties`: Click Properties.
- `tab.split`: You need the map from above for this. Click Split, and you see it beside the 3D view.
- `column.selected`: That is on the page Selected. Click its name here.
- `tab.split`: You need the 3D view for this. Click Split, and you see it beside the map from above.
- `menu.view`: Map Explorer is closed. Open the menu View, and click Map Explorer there.
- the list: It is in this list, but out of sight now. Turn the mouse wheel over the list until you see it.
- `toolbox.clear`: The Toolbox shows only what you have searched for. Click this cross, and everything is back.

## A walk through the window

### 1. Toolbox, in Classic The tools

New window:

- `toolbox.tab`: The Toolbox shares this place with other lists now. Click its name here.
- `toolbox`: Welcome. First we walk once round the window, and then you build a map. This is the Toolbox. Everything you can put into a map is in here: rooms, lamps, monsters, weapons.

Classic:

- `tool`: Welcome. First we walk once round the window, and then you build a map. These buttons are the tools. With them you make rooms and doors, hang up lamps, and put in monsters and weapons.

### 2. Your map from above

- the plan: This is your map as a bird sees it. It is still empty. Turn the mouse wheel to come closer, or press the wheel down and pull to move it. Try it.

### 3. Properties, in Classic Selected

New window:

- `properties.front`: Properties shares this place with other lists now. Click its name here.
- `properties`: Click something in the map, and this window tells you all about it: how large it is, what colour it has, how strong it is. The box at the bottom explains the line you have clicked.

Classic:

- `column.selected` and `column.values`: Click something in the map, and this page tells you all about it: how large it is, what colour it has, how strong it is. You can change all of it here.

### 4. Map Explorer, in Classic All your maps

New window:

- `menu.view`: Map Explorer is closed. Open the menu View, and click Map Explorer there.
- `popup.view.explorer`: Click Map Explorer.
- `explorer.tab`: The Map Explorer shares this place with other lists now. Click Explorer here.
- `explorer`: This is a list of everything you have made: your maps, the rooms in them, and what stands in the rooms. One click chooses a thing, and two clicks take you to it.

Classic:

- `map.campaign`: This flag opens a page with all your maps. There you can make another one, and say which one comes first. Click the flag again, and you are back here.

### 5. Problems

New window:

- `dock.problems`: Quarry checks your map all the time. If something is missing or wrong, it stands in a list that opens here. Click a line twice, and you are at the place.
- `dock.faults+dock.problems`: Quarry checks your map all the time. If something is missing or wrong, it stands in this list. Click a line twice, and you are at the place.

Classic:

- `status.problems`: Quarry checks your map all the time. If something is missing or wrong, it stands in a list that opens here. Click a line twice, and you are at the place.

### 6. Play

New window:

- `play`: The green triangle starts the game with your map in it. In the list beside it you choose where the game begins, and how hard it is.

Classic:

- `map.play` and `play.more`: The green triangle starts the game with your map in it. The small arrow beside it has more to choose, for example how hard the game is.

### 7. Help

- `menu.help`: This tour is in here, so you can see it again whenever you like. There is also a list called Where do I find ...?, and a page with all the keys.

After somebody has moved the map at stop 2, the note says: That is all there is to it. Now click Next.

## Your first map

### 1. A room

New window:

- `toolbox.tab`: The Toolbox shares this place with other lists now. Click its name here.
- `toolbox.build`: Rooms are in the Toolbox, under Build. Click the line Build, and it opens.
- `tool.room`: Rooms are in the Toolbox, under Build. Click Room.
- in the map: At first everything is solid rock, and you cut the rooms out of it. Press the left mouse button in this corner, hold it down, pull to the other corner and let go.

Classic:

- `tool.room`: This button makes rooms, and it is called Room. Click it.
- in the map: At first everything is solid rock, and you cut the rooms out of it. Press the left mouse button in this corner, hold it down, pull to the other corner and let go.

### 2. A lamp

New window:

- `toolbox.tab`: The Toolbox shares this place with other lists now. Click its name here.
- `toolbox.light`: It is dark in the room. Lamps are in the Toolbox, under Light and texture. Click that line, and it opens.
- `tool.light`: It is dark in the room. Lamps are in the Toolbox, under Light and texture. Click Light.
- in the map: Click here, in the middle of the room. The lamp hangs itself up below the ceiling.

Classic:

- `tool.light`: It is dark in the room. This button makes lamps, and it is called Light. Click it.
- in the map: Click here, in the middle of the room. The lamp hangs itself up below the ceiling.

### 3. Look round

New window:

- `toolbox.tab`: The Toolbox shares this place with other lists now. Click its name here.
- `toolbox.build`: Pointer is in the Toolbox, under Build. Click the line Build, and it opens.
- `tool.select`: The lamp is still in your hand. To put it away, click Pointer, the first line in the Toolbox.
- `tab.split`: You need the 3D view for this. Click Split, and you see it beside the map from above.
- the 3D view: This is your room from the inside, as in the game. Hold the right mouse button down in here and move the mouse, and you look round. Hold W down as well, and you walk.

Classic:

- `tool.select`: The lamp is still in your hand. To put it away, click this arrow. It is called Select.
- the 3D view: This is your room from the inside, as in the game. Hold the right mouse button down in here and move the mouse, and you look round. Hold W down as well, and you walk.

### 4. A brighter lamp

New window:

- `toolbox.tab`: The Toolbox shares this place with other lists now. Click its name here.
- `toolbox.build`: Pointer is in the Toolbox, under Build. Click the line Build, and it opens.
- `tool.select`: First put away what is in your hand. Click Pointer, the first line in the Toolbox.
- in the map: The room is still rather dark. Click the lamp here. What you click is chosen, and it turns yellow.
- `properties.front`: Properties shares this place with other lists now. Click its name here.
- `values.brightness.label` and `values.brightness`: Properties now tells you all about the lamp. Click the number beside Brightness, type 200 and press Enter. The box at the bottom says what the line is for.

Classic:

- `tool.select`: First put away what is in your hand. Click this arrow. It is called Select.
- in the map: The room is still rather dark. Click the lamp here. What you click is chosen, and it turns yellow.
- `values.brightness.label` and `values.brightness`: All about the lamp now stands here on the right. Click the number beside Brightness, type 200 and press Enter.

### 5. Take it back

- in the map: Everybody makes mistakes, so let us make one. Click the lamp here.
- in the map: Everybody makes mistakes, so let us make one. The lamp is still chosen. Press the Delete key, and it is gone.
- `edit.undo`: The lamp is gone. This arrow takes back the last thing you did, and you can click it as often as you like. It is called Undo. Click it.

### 6. The player

New window:

- `toolbox.tab`: The Toolbox shares this place with other lists now. Click its name here.
- `toolbox.start`: The player needs a place to begin. It is in the Toolbox, under Start and exit. Click that line, and it opens.
- `toolbox.start.player-start`: The player needs a place to begin. It is in the Toolbox, under Start and exit. Click Player start.
- in the map: The player begins here. Press the left mouse button here, pull along the arrow and let go. The way you pull is the way he looks.

Classic:

- `tool.thing`: The player needs a place to begin. Everything that stands in a map is behind this button, and it is called Thing. Click it.
- `shelf.kind`: This list shows only one group now. Click here to see the groups.
- `popup.everything`: Click Everything.
- `shelf.player-start`: This is the list of all things. The first one is Player start. Click it.
- in the map: The player begins here. Press the left mouse button here, pull along the arrow and let go. The way you pull is the way he looks.

### 7. The exit

New window:

- `toolbox.tab`: The Toolbox shares this place with other lists now. Click its name here.
- `toolbox.start`: The exit is in the Toolbox, under Start and exit. Click that line, and it opens.
- `toolbox.start.exit`: The exit is in the Toolbox too, under Start and exit. Click Exit.
- in the map: Click here, at the wall across from the player. The exit is a button, and when he presses it, he has finished the map.

Classic:

- `tool.thing`: Everything that stands in a map is behind this button, and it is called Thing. Click it.
- `shelf.kind`: This list shows only one group now. Click here to see the groups.
- `popup.everything`: Click Everything.
- `shelf.exit`: The exit is in the same list. Click Exit.
- in the map: Click here, at the wall across from the player. The exit is a button, and when he presses it, he has finished the map.

### 8. A weapon

New window:

- `toolbox.tab`: The Toolbox shares this place with other lists now. Click its name here.
- `toolbox.weapons`: Weapons are in the Toolbox, under Weapons. Click the line Weapons, and it opens.
- `toolbox.weapons.shotgun`: Here are the weapons. Click Shotgun.
- in the map: Click here, in front of the player. When he walks over it, he has it.

Classic:

- `tool.thing`: Everything that stands in a map is behind this button, and it is called Thing. Click it.
- `shelf.kind`: This list has groups, and one of them is Weapons. Click here to see the groups.
- `popup.weapons`: Click Weapons.
- `shelf.shotgun`: Here are the weapons. Click Shotgun.
- in the map: Click here, in front of the player. When he walks over it, he has it.

### 9. A monster

New window:

- `toolbox.tab`: The Toolbox shares this place with other lists now. Click its name here.
- `toolbox.enemies`: Monsters are in the Toolbox, under Enemies. Click the line Enemies, and it opens.
- `toolbox.enemies.brute`: Here are all the monsters. Click Brute.
- in the map: Click here, close to the exit. The player has to get past him.

Classic:

- `tool.thing`: Everything that stands in a map is behind this button, and it is called Thing. Click it.
- `shelf.kind`: Monsters are a group in the same list, and it is called Enemies. Click here to see the groups.
- `popup.enemies`: Click Enemies.
- `shelf.brute`: Here are all the monsters. Click Brute.
- in the map: Click here, close to the exit. The player has to get past him.

### 10. Play it

New window:

- `map.play`: Your map is ready. Click this green triangle, and the game starts with it. There you walk with W, A, S and D, shoot with the left mouse button and press the exit with E.

Classic:

- `map.play`: Your map is ready. Click Play, and the game starts with it. There you walk with W, A, S and D, shoot with the left mouse button and press the exit with E.

While the game is copied and starts, the note says: In the game W, A, S and D walk, the left mouse button shoots, and E presses the exit. Alt+F4 brings you back here. Under it is a bar that shows how much is copied, and the button Stop.

If Quarry has not found Zortch, the last step says: Quarry did not find Zortch on this computer, and without it the map cannot be played. Choose the folder of the game, or skip this step. The button Folder of Zortch... opens the window for it.

## A second room and a locked door

### 1. Another room

New window:

- `toolbox.tab`: The Toolbox shares this place with other lists now. Click its name here.
- `toolbox.build`: Now a second room. Click the line Build in the Toolbox, and it opens.
- `tool.room`: Now a second room. Click Room again, in the Toolbox under Build.
- in the map: Pull out a room here, beside the first one. Leave the small gap between them, and Quarry makes a door there by itself.

Classic:

- `tool.room`: Now a second room. Click Room again.
- in the map: Pull out a room here, beside the first one. Leave the small gap between them, and Quarry makes a door there by itself.

### 2. The exit moves

New window:

- `toolbox.tab`: The Toolbox shares this place with other lists now. Click its name here.
- `toolbox.build`: Pointer is in the Toolbox, under Build. Click the line Build, and it opens.
- `tool.select`: First put away what is in your hand. Click Pointer, the first line in the Toolbox.
- in the map: Press the left mouse button on the exit, hold it down, and pull the exit into the new room.

Classic:

- `tool.select`: First put away what is in your hand. Click this arrow. It is called Select.
- in the map: Press the left mouse button on the exit, hold it down, and pull the exit into the new room.

### 3. A monster (only if there is none)

New window:

- `toolbox.tab`: The Toolbox shares this place with other lists now. Click its name here.
- `toolbox.enemies`: Monsters are in the Toolbox, under Enemies. Click the line Enemies, and it opens.
- `toolbox.enemies.brute`: Here are all the monsters. Click Brute.
- in the map: Click here, in the first room.

Classic:

- `tool.thing`: Everything that stands in a map is behind this button, and it is called Thing. Click it.
- `shelf.kind`: Monsters are a group in the same list, and it is called Enemies. Click here to see the groups.
- `popup.enemies`: Click Enemies.
- `shelf.brute`: Here are all the monsters. Click Brute.
- in the map: Click here, in the first room.

### 4. The locked door

New window:

- `toolbox.tab`: The Toolbox shares this place with other lists now. Click its name here.
- `toolbox.connect`: The door should stay shut until the monster is dead. That is in the Toolbox, under Connect. Click the line Connect, and it opens.
- `tool.connect`: The door should stay shut until the monster is dead. Connection does that, in the Toolbox under Connect: it ties two things together. Click it.
- in the map: First click the monster.
- in the map: Now click the door. From now on it opens when he is dead.

Classic:

- `tool.connect`: The door should stay shut until the monster is dead. This button ties two things together, and it is called Connect. Click it.
- in the map: First click the monster.
- in the map: Now click the door. From now on it opens when he is dead.

## Walls and light

### 1. Other walls

New window:

- `toolbox.tab`: The Toolbox shares this place with other lists now. Click its name here.
- `toolbox.light`: The pictures on walls and floors are called textures. They are in the Toolbox, under Light and texture. Click that line, and it opens.
- `tool.texture`: The pictures on walls and floors are called textures. They are in the Toolbox, under Light and texture. Click Texture.
- `properties.front`: Properties shares this place with other lists now. Click its name here.
- `textures`: The pictures are on the page Textures. Click its name here.
- `browser.tiles`: These are the pictures for walls and floors. The box above them says which: those of this map, or all of Zortch. Click a picture that you like.
- `tab.split`: You need the 3D view for this. Click Split, and you see it beside the map from above.
- the 3D view: Now click a wall in here with the right mouse button, and it gets your picture.

Classic:

- `tool.texture`: The pictures on walls and floors are called textures. They are behind this button, Texture. Click it.
- `browser.tiles`: These are the pictures that are in your map already. The box above them has all the others. Click a picture that you like.
- the 3D view: Now click a wall in here with the right mouse button, and it gets your picture.

### 2. A coloured lamp

New window:

- `toolbox.tab`: The Toolbox shares this place with other lists now. Click its name here.
- `toolbox.build`: Pointer is in the Toolbox, under Build. Click the line Build, and it opens.
- `tool.select`: First put away what is in your hand. Click Pointer, the first line in the Toolbox.
- in the map: Click the lamp here.
- `properties.front`: Properties shares this place with other lists now. Click its name here.
- `values.colour.label` and `values.colour`: Properties tells you all about the lamp. Click the small field beside Colour.
- `values.colour.colours`: Pull the first bar to a colour that you like, and the second one to the right.

Classic:

- `tool.select`: First put away what is in your hand. Click this arrow. It is called Select.
- in the map: Click the lamp here.
- `values.colour.label` and `values.colour`: All about the lamp stands here on the right. Click the small field beside Colour.
- `values.colour.colours`: Pull the first bar to a colour that you like, and the second one to the right.

## Save it and give it away

This part changes nothing in a map. So if somebody has a map of his own open and chooses this part under Help, Chapters of the tour, it runs on that map. It ends with the note that points at Help, and the place in the first map is kept.

### 1. Save it

- `file.save`: This button saves your map. As long as something is not saved, there is a star behind the name of the map at the top. Click the button.

### 2. For a friend

- `menu.file`: To give your map to a friend, you pack all of it into one file, a ZIP. That is in the menu File. Click it.
- `popup.file.zip`: Click Make ZIP.

## The buttons

| Button | What it does |
| --- | --- |
| Next | the next stop of the walk. On the last stop it is called First map |
| Back | one step back. That step stays until it is done again or until Next |
| Skip | leaves this step out. If the map needs it, Quarry does it and says so |
| Skip the walk | goes to the first map at once |
| Do it for me | does the half of the step that the note speaks of. It is there when the Tab key has come to the note, and after something went wrong |
| Show the place | brings back the place in the map after somebody has moved it out of sight |
| End the tour | the same as Esc. If somebody is just drawing something, Esc drops only that |

At the end the note points at Help and says: The tour is here in Help, if you want to see it again.

## The window The tour

It comes after the first game. Help, Chapters of the tour... opens it at any time. A click on a line begins there, and chapters that somebody has seen have a tick. If the map does not have yet what a chapter needs, Quarry builds it first and says: Quarry has built the first room for you, so that you can begin here. A click on Your first map begins a new map if the old one is finished.

Above the lines it says one of these:

- That was your first map. What do you want to do next?
- That was the whole tour. You can see any part of it again.
- What do you want to do next?
- The tour has a map of its own. Only its last part uses yours. (if another map is open)
- Where do you want to begin?

Below the lines are the buttons Where do I find ...? and Close. After Close the next game begins at the player start and not at the camera, so that somebody who has just made the locked door can try it.

## Where do I find ...?

It is under Help and in the window The tour. A click on a line closes the list and puts the frame round the real place, in the same way as in a step. The note has the buttons Back to the list and Close, and goes when somebody has clicked the last place.

### A room

New window:

- `toolbox.tab`: The Toolbox shares this place with other lists now. Click its name here.
- `toolbox.build`: Rooms are in the Toolbox, under Build. Click the line Build, and it opens.
- `tool.room`: Rooms are in the Toolbox, under Build. Click Room, then pull out a room in the map.

Classic:

- `tool.room`: This button makes rooms, and it is called Room. Click it, then pull out a room in the map.

### One wall of a room

New window:

- `tab.split`: You need the 3D view for this. Click Split, and you see it beside the map from above.
- the 3D view: Click a wall in here, and you have the room. Click the same wall again, and you have this wall alone. Ctrl and a click add another one.

Classic:

- the 3D view: Click a wall in here, and you have the room. Click the same wall again, and you have this wall alone. Ctrl and a click add another one.

### A door or a window between two rooms

New window:

- `toolbox.tab`: The Toolbox shares this place with other lists now. Click its name here.
- `toolbox.build`: Doors are in the Toolbox, under Build. Click the line Build, and it opens.
- `tool.door`: Doors are in the Toolbox, under Build. Click Door, then click the wall between two rooms. Windows and openings are in the list above the map.

Classic:

- `tool.door`: This button is called Door. Click it, then click the wall between two rooms. Windows and openings are in the list above the map.

### Blocks, pillars, stairs and lifts

New window:

- `toolbox.tab`: The Toolbox shares this place with other lists now. Click its name here.
- `toolbox.build`: They are in the Toolbox, under Build. Click the line Build, and it opens.
- `tool.block` and `tool.lift`: They are in the Toolbox, under Build. Block makes blocks, pillars, stairs and ramps, and Lift makes everything that moves.

Classic:

- `tool.block` and `tool.lift`: The upper button is Block. It makes blocks, pillars, stairs and ramps. The lower one is Lift, for everything that moves.

### Enemies, the monsters

New window:

- `toolbox.tab`: The Toolbox shares this place with other lists now. Click its name here.
- `toolbox.enemies`: Monsters are in the Toolbox, under Enemies. Click the line Enemies, and it opens.
- `toolbox.enemies.brute`: Here are all the monsters. Click one, then click where he should stand.

Classic:

- `tool.thing`: Everything that stands in a map is behind this button, and it is called Thing. Click it.
- `shelf.kind`: Monsters are a group in the same list, and it is called Enemies. Click here to see the groups.
- `popup.enemies`: Click Enemies.
- `shelf.in.enemies`: Here are all the monsters. Click one, then click where he should stand.

### Weapons and ammunition

New window:

- `toolbox.tab`: The Toolbox shares this place with other lists now. Click its name here.
- `toolbox.weapons`: Weapons are in the Toolbox, under Weapons. Click the line Weapons, and it opens.
- `toolbox.weapons.shotgun`: Here are the weapons. Ammunition is in the group below, Ammunition and health.

Classic:

- `tool.thing`: Everything that stands in a map is behind this button, and it is called Thing. Click it.
- `shelf.kind`: This list has groups, and one of them is Weapons. Click here to see the groups.
- `popup.weapons`: Click Weapons.
- `shelf.in.weapons`: Here are the weapons, and the ammunition is further down in the same list.

### Food, armour and keys

New window:

- `toolbox.tab`: The Toolbox shares this place with other lists now. Click its name here.
- `toolbox.health`: Food and armour are in the Toolbox, under Ammunition and health. Click that line, and it opens.
- `toolbox.health.burger`: Food and armour are here. Keys have a group of their own below it.

Classic:

- `tool.thing`: Everything that stands in a map is behind this button, and it is called Thing. Click it.
- `shelf.kind`: Food, armour and keys are a group in this list, and it is called Pick-ups. Click here to see the groups.
- `popup.pick-ups`: Click Pick-ups.
- `shelf.in.pick-ups`: Here is everything that the player can pick up: food, armour and keys.

### Player start and exit

New window:

- `toolbox.tab`: The Toolbox shares this place with other lists now. Click its name here.
- `toolbox.start`: They are in the Toolbox, under Start and exit. Click that line, and it opens.
- `toolbox.start.player-start` and `toolbox.start.exit`: Here are both. Click one, then click where it should be. A map has one of each.

Classic:

- `tool.thing`: Everything that stands in a map is behind this button, and it is called Thing. Click it.
- `shelf.kind`: This list shows only one group now. Click here to see the groups.
- `popup.everything`: Click Everything.
- `shelf.player-start` and `shelf.exit`: Here are both. Click one, then click where it should be. A map has one of each.

### Lights and lamps

New window:

- `toolbox.tab`: The Toolbox shares this place with other lists now. Click its name here.
- `toolbox.light`: Lamps are in the Toolbox, under Light and texture. Click that line, and it opens.
- `tool.light`: Lamps are in the Toolbox, under Light and texture. Click Light, then click into a room.

Classic:

- `tool.light`: This button makes lamps, and it is called Light. Click it, then click into a room.

### The light of the whole map

New window:

- `properties.front`: Properties shares this place with other lists now. Click its name here.
- `properties.list`: The light is a value of the whole map. Click this list, and choose The whole map at the top.
- `popup.the-whole-map`: Click The whole map.
- `values.base-light`: Base light is the light that is everywhere, also where no lamp hangs. With a larger number the whole map gets brighter.

Classic:

- `column.map`: The light is a value of the whole map. Click Map here.
- `values.base-light`: Base light is the light that is everywhere, also where no lamp hangs. With a larger number the whole map gets brighter.

### Textures for walls and floors

New window:

- `toolbox.tab`: The Toolbox shares this place with other lists now. Click its name here.
- `toolbox.light`: The pictures on walls and floors are called textures. They are in the Toolbox, under Light and texture. Click that line, and it opens.
- `tool.texture`: Click Texture, then a picture in the list. The right mouse button puts it on a wall in the 3D view.

Classic:

- `tool.texture`: The pictures on walls and floors are called textures. Click this button, then a picture on the right. The right mouse button puts it on a wall in the 3D view.

### A door that waits for something

New window:

- `toolbox.tab`: The Toolbox shares this place with other lists now. Click its name here.
- `toolbox.connect`: It is in the Toolbox, under Connect. Click the line Connect, and it opens.
- `tool.connect`: This is Connection. Click it, then click what has to happen first, for example a monster that has to die. Then click the door.

Classic:

- `tool.connect`: This is Connect. Click it, then click what has to happen first, for example a monster that has to die. Then click the door.

### The size, the colour or the name of a thing

New window:

- `properties.front`: Properties shares this place with other lists now. Click its name here.
- `properties`: Click the thing in the map, and everything about it stands here in Properties.

Classic:

- `column.selected` and `column.values`: Click the thing in the map, and everything about it stands here on the right.

### Take something back

- `edit.undo`: This arrow takes back the last thing you did. It is called Undo. The keys for it are Ctrl and Z.

### My other maps

New window:

- `menu.view`: Map Explorer is closed. Open the menu View, and click Map Explorer there.
- `popup.view.explorer`: Click Map Explorer.
- `explorer.tab`: The Map Explorer shares this place with other lists now. Click Explorer here.
- `explorer`: All your maps are in this list, at the top. Click one twice to open it.

Classic:

- `map.campaign`: This flag opens the page with all your maps. Click one twice to open it.

### A new map

New window:

- `menu.file`: A new map is in the menu File. Click it.
- `popup.map.new`: Click New map.

Classic:

- `menu.map`: A new map is in the menu Map. Click it.
- `popup.map.new`: Click New map.

### What is wrong with my map

New window:

- `dock.problems`: Click here, and a list opens with everything that is missing or wrong.
- `dock.faults+dock.problems`: This list has everything that is missing or wrong. Click a line twice, and you are at the place.

Classic:

- `status.problems`: Click here, and a list opens with everything that is missing or wrong.

### Hide the names, the lamps or the walls

New window:

- `menu.view`: The menu View says what you see in the map. The game always shows everything.
- `view.shown`: This is the list Show. Click it, and tick what you want to see in the map. The game always shows everything.

Classic:

- `shown`: A tick here says what you see in the map. The game always shows everything.

### Play my map

New window:

- `play`: Click the green triangle, and the game starts with your map. In the list beside it you choose where the game begins, and how hard it is.

Classic:

- `map.play` and `play.more`: Click the green triangle, and the game starts with your map. The small arrow beside it has more to choose, for example how hard the game is.

### A file for a friend

- `menu.file`: To give your map to a friend, you pack all of it into one file, a ZIP. That is in the menu File. Click it.
- `popup.file.zip`: Click Make ZIP.

## Answers to a wrong click

They are beside the mouse, on a small note without buttons. They go with the next thing that somebody does, or after nine seconds.

| What happened | Words |
| --- | --- |
| Another tool or thing than the one in the frame | That is Door. Click the one in the red frame. |
| A click into the map while the frame is still in the window | Not in the map yet. First click what is in the red frame. |
| A click where a room should be pulled out | Hold the left mouse button down and pull to the other corner. Then let go. |
| A room is pulled out in the 3D view | Not here. Pull the room out in the red frame. |
| The room is smaller than 6 by 6 squares | That is too small for anybody to walk in. Pull further. |
| A lamp is put into the rock | That is still rock. Click inside the room. |
| The left button in the 3D view | That was the left button. Use the right one. |
| The right button in another view | Not here. Do it in the picture with 3D in its corner. |
| The right button was only clicked, or W was pressed without it | Hold the right mouse button down, and press W as well. |
| The right button and W were held, and the mouse did not move | Good, you walk. Now move the mouse as well, and you look round. |
| Somebody has looked round and not walked yet | Good. Now press W as well, and you walk. |
| Something else than the lamp was clicked | That is not the lamp. It is the small one in the red frame. |
| The second room got no door | It is too far away for a door. Put it closer to the first room. |
| Connect was clicked on something else than the monster | First the monster, then the door. The half pair is dropped, so the next click begins anew. |
| The monster was tied to something else than the door | That tied two other things together, so Quarry took it back. First the monster, then the door. |
| The door calls something already when that step begins | The door called something when it opens. Quarry took that away, because now the door has to wait. |
| The picture that is on the walls already was chosen | That one is on the walls already. Take another one. |
| The left button on a wall, with a texture in the hand | That took the picture off the wall and into your hand. The right button puts one on. |
| The monster is less than 6 squares from the player start | He is close to the player and finds him at once. A little further away is easier. |
| A room was hidden with H | The room is only hidden. Press U, and you see it again. |
| Skip left out something that the map needs | The map needs that, so Quarry did it for you. |
| The game did not start | the reason that `parts/play.rs` gives |

If the start, the exit or the room is gone when the last step comes, the tour goes back to it. If another map or another page is open, the tour waits and is not shown.

## What the tour changes by itself

It takes no tool. These things it does set, so that the first map cannot go wrong: the grid is on with squares of 64, the rooms, lamps, doors, enemies and pick-ups are shown, hidden rooms come back, the first room is made without a lamp, and a new start or enemy looks the right way. In Classic it brings Top or 3D back if the step needs that view and it is closed, and it moves the plan so that the room is in sight. At the beginning of a chapter it puts the tool away.

## What it looks like

The note is light yellow with a thin black edge, black letters and a bold title, like the notes that programs had around 2005. It is the same in every look. Its buttons are the ordinary buttons of the look. A frame in the window is a red line with a thin white edge on both sides, so that it can be seen on grey and on black. In the map it is made of dashes, because it says "here" and not "this".

The note looks for the place where it covers least: never the frame, never an open list, and never the Toolbox, the Map Explorer or Properties while the frame is in there. Then as little as possible of the rooms, of the 3D view and of the lists at the side. If the frame is a view that fills the window, the note stands in its corner. It stays where it is until the step changes, the frame moves or a list opens under it. While a note is there, the buttons show no hints, so there are never two yellow notes at once.

## Names for `--drive`

| Name | What it is |
| --- | --- |
| `tour.mark` | what is in the frame |
| `tour.from`, `tour.to` | where a marked drag begins and ends |
| `tour.words` | the note |
| `tour.back`, `tour.skip`, `tour.walked`, `tour.do`, `tour.take`, `tour.game`, `tour.stop`, `tour.end` | its buttons: Back, Next or Skip, Skip the walk, Do it for me, Show the place, Folder of Zortch, Stop, End the tour |
| `tour.list`, `tour.shut` | the buttons of a place from the list: Back to the list, Close |
| `tour.go.0` to `tour.go.4` | the lines of the window The tour |
| `tour.find`, `tour.close` | its buttons |
| `tour.lines.0` to `tour.lines.19` | the lines of Where do I find ...? |

`do help.first` starts the tour, `do help.tour` opens the chapters and `do help.where` the list. `desk.tour.on()` says whether the tour is shown.

The tour needs the places of things without `--drive`, so it sets `ui.places` when it starts. The places of an open list are kept for one picture longer than the others, because the list is drawn last.

`tests/tour` goes through all of it. It clicks what is in the frame until the note says what to do in the map, so it does not need to know the window. `map-tour-classic` and `map-tour-sizes` do this in Classic in three sizes of the window, `map-tour-window` in the new one, `map-tour-where` has all lines of Where do I find ...?, `map-tour-wrong` the wrong clicks, `map-tour-finds` the search and the wheel in the Toolbox and the last part with a map of one's own, `map-tour-trouble` what else can happen, and `map-tour-keys` the way without a mouse. `tests/play-tour` does all of it with a real mouse and the game, once for each look that it is given. A test player walks to the exit there, and has three tries for each map, because he cannot see the enemy.
