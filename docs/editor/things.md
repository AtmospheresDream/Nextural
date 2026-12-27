# Things, connections and problems

## A first room

A map without a room, a start, an exit or a light shows a short guide in the right column. In a map without a room the Room tool is in hand. When a step is done, the tool of the next one follows. A click on a step takes its tool too. The step after the ticked ones says what to do. The cross hides the guide until the map is opened again.

## Put a thing into the map

Take the tool Thing (Shift+E). Below the page Selected is a list of everything the game has: enemies, weapons, pick-ups, switches, boxes, sounds, scenery. The left field picks a group, the right one searches names and descriptions. Enter takes the first hit.

- A click in a flat view or on a floor in the 3D view puts it there. In the view Top, hold the button and pull to turn it. With Shift it turns by single degrees.
- Switches and the exit hang on the closest wall behind them. In 3D, click the wall.
- Boxes (triggers, secrets, water, sound boxes) are drawn like a room. A click alone makes one of 256 by 256.
- Player start and exit exist once. A click moves them.
- The field Difficulty above the views says from which level on a new enemy is there.

## Change it

The page Selected shows what the chosen thing has. With several things chosen it shows what they share, and `mixed` where they differ. A number typed there changes all of them.

- Grey is the usual value and is not written into the file. A changed value has a coloured ground. The right mouse button on its name offers "Back to the usual value".
- A texture opens a short list: the usual one, the one in hand, the ones of this map, and Browse for all of them.
- Kind opens a list with a picture of each thing. What the map has already stands first. Type a part of a name or of what it does, such as `shotgun` or `flies`, and Enter takes the first one.
- Difficulty opens seven boxes, one for each level.
- A room lists its doors and the things in it. One click chooses one, two clicks go there.
- "For the game" are values that Quarry has no name for. They come from the plan and stay as they are.

The page Map has title, music and sky, the light that is everywhere, daylight and sun, and the usual textures.

## Connect

Take the tool Connect (Shift+C). Click what sets something off, then what should happen. What you had selected before counts as the first click. A thing that you only just put down does not. Quarry finds the number for it, and a violet line with a word shows the connection. In the wrong order it turns the two round. Hold Shift to connect the same thing to several. If two things do not go together, the status bar says why.

- What can set something off: switches, enemies when they die, trigger boxes, pick-ups, things that break, timers.
- What can be set off: doors, the exit, lifts and other moving pieces, enemies that wait, sounds, lights and more.
- A door that opens by itself becomes a gate that waits for its signal.
- With several enemies chosen, all of them have to die first. The page of the door says "all are dead" or "each one dies", and a click changes it.

The sections "When it dies", "When it is used", "Set off by" and "Unlocked by" on the page Selected list the same connections. A click on a row goes to the other end, the arrow picks another one, the cross takes the connection away. If a script does something with the thing, that stands below, and a click opens the script.

One number serves for each connection. Where the game has only one number to give, Quarry adds a timer or a counter of its own, marks it with `"editor": {"link": ...}` in the plan, and does not show it. It goes away together with the connection.

## Find

Ctrl+F lists everything in the map. Type parts of a name, a kind or a room. The names that fit come first, then the kinds, then the rooms. Up and Down choose, Enter goes there. "Choose all" selects every hit, for example to change all of them at once. Map, Numbers of the map counts everything, and the enemies on each difficulty.

## Problems

F7 shows what is wrong. The map is checked after each change. Red ones keep the map from working, yellow ones are worth a look. All of them are listed at once. Only when a room itself cannot be built do the ones that depend on it come later.

- A click on a row chooses the thing it names, so Del deletes that one. Go there, or two clicks, shows the place too.
- Repair stands only where there is one right answer: a signal nobody hears, a door that never opens because of its kind, a link to a piece that is gone. Undo takes it back.
- A thing that hangs more than 145 units above the floor, higher than a jump, is told: the start, weapons, pick-ups, and enemies that walk. Repair puts it on the floor.
- A door that needs a key but looks like any other door is told too. Repair gives it the look of its key.
- Put one takes a missing start, exit or key into the hand.
- Connect waits for a click on what should unlock the exit.
- "Nothing opens it" and "Nothing sets it off" stand at a door, a sound, a counter or anything else that waits for a signal nobody sends, not even a script. A door that leads into a small empty room and nowhere else is left out: it is there for the look.
- Mistakes in the scripts come last. Go there opens the line.
