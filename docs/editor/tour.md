# The tour

The tour helps someone who's never used a map editor find their way round Quarry and build a first map. The full script is below.

You pick each tool yourself. First, a red frame shows where to click in the window. Click there and the frame moves to the map, with a note explaining what to do. If you switch tools by mistake, the tour shows you where to find the right one again.

The code is `parts/tour.rs` and the folder `parts/tour`:

| File | What is in it |
| --- | --- |
| `tour.rs` | the chapters and their steps, how the tour goes on, the answers to a wrong click |
| `places.rs` | the table: for each half of a step the places and the words, one column for the new window and one for Classic |
| `steps.rs` | when a step is done, and where in the map its frame is |
| `show.rs` | the frame, the note and its arrow |
| `lists.rs` | the two small windows, The tour and Where do I find ...? |

`steps.rs` checks the map itself. A menu command, a shortcut or Paste works as well as a mouse click. The tour skips steps you've already completed.

## How a place is found

The table lists places from the outside in. For example, to point to Brute, start with the Enemies group in the Toolbox, then the Brute row. The tour frames the last visible item in the sequence. That means the group name when collapsed, Brute when expanded, or the list if Brute is off screen.

The tour and Where do I find ...? clear the Toolbox search and scroll to the item once. If you scroll away, the list stays where you left it and the note tells you the item is out of sight.

The names are those of `--drive`, see [drive.md](drive.md). `a+b` is one frame round both. `list|a` is a place in a list, and counts only while that list is shown. `here` is the place in the map that `steps.rs` gives. `top` and `3d` are the views.

These sentences come when a part is closed or out of sight:

- `menu.view`: The Toolbox is closed. Open View and click Toolbox.
- `popup.view.toolbox`: Click Toolbox.
- `menu.view`: Properties is closed. Open View and click Properties.
- `popup.view.properties`: Click Properties.
- `tab.split`: Click Split to see the plan beside the 3D view.
- `column.selected`: Click Selected to see the settings.
- `tab.split`: Click Split to see the 3D view beside the plan.
- `menu.view`: Map Explorer is closed. Open View and click Map Explorer.
- the list: It is in this list, but out of sight now. Turn the mouse wheel over the list until you see it.
- `toolbox.clear`: The Toolbox only shows your search results. Click this cross to clear the search.

## A walk through the window

### 1. Toolbox, in Classic The tools

New window:

- `toolbox.tab`: Click the Toolbox tab to bring it to the front.
- `toolbox`: Welcome. Let's look round before you build your first map. This is the Toolbox. You'll find everything from rooms and lamps to monsters and weapons here.

Classic:

- `tool`: Welcome. Let's look round before you build your first map. These are your tools. Use them to draw rooms and doors, hang lamps or put monsters and weapons on the map.

### 2. Your map from above

- the plan: Here's your empty map from above. Turn the mouse wheel to zoom. Hold the wheel down and drag to move the plan. Give it a go.

### 3. Properties, in Classic Selected

New window:

- `properties.front`: Click the Properties tab to bring it to the front.
- `properties`: Click something on the map to see its settings here. A lamp has a colour and brightness, for example. Click a row for an explanation in the box below.

Classic:

- `column.selected` and `column.values`: Click something on the map to see its settings here. This is where you can change a lamp's colour or brightness, for example.

### 4. Map Explorer, in Classic All your maps

New window:

- `menu.view`: Map Explorer is closed. Open View and click Map Explorer.
- `popup.view.explorer`: Click Map Explorer.
- `explorer.tab`: Click the Explorer tab to bring Map Explorer to the front.
- `explorer`: Map Explorer lists your maps and the rooms and things in them. Click once to select something. Double-click to go there.

Classic:

- `map.campaign`: This flag opens a page with all your maps. Add a map or change the order you play them in. Click the flag again to come back.

### 5. Problems

New window:

