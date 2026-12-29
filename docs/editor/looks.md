# The looks of Quarry

This page is for people who work on the window, its themes, the page of the first start or the tour. It says what each part does and what it is called in the code. [frame.md](frame.md) explains the program itself.

Quarry has one arrangement with themes, and Classic beside it.

| Name | What it is |
| --- | --- |
| **Sandstone** | The first theme of the new window. It follows the programs of 2005: light stone, blue title bars, small coloured pictures, every window with its name. |
| **Olivine** | The same window after the tools for shooters of 2004: one olive green, light words, and yellow for what is in use. |
| **Granite** | After the 3D programs of 2005: middle grey, steel blue heads, and dark fields with light words. |
| **Slate** | After the web and drawing programs of 2003 to 2005: silver, dark bars that fold, and tabs that lean to the right. |
| **Bluestone** | After the office programs of 2003: bright blue with shining bars, and orange for what is on or chosen. |
| **Classic** | The window of Quarry 0.1: four views, small rows, light or dark. It is an arrangement of its own and does not change. |

Above and Inside, the two looks of 0.2.0, are gone. `look above` and `look inside` in old settings lead to Sandstone without a question.

## What no look changes

- Commands, menus, keys, what the mouse does in a view, files, scripts and settings of the map.
- The hues in the views: door orange, enemy red, pick-up blue, trigger green, light pale yellow, connection violet, chosen yellow. They stay in `look::view`, and the ground of the views stays black.
- The star for unsaved work, larger letters, OpenGL 2.1 and 3.3.
- The names for [`--drive`](drive.md) that both windows have. The list is [below](#names-for---drive).
- Classic. Its arrangement, letters and colours are those of Quarry 0.1.2, light and dark.

## The arrangement

`frame/docked.rs` draws it. All numbers are units: one unit is one dot at 100 %. The window is never smaller than 860 by 540 units.

| Part | Place | Size |
| --- | --- | --- |
| Title bar | top | 27 high |
| Menus | under it | 21 high |
| Tool bars | under the menus | 27 high. File and edit, grid and magnet, Move Turn Scale, Play, and turning and hiding. A bar that does not fit is left out, from the right. |
| Options of the tool in hand | under the tool bars | 25 high, with the picture and the name of the tool. Not on the Start Page and the campaign page. |
| **Toolbox** | left | 208 wide, 192 below a width of 1400, 176 below 1200. 150 to 460 by hand |
| Documents | middle | tabs of 24: Start Page, the map, its script, the campaign or Publish |
| Views | in the document of the map | tabs of 22 under them: Plan, Split, 3D, Front, Side, All four, and Show at the right |
| **Map Explorer** and **Properties** | right, one above the other | 292 wide, 264 below 1400, 240 below 1200. 150 to 520 by hand |
| **Problems**, **Log**, **Script output** | bottom | a window with three tabs. Below a height of 860 only the tabs are there until one is clicked. |
| Status bar | bottom | 22 high: a sentence for the tool in hand, the place of the mouse, the zoom |

Below a width of 1000 or a height of 640 the three windows at the sides share one place at the right, with a tab for each.

Every window at the side or the bottom has a title bar with its name and a cross. View brings it back. What is open, and how wide, is kept in the settings. The windows cannot be moved to another side.

### Toolbox

`parts/toolbox.rs`. Its table `ALL` has the groups and their lines: the tools, and every thing that the game has, from `plan/kinds.rs`. A test says that each stands there once. A click on a line takes the tool or the thing. Dragging a line onto the plan or into the 3D view puts it there at once, and the Pointer comes back. A room or a block that is dropped gets a usual size, and Room, Block and Lift stay yellow like a drawn one.

The search leaves the lines that fit and opens their groups. Enter takes the nearest one.

### Map Explorer

`parts/explorer.rs`. The tree of the mod: its maps, of the open map the rooms, in each room its walls, floor and ceiling and what stands in it, then what stands in no room, the scripts and the numbers. A click chooses, Ctrl and a click adds, a double click goes there. What is chosen in a view is shown in the tree, and its room opens. The right button has the menu of the views.

### Properties

`parts/column.rs`, `parts/values.rs`, `ui/sheet.rs`. On top is the list with the chosen thing, then the rows in groups that fold, and at the bottom a box that explains the row in hand in one sentence.

The sentence comes from the field in `plan/fields.rs`, or from the table in `plan/about.rs`. A test goes through all rows and fails if one has no sentence.

With the tool Texture, Properties has a second tab with the textures.

### Start Page

`parts/home.rs`. Boxes with title bars: Begin, New in this version, the folder of Zortch, Recent mods, and the eight plans. `NEWS` has the lines about what is new, change them for each version.

### What makes each theme that theme

Somebody who used a computer in 2005 should know the kind of program at once, and tell the five apart from across the room. Quarry copies no picture, sign or word of another program. It takes over how such programs drew their parts:

| | Title of a window | Button | Field | Chosen line | Signs | Scroll bar |
| --- | --- | --- | --- | --- | --- | --- |
| **Sandstone** | light stone, blue with the keyboard | white with a blue edge, a short shine | white with a thin line | light blue with a blue line | plus and minus | blue, with lines on it |
| **Olivine** | olive as everything else, yellow with the keyboard | only a raised line, its words at the left | sunk, darker olive | dull gold | plus and minus on dark olive | a plain raised block |
| **Granite** | steel blue with black words | raised by two lines, and nearly white when it is on | nearly black with light words | nearly white in a list, blue in the tree | black arrows, plus and minus in the tree | a plain raised block |
| **Slate** | dark slate with dots to hold it | white with a dark edge | white with a thin line | pale blue with a dark line | white arrows on dark bars | silver, with lines on it |
| **Bluestone** | light blue, dark blue with the keyboard | white with a dark blue edge | white with a thin line | orange with a navy line | plus and minus | light blue, with lines on it |

The arrangement, the words and the names for `--drive` are the same in all five. `map-look-options` compares them.

## A theme is data

`look::Theme` names the one in use, `desk.theme` holds it, and `Theme::look(dark)` gives the `Look`. The colours of the window are fields of `Look`. How the parts are drawn is in `Look::skin`, a `Skin`. Classic has no skin and is drawn as before.

A `Slab` is a ground with an edge and an ink. Its three tints run from top to bottom: from the first to the second until `part`, then from the second to the third. `flat(..)` makes one in one colour, `shine(..)` one with three, and `sweep(..)` one whose tints run from left to right.

An `Edge` is a line, a line with soft corners, one line that is raised or sunk, or `Deep` with two of them.

| Field of `Skin` | What it draws |
| --- | --- |
| `window`, `caps`, `shut` | the title bar, its buttons, and the button that closes, each also under the mouse |
| `rim`, `frame` | the border around the window and around a dialog, and the edge outside of it |
| `gutter`, `pane` | the ground between the tool windows, and the edge of each |
| `plate` | the ground under the pictures of enemies and other things of the game, for a theme on which they are too dark |
| `menu`, `menu_hot`, `menu_open` | the row of menus, a word under the mouse, and an open one |
| `shelf`, `band`, `grip`, `cut` | the ground behind the tool bars, a tool bar, its grip, and the line between its groups |
| `tool`, `push` | a button in a tool bar and a button in a page: at rest or under the mouse, pressed, switched on |
| `push_left` | whether the words of a button stand at its left |
| `head`, `head_grip` | the title of a tool window, without and with the keyboard, and dots to hold it |
| `heading` | the heads of a table |
| `tabs_row`, `tabs`, `slant` | the tabs of the documents, and how far they lean: at the left, at the right if it is less than 0, square at 0 |
| `low_row`, `low` | the tabs under a view or a window |
| `field`, `drop` | the edge of a field and the button of a list |
| `typing` | the colours in a field, for a theme that has dark fields on light grey. `Look::typing()` gives the `Look` for whatever stands in a field. |
| `group`, `section`, `signs` | a group in the Toolbox, a group in Properties, and the signs that fold them and the lines of the tree: a box with plus and minus, or an arrow |
| `leaf`, `row` | a chosen line in a tree and in a list, with and without the keyboard |
| `popup`, `popup_side`, `popup_row` | an open menu, the strip with its pictures, the line under the mouse |
| `bar`, `thumb`, `bar_wide`, `bar_ends`, `bar_lines` | the scroll bar, how wide it is, and whether it has arrows at its ends and lines on it |
| `status`, `cell` | the status bar and the edge of its cells |
| `tip`, `note` | a hint, and the box that explains |

The small pictures are the same in all themes. They are in `paint/icons.txt`, and the theme gives them their colours: `Look::outline` goes around a filled shape and is used for lines inside of one, `Look::edge` is for lines on the ground of the window. If a picture cannot be read on a theme, it gets one of its own there with the word of the theme in front, such as `olivine.tick`.

A new theme needs a name in `Theme` with its word, its name and its sentence, and a file in `look/` with a `Look` and a `Skin`. Nothing in `frame/` or `parts/` has to change. The test `words_can_be_read_on_every_ground_of_the_new_themes` measures the contrast: 4.5 to 1 for words, 3 to 1 for what cannot be used now.

What a theme must not do: no large words, no wide empty space, no round cards, no shadows, no glow, no thin grey outline for pictures. It should look like a program that has been there for years.

## Changing the look

View, Look has the names. The change comes with the next picture. The map, what is chosen, undo, the camera, the zoom of each view, the tool, a thing that is being drawn, open lists and the height of the panes stay, because all of them are in `Desk` and no look keeps its own copy. A click into the menu ends the field in which somebody types, as every other click does, so a half typed value is taken over and not lost.

Classic keeps `views`, `large`, `layout` and `split`. The new window keeps `desk.windows`. Neither writes into the state of the other. The slot of a view is its place in `desk.views` in every look.

### In the settings

| Line in `settings.txt` | Meaning |
| --- | --- |
| `look sandstone`, or `olivine`, `granite`, `slate`, `bluestone`, `classic` | The look somebody has taken |
| `dark yes`, `dark no` | As before, for Classic. It stays when another look is in use. |
| `toolbox`, `explorer`, `properties`, `dock` | `yes` or `no`: whether the window is open |
| `toolbox_wide`, `side_wide`, `split_views`, `split_side` | what was pulled by hand |
| `play_from_start` | whether Play begins at the start of the map or at the camera |
| `tour done` | The tour was played to the end once |

| Who starts Quarry | What happens |
| --- | --- |
| Nobody has used Quarry here (no `settings.txt`) | The page of the first start, with Sandstone marked |
| Quarry 0.1.2 or older was used (`settings.txt` without `look`) | The first page only, once, with Classic marked, in light or dark as `dark` says. Enter or one click goes on as before. All other settings are kept. |
| A look was taken before | Quarry starts in it |
| `quarry FOLDER`, or a file was dropped on the program | The page of the first start comes first if it is due, then the map |
| `--drive` | Always Classic, never the page of the first start. No settings are read or written. |

`look` is written only after somebody has taken one. Whoever closes the window on the page of the first start sees it again next time. Quarry 0.1.2 ignores the line but does not write it back, so somebody who goes back to 0.1.2 and returns is asked once more.

## The page of the first start

`parts/first.rs`, `desk.first`. The page asks one thing: "What should Quarry look like?"

At the left is a list with the names and a box with a sentence about the marked one. At the right is Quarry itself in that look, with a small map and a room that is being drawn. It is not a picture: `ui.within(area, ..)` draws the window into the right part, and nothing in it can be clicked or reached with Tab. "Use this one" takes the marked name.

Up, Down, Tab and the numbers move the mark, a click marks a name. Enter, Space, the button and a double click take it. Esc takes the one that is marked at the start. Then the Start Page comes, or the map that was asked for.

"How do you want to begin?" is a second page for somebody new who asked for no map. It has "Show me how to make a map" (`first.show`, it orders `Do::FirstMap`) and "Let me look around myself" (`first.alone`). If Zortch was not found, the page says so and has the button `first.game`.

The map in the right part is "Key and door" from `doc/starts.rs`. It is read from memory, never written to the disk and never put among the recent ones. It needs no installed Zortch. If a driver is too slow for it (the first picture takes more than 300 ms), the right part shows only the plan of the map.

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

- **A room that is drawn is kept.** It rests in the map (`desk.draft.rests`) as soon as the button is let go. As long as it is yellow, the white squares still change it. A second drag, another tool, a click somewhere else, Enter, saving and Play go on from there. Esc and Undo take it back, Redo brings it again. The same goes for blocks, lifts and tunnels.
- **Play says what is missing.** `play::misses(desk)` gives "no player start yet" or "no exit yet". If somebody orders it all the same, Problems opens in every look, and not the log. F9 plays from the camera in every look. Play in the new window begins where the list beside it says.

One thing is different on purpose. **The camera stays in the rooms** in the new window: `view::walk` stops it at the walls, as the game stops the player. If it is in the rock all the same, the 3D view says "You are in the rock.", and a click there leads back into the nearest room. In Classic the camera flies through everything, as before.

## Names for `--drive`

A test says `look sandstone`, or `olivine`, `granite`, `slate`, `bluestone`, `classic`. `first` opens the page of the first start, with the mark on the present look. `do help.first` starts the tour.

Both windows have these names while the thing is on the screen: `menu.*`, `tool.*`, `view.1` to `view.4` and `view.N.name`, `map.play`, `play.more`, `view.problems`, `file.save`, `edit.undo`, `edit.redo`, `view.grid`, `view.snap`, `view.lock`, `grid.size`, `shown.*`, `strip.*`, `values.*`, `split.*`, `window.*`, `welcome.*`.

| Only in the new window | What |
| --- | --- |
| `toolbox`, `explorer`, `properties`, `dock` | the windows. Each has `.title` and `.close`. In a small window `toolbox.tab`, `explorer.tab` and `properties.front` are their tabs. |
| `toolbox.find`, `toolbox.enemies`, `toolbox.enemies.brute` | the search, a group, a line. The groups are `build`, `light`, `connect`, `start`, `enemies`, `weapons`, `health`, `keys`, `triggers`, `switches`, `sounds`, `scenery`, `furniture`. |
| `explorer.tree`, `explorer.maps`, `explorer.map.NAME`, `explorer.rooms`, `explorer.room.NAME`, `explorer.room.NAME.north`, `explorer.thing.NAME`, `explorer.scripts`, `explorer.script.NAME`, `explorer.numbers` | the lines of the tree. The sign that opens a line is its name with `.open`. |
| `properties.list`, `properties.explain` | the list on top and the box at the bottom |
| `doc.start`, `doc.map`, `doc.script`, `doc.campaign`, `doc.close` | the documents |
| `tab.plan`, `tab.split`, `tab.3d`, `tab.front`, `tab.side`, `tab.four`, `view.shown` | the tabs under the views, and Show |
| `dock.problems`, `dock.log`, `dock.output` | the tabs at the bottom |
| `script.alone`, `script.split` | the script alone or beside the map |
| `play`, `play.how`, `map.stop` | Play, the list beside it, and Stop |

| Name | What |
| --- | --- |
| `first.sandstone` and the words of the other looks, `first.take` | the page of the first start |
| `first.show`, `first.alone`, `first.back`, `first.game` | its second page |
| `welcome.first`, `welcome.new`, `welcome.open`, `welcome.game`, `welcome.recent.0`, `welcome.starts.0` | the Start Page |

Most window tests run in Classic. `map-window` walks through the new window. Those for the looks, the first page and the tour have names that begin with `map-look-`, `map-first-` and `map-tour-`.

## Before a change to a look is finished

1. `make test-editor` and `make test-editor-window` pass, and Classic gives the same pictures as before, light and dark.
2. The part works at 860 by 540, 1024 by 700, 1280 by 720, 1600 by 1000, 1920 by 1080, and at 200 %, with OpenGL 3.3 and 2.1.
3. All of it can be used with the keyboard alone.
4. Its words have their contrast on every ground they can stand on.
5. With hands off the window is still, and Quarry draws nothing.
6. Somebody has looked at the pictures at full size and asked: is this an old, good program?
