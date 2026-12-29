# The looks of Quarry

This page is for people who work on the looks, the page of the first start or the tour. It says what each part does and what it is called in the code. [frame.md](frame.md) explains the program itself.

Quarry has three looks.

| Look | What the page of the first start says | What it puts first | For whom |
| --- | --- | --- | --- |
| **Above** | You look down on your map. Dark is where you walk. | One large plan. Everything that is rock has the colour of the window, and every room is a dark hole in it. | Somebody who has never made a map, and everybody who thinks in plans |
| **Inside** | You stand in your map. The plan opens beside it while you draw. | One large 3D view, with a list of everything in the map beside it. | Somebody who wants to see and walk |
| **Classic** | Four views and every row. Quarry as it was. | Four views, small rows, light or dark. | Somebody who knows Quarry or another editor with four views |

Above and Inside have one set of colours each, a light one and a dark one. Dark colours in the View menu belongs to Classic and is off in the other two.

## What no look changes

- Commands, menus, keys, what the mouse does in a view, files, scripts and settings of the map.
- The hues in the views: door orange, enemy red, pick-up blue, trigger green, light pale yellow, connection violet, chosen yellow. They stay in `look::view`.
- Where Play is (at the upper right), the number of problems, the star for unsaved work, larger letters, OpenGL 2.1 and 3.3.
- The names for [`--drive`](drive.md). The list is [below](#names-for---drive).
- Classic. Its arrangement, letters and colours are those of Quarry 0.1.2, light and dark. New there are the lines in the View and Help menus and one button on the start page. The names of commands and the hints are the same in every look, so they changed in Classic too.

A look may show less at first. What it does not show is one step away and in the menus.

## What a look is in the code

`look::Theme` is `Classic`, `Above` or `Inside`. `desk.theme` has the one in use. `Theme::look(dark)` gives the `Look`, and every part gets it from `ui.look()`. A part asks `look.theme` only if it has a different shape in that look. For a colour or a size it takes the field.

| What | Where | Classic | Above | Inside |
| --- | --- | --- | --- | --- |
| Colours | `Look` | as before | light plaster, near-black plum | plum, off-white words |
| Letters | `Face::Plain`, `Face::Bold` | Arimo | Overpass, weights 460 and 760 | B612 |
| Largest letters | `Face::Name(theme)` | Arimo Bold | Londrina Solid Black | B612 Bold |
| Text, `sizes.text` | `ui.say`, `ui.bold` | 12 | 14 | 13 |
| Names of panels, `sizes.head` | `Style::Head` | 12 | 20 | 18 |
| Sentence of the tour, `sizes.big` | `Style::Big` | 20 | 32 | 28 |
| Names on the first page, `sizes.huge` | `Style::Name(theme)` | 46 | 56 | 46 |
| Height of a row, `sizes.row` | rows of values, lists | 18 | 28 | 26 |
| Height of a tool | arrangement | 34, picture only | 38, picture and name | 32, picture and name |
| Views at the start | arrangement | four | Top large, 3D small | 3D |
| First thing in the column | arrangement | what the views show | the small 3D view, then the chosen thing | list of the map, then the chosen thing |
| Rooms in the plan | `Look::plan` | lines | filled | filled |

Letters that Overpass, B612 or Londrina Solid does not have come from Arimo. Londrina Solid only writes sentences that Quarry says itself: the names on the first page, "Make your first map" and the tour. It never writes the name of a map, a mod or a thing. The script window keeps DejaVu Sans Mono in 12 in every look.

`Painter::icon("tool.room", ..)` first looks for `above.tool.room` or `inside.tool.room` in `paint/icons.txt` and then for `tool.room`. So a look can have its own drawing, and a part never asks which.

### Colours and what they mean

The numbers are in `look.rs`. Each colour has one meaning.

| Field | Meaning |
| --- | --- |
| `ground` | The window. In Above this is also the rock in the plan. |
| `changed` | Under the mouse |
| `on` | What is pressed, and a chosen row in Classic |
| `line` | A line that only divides |
| `line2` | The line under a field, the edge of a tick |
| `ink`, `dim` | Words, and words that matter less. Both have at least 4.5 to 1 on `ground`, `changed` and `on`. |
| `off` | A command that is not possible now. At least 3 to 1. |
| `fault` | A fault, always with a sign or a word. Not on `ground2`: there it has 4.35 to 1 in Above. |
| `play`, `on_play` | The block Play, and its words |
| `plan` | The filled plan, see [below](#the-filled-plan) |

Yellow means chosen, and nothing else in the window is yellow. The title of the chosen thing has the same yellow as a bar at its left. In Above the bar has a dark edge, because yellow on plaster is hard to see.

### States

| State | Above and Inside |
| --- | --- |
| Under the mouse | The ground changes to `changed` at once |
| Pressed | `on` |
| The one in use (tool, view, page) | A bar of 5 units at the left, or under the word if it stands in a line. The word is bold. The place for the bar is always free, so nothing moves. |
| Switched on (grid, snap) | A tick |
| Chosen in a list or among pictures | A bar of 4 units at the left, and the words are bold. Reached with the arrow keys it also has the ring. |
| Not possible now | `off`. The hint says why. |
| Reached with Tab | A ring of 2 units outside the edge, in `ink`. Nothing else uses a ring. |
| A command inside a page | A word with a line under it. Small pictures without words are only in Classic. |
| Something went wrong | The sign of a fault and the words in `fault`, in the message under the view |

There are no raised buttons, no boxes around groups, no round corners, no shadows and no colour gradients. Space and thin lines make the groups. Nothing in the window moves by itself, so there is no switch for less movement.

## The arrangement

All numbers are units: one unit is one dot at 100 %. The window is never smaller than 860 by 540 units. Whatever does not fit scrolls.

### Above

| Part | Place | Size |
| --- | --- | --- |
| Head | top, whole width | 40 high: sign, menus from 52, map and mod, and at the right Undo, Redo, Save, problems, the three window buttons |
| Tools | left | 176 wide, 148 below a width of 1200. Rows of 38, and 32 below a height of 700. Drawings of 26. The tool in use shows its key. |
| Campaign, Script, Problems, Log | left, at the bottom | rows of 30, and 24 below a height of 700 |
| Sentence and options of the tool | over the large view | 48 high. The sentence in `Style::Head`, the options as words, ticks behind them. What does not fit goes into a list called More. |
| Large view | middle | the rest |
| Line under the view | under the view | 30 high: Top, Front, Side, 3D at the left. Place, Grid, Snap, Show at the right. |
| Column | right | 344 wide, 304 below 1400, 276 below 1200, none below 860 |

The column has from the top: Play (a block of 104 by 36, and beside it "from the start" with the list of `play.more`), the small view (0.674 of the width high) with "Make it large", then the chosen thing. If nothing is chosen, the column shows the values of the map.

`desk.sight.main` is the large view. If it is flat, the small one is 3D. If it is 3D, the small one is the flat view that was large before. Shift+Z changes them. Show opens the ticks for rooms, blocks, names and the rest as a list.

### Inside

| Part | Place | Size |
| --- | --- | --- |
| Head | top, whole width | 40 high, as in Above, and Play at the right of the problems (82 by 28 with its arrow) |
| Tools | left | 208 wide, 168 below a width of 1200. Rows of 32, and 28 below a height of 700. |
| Options of the tool | left, under the tools | One sentence in `Style::Head`, then the options one under the other. Below a height of 800 the second, smaller sentence is left out. Options that are used less stand behind More. |
| Things or textures | left, under the options | the lists of `parts/shelf.rs` and `parts/browser.rs`. Below a height of 900 they stand at the right, under the chosen thing. |
| Views | middle | the rest |
| Foot | under the views | 28 high: Script, Problems, Log at the left. Place, Grid, Snap, Textures move along at the right. |
| List "In this map" | right, at the top | 264 wide, 248 below 1400, 240 below 1200, none below 860 |
| The chosen thing | right, under the list | the rest |

The 3D view is always open. A flat view opens beside it while Room, Block, Lift, Cut or Connect is in the hand, with 0.55 of the width. Below a width of 1200 it opens above the 3D view, with 0.58 of the height. "Open the plan" in the corner of the 3D view and Shift+Z open it by hand, and the same closes it. That choice (`desk.sight.open`) lasts until another tool is taken. The name of the flat view has the list Top, Front, Side.

"In this map" has a row for each group: Rooms, Blocks, Doors and switches, Enemies, Pick-ups, Triggers, Lights, with their number. A click opens the row and shows its things, each with the room it stands in. A click on a thing chooses it, a double click goes to it. The small square at the left hides and shows the group, as the ticks in Classic do. A room that cannot be reached has "no way in yet" there.

The first group in the list of things has Player start and Exit until the map has both.

### Rows of values

At most ten rows stand before the first fold. The fold says in words what is behind it. Both looks have the same rows. The names for `--drive` stay those of `parts/values.rs`.

| Thing | Rows | Behind the fold |
| --- | --- | --- |
| Room | Name, Height, Walls, Floor, Ceiling, and Door for a new one | Size, place and open sky |
| Block, pillar, stairs | Name, Height, Texture | Size, place and corners |
| Door | Kind, Opens how, Texture | Size, place, speed and name |
| Lift, mover | Kind, How far, Speed, Waits | Size, place, texture and name |
| Enemy | Kind, Angle, Difficulty, Starts, then "When it dies": Opens, When | Name, place, what it waits for |
| Pick-up, weapon | Kind, Difficulty, then "When it is taken": Opens | Name, place and angle |
| Light | Colour, Reach, Power, Shadow | Place, flicker and name |
| Trigger | Kind, then "When somebody walks in": Opens | Size, place and name |
| Player start, exit | Angle | Place |
| Several of a kind | the rows they share | the same fold, and "All by name" |

A value that nobody changed is written in `dim`.

### The filled plan

`Look::plan` has the colours. `plan.filled` is false in Classic. In the other two looks `view::plan::show` draws the flat views and `view::plan::picture` draws the small plans on the start page and in the dialogs for a new map.

1. The whole view gets `rock`, then the grid.
2. Each room, opening, corridor and tunnel is filled with `room`. There is no line where a door or a passage joins two rooms, so the way through is really open.
3. A room that cannot be reached gets `shut` instead, with a line around it and the words "No way in yet".
4. Blocks and pillars of at least 160 units over the floor are filled with `rock`. Lower ones get a tone between `room` and `step`, the higher the lighter. What hangs more than 180 over the floor has a dashed edge only.
5. Stairs have a line for each step. A door has one filled bar across the passage.
6. Enemies are solid red, pick-ups and switches have an edge and a pale filling, the player start is a white point with an arrow.
7. The grid goes on inside the rooms in `floor_grid`.

Front and Side are cuts through the middle of what is chosen, drawn in the same way.

A name stands where it covers no thing. `view/names.rs` already looks for such a place, and it now also keeps clear of the words of the tool. A room that is too small has its name beside it in `out_name`. If there is no free place, the name is left out.

Whether a room can be reached is `view::reach::closed(plan)`. It starts at the player start and walks through doors, corridors, stairs, lifts and openings. As long as the map has no player start, nothing is marked.

## Changing the look

View, Look has the three names. The change comes with the next picture. The map, what is chosen, undo, the camera, the zoom of each view, the tool, a thing that is being drawn, open lists and the height of the panes stay, because all of them are in `Desk` and no look keeps its own copy. A click into the menu ends the field in which somebody types, as every other click does, so a half typed value is taken over and not lost.

Classic keeps `views`, `large`, `layout` and `split`. Above and Inside share `desk.sight`. Neither writes into the state of the other, so four views stand as before when somebody comes back to Classic. The slot of a view is its place in `desk.views` in every look.

### In the settings

| Line in `settings.txt` | Meaning |
| --- | --- |
| `look above`, `look inside`, `look classic` | The look somebody has taken |
| `dark yes`, `dark no` | As before, for Classic. It stays when another look is in use. |
| `tour done` | The tour was played to the end once |

| Who starts Quarry | What happens |
| --- | --- |
| Nobody has used Quarry here (no `settings.txt`) | The page of the first start, with Above marked |
| Quarry 0.1.2 or older was used (`settings.txt` without `look`) | The first page only, once, with Classic marked, in light or dark as `dark` says. Enter or one click goes on as before. All other settings are kept. |
| A look was taken before | Quarry starts in it |
| `quarry FOLDER`, or a file was dropped on the program | The page of the first start comes first if it is due, then the map |
| `--drive` | Always Classic, never the page of the first start. No settings are read or written. |

`look` is written only after somebody has taken one. Whoever closes the window on the page of the first start sees it again next time. Quarry 0.1.2 ignores the line but does not write it back, so somebody who goes back to 0.1.2 and returns is asked once more.

## The page of the first start

`parts/first.rs`, `desk.first`. The page asks one thing: "What should Quarry look like?"

- The left part is 448 units wide, 372 below a window width of 1200. On one left edge are the sign, the question and the three names, in the order Above, Inside, Classic. Each name is written in the largest letters of its own look, with its sentence under it. The marked name has a bar of 20 units at the edge of the window and is in `ink`. The other two are in `dim`.
- The right part is Quarry itself in the marked look, with a small map that is open and a room that is being drawn. It is not a picture. `ui.within(area, ..)` draws the arrangement into the right part, and nothing in it can be clicked or reached with Tab. Below a width of 860 units an arrangement leaves its column out, so nothing is cut off.
- The whole page has the colours of the marked look. There is one look in one picture, so the letters are drawn anew only when the mark moves.
- Under the names is a block "Take Above" with "Enter" beside it. Under that: "Nothing in your maps changes." and "Later: View, Look."

For somebody with old settings the question is "Quarry has two new looks. Yours is marked." and the block says "Go on with Classic".

Up, Down, Tab, 1, 2 and 3 move the mark. A click on a name marks it. Enter, Space, the block and a double click on a name take it. Esc takes the one that is marked at the start. Then the start page comes, or the map that was asked for.

"How do you want to begin?" is a second page for somebody new who asked for no map. It has "Show me how to make a map" (`first.show`, it orders `Do::FirstMap`) and "Let me look around myself" (`first.alone`). A click takes one. Up and Down change between them, Enter takes the marked one, "Back to the looks" or Backspace goes back. If Zortch was not found, the page says so and has the button `first.game`.

The map in the right part is "Key and door" from `doc/starts.rs`. It is read from memory, never written to the disk and never put among the recent ones. It needs no installed Zortch. If a driver is too slow for it (the first picture takes more than 300 ms), the right part shows only the plan of the map.

## The start page

It comes when no mod is open. "Make your first map" is the largest thing on it until the tour is done. After that it is a line like New mod.

- **Above**: at the left the block, then "Go on with": the last mods, each with the plan of the map that was open last. At the right "Begin a new one from a plan" with the eight plans, four in a row or three below a width of 1200. They are drawn straight onto the ground, without frames. Under them New mod, Open and Folder of Zortch with their keys.
- **Inside**: at the left the block, "Open again" and the eight plans as words. At the right the last picture of the 3D view of the mod under the mark, with the words "Landing Deck, as you left it". Quarry writes that picture when a mod is closed, into its own data folder as `last/ID-NUMBER.png`, at most 1280 wide, and keeps ten. NUMBER is made from the folder, so two mods with the same id stay apart. A small `.txt` beside it names the map that was open last.
- **Classic**: as before, with one more button, "Make your first map...".

Without Zortch each look says "Zortch was not found on this computer." and what still works, with a button to choose its folder.

## The tour

`parts/tour.rs`, `desk.tour`. It starts from "Make your first map" on the start page and from Help, Make your first map. It is the same in every look, with the same steps and the same words.

It makes an empty map called "My first map" without a dialog. The map goes where New mod would put it: beside the last mod, or into `nextural-mods` in the home folder. If there is one already, the new one is "My first map 2". What a failed try left behind is taken away first. It sets the grid to 64, turns the snap on, switches "With a light" off and sets the zoom so that 16 squares fill half of the view.

A step is done when the person has done it. The tour looks at the map and never at the way it got there, so a menu, a key and Paste are as good as the mouse. A step that is already done when the tour comes to it is passed over. If the next steps need one that was skipped, Quarry does it and says so: "The next steps need it, so Quarry did it for you." If everything is undone, the tour goes back to the first step.

### The first map

| | Word | Says | In the hand | Marks | Is done when |
| --- | --- | --- | --- | --- | --- |
| 1 | `room` | Everything is rock. Drag a box here to cut out a room. | Room, Box | a dashed box of 16 by 12 squares in Top, "Drag from here", "to here" | the map has a room of at least 6 by 6 squares |
| 2 | `light` | It is dark in there. Click where a lamp should hang. | Light | the middle of the room, in Top | the map has a light |
| 3 | `inside` | Look inside. Hold the right button, then fly with W A S D. | Select | the 3D view | the camera has turned by 15 degrees and moved by 64 units |
| 4 | `start` | Click where the player starts. Drag the way he should look. | Player start | a place near the left wall, in Top | the map has a player start inside a room |
| 5 | `exit` | Now the way out. Click the wall at the other end. | Exit | the wall across from the start, in Top | the map has an exit |
| 6 | `gun` | Give him a shotgun. Click in front of him. | Shotgun | a place in front of the start, in Top | the map has a weapon |
| 7 | `enemy` | Put an enemy near the exit. Another kind is in the list. | Brute, with the list of enemies open | a place in front of the exit, in Top | the map has an enemy |
| 8 | `play` | Play it. Walk with W A S D and press the exit with E. | Select | Play | the game has run and is closed |

After the game: "That was your map. What next?" with three lines, and "That is enough" under them. Each line is a chapter of its own. A chapter that is done has a tick, and the page comes back after it.

| Chapter | | Word | Says | In the hand | Marks | Is done when |
| --- | --- | --- | --- | --- | --- | --- |
| A second room behind a locked door | 1 | `second` | Cut a second room beside it. The door comes by itself. | Room, Box | a dashed box at a free side of the first room | two rooms have a door between them |
| | 2 | `moves` | Drag the exit into the new room. | Select, the exit is chosen | the exit, and the far wall of the new room | the exit stands in another room than the player start |
| | 3 | `opens` | Click the enemy, then the door. It opens when he is dead. | Connect | first the enemy, then the door | the door waits for the death of an enemy |
| Walls and light | 1 | `walls` | Pick a texture. Then right click the walls in 3D. | Texture, with the stone walls of the game in the list | the list of textures, then the 3D view | a wall, floor or ceiling has another texture than at the start of the chapter |
| | 2 | `colour` | Give the lamp a colour. | Select, the light is chosen | the row Colour in the column | a light has a colour |
| Keep it and hand it on | 1 | `save` | Press Ctrl+S to save it. | Select | Save | nothing is unsaved |
| | 2 | `zip` | File, Make ZIP. Send that file to a friend. | Select | File | a ZIP was made. Its page stays, because it says what the friend does with it, and the tour goes on behind it |

"That is enough", or the last chapter, ends the tour with "You find this tour again under Help." There the line is called "Make your first map...", "Go on with the tour" while its map is open, and "Start the tour again..." once the first map is done.

### What the tour says when it goes differently

These words stand under the sentence. They go with the next thing that somebody does, or after nine seconds.

| What happened | Words |
| --- | --- |
| The room is smaller than 6 by 6 squares | He would not fit. Pull further. |
| Room was dragged in the 3D view | Draw on the plan. 3D only shows it. |
| The click for a thing was outside of every room | Inside a room, please. |
| The second room got no door | Move it beside the first. Then a door fits. |
| The enemy stands less than 6 squares from the player start | He is quick there. A little further away is better. |
| Something needed is gone when step 8 comes | The tour goes back to the first step that is no longer done. |
| Another tool was taken | The sentence stays. Behind "Skip" comes "Take the tool again". |
| Another map or the campaign page is open | The tour waits and is not shown. It goes on when the map is back. |

**Do it for me** does the step in the map. It is there for the keys alone, when Tab reaches the words, and for everybody after something went differently.

**Back** goes to the step before. That step stays until it is done again or until "Go on", which is there in the place of "Skip". **Skip** leaves a step out. **End the tour** and Esc end it. If a room or a thing is just being drawn, the first Esc drops only that. The map stays as it is. Help, Make your first map goes on at the same step if that map is open, and begins a new one if not.

### Without Zortch, and the first game

Steps 1 to 7 work without the game. Rooms are shown with plain walls. If Zortch is not found, step 8 says "Zortch was not found. Choose its folder, or go on without it." with the button "Folder of Zortch..." and "Skip" beside it.

Before the first game Quarry has to copy it, and that takes a while. During the tour a page covers the window until the game is there: "Alt+F4 brings you back." in `Style::Big`, under it the bar of the copy with its true part, and "Stop". If the game cannot start, the page goes and the tour says the reason that `parts/play.rs` gives.

In the tour Play starts at the player start and not at the camera.

### How the mark looks

The mark is one place and one sentence. The sentence stands on the bare ground of the view beside its place, never on it, with its left edge on the left edge of the place if there is room. Under it are the count ("1 of 8"), Back, Skip and End the tour. There is no box and no arrow bubble, and nothing outside gets darker.

| | Above | Inside | Classic |
| --- | --- | --- | --- |
| A place on rock | dashed line of 3 units in `ink` | dashed line of 3 units in yellow with a dark edge | as in Inside |
| A place in a dark room, or in the 3D view | dashed line in yellow with a dark edge | the same | the same |
| Sentence | Londrina Solid 32 in `ink` on `plan.rock` | B612 Bold 28 in `ink` on `plan.rock` | Arimo Bold 20, white on black |
| A tool, Play, a menu or a row | a frame of 3 units around it | the same in yellow | the same in yellow |

The sentence looks for its place above, below, right and left of the mark, 28 units away, and takes the first where it fits into the view and covers no thing. If the view is narrower than 420 units, the sentence is in `Style::Head`.

While the tour is on, nothing else gives orders. The sentence of the tool in Above and the one under the tools in Inside are not shown, and the number of problems is not red.

`desk.tour.on()` says whether the tour is shown.

## The same in every look

- **A room that is drawn is kept.** It rests in the map (`desk.draft.rests`) as soon as the button is let go, and the words are "It stays, with a door. 128 of rock to room 1." As long as it is yellow, the white squares still change it. A second drag, another tool, a click somewhere else, Enter, saving and Play go on from there. Esc and Undo take it back, Redo brings it again. The same goes for blocks, lifts and tunnels.
- **The camera stays in the rooms.** `view::walk` stops it at the walls in Above and Inside, as the game stops the player. If it is in the rock all the same, the 3D view says "You are in the rock.", and a click there leads back into the nearest room. In Classic the camera flies through everything, as before.
- **Play says what is missing.** `play::misses(desk)` gives "no player start yet" or "no exit yet". Above and Inside show Play hollow with these words beside it. If somebody orders it all the same, Problems opens in every look, and not the log. F9 plays from the camera in every look. The block Play in Above and Inside orders "from the start", and its list has both.

## Names for `--drive`

A test says `look above`, `look inside` or `look classic`. `first` opens the page of the first start, with the mark on the present look. `do help.first` starts the tour.

Every look has these names while the thing is on the screen: `menu.*`, `tool.*`, `view.1` to `view.4` and `view.N.name`, `map.play`, `play.more`, `view.problems`, `status.script`, `status.problems`, `status.log`, `file.save`, `edit.undo`, `edit.redo`, `view.grid`, `view.snap`, `view.lock`, `grid.size`, `shown.*`, `strip.*`, `shelf.*`, `values`, `split.*`, `window.*`, `welcome.*`.

| New name | What |
| --- | --- |
| `sight.top`, `sight.front`, `sight.side`, `sight.3d` | the words under the large view in Above |
| `sight.swap` | Make it large in Above, Open the plan in Inside |
| `sight.show` | Show in Above, and in the head of "In this map" in Inside |
| `status.campaign` | Campaign at the left in Above |
| `strip.more` | the list More of a tool, with the options that have no room of their own |
| `values.more`, `values.inside`, `values.all` | the folds in the column: size and place, what is in a room, all by name |
| `things.0` to `things.6`, `things.find` | the rows of "In this map". Each thing in an open row has its own name, as `things.sawbot` |
| `first.above`, `first.inside`, `first.classic`, `first.take` | the page of the first start |
| `first.show`, `first.alone`, `first.back`, `first.game` | its second page |
| `welcome.look`, `welcome.game` | the look and the folder of Zortch on the start page |
| `welcome.first` | Make your first map |
| `tour.from`, `tour.to`, `tour.mark` | where the marked drag begins and ends, and the marked place |
| `tour.back`, `tour.skip`, `tour.end`, `tour.take`, `tour.do`, `tour.game`, `tour.stop` | the words under the sentence, and the buttons of step 8 |
| `tour.go.0` to `tour.go.2`, `tour.enough` | the page after the game |

Most window tests run in Classic. Those for the looks, the first page and the tour have names that begin with `map-look-`, `map-first-` and `map-tour-`. The tour also needs the places of things without `--drive`, so it sets `ui.places` when it starts.

## Before a change to a look is finished

1. `make test-editor` and `make test-editor-window` pass, and Classic gives the same pictures as before, light and dark.
2. The part works at 860 by 540, 1024 by 768, 1280 by 720, 1920 by 1080, and at 200 %, with OpenGL 3.3 and 2.1.
3. All of it can be used with the keyboard alone.
4. Its words have their contrast on every ground they can stand on, measured in a picture.
5. The views have at least 58 % of a window of 1280 by 720 and 68 % of 1920 by 1080.
6. With hands off the window is still, and Quarry draws nothing.
7. Somebody has looked at the pictures, and also at half their size in grey: all three looks can still be told apart, and it is clear that rooms are built there.