- `dock.problems`: Quarry checks the map as you work. Open this list to see what's wrong or missing. Double-click a problem to go straight to it.
- `dock.faults+dock.problems`: Quarry checks the map as you work. This list shows what's wrong or missing. Double-click a problem to go straight to it.

Classic:

- `status.problems`: Quarry checks the map as you work. Open this list to see what's wrong or missing. Double-click a problem to go straight to it.

### 6. Play

New window:

- `play`: Play opens the game in the map view. Click to play. F10 releases the mouse. The list beside Play offers a separate window and difficulty.

Classic:

- `map.play` and `play.more`: Click the green triangle to play your map. The small arrow beside it gives you more options, including the difficulty.

### 7. Help

- `menu.help`: Come back to Help to repeat the tour. You'll also find a list called Where do I find ...? and a page with all the keys.

After somebody has moved the map at stop 2, the note says: That is all there is to it. Now click Next.

## Your first map

### 1. A room

New window:

- `toolbox.tab`: Click the Toolbox tab to bring it to the front.
- `toolbox.build`: Rooms are in the Toolbox, under Build. Click the line Build, and it opens.
- `tool.room`: Rooms are in the Toolbox, under Build. Click Room.
- in the map: At first everything is solid rock. To cut out a room, hold the left mouse button in this corner, drag to the opposite corner and let go.

Classic:

- `tool.room`: Click Room to draw your first room.
- in the map: At first everything is solid rock. To cut out a room, hold the left mouse button in this corner, drag to the opposite corner and let go.

### 2. A lamp

New window:

- `toolbox.tab`: Click the Toolbox tab to bring it to the front.
- `toolbox.light`: Let's light the room. Click Light and texture in the Toolbox to open the group.
- `tool.light`: Let's light the room. Click Light under Light and texture in the Toolbox.
- in the map: Click here in the middle of the room. Quarry hangs the lamp just below the ceiling.

Classic:

- `tool.light`: Click Light to add a lamp to the dark room.
- in the map: Click here in the middle of the room. Quarry hangs the lamp just below the ceiling.

### 3. Look round

New window:

- `toolbox.tab`: Click the Toolbox tab to bring it to the front.
- `toolbox.build`: Click Build in the Toolbox to find Pointer.
- `tool.select`: To stop placing lamps, click Pointer at the top of the Toolbox.
- `tab.split`: Click Split to see the 3D view beside the plan.
- the 3D view: Look round as in the game. Hold the right mouse button down and move the mouse. Hold W to walk. Quarry updates light and shadows automatically, which can take a moment.

Classic:

- `tool.select`: To stop placing lamps, click this arrow. It's called Select.
- the 3D view: Look round as in the game. Hold the right mouse button down and move the mouse. Hold W to walk. Quarry updates light and shadows automatically, which can take a moment.

### 4. A brighter lamp

New window:

- `toolbox.tab`: Click the Toolbox tab to bring it to the front.
- `toolbox.build`: Click Build in the Toolbox to find Pointer.
- `tool.select`: To select things on the map, click Pointer at the top of the Toolbox.
- in the map: The room's still a bit dark. Click the lamp here to select it. It'll turn yellow.
- `properties.front`: Click the Properties tab to bring it to the front.
- `values.brightness.label` and `values.brightness`: In Properties, click the number beside Brightness. Now type 200 and press Enter. The box below explains the setting.

Classic:

- `tool.select`: Click the Select arrow so you can pick things on the map.
- in the map: The room's still a bit dark. Click the lamp here to select it. It'll turn yellow.
- `values.brightness.label` and `values.brightness`: Look on the right for the lamp settings. Click the number beside Brightness, type 200 and press Enter.

### 5. Take it back

- in the map: Try removing the lamp. Click it here.
- in the map: The lamp is still selected. Press the Delete key to remove it.
- `edit.undo`: The lamp is gone. Click the Undo arrow to bring it back. Each click takes you back one step.

### 6. The player

New window:

