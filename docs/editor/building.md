# Building a map

How to draw rooms, doors, blocks, lifts and lights in Quarry, and how to change them. A usual door is 256 units wide and 256 high.

## Look around

| View | What to do |
| --- | --- |
| Flat views | The wheel zooms to the pointer. The middle button, or Space and the left button, moves the picture. The arrow keys do it too when nothing is selected. |
| 3D view | Hold the right button: the mouse looks, W A S D walks, E and Q go up and down, Shift is faster, the wheel changes the speed. The wheel alone moves towards the pointer. The middle button slides sideways. Z keeps the mouse look on until Z or Esc. |

Front and Side draw what lies in the depth of the selected thing and of its room. Without a selection it is the room in which the 3D view stands. Everything before and behind that is pale and has no name. A click takes it only if nothing nearer is under the pointer.

The white camera in the flat views shows where the 3D view stands. Drag it to stand somewhere else, drag its dotted tip to look somewhere else. If it covers the thing that is selected, the mouse takes the thing. Ctrl+E goes to what is selected, for a room into the room. In the flat views a room then fills at least about half of the picture. The camera stays in front of the walls, and it looks at a switch from its front. Map, Go to a place takes three numbers. Ctrl+Shift+E fits the whole map in the flat views.

F1 shows the mouse and all keys on one page. Tools, Keys changes them.

`[` and `]` change the size of the grid, from 1 to 256. Shift+W turns snapping off and on.

## Start on a landing

Point at the landing in 3D and press Y. In Top, Y takes the highest surface there. In Front and Side it takes the height of the pointer. Shift+Y rounds to the grid. You can also choose Map, Take height and click.

The green lines mark the same height in all four views. Draw in Top to start there. A pit goes down from that height. Alt+Y clears it. Taking a height needs no selection and leaves the map and its undo history alone.

## Draw something new

Take a tool, drag a box in any flat view. The third direction is taken from the room or from the box before. The new thing is yellow and not in the map yet:

- The white squares change its size in every view, dragging inside it moves it, the arrow keys move it by one step of the grid.
- The numbers on the right can be typed.
- Enter keeps it, Esc drops it. Taking another tool, saving and Play keep it too.

| Tool | What it makes |
| --- | --- |
| Room | A box, a room with corners (click one after the other, click the first one to finish), a round room, a tunnel (click the points of its way), a pit in the floor. |
| Door | Click a wall between two rooms, in a flat view or in 3D. A door that opens by itself, a gate that waits for something, an opening, a window, a balcony. If the floors differ, it becomes an opening with steps. If that would be too steep, it becomes a balcony: an open edge at the floor of the upper room, for a gallery above a hall or the landing of a lift. |
| Block | A box, a round pillar, stairs, a ramp. Stairs and ramps drawn up to a block get its height. |
| Lift | A lift, a platform that goes to and fro, one that goes once when something sets it off, one that turns round. The dashed box is the end of its way and can be dragged. A lift beside a block goes up to its top. Draw one against the wall below a balcony to reach the upper floor. |
| Light | Click. The ring is its reach, the square on the ring changes it. A wall cannot get brighter than its texture, so beside a very bright lamp the others do not show. Turn the bright one down to see them. |
| Cut | Select a block or a ramp, drag a line, Enter. Either both parts stay, or the red one goes. |

A room keeps 128 units of rock to its neighbour, so there is space for a door. If a neighbour is near, a door comes with the room. It leads to the nearest room, and a room on another floor counts as farther away by the height between them. Click the door to leave it out, or click a pale one to have it as well. Rooms that overlap or touch become one. With a light puts a lamp under the middle of the ceiling.

On the Map page, **Lighting** starts at **Game** for new maps. A lamp fades steadily to the edge of its reach. Each side of a doorway gets light from its own room. The light stays put when the door opens. **Quarry** keeps the lighting of older plans. You can switch back with Undo.

The door itself shows its texture at full brightness in both settings. Turn down **Brightness** on the door to hide it in a dark wall.

In maps with six or more rooms, Problems gives a hint if almost none of the floor is dark. **Dismiss** hides the hint for this map.

For a frame, tick **Frame** above the views with Door in hand, or use Tools, Door with frame (Ctrl+Shift+B). Set the width and depth before you click. Leave Texture blank to use the opening’s texture. Quarry leaves the frame off if either wall slopes across the opening. The door and its frame undo together.

To change existing frames, select one or more openings and use Frame on the right. You can add frames together if all the openings have straight walls.

The field Opens of a door has the three keys. A door with a key gets the red, green or blue panel of the game, and in the views the colour of its key.

## Change something

| What | How |
| --- | --- |
| Select | Click. Click again for what lies behind it. Ctrl adds. Dragging a frame over empty space takes everything inside. |
| Move | Drag it, or use the arrow keys. In 3D drag the thing or one of the coloured arrows. Enemies, pick-ups, triggers, the start and the exit keep their height above the floor when they get to a higher or lower one in the Top view or in 3D. |
| Copy | Shift and drag in a flat view, or Ctrl+C and Ctrl+V. |
| Size | The white squares. The numbers beside the box show the size while you drag. |
| Push a wall in 3D | Shift and drag the wall. Or take One wall in the strip, click the wall and drag its handle. |
| Corners | Drag the yellow points of a room with corners. The right button on a wall in the Top view has Add a corner here, on a corner Take this corner out. This works for plain boxes too. |
| Turn, mirror | Ctrl+R turns by 90 degrees, Ctrl+L and Ctrl+I mirror. For other angles take the button Turn in the strip and drag a round handle in Top. Click Move to move things again. |
| Line up | Select several things, right button, Line up. They follow the one selected last. |
| Group | Ctrl+G and Ctrl+U. Selecting one selects all. |
| Hide | H hides, Ctrl+H hides everything else, U shows all again. |
| Lock | K locks the selection. Ctrl+K locks every kind in it. Click Locked or press Alt+K to unlock all. |
| Pick things only | Shift+T lets you pick things through walls in 3D. Drag in a flat view to move them. Alt+K clears this too. |

The View menu has the locks. Locked objects stay visible. A lock stops picking, so a locked thing can still move with its room. Locks belong to the open map and take no undo step.

## Repeat a piece

Select the pieces, then Edit, Repeat selection (Ctrl+Shift+D). **Copies** counts the new sets. Type the distance from one set to the next in Across, Deep and Up. Negative numbers go the other way. The green outline shows the last set. **Length** includes the width of the selection along that line. If there is room, **Last** shows how far the last set moves.

Apply adds all copies in one undo step. Esc cancels. You can repeat static pieces, waiting enemies and jump nodes. The same caller wakes or reveals the copies. Leave rooms and moving parts out. A staircase stays in one piece. You can add up to 128 sets at once, fewer if they would add more than 512 pieces or 4 MiB of plan data.

## Move a room

A door stays where it is when a room grows. When a room moves or turns, its doors follow and everything that stands in it comes along: lights, enemies, pick-ups, blocks, pits, the start and the exit. The line at the bottom says how many. This holds for a drag, the arrow keys and a number typed at Place. When you move a room, the end of a tunnel in it follows. Move both rooms together to move the whole tunnel.

A copy of a room includes its contents and trim. The player start and exit stay unique. To copy the door or tunnel between two rooms, copy both rooms together.

A box room and its doors turn by 90 degrees. A room with corners and everything else can stand at any angle.
