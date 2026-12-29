# The looks of Quarry

If you're working on the window, themes, welcome screen or tour, use this guide to match what you see to the names in the code. For the rest of Quarry, see [frame.md](frame.md).

Five themes share the new layout. Classic has its own.

| Name | What it is |
| --- | --- |
| **Sandstone** | The first theme in the new window borrows its light stone background, blue title bars and small coloured icons from 2005 desktop software. Each window has a title. |
| **Olivine** | Olive green with light text and yellow highlights, like the tools for making shooters in 2004. |
| **Granite** | Mid-grey with steel blue headers and light text on dark fields, as in 3D software from 2005. |
| **Slate** | Silver with dark folding bars and tabs that lean to the right. Based on web and drawing tools from 2003 to 2005. |
| **Bluestone** | The bright blue and glossy bars of 2003 office software. Orange marks active controls and selections. |
| **Classic** | The window of Quarry 0.1: four views, small rows, light or dark. It is an arrangement of its own and does not change. |

Above and Inside, the two looks of 0.2.0, are gone. `look above` and `look inside` in old settings automatically select Sandstone.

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

Use the cross in a title bar to close a side or bottom panel. Reopen it from View. Quarry remembers which panels you left open and their widths. Each panel stays on its own side.

### Toolbox

`parts/toolbox.rs` groups the tools and every thing from `plan/kinds.rs` in the `ALL` table. A test checks that each appears once. Click a row to pick up the tool or thing. Drag a row onto the plan or into the 3D view to place it and switch back to the Pointer. Dropped rooms and blocks get a default size. Room, Block and Lift stay yellow as if you'd drawn them.

Searching hides rows that don't match and expands the groups that do. Enter selects the closest match. `LINES` and `GROUPS` hold alternative search terms such as monster, lamp and stairs. Clear the search with Esc or the cross beside the field.

### Map Explorer

`parts/explorer.rs` lists the maps in a mod. Expand the current map to see its rooms. Each room contains its walls, floor, ceiling and the things inside. Things outside rooms appear separately, followed by scripts and numbers.

Click to select an item, Ctrl-click to add to the selection or double-click to go there. This works for a single wall too. Selecting something in a view opens its room in the tree and highlights the item. Right-click for the same menu you get in a view.

### Properties

`parts/column.rs`, `parts/values.rs`, `ui/sheet.rs`. The list at the top shows your selection. The rows below it sit in groups you can collapse. The box at the bottom explains the current row in one sentence.

The text comes from the field in `plan/fields.rs` or the table in `plan/about.rs`. A test checks that every row has an explanation.

Select a wall, floor or ceiling to see its texture, shift, size, turn and glow. The Texture tool opens a second tab and changes the title to Textures. If you've selected a side, clicking a texture applies it straight away.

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

The small pictures are the same in all themes. They are in `paint/icons.txt`, and the theme gives them their colours: `Look::outline` goes around a filled shape and is used for lines inside of one, `Look::edge` is for lines on the ground of the window. If a picture cannot be read on a theme, it gets one of its own there with the word of the theme in front, such as `olivine.tick`. In a dark field on a light window it is the one that ends with `.light`, such as `mid.light`.

To add a theme, give it an entry in `Theme` with a keyword, a name and a description. Add a file in `look/` with a `Look` and a `Skin`. Leave `frame/` and `parts/` alone. The test `words_can_be_read_on_every_ground_of_the_new_themes` checks for contrast ratios of 4.5 to 1 for text and 3 to 1 for disabled controls.

What a theme must not do: no large words, no wide empty space, no round cards, no shadows, no glow, no thin grey outline for pictures. It should look like a program that has been there for years.

## Changing the look

Choose a theme in View, Look. The change takes effect on the next frame. All themes share one `Desk`, so you keep the map, selection, undo history, camera and zoom in each view. Open lists, pane heights, the current tool and anything you're drawing stay put too. Clicking the menu finishes the current field like any other click, so you keep the value you've typed so far.

Classic keeps `views`, `large`, `layout` and `split`. The new window keeps `desk.windows`. Neither writes into the state of the other. The slot of a view is its place in `desk.views` in every look.

### In the settings

| Line in `settings.txt` | Meaning |
| --- | --- |
| `look sandstone`, or `olivine`, `granite`, `slate`, `bluestone`, `classic` | The look somebody has taken |
| `dark yes`, `dark no` | As before, for Classic. It stays when another look is in use. |
| `toolbox`, `explorer`, `properties`, `dock` | `yes` or `no`: whether the window is open |
| `toolbox_wide`, `side_wide`, `split_views`, `split_side` | what was pulled by hand |
| `play_from_start` | whether Play begins at the start of the map or at the camera |
| `tour done` | The first map of the tour was made once |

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

The list on the left gives a short description of the selected look. The preview on the right shows Quarry with a small map and a room in progress. `ui.within(area, ..)` draws the window live. The preview ignores clicks and Tab. Choose “Use this one” to keep the selected look.

Use Up, Down, Tab or the number keys to change the selection, or click a name. Confirm with Enter, Space, the button or a double-click. Esc keeps the original selection. Quarry then opens the Start Page or the requested map.

"How do you want to begin?" is a second page for somebody new who asked for no map. It has "Show me how to make a map" (`first.show`, it orders `Do::FirstMap`) and "Let me look around myself" (`first.alone`). If Zortch was not found, the page says so and has the button `first.game`.

The map in the right part is "Key and door" from `doc/starts.rs`. It is read from memory, never written to the disk and never put among the recent ones. It needs no installed Zortch. If a driver is too slow for it (the first picture takes more than 300 ms), the right part shows only the plan of the map. A script always gets the whole window, so that its pictures are the same on every computer.

## The tour

The tour has a page of its own, [tour.md](tour.md). It works in every look: the table in `parts/tour/places.rs` has one column for Classic and one for the other window.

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
| `toolbox.find`, `toolbox.clear`, `toolbox.enemies`, `toolbox.enemies.brute` | the search, the cross that empties it, a group, a line. The groups are `build`, `light`, `connect`, `start`, `enemies`, `weapons`, `health`, `keys`, `triggers`, `switches`, `sounds`, `scenery`, `furniture`. |
| `explorer.tree`, `explorer.maps`, `explorer.map.NAME`, `explorer.rooms`, `explorer.room.NAME`, `explorer.room.NAME.north`, `explorer.thing.NAME`, `explorer.scripts`, `explorer.script.NAME`, `explorer.numbers` | the lines of the tree. The sign that opens a line is its name with `.open`. |
| `properties.list`, `properties.explain` | the list on top and the box at the bottom |
| `doc.start`, `doc.map`, `doc.script`, `doc.campaign`, `doc.close` | the documents |
| `tab.plan`, `tab.split`, `tab.3d`, `tab.front`, `tab.side`, `tab.four`, `view.shown` | the tabs under the views, and Show |
| `dock.problems`, `dock.log`, `dock.output` | the tabs at the bottom |
| `dock.faults` | the window at the bottom while it shows Problems |
| `script.alone`, `script.split` | the script alone or beside the map |
| `papers.files`, `papers.numbers` | the tabs under the lists at the lower right of the campaign page |
| `campaign.head`, `campaign.map.head`, `campaign.episode.head` | the groups in Properties on the campaign page. A click folds them. |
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