- `toolbox.tab`: Click the Toolbox tab to bring it to the front.
- `toolbox.start`: Choose where the player starts. Click Start and exit in the Toolbox.
- `toolbox.start.player-start`: To choose where the player starts, click Player start under Start and exit in the Toolbox.
- in the map: The player begins here. Hold the left mouse button, drag along the arrow and let go. You'll face that way when you start.

Classic:

- `tool.thing`: Choose where the player starts. Click Thing to see what you can put on the map.
- `shelf.kind`: You're looking at one group. Click here to see the others.
- `popup.everything`: Click Everything.
- `shelf.player-start`: Click Player start at the top of the list.
- in the map: The player begins here. Hold the left mouse button, drag along the arrow and let go. You'll face that way when you start.

### 7. The exit

New window:

- `toolbox.tab`: Click the Toolbox tab to bring it to the front.
- `toolbox.start`: Click Start and exit in the Toolbox to find the exit.
- `toolbox.start.exit`: The exit is in the Toolbox too, under Start and exit. Click Exit.
- in the map: Click here at the wall across from the player. In the game, press this button to finish the map.

Classic:

- `tool.thing`: Click Thing to see what you can put on the map.
- `shelf.kind`: You're looking at one group. Click here to see the others.
- `popup.everything`: Click Everything.
- `shelf.exit`: The exit is in the same list. Click Exit.
- in the map: Click here at the wall across from the player. In the game, press this button to finish the map.

### 8. A weapon

New window:

- `toolbox.tab`: Click the Toolbox tab to bring it to the front.
- `toolbox.weapons`: Click Weapons in the Toolbox to see the list.
- `toolbox.weapons.shotgun`: Here are the weapons. Click Shotgun.
- in the map: Click here in front of the player. Walk over the gun to pick it up.

Classic:

- `tool.thing`: Click Thing to see what you can put on the map.
- `shelf.kind`: This list has groups, and one of them is Weapons. Click here to see the groups.
- `popup.weapons`: Click Weapons.
- `shelf.shotgun`: Here are the weapons. Click Shotgun.
- in the map: Click here in front of the player. Walk over the gun to pick it up.

### 9. A monster

New window:

- `toolbox.tab`: Click the Toolbox tab to bring it to the front.
- `toolbox.enemies`: Click Enemies in the Toolbox to see the monsters.
- `toolbox.enemies.brute`: Here are all the monsters. Click Brute.
- in the map: Click here, close to the exit. You'll have to get past the brute.

Classic:

- `tool.thing`: Click Thing to see what you can put on the map.
- `shelf.kind`: Monsters are a group in the same list, and it is called Enemies. Click here to see the groups.
- `popup.enemies`: Click Enemies.
- `shelf.brute`: Here are all the monsters. Click Brute.
- in the map: Click here, close to the exit. You'll have to get past the brute.

### 10. Play it

New window:

- `map.play`: Play opens a separate window so you can still see the tour. After the tour, play inside Quarry. F10 releases the mouse.

Classic:

- `map.play`: Click Play. Classic opens a separate game window. Move with W, A, S and D. Click to shoot and press E at the exit.

While the game is copied and starts, the note says: In the game W, A, S and D walk, the left mouse button shoots, and E presses the exit. Alt+F4 brings you back here. Under it is a bar that shows how much is copied, and the button Stop.

If Quarry has not found Zortch, the last step says: Quarry did not find Zortch on this computer, and without it the map cannot be played. Choose the folder of the game, or skip this step. The button Folder of Zortch... opens the window for it.

## A second room and a locked door

### 1. Another room

New window:

- `toolbox.tab`: Click the Toolbox tab to bring it to the front.
- `toolbox.build`: For the second room, click Build in the Toolbox.
- `tool.room`: Now a second room. Click Room again, in the Toolbox under Build.
- in the map: Pull out a room here beside the first one. Leave a small gap for Quarry to add a door.

Classic:

- `tool.room`: Now a second room. Click Room again.
- in the map: Pull out a room here beside the first one. Leave a small gap for Quarry to add a door.

