# Things, connections and problems

## A first room

**Help, Make your first map** walks once round the window with you and then makes a first map: a room, a lamp, a look inside, the player start, the exit, a gun, an enemy, and the first game. A red frame shows where each thing is in the window. Click it, and the note says what to do with it in the map. The tour takes no tool for you, and nothing is locked meanwhile. Back, Skip and End the tour are on the note. End the tour and Esc leave the map as it is, and the same line under Help goes on at the same step. **Help, Chapters of the tour** begins at any part of it: there are three more, a second room behind a locked door, walls and light, and a ZIP for a friend. The tour has a map of its own and leaves yours alone. Only the last part, which saves a map and packs the ZIP, uses the one you have open. **Help, Where do I find ...?** is a list of twenty things. Click one, and the frame shows you its place. It needs an open map.

In a map without a room the Room tool is in hand.

## Put a thing into the map

The Toolbox at the left has everything the game has, in groups that open and close with a click on their line:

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

Click a line and then the map, or drag the line onto the plan or into the 3D view. When it is in the map, the box at the bottom of Properties says what it does.

The field on top searches names and descriptions, and Enter takes the nearest one. The list then shows only what fits. Esc or the small cross beside the field brings all groups back.

In Classic take the tool Thing (Shift+E). The list stands at the lower right, below the page Selected. Its left field picks a group, the right one searches.

- A click in a flat view or on a floor in the 3D view puts it there. In the view Top, hold the button and pull to turn it. With Shift it turns by single degrees.
- Switches and the exit hang on the closest wall behind them. In 3D, click the wall.
- Boxes (triggers, secrets, water, sound boxes) are drawn like a room. A click alone makes one of 256 by 256.
- Player start and exit exist once. A click moves them.
- The field Difficulty in the strip above the map says from which level on a new enemy is there.

## Change it

Properties shows what the chosen thing has. In Classic this is the page Selected at the right. With several things chosen it shows what they share, and `mixed` where they differ. A number typed there changes all of them.

- Grey is the default and is not written into the file. A changed value has a coloured ground. The right mouse button on its name offers "Back to the default".
- A texture opens a short list: the default, the one in hand, the ones of this map, and Browse for all of them.
- Kind opens a list with a picture of each thing. What the map has already stands first. Type a part of a name or of what it does, such as `shotgun` or `flies`, and Enter takes the first one.
- Difficulty opens seven boxes, one for each level.
- A room lists its doors and the things in it. One click chooses one, two clicks go there.
- "For the game" are values that Quarry has no name for. They come from the plan and stay as they are.

If nothing is chosen, Properties belongs to the whole map. In Classic this is the page Map. It has title, music and sky, the light that is everywhere, daylight and sun, and the default textures.

## Put things back on the floor

Choose things or the rooms they stand in. Edit, Put on the floor below (Ctrl+D) marks the floor below each one in green, even for a short drop. A switch, keypad or exit button goes against the wall behind it at its present height. Waiting enemies keep their calls. A jump node keeps its height above the new floor. Riders and flying enemies stay where they are.

Apply moves them all in one undo step. Esc cancels. If nothing can move, the line at the bottom says so.

## Connect

Click **Connection** in the Toolbox (Shift+C). In Classic the tool is called Connect. Click what sets something off, then what should happen. What you had selected before counts as the first click. A thing that you only just put down does not. Quarry finds the number for it, and a violet line with a word shows the connection. In the wrong order it turns the two round. Hold Shift to connect the same thing to several. If two things do not go together, the status bar says why.

- A switch or a trigger box can set something off. So can a pick-up, a death, a broken pane, a timer, a counter or a sliding door opening.
- What can be set off: doors, the exit, lifts and other moving pieces, enemies that wait, sounds, lights and more.
- A door that opens by itself becomes a gate that waits for its signal.
- With several enemies chosen, all of them have to die first. Among the properties of the door stands "all are dead" or "each one dies", and a click changes it.

The sections "When it dies", "When it is used", "Set off by" and "Unlocked by" in Properties list the same connections. A click on a row goes to the other end, the arrow picks another one, the cross takes the connection away. If a script does something with the thing, that stands below, and a click opens the script.

One number serves for each connection. Where the game has only one number to give, Quarry adds a timer or a counter of its own, marks it with `"editor": {"link": ...}` in the plan, and does not show it. It goes away together with the connection.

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

Choose Map, Add jumps for enemies. Quarry looks along ledges and across gaps the test player can reach. It tries a landing on either side and checks the jump both ways. It leaves hand placements alone. It skips a jump if adding it would put more than 64 nodes within 2000 units of a new landing. Undo takes the whole addition back.

A green point shaped like a roof marks each landing. Tick **Triggers** under **Show** to see them. Move one like any other thing or select it and press Del. To add one by hand search for `jump node` in the Toolbox, in Classic in the list of the tool Thing. Above floor starts at 96. For a lift pick Jump node on a lift.

The jumper needs only a landing. Put one on the low floor too if it must come back. Leave 400 to 2000 units across and plenty of room overhead. Try a Jumpbrute with the player up on the ledge. It can choose another landing or stay where it is.

## Find

Ctrl+F lists everything in the map. Type parts of a name, a kind or a room. The names that fit come first, then the kinds, then the rooms. Up and Down choose, Enter goes there. "Choose all" selects every hit, for example to change all of them at once. Map, What is in the map counts everything, and the enemies on each difficulty.

For a number from a script, use Edit, Find by signal number (Ctrl+Shift+F), or choose **Signal number** in Find. Type the whole number. First come the things that send it, then those that wait for it. Next visits each in turn. Choose all takes the unlocked matches across the map. Find works without a selection and changes no connections.

## Problems

F7, or a click on **Problems** at the bottom of the window, shows what is wrong. The map is checked after each change. Red ones keep the map from working, yellow ones are worth a look. All of them are listed at once. If a room cannot be built, Quarry lists the doors that need it. Some checks, such as whether the player can reach the exit, have to wait until the room is fixed.

- A click on a row chooses the thing it names, so Del deletes that one. If the problem has a place, Go there or a double click shows it in the views.
- Repair stands only where there is one right answer: a signal nobody hears, a door that never opens because of its kind, a link to a piece that is gone. Undo takes it back.
- A thing that hangs more than 145 units above the floor, higher than a jump, is told: the start, weapons, pick-ups, and enemies that walk. Repair puts it on the floor.
- A door that needs a key but looks like any other door is told too. Repair gives it the look of its key.
- Put one takes a missing start, exit or key into the hand.
- For an enemy that nobody calls, click Connect, then click the caller. If the only caller is behind a locked door, check what opens that door.
- If a caller has lost its last listener, Repair clears the unused number. Undo restores it.
- Move a hidden enemy clear of walls and the place where the player stands. A warning within 200 units means the player may see it appear. Try putting it round a corner.
- Connect on a locked exit waits for a click on what should unlock it.
- "Nothing opens it" and "Nothing sets it off" stand at a door, a sound, a counter or anything else that waits for a signal nobody sends, not even a script. A door that leads into a small empty room and nowhere else is left out: it is there for the look.
- Mistakes in the scripts come last. Go there opens the line.
