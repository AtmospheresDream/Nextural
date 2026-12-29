# Building a map

How to draw rooms, doors, blocks, lifts and lights in Quarry, and how to change them. A door is 256 units wide and 256 high if you do not say otherwise.

## Look around

| View | What to do |
| --- | --- |
| Flat views | The wheel zooms to the pointer. The middle button, or Space and the left button, moves the picture. The arrow keys do it too when nothing is selected. |
| 3D view | Hold the right button: the mouse looks, W A S D walks, E and Q go up and down, Shift is faster, the wheel changes the speed. The wheel alone moves towards the pointer. The middle button slides sideways. Z keeps the mouse look on until Z or Esc. |

In the new window **Split** shows the plan beside the 3D view. The tabs under the map also have **Plan**, **3D**, **Front**, **Side** and **All four**. The small arrow beside the name of a view puts another view in its place. Classic starts with all four.

Front and Side draw what lies in the depth of the selected thing and of its room. Without a selection it is the room in which the 3D view stands. Everything before and behind that is pale and has no name. A click takes it only if nothing nearer is under the pointer.

The white camera in the flat views shows where the 3D view stands. Drag it to stand somewhere else, drag its dotted tip to look somewhere else. If it covers the thing that is selected, the mouse takes the thing. Ctrl+E goes to what is selected, for a room into the room. In the flat views a room then fills at least about half of the picture. The camera stays in front of the walls, and it looks at a switch from its front. Map, Go to a place takes three numbers. Ctrl+Shift+E fits the whole map in the flat views.

F1 shows the mouse and all keys on one page, and so does [Keys and mouse](keys.md). Tools, Keys changes them.

The walls stop the camera, as they stop the player. In Classic it flies through them.

## The magnet

What you move, scale or draw goes where the mouse goes, one unit at a time. When it comes close to a part of something else it clicks there: a side, a corner, the top, a wall, the floor or the ceiling, the end of stairs, the edge of a door, the middle of a room. A thin pink line shows the place and a word names it. The line at the bottom says whose part it is.

- Close means a few dots on the screen. Zoom in to place something finely beside another thing.
- The place where a thing was counts too. Bring it back close to it and it is exactly where it was.
- Hold **Ctrl** while you drag and it lets go. Press it after the drag has begun, because Ctrl and a click adds to the selection.
- The list beside the magnet has three states. **To parts** is the usual one. **To parts and grid** also keeps to the grid where no part is near. **Off** leaves only whole units. Quarry remembers the state.
- Shift+W turns the magnet off and on again.

`[` and `]` change the size of the grid, from 1 to 256. It counts for the arrow keys and for **To parts and grid**.

A room clicks 128 units away from its neighbour, where a door fits well. In **To parts** it may go closer, down to 32 units, which is the least that a door needs. Pull it on into the neighbour and the two become one room. With Ctrl or with the magnet off it stops nowhere.

## Start on a landing

Point at the landing in 3D and press Y. In Top, Y takes the highest surface there. In Front and Side it takes the height of the pointer. Shift+Y rounds to the grid. You can also choose Map, Draw at this height, and click. Map, Draw on the floor again ends it.

The green lines mark the same height in all four views. Draw in Top to start there. A pit goes down from that height. Alt+Y clears it. Taking a height needs no selection and leaves the map and its undo history alone.

## Draw something new

Take a tool and drag a box in any flat view. The tools are in the Toolbox under **Build** and **Light and texture**, in Classic they are the small pictures at the left. What a tool can make stands in the strip above the map as soon as you have it in hand, for example the round room or the stairs. The third direction is taken from the room or from the box before. When you let go, the new thing stays. As long as it is yellow you can still change it:

- The white squares change its size in every view, dragging inside it moves it, the arrow keys move it by one step of the grid.
- The numbers on the right can be typed.
- Drawing the next one, taking another tool, saving, Play or Enter ends this and leaves the thing in the map. Esc or Ctrl+Z takes it back.

| Tool | What it makes |
| --- | --- |
| Room | A box, a room with corners (click one after the other, click the first one to finish), a round room, a tunnel (click the points of its way), a pit in the floor. |
| Door | Click a wall between two rooms, in a flat view or in 3D. A door that opens by itself, a gate that waits for something, an opening, a window, a balcony. If the floors differ, it becomes an opening with steps. If that would be too steep, it becomes a balcony: an open edge at the floor of the upper room, for a gallery above a hall or the landing of a lift. |
| Block | A box, a round pillar, stairs, a ramp. Stairs and ramps drawn up to a block get its height. |
| Lift | A lift, a platform that goes to and fro, one that goes once when something sets it off, one that turns round. The dashed box is the end of its way and can be dragged. A lift beside a block goes up to its top. Draw one against the wall below a balcony to reach the upper floor. |
| Light | Click. The ring is its reach, the square on the ring changes it. A wall cannot get brighter than its texture, so beside a very bright lamp the others do not show. Turn the bright one down to see them. |
| Cut | Select a block or a ramp, drag a line, Enter. Either both parts stay, or the red one goes. |