### 2. The exit moves

New window:

- `toolbox.tab`: Click the Toolbox tab to bring it to the front.
- `toolbox.build`: Click Build in the Toolbox to find Pointer.
- `tool.select`: To select things on the map, click Pointer at the top of the Toolbox.
- in the map: Hold the left mouse button on the exit and drag it into the new room.

Classic:

- `tool.select`: Click the Select arrow so you can pick things on the map.
- in the map: Hold the left mouse button on the exit and drag it into the new room.

### 3. A monster (only if there is none)

New window:

- `toolbox.tab`: Click the Toolbox tab to bring it to the front.
- `toolbox.enemies`: Click Enemies in the Toolbox to see the monsters.
- `toolbox.enemies.brute`: Here are all the monsters. Click Brute.
- in the map: Click here, in the first room.

Classic:

- `tool.thing`: Click Thing to see what you can put on the map.
- `shelf.kind`: Monsters are a group in the same list, and it is called Enemies. Click here to see the groups.
- `popup.enemies`: Click Enemies.
- `shelf.brute`: Here are all the monsters. Click Brute.
- in the map: Click here, in the first room.

### 4. The locked door

New window:

- `toolbox.tab`: Click the Toolbox tab to bring it to the front.
- `toolbox.connect`: Let's keep the door shut until the monster dies. Click Connect in the Toolbox.
- `tool.connect`: To keep the door shut until the monster dies, link the two. Click Connection under Connect in the Toolbox.
- in the map: First click the monster.
- in the map: Now click the door. Killing the monster will open it.

Classic:

- `tool.connect`: To keep the door shut until the monster dies, link the two. Click Connect.
- in the map: First click the monster.
- in the map: Now click the door. Killing the monster will open it.

## Walls and light

### 1. Other walls

New window:

- `toolbox.tab`: Click the Toolbox tab to bring it to the front.
- `toolbox.light`: The pictures on walls and floors are called textures. Click Light and texture in the Toolbox to find them.
- `tool.texture`: The pictures on walls and floors are called textures. Click Texture under Light and texture in the Toolbox.
- `properties.front`: Click the Properties tab to bring it to the front.
- `textures`: Click the Textures tab to see the pictures.
- `browser.tiles`: These are the pictures for walls and floors. The box above shows whether you're looking at this map or all of Zortch. Pick a picture you like.
- `tab.split`: Click Split to see the 3D view beside the plan.
- the 3D view: Use the right mouse button on a wall or the floor to put your texture on it.

Classic:

- `tool.texture`: The pictures on walls and floors are called textures. Click Texture to see them.
- `browser.tiles`: These are the pictures already in your map. Use the box above to see the others. Pick one you like.
- the 3D view: Use the right mouse button on a wall or the floor to put your texture on it.

### 2. A coloured lamp

New window:

- `toolbox.tab`: Click the Toolbox tab to bring it to the front.
- `toolbox.build`: Click Build in the Toolbox to find Pointer.
- `tool.select`: To select things on the map, click Pointer at the top of the Toolbox.
- in the map: Click the lamp here.
- `properties.front`: Click the Properties tab to bring it to the front.
- `values.colour.label` and `values.colour`: In Properties, click the box beside Colour.
- `values.colour.colours`: Pull the first bar to pick a colour. Drag the second bar to the right.

Classic:

- `tool.select`: Click the Select arrow so you can pick things on the map.
- in the map: Click the lamp here.
- `values.colour.label` and `values.colour`: Here are the lamp settings. Click the box beside Colour.
- `values.colour.colours`: Pull the first bar to pick a colour. Drag the second bar to the right.

## Save it and give it away

This part changes nothing in a map. So if somebody has a map of his own open and chooses this part under Help, Chapters of the tour, it runs on that map. It ends with the note that points at Help, and the place in the first map is kept.

### 1. Save it

- `file.save`: This button saves your map. A star after the map name means you have unsaved changes. Click the button now.

