# Building a map

Start by cutting a room out of the rock. Leave space for a door if you want a second room beside it. The default door is 256 units wide and 256 high.

## Look around

| View | What to do |
| --- | --- |
| Flat views | The wheel zooms to the pointer. The middle button, or Space and the left button, moves the picture. The arrow keys do it too when nothing is selected. |
| 3D view | Hold the right button: the mouse looks, W A S D walks, E and Q go up and down, Shift is faster, the wheel changes the speed. The wheel alone moves towards the pointer. The middle button slides sideways. Z keeps the mouse look on until Z or Esc. |

In the new window **Split** shows the plan beside the 3D view. The tabs under the map also have **Plan**, **3D**, **Front**, **Side** and **All four**. The small arrow beside the name of a view puts another view in its place. Classic starts with all four.

Front and Side focus on the selected thing and its room. If nothing is selected, they use the room the 3D camera is in. Everything in front or behind fades and loses its label. You can still click it if nothing nearer is under the pointer.

The white camera in each flat view marks your position in 3D. Drag the camera to move it or its dotted tip to look round. If it covers the selection, dragging moves the selection.

Press Ctrl+E to go to the selection. For a room, the camera moves inside and the room fills at least about half of each flat view. The camera stays in front of walls and faces switches head on. To go to specific coordinates, enter three numbers in Map, Go to a place. Ctrl+Shift+E fits the whole map in the flat views.

F1 shows the mouse and all keys on one page, and so does [Keys and mouse](keys.md). Tools, Keys changes them.

The walls stop the camera, as they stop the player. In Classic it flies through them.

## The magnet

When you move, scale or draw something, it follows the pointer one unit at a time. Near another surface or corner it snaps into place. Try the end of a staircase, the edge of a door or the middle of a room. A thin pink line and a label mark the spot. The status bar tells you what you've snapped to.

- Snapping works within a few pixels. Zoom in to leave a small gap.
- Drag something back near its starting point to snap it exactly into place.
- Hold **Ctrl** to ignore snapping. Start dragging first, as Ctrl-click adds to the selection.
- The magnet defaults to **To parts**. Choose **To parts and grid** to snap to the grid when nothing else is close. **Off** lets you move in whole units. Quarry remembers your choice.
- Shift+W turns the magnet off and on again.

`[` and `]` change the size of the grid, from 1 to 256. It counts for the arrow keys and for **To parts and grid**.

A room snaps into place 128 units away from its neighbour, where a door fits well. In **To parts** it may go closer, down to 32 units, which is the least that a door needs. Keep dragging into the next room to merge them. Hold Ctrl or turn off the magnet to drag without stopping.

## Start on a landing

Point at the landing in 3D and press Y. In Top, Y takes the highest surface there. In Front and Side it takes the height of the pointer. Shift+Y rounds to the grid. You can also choose Map, Draw at this height, and click. Map, Draw on the floor again ends it.

The green lines mark the same height in all four views. Draw in Top to start there. A pit goes down from that height. Alt+Y clears it. Taking a height needs no selection and leaves the map and its undo history alone.

## Draw something new

Choose a tool under **Build** or **Light and texture** in the Toolbox. In Classic, use the icons on the left. The strip above the map shows the options for that tool, such as round rooms or stairs.

Drag a box in any flat view. Quarry takes the third dimension from the room or the previous box. When you let go, you can still adjust the new piece while it's yellow.

- Drag the white squares to resize it in any view. Drag inside to move it or use the arrow keys to move one grid step at a time.
- For an exact size, type the numbers on the right.
- Press Enter to keep it. Drawing another piece, switching tools, saving or pressing Play also keeps it. Esc or Ctrl+Z cancels.

| Tool | What it makes |
| --- | --- |
| Room | A box, a room with corners (click one after the other, click the first one to finish), a round room, a tunnel (click along its path), a pit in the floor. |
| Door | Click the wall between two rooms in a flat view or in 3D. Choose an automatic door, a gate that waits for a signal, an opening, a window or a balcony. Between floors at different heights, Quarry makes an opening with steps. If the steps would be too steep, you get a balcony instead. This open edge on the upper floor works well for a gallery or a lift landing. |
| Block | A box, a round pillar, stairs, a ramp. Stairs and ramps drawn up to a block get its height. |
| Lift | Choose a lift or a platform that travels back and forth, moves once when triggered or turns. Drag the dashed box to set the end of its path. A lift beside a block rises to the top of the block. To reach a balcony, draw the lift against the wall below it. |
| Light | Click to place a light. Drag the square on the ring to change its reach. A wall cannot get brighter than its texture, so beside a very bright lamp the others do not show. Turn the bright one down to see them. |
| Cut | Select a block or a ramp, drag a line, Enter. Either both parts stay, or the red one goes. |