A room stops 128 units before its neighbour, so there is space for a door, see [The magnet](#the-magnet). If a neighbour is near, a door comes with the room. It leads to the nearest room, and a room on another floor counts as farther away by the height between them. Click the door to leave it out, or click a pale one to have it as well. Rooms that overlap or touch become one. With a light puts a lamp under the middle of the ceiling.

**Lighting** is one of the values of the whole map. Click into the empty rock with the Pointer and it stands in Properties, in Classic on the page **Map**. It starts at **Zortch** for new maps, which lights a map like the maps of the game and follows zlightmap, the light program by Mutantleg, used with his permission. A lamp fades steadily to the edge of its reach, and the light of several lamps adds up. Each side of a doorway gets light from its own room. The light stays put when the door opens. **Game** and **Quarry** are the two older settings. A map keeps the one it was made with, also when you copy it, until you choose another here. Undo takes that back.

The door itself shows its texture at full brightness in all three. Turn down **Brightness** on the door to hide it in a dark wall.

In maps with six or more rooms, Problems gives a hint if almost none of the floor is dark. **Dismiss** hides the hint for this map.

For a frame, take the tool Door and tick **Frame** in the strip above the map, or use Tools, Door with frame (Ctrl+Shift+B). Set the width and depth before you click. Leave Texture blank to use the opening’s texture. Quarry leaves the frame off if either wall slopes across the opening. The door and its frame undo together.

To change existing frames, select one or more openings and use Frame on the right. You can add frames together if all the openings have straight walls.

The field Opens of a door has the three keys. A door with a key gets the red, green or blue panel of the game, and in the views the colour of its key.

## Change something

| What | How |
| --- | --- |
| Select | Click. Alt and a click takes what lies behind it, and so does the right button with **Choose what lies behind**. In Classic another click does it. Ctrl adds. Dragging a frame over empty space takes everything inside. |
| Move | Drag it, drag one of its arrows (W), or use the arrow keys. Enemies, pick-ups, triggers, the start and the exit keep their height above the floor when they get to a higher or lower one in the Top view or in 3D. |
| Copy | Shift and drag in a flat view, Shift and an arrow of Move in any view, or Ctrl+C and Ctrl+V. |
| Size | The handles of Scale (R), or the white squares in the flat views. The numbers beside the box show the size while you drag. |
| One wall | In 3D click the wall twice, on the plan click its line. Its arrow pushes it. See [One wall alone](#one-wall-alone). |
| Push a wall in 3D | Shift and drag the wall. |
| Corners | Drag the yellow points of a room with corners. The right button on a wall in the Top view has Add a corner here, on a corner Take this corner out. This works for plain boxes too. |
| Turn, mirror | The rings of Turn (E). Ctrl+R turns by 90 degrees, Ctrl+L and Ctrl+I mirror. |
| Line up | Select several things, right button, Line up. They follow the one selected last. |
| Group | Ctrl+G and Ctrl+U. Selecting one selects all. |
| Hide | H hides, Ctrl+H hides everything else, U shows all again. |
| Lock | K locks the selection, and so does the lock in the tool bar. Ctrl+K locks every kind in it. View, Unlock all (Alt+K) opens all of them again. |
| Things only | With Shift+T a click in 3D takes only things, also through walls. Drag in a flat view to move them. Alt+K clears this too. |

### One wall alone

Each wall of a room, its floor and its ceiling can be chosen alone. So can each side of a block, a pit, a pillar, stairs and ramps.

| Where | How |
| --- | --- |
| 3D view | The first click takes the whole room. The second click takes the wall under the pointer, the next one the room again. The line at the bottom says what the next click does. If an arrow of the room lies over the wall, click beside it. With **One wall** in the strip the first click takes the wall. |
| Flat views | Click the line of the wall. A click inside the room takes the room. Of a block the first click takes all, the next one the side. |
| All walls | Ctrl+Shift+W, or the right button and **Choose all walls**. |

Dragging the line of a room still moves the whole room. If the walls of two rooms lie on one line, or a block stands against the wall, another click goes on to the other one.

Ctrl and a click adds more sides, also those of other rooms, and takes one out again. Yellow marks only what is chosen, with its name beside it. In the Map Explorer each room has its walls, floor and ceiling as lines, and a click there chooses one too. That is the easiest way to a wall that stands behind something. Then:

- **Push it.** Drag the arrow. The room grows or shrinks on that side, the magnet works and a door in the wall stays where it is. The arrow keys push by one step of the grid. All chosen sides go by the same distance, each in its own direction. With more than twelve sides only the last one has an arrow, and it pushes them all.
- **Give it a look.** In Properties, in Classic on the page Selected, are its texture, shift, size, turn and glow. With several sides, *mixed* stands where they differ, and what you type goes to all of them. Below is a line for each one, and a click there chooses that one alone. The yellow colour in 3D goes away as soon as the side has a new texture, so that you see how it looks. The yellow lines round it stay.
- **Copy the look.** Ctrl+C on one side, then choose others and press Ctrl+V.

Each wall of a room with corners is a side of its own, wall 1, wall 2 and so on. The walls beside it get longer or shorter when you push one. A wall of a round room goes in and out until its neighbours are used up.

A wall cannot be deleted, because a room needs all of them. Delete says so and leaves the room alone. H hides and K locks the whole room. A click passes through a locked room.

Under an open sky the texture of the ceiling is kept, but the sky covers it.

### Move, Turn and Scale

One click on a thing shows its handles in all four views. Move, Turn and Scale change what they do. They are three pictures in the tool bar, in Classic in the strip over the views. W, E and R are their keys while the pointer is over a view. With the right button held, W and E still walk and fly.

| Button | Key | Handles |
| --- | --- | --- |
| Move | W | An arrow for each direction: red is across, green is up, blue is deep. The small corner or square between them moves it in two directions at once. A lift also shows the stops of its way. |
| Turn | E | A ring for each direction in which the thing can turn. It turns in steps of 15 degrees, **Turn by** changes that. The angle stands beside the ring. An enemy, the start and everything else that looks one way also has a yellow arrow. Drag it to where it should look. |
| Scale | R | A square for each side and one in the middle for all sides together. The middle one scales from the floor: up and to the right is larger. |

| While you drag | |
| --- | --- |
| Ctrl | No snapping. Turn goes by single degrees |
| Shift | Scale keeps the proportions. An arrow of Move makes a copy |
| Alt | Scale grows from the middle, to both sides |
| Esc | Drops the drag |

A drag is one step for Undo. While you drag, the other keys and the tools wait. Several selected things and groups move, turn and scale together. The middle square of a room takes everything inside along, and lamps get a longer or shorter reach with it. The side squares of a room move only that wall. When both rooms of a door are selected, the door goes along. Windows and openings without a door get larger with the rooms, a door keeps its size and only gets smaller when the rooms do.

Some things have limits, and then the handle is missing or goes in steps:

- Box rooms, box pits, triggers and what is selected together with them turn by 90 degrees. Until the ring is halfway there nothing turns, and a pale line shows the next step.
- Only solids with free points (Hull) turn over. Everything else turns like a door does.
- Enemies, pick-ups, the start and the exit have a fixed size. Scale on a lamp changes its reach.
- Doors and windows move along their wall and get wider or higher. They turn with their rooms.
- When a room moves so far that a door or an opening no longer fits, the line at the bottom says which one.
- If a piece cannot have a size, it keeps the last good one and the line at the bottom says why.

A block that stands at an angle shows its own width, depth and height on the right, and **Middle** instead of Place.

View, Handles hides the arrows, rings and squares. W, E or R brings them back.

The View menu has the locks. Locked objects stay visible. A lock stops picking, so a locked thing can still move with its room. Locks belong to the open map and take no undo step.

## Repeat a piece

Select the pieces, then Edit, Repeat the selected (Ctrl+Shift+D). **Copies** counts the new sets. Type the distance from one set to the next in Across, Deep and Up. Negative numbers go the other way. The green outline shows the last set. **Length** includes the width of the selection along that line. If there is room, **Last** shows how far the last set moves.

Apply adds all copies in one undo step. Esc cancels. You can repeat static pieces, waiting enemies and jump nodes. The same caller wakes or reveals the copies. Leave rooms and moving parts out. A staircase stays in one piece. You can add up to 128 sets at once, fewer if they would add more than 512 pieces or 4 MiB of plan data.

## Move a room

A door stays where it is when a room grows. When a room moves or turns, its doors follow and everything that stands in it comes along: lights, enemies, pick-ups, blocks, pits, the start and the exit. The line at the bottom says how many. This holds for a drag, the arrow keys and a number typed at Place. When you move a room, the end of a tunnel in it follows. Move both rooms together to move the whole tunnel.

A copy of a room includes its contents and trim. The player start and exit stay unique. To copy the door or tunnel between two rooms, copy both rooms together.

A box room and its doors turn by 90 degrees. A room with corners and everything else can stand at any angle.
