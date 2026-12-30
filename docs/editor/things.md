# Things, connections and problems

## A first room

Choose **Help, Make your first map** for a tour of the window. You'll draw a room, add a lamp and look inside. Put in the player start and exit, add a gun and an enemy, then play.

Click the tool in the red frame. The note tells you what to do next on the map. You choose the tools yourself and can still use everything else. The note has Back, Skip and End the tour. End the tour or press Esc to leave the map as it is. Choose the same entry under Help to pick up where you left off.

**Help, Chapters of the tour** lets you jump to any chapter. Try adding a second room behind a locked door, working on walls and lighting or making a ZIP for a friend. The tour uses a separate map except in that last chapter, which saves and packs your open map.

With a map open, choose **Help, Where do I find ...?** and click any of the twenty entries to see it framed in the window.

If the map has no rooms, Quarry selects the Room tool for you.

## Put a thing into the map

Click a group name in the Toolbox on the left to open or close it. Scroll down if the pictures fill the list. Search for **health** to find food and first aid, or **shotgun** for the weapon and the brute. In the sound list, click the play mark to hear up to eight seconds.

Quarry makes the small pictures from your game in the background and keeps them in `pictures-v1` in its data folder. It also looks in the open mod and [mods it needs](campaign.md#files-and-numbers). Problems names missing files and the folders it checked. A speaker marks a sound, a person marks a start and a box shows the limits of a trigger. Effects have signs. Enemies hold a pose and movers start at home.

A replacement model uses the path of an existing game model. The game [keeps some models it loads at startup](../sdk/assets.md#files-the-game-loads-before-mods). Check `mods/conflicts.log` if Play shows the original. See the [coverage table](thing-coverage.md) for the checks on each kind.

| Group | What is in it |
| --- | --- |
| Start and exit | the place where the player begins, and the button that ends the map |
| Enemies | all of them, the bosses too, and jump nodes |
| Weapons | the guns |
| Ammunition and health | rounds, food, first-aid kits, armour and what helps for a while |
| Keys | the red, the green and the blue key |
| Triggers | boxes that do something when the player walks in, secrets, teleports, water, lava |
| Switches | levers, buttons, timers and counters |
| Sounds and effects | sounds, music, explosions, earthquakes, smoke, fire |
| Scenery | crates, barrels, vending machines, plants |
| Furniture | tables, benches, shelves, pipes and rails |

Click a row and then the map, or drag the row onto the plan or into the 3D view. The box at the bottom of Properties explains what you've placed.

Type in the search field at the top to filter by name or description. Press Enter to pick the closest match. Esc or the small cross clears the search.

In Classic, choose Thing (Shift+E). Look below Selected at the bottom right. Use the left field to pick a group and the right one to search.

- Click in a flat view or on the floor in 3D to place a thing. In Top, drag to turn it as you place it. Hold Shift to turn one degree at a time.
- Switches and the exit hang on the closest wall behind them. In 3D, click the wall.
- Draw boxes for triggers, secrets, water and sound as you would a room. A single click makes a box 256 by 256.
- Each map has one player start and one exit. Click again to move either one.
- Set Difficulty above the map to choose the lowest difficulty where a new enemy appears.

## Change it

Select a thing to see its settings in Properties (Selected in Classic). Select several to see the fields they share. Where the values differ you'll see `mixed`. Type a number to change them all.

- Grey is the default and is not written into the file. Changed values have a coloured background. Right-click a name and choose "Back to the default".
- A texture opens a short list: the default, the one in hand, the ones of this map, and Browse for all of them.
- Kind opens a list with a picture of each thing. Things already in the map come first. Type a part of a name or of what it does, such as `shotgun` or `flies`, and Enter takes the first one.
- Difficulty opens seven boxes, one for each level.
- A room lists its doors and the things in it. One click chooses one, two clicks go there.
- "For the game" are values that Quarry has no name for. They come from the plan and stay as they are.

If nothing is chosen, Properties belongs to the whole map. In Classic this is the page Map. It has title, music and sky, the light that is everywhere, daylight and sun, and the default textures.

## Put things back on the floor

Choose things or the rooms they stand in. Edit, Put on the floor below (Ctrl+D) marks the floor below each one in green, even for a short drop. A switch, keypad or exit button goes against the wall behind it at its present height. Waiting enemies keep their calls. A jump node keeps its height above the new floor. Riders and flying enemies stay where they are.

Apply moves them all in one undo step. Esc cancels. If nothing can move, the line at the bottom says so.

## Connect

Click **Connection** in the Toolbox (Shift+C). In Classic the tool is called Connect. Click what sets something off, then what should happen. An existing selection counts as the first click, unless you've just placed it. Quarry assigns a number and draws a labelled violet line. If you click in reverse order, Quarry swaps the ends for you. Hold Shift to connect the same thing to several. If two things do not go together, the status bar says why.

- A switch or a trigger box can set something off. So can a pick-up, a death, a broken pane, a timer, a counter or a sliding door opening.
- What can be set off: doors, the exit, lifts and other moving pieces, enemies that wait, sounds, lights and more.
- A door that opens by itself becomes a gate that waits for its signal.
- With several enemies chosen, all of them have to die first. Click "all are dead" or "each one dies" in the door's properties to switch between them.

The sections "When it dies", "When it is used", "Set off by" and "Unlocked by" in Properties list the same connections. Click a row to go to the other end. Use the arrow to choose a different target or the cross to remove the connection. If a script uses the thing, click the entry below to open the script.

Each connection uses a number. When the game only allows one, Quarry adds a hidden timer or counter and marks it with `"editor": {"link": ...}` in the plan. Removing the connection removes the timer or counter too.

## Call an enemy

Put down a red key and two brutes. Take **Connection** and click the key. Hold Shift while clicking the first brute, let go and click the second. The line at the bottom says “Two brutes appear here when the player takes the red key.” To call another enemy when both are dead, select both brutes first, take **Connection** and click the next enemy.

Choose the enemy and look under Starts.

- **Stands there** leaves it in the room from the start. Choosing this again removes the call.
- **Asleep until called** shows two violet bars. It can see the player and wake early. Damage or a nearby alert can wake it too. This choice leaves it out on Not That Maxed.
- **Not there until called** shows a violet diamond. Connection picks this unless the enemy already waits. The call makes it appear. Turn it towards the player if it should see him straight away.

Select either end to see the line in all four views. Tick **Connections** to see them all: it is in the list **Show** under the map, in Classic at the upper right. Under Set off by, click a caller to go there. Copy both ends together to give the copy its own number. Map, What is in the map includes later enemies and says how many wait.

If two hidden enemies wait for each other to die, open Problems. Click **Connect** on either enemy and click a caller the player can reach. This adds another way to start the fight. The old call stays. Connecting several enemies as before still waits for the last death.

Deleting the caller leaves its enemy waiting. Reconnect it or choose **Stands there**. To remove the wait as well as the link, disconnect the last caller.

## Jump nodes

Choose Map, Add jumps for enemies. Quarry looks along ledges and across gaps the test player can reach. It tries a landing on either side and checks the jump both ways. It leaves any nodes you placed by hand alone. It skips a jump if adding it would put more than 64 nodes within 2000 units of a new landing. Undo takes the whole addition back.

A green point shaped like a roof marks each landing. Tick **Triggers** under **Show** to see them. Move one like any other thing or select it and press Del. To add one by hand search for `jump node` in the Toolbox, in Classic in the list of the tool Thing. Above floor starts at 96. For a lift pick Jump node on a lift.

The jumper needs only a landing. Put one on the low floor too if it must come back. Leave 400 to 2000 units across and plenty of room overhead. Try a Jumpbrute with the player up on the ledge. It can choose another landing or stay where it is.

## Find

Press Ctrl+F to list everything on the map. Type part of a name, kind or room. Matching names come first, then kinds, then rooms. Use Up and Down to select a result and Enter to go there. “Choose all” lets you edit all the matches at once. Map, What is in the map gives you totals and an enemy count for each difficulty.

For a number from a script, use Edit, Find by signal number (Ctrl+Shift+F), or choose **Signal number** in Find. Type the whole number. First come the things that send it, then those that wait for it. Next visits each in turn. Choose all takes the unlocked matches across the map. Find works without a selection and changes no connections.

## Problems

F7, or a click on **Problems** at the bottom of the window, shows what is wrong. The map is checked after each change. The list shows all problems together. Red means the map won't work. Yellow is worth a look. If a room cannot be built, Quarry lists the doors that need it. Some checks, such as whether the player can reach the exit, have to wait until the room is fixed.

- Click a row to select the item it names. Del will delete that item. If the problem has a location, double-click the row or choose Go there to see it.
- Quarry only offers Repair when there's one clear fix. You might see it for a signal nothing listens for, a door of a kind that can't open or a connection to a missing piece. Undo reverses the repair.
- Quarry flags the player start, weapons, pick-ups and walking enemies more than 145 units above the floor. That's higher than you can jump. Repair puts them on the floor.
- Quarry also flags locked doors that look like ordinary doors. Repair gives the door the panel for its key.
- Click Put one to place a missing start, exit or key.
- For an enemy that nobody calls, click Connect, then click the caller. If the only caller is behind a locked door, check what opens that door.
- If a caller has lost its last listener, Repair clears the unused number. Undo restores it.
- Move a hidden enemy clear of walls and the place where the player stands. A warning within 200 units means the player may see it appear. Try putting it round a corner.
- Connect on a locked exit waits for a click on what should unlock it.
- If nothing sends the signal a door, sound or counter needs, you'll see "Nothing opens it" or "Nothing sets it off". Quarry checks scripts too. It ignores decorative doors that lead only into a small empty room.
- Mistakes in the scripts come last. Go there opens the line.