A room stops 128 units short of its neighbour to leave space for a door. See [The magnet](#the-magnet). If another room is close enough, Quarry adds a door to the nearest room. A difference in floor height adds to the distance. Click the door to leave it out or click a pale door to add it too. Rooms that touch or overlap merge. Choose With a light to hang a lamp in the middle of the ceiling.

Click the empty rock with the Pointer and look for **Quality** in Properties. In Classic, choose **Lighting** under **Map**. The choice stays with the map. Undo takes you back to the previous setting.

| Quality | What changes |
| --- | --- |
| Off | Even light at full brightness. Hides shafts. |
| Old style | Hard shadows and a steady falloff from each lamp. |
| Normal | Soft shadows, glowing surfaces and coloured light reflected from walls and floors. New maps start here. |
| High | Finer shadows and more samples of reflected light. Takes longer. |

Select a thing on the map. Properties shows whether its light is baked or moves with it. **Glows** uses the usual light for known objects. Choose **On** for a custom one, then set its colour, strength and reach. A cone of zero shines in every direction. Give a lamp a name if you want to switch it during play.

Try it in `examples/two_rooms`. Choose **Normal** quality, search the Toolbox for `beach`, select **Beach ball** and click an empty spot in a room on the plan. Set **Glows** to **On** in Properties.

Older maps keep **Zortch**, **Game** or **Quarry** until you change them. Zortch follows zlightmap by Mutantleg, used with his permission. Closed doors keep the light of each room on its own side. The shadow stays when the door opens. Turn down **Brightness** on the door itself to hide it in a dark wall.

In 3D you see light on the surfaces. Move over a lamp to show its diamond, then click the diamond or the panel to change the lamp. The Light tool and **Show → Lamp marks** reveal all the diamonds. The plan always shows them when Lights is on.

**Shaft** starts on **Automatic**. Bright openings and strong lamps high above a dark room can cast beams. Choose **On** or **Off** on a lamp, window or skylight to decide for yourself. **Show → Light beams** previews the beams in 3D. Step into a beam and look up towards the light. You can click straight through the beam. Classic keeps its tick box.

Build, Play and Make ZIP finish the lighting even if the preview is still catching up. The Show settings only affect the editor.

In maps with six or more rooms, Problems gives a hint if almost none of the floor is dark. **Dismiss** hides the hint for this map.

For a frame, take the tool Door and tick **Frame** in the strip above the map, or use Tools, Door with frame (Ctrl+Shift+B). Set the width and depth before you click. Leave Texture blank to use the opening’s texture. Quarry leaves the frame off if either wall slopes across the opening. The door and its frame undo together.

To change existing frames, select one or more openings and use Frame on the right. You can add frames together if all the openings have straight walls.

Choose a key in the door's Opens field. The door gets the matching red, green or blue panel from the game. The editor shows it in the colour of the key.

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
| 3D view | Click once to select the room, again for the wall under the pointer and once more for the room. The line at the bottom tells you what the next click will select. If a room arrow covers the wall, click beside it. Turn on **One wall** in the strip to select the wall on the first click. |
| Flat views | Click the line to select a wall or click inside to select the room. Click a block once to select it and again to select a side. |
| All walls | Ctrl+Shift+W, or the right button and **Choose all walls**. |

Dragging the outline still moves the whole room. If two walls share a line or a block sits against a wall, click again to select the other one.

Ctrl-click to add or remove sides, even across rooms. Selected sides turn yellow and show their names. You can also select a wall, floor or ceiling under its room in the Map Explorer. That's often the easiest way to reach a wall hidden behind something.

- **Push it.** Drag the arrow. The room grows or shrinks on that side. The magnet still works and any door in the wall stays put. The arrow keys push by one step of the grid. All chosen sides go by the same distance, each in its own direction. With more than twelve sides only the last one has an arrow, and it pushes them all.
- **Give it a look.** Set the texture, shift, size, turn and glow in Properties (Selected in Classic). If you select several sides, *mixed* marks values that differ. Typing a value sets it for all of them. Below is a line for each one, and a click there chooses that one alone. The yellow colour in 3D goes away as soon as the side has a new texture, so that you see how it looks. The yellow lines round it stay.
- **Copy the look.** Ctrl+C on one side, then choose others and press Ctrl+V.

Each wall of a room with corners is a side of its own, wall 1, wall 2 and so on. The walls beside it get longer or shorter when you push one. A wall of a round room goes in and out until its neighbours are used up.

A room needs all its walls. Press Delete on a wall and Quarry explains why it has to stay. H hides the whole room and K locks it. Clicks pass through locked rooms.

Under an open sky the texture of the ceiling is kept, but the sky covers it.

### Move, Turn and Scale

One click on a thing shows its handles in all four views. Move, Turn and Scale change what they do. They are three pictures in the tool bar, in Classic in the strip over the views. W, E and R are their keys while the pointer is over a view. With the right button held, W and E still walk and fly.

| Button | Key | Handles |
| --- | --- | --- |
| Move | W | An arrow for each direction: red is across, green is up, blue is deep. The small corner or square between them moves it in two directions at once. A lift also shows the stops of its way. |
| Turn | E | A ring for each direction in which the thing can turn. It turns in steps of 15 degrees, **Turn by** changes that. The angle appears beside the ring. An enemy, the start and everything else that looks one way also has a yellow arrow. Drag it to where it should look. |
| Scale | R | A square for each side and one in the middle for all sides together. The middle one scales from the floor: up and to the right is larger. |

| While you drag | |
| --- | --- |
| Ctrl | No snapping. Turn goes by single degrees |
| Shift | Scale keeps the proportions. An arrow of Move makes a copy |
| Alt | Scale grows from the middle, to both sides |
| Esc | Cancels the drag |

A drag is one step for Undo. While you drag, the other keys and the tools wait. Several selected things and groups move, turn and scale together. The middle square of a room takes everything inside along, and lamps get a longer or shorter reach with it. The side squares of a room move only that wall. When both rooms of a door are selected, the door goes along. Windows and openings without a door get larger with the rooms, a door keeps its size and only gets smaller when the rooms do.

Some things have limits, and then the handle is missing or goes in steps:

- Box rooms, box pits, triggers and what is selected together with them turn by 90 degrees. Until the ring is halfway there nothing turns, and a pale line shows the next step.
- Only solids with free points (Hull) turn over. Everything else turns like a door does.
- Enemies, pick-ups, the start and the exit have a fixed size. Scale on a lamp changes its reach.
- Doors and windows move along their wall and get wider or higher. They turn with their rooms.
- When a room moves so far that a door or an opening no longer fits, the line at the bottom says which one.
- If you try an invalid size, Quarry keeps the last valid one and explains why in the status bar.

A block that stands at an angle shows its own width, depth and height on the right, and **Middle** instead of Place.

View, Handles hides the arrows, rings and squares. W, E or R brings them back.

The View menu has the locks. Locked objects stay visible. A lock stops picking, so a locked thing can still move with its room. Locks belong to the open map and take no undo step.

## Repeat a piece

Select the pieces, then Edit, Repeat the selected (Ctrl+Shift+D). **Copies** counts the new sets. Type the distance from one set to the next in Across, Deep and Up. Negative numbers go the other way. The green outline shows the last set. **Length** includes the width of the selection along that line. If there is room, **Last** shows how far the last set moves.

Apply adds all copies in one undo step. Esc cancels. You can repeat static pieces, waiting enemies and jump nodes. The same caller wakes or reveals the copies. Leave rooms and moving parts out. A staircase stays in one piece. You can add up to 128 sets at once, fewer if they would add more than 512 pieces or 4 MiB of plan data.

## Move a room

Enlarging a room leaves the door in place. Moving or turning the room takes the doors and everything inside with it, including lights, enemies, pick-ups, blocks, pits, the start and the exit. The bottom line gives the count. You can drag, use the arrow keys or type a number in Place. If a tunnel ends in the room, that end follows it. Move both rooms together to move the whole tunnel.

A copy of a room includes its contents and trim. The player start and exit stay unique. To copy the door or tunnel between two rooms, copy both rooms together.

A box room and its doors turn by 90 degrees. A room with corners and everything else can stand at any angle.