### 2. For a friend

- `menu.file`: To give your map to a friend, pack it into a ZIP. Click File to open the menu.
- `popup.file.zip`: Click Make ZIP.

## The buttons

| Button | What it does |
| --- | --- |
| Next | Move to the next stop. At the last stop the button reads First map |
| Back | Repeat the previous step. Stay there until you finish it or click Next |
| Skip | Move on. If the map needs this step, Quarry does it for you and tells you |
| Skip the walk | Go straight to building your first map |
| Do it for me | Let Quarry do the part described in the note. This button appears when you Tab to the note or make a mistake |
| Show the place | Bring the marked spot back into view |
| End the tour | Leave the tour. Esc does the same, unless you're drawing. In that case the first press cancels the drawing |

At the end the note points at Help and says: The tour is here in Help, if you want to see it again.

## The window The tour

The chapter list opens after your first game. To bring it back, choose Help, Chapters of the tour... Click a chapter to jump to it. A tick marks each chapter you've seen. Quarry adds anything the chapter needs before you start. For example, it may tell you “Quarry has built the first room for you, so that you can begin here.” Choose Your first map to start a new map once you've finished the old one.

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

- `toolbox.tab`: Click the Toolbox tab to bring it to the front.
- `toolbox.build`: Rooms are in the Toolbox, under Build. Click the line Build, and it opens.
- `tool.room`: Rooms are in the Toolbox, under Build. Click Room, then drag on the map to draw one.

Classic:

- `tool.room`: Click Room, then drag on the map to draw a room.

### One wall of a room

New window:

- `tab.split`: Click Split to see the 3D view beside the plan.
- the 3D view: Click a wall to select the room. Click again to select just that wall. Hold Ctrl and click another wall to add it to the selection.

Classic:

- the 3D view: Click a wall to select the room. Click again to select just that wall. Hold Ctrl and click another wall to add it to the selection.

### A door or a window between two rooms

New window:

- `toolbox.tab`: Click the Toolbox tab to bring it to the front.
- `toolbox.build`: Click Build in the Toolbox to find Door.
- `tool.door`: Doors are in the Toolbox, under Build. Click Door, then click the wall between two rooms. Windows and openings are in the list above the map.

Classic:

- `tool.door`: Click Door, then click the wall between two rooms. Windows and openings are in the list above the map.

### Blocks, pillars, stairs and lifts

New window:

- `toolbox.tab`: Click the Toolbox tab to bring it to the front.
- `toolbox.build`: Click Build in the Toolbox to find Block and Lift.
- `tool.block` and `tool.lift`: They are in the Toolbox, under Build. Block makes blocks, pillars, stairs and ramps, and Lift makes everything that moves.

Classic:

- `tool.block` and `tool.lift`: The upper button is Block. It makes blocks, pillars, stairs and ramps. The lower one is Lift, for everything that moves.

### Enemies, the monsters

New window:

- `toolbox.tab`: Click the Toolbox tab to bring it to the front.
- `toolbox.enemies`: Click Enemies in the Toolbox to see the monsters.
- `toolbox.enemies.brute`: Here are all the monsters. Pick one, then click where you want it to stand.

Classic:

- `tool.thing`: Click Thing to see what you can put on the map.
- `shelf.kind`: Monsters are a group in the same list, and it is called Enemies. Click here to see the groups.
- `popup.enemies`: Click Enemies.
- `shelf.in.enemies`: Here are all the monsters. Pick one, then click where you want it to stand.

### Weapons and ammunition

New window:

- `toolbox.tab`: Click the Toolbox tab to bring it to the front.
- `toolbox.weapons`: Click Weapons in the Toolbox to see the list.
- `toolbox.weapons.shotgun`: Type shotgun in the Toolbox to find both the gun and the brute. Look below Weapons for ammunition.

Classic:

- `tool.thing`: Click Thing to see what you can put on the map.
- `shelf.kind`: This list has groups, and one of them is Weapons. Click here to see the groups.
- `popup.weapons`: Click Weapons.
- `shelf.in.weapons`: Here are the weapons, and the ammunition is further down in the same list.

### Food, armour and keys

New window:

- `toolbox.tab`: Click the Toolbox tab to bring it to the front.
- `toolbox.health`: Food and armour are in the Toolbox. Click Ammunition and health to see them.
- `toolbox.health.burger`: Type health in the Toolbox to find the burger and first aid. Keys have their own group below.

Classic:

- `tool.thing`: Click Thing to see what you can put on the map.
- `shelf.kind`: You'll find food, armour and keys under Pick-ups. Click here to see the groups.
- `popup.pick-ups`: Click Pick-ups.
- `shelf.in.pick-ups`: Here is everything that the player can pick up: food, armour and keys.

### Player start and exit

New window:

- `toolbox.tab`: Click the Toolbox tab to bring it to the front.
- `toolbox.start`: Click Start and exit in the Toolbox to see both.
- `toolbox.start.player-start` and `toolbox.start.exit`: Each map has one start and one exit. Pick one here, then click where you want it on the map.

Classic:

- `tool.thing`: Click Thing to see what you can put on the map.
- `shelf.kind`: You're looking at one group. Click here to see the others.
- `popup.everything`: Click Everything.
- `shelf.player-start` and `shelf.exit`: Each map has one start and one exit. Pick one here, then click where you want it on the map.

### Lights and lamps

New window:

- `toolbox.tab`: Click the Toolbox tab to bring it to the front.
- `toolbox.light`: Click Light and texture in the Toolbox to find the lamps.
- `tool.light`: Under Light and texture in the Toolbox, click Light. Then click in a room to hang a lamp.

Classic:

- `tool.light`: Click Light, then click in a room to hang a lamp.

### The light of the whole map

New window:

- `properties.front`: Click the Properties tab to bring it to the front.
- `properties.list`: Click this list and choose The whole map at the top to adjust the lighting.
- `popup.the-whole-map`: Click The whole map.
- `values.base-light`: Base light brightens the whole map. Quarry updates the shadows as you edit. Choose Normal or High for reflections.

Classic:

- `column.map`: Click Map to adjust the lighting for the whole map.
- `values.base-light`: Base light is the light you get even without lamps. Raise it to brighten the whole map.

### Textures for walls and floors

New window:

- `toolbox.tab`: Click the Toolbox tab to bring it to the front.
- `toolbox.light`: The pictures on walls and floors are called textures. Click Light and texture in the Toolbox to find them.
- `tool.texture`: Click Texture, then a picture in the list. The right mouse button puts it on a wall in the 3D view.

Classic:

- `tool.texture`: The pictures on walls and floors are called textures. Click this button, then a picture on the right. The right mouse button puts it on a wall in the 3D view.

### A door that waits for something

New window:

- `toolbox.tab`: Click the Toolbox tab to bring it to the front.
- `toolbox.connect`: Click Connect in the Toolbox to find Connection.
- `tool.connect`: This is Connection. Click it, then click what has to happen first, for example a monster that has to die. Then click the door.

Classic:

- `tool.connect`: This is Connect. Click it, then click what has to happen first, for example a monster that has to die. Then click the door.

### The size, the colour or the name of a thing

New window:

- `properties.front`: Click the Properties tab to bring it to the front.
- `properties`: Click something on the map to see its settings here in Properties.

Classic:

- `column.selected` and `column.values`: Click something on the map to see its settings here on the right.

### Take something back

- `edit.undo`: Click the Undo arrow or press Ctrl and Z to undo your last change.

### My other maps

New window:

- `menu.view`: Map Explorer is closed. Open View and click Map Explorer.
- `popup.view.explorer`: Click Map Explorer.
- `explorer.tab`: Click the Explorer tab to bring Map Explorer to the front.
- `explorer`: Your maps are at the top of this list. Double-click one to open it.

Classic:

- `map.campaign`: This flag opens the page with all your maps. Double-click one to open it.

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

- `play`: Play opens the game in the map view. Click to play. F10 releases the mouse. The list beside Play offers a separate window and difficulty.

Classic:

- `map.play` and `play.more`: Click the green triangle to play your map. The small arrow beside it gives you more options, including the difficulty.

### A file for a friend

- `menu.file`: To give your map to a friend, pack it into a ZIP. Click File to open the menu.
- `popup.file.zip`: Click Make ZIP.

## Your first rule

### Open Rules

Click View. A rule says when something happens and what to do. You can also select a Brute and click When this dies in Properties.

Click Rules to see the sentences beside your map.

### A message at the start

Click New rule. It starts with a message when the map starts.

Click Add rule. This sets up co-op even if you play alone. The host runs the rule once for everyone.

### Your own words

Click Run!, press Ctrl+A and type Find the door. Press Enter to keep your message.

If you left the pane, the hint says “Click View and choose Rules.”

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

If the player start, exit or room is missing at the last step, the tour takes you back to the step that adds it. Switch to another map or page and the tour hides until you return.

## What the tour changes by itself

You choose the tools. At the start of a chapter Quarry puts the current tool away. It turns on the 64-unit grid, shows rooms, lamps, doors, enemies and pick-ups, and unhides any hidden rooms. The first room comes without a lamp. Quarry sets the direction of a new player start or enemy for you.

In Classic, Quarry reopens Top or 3D if the step needs it and moves the plan to bring the room into view.

## What it looks like

The tour uses the same pale yellow note in every look. It has a thin black border, black text and a bold title, like a tooltip from around 2005. The buttons match the current look. Thin white edges on either side of the red frame keep it visible against grey or black. On the map a dashed frame marks where to work.

The note never covers the frame or an open list. When the frame points into the Toolbox, Map Explorer or Properties, the note stays clear of that panel too. It covers as little as possible of the rooms, 3D view and side lists. If a view fills the window, the note sits in a corner.

The note stays put until the step changes, the frame moves or a list opens underneath. Buttons hide their hints while the note is visible so you only see one yellow note at a time.

## Names for `--drive`

| Name | What it is |
| --- | --- |
| `tour.mark` | what is in the frame |
| `tour.from`, `tour.to` | where a marked drag begins and ends |
| `tour.words` | the note |
| `tour.back`, `tour.skip`, `tour.walked`, `tour.do`, `tour.take`, `tour.game`, `tour.stop`, `tour.end` | its buttons: Back, Next or Skip, Skip the walk, Do it for me, Show the place, Folder of Zortch, Stop, End the tour |
| `tour.list`, `tour.shut` | the buttons of a place from the list: Back to the list, Close |
| `tour.go.0` to `tour.go.5` | the lines of the window The tour |
| `tour.find`, `tour.close` | its buttons |
| `tour.lines.0` to `tour.lines.19` | the lines of Where do I find ...? |

`do help.first` starts the tour, `do help.tour` opens the chapters and `do help.where` the list. `desk.tour.on()` says whether the tour is shown.

The tour needs to know where the controls are even without `--drive`, so it sets `ui.places` on startup. It keeps the positions in an open list for one extra frame because lists are drawn last.

`tests/tour` follows the frame until the note gives an instruction for the map. That lets the same test run in different layouts. `map-tour-classic` and `map-tour-sizes` cover Classic at three window sizes. `map-tour-window` checks the new layout.

`map-tour-where` checks every entry in Where do I find ...? Use `map-tour-wrong` for missed clicks and `map-tour-trouble` for other interruptions. `map-tour-finds` checks searching and scrolling in the Toolbox and finishing the tour on your own map. `map-tour-keys` runs without a mouse.

`tests/play-tour` runs the whole tour with a real mouse and the game for each look you specify. The test player walks to the exit. It gets three attempts per map because it can't see the enemy.
