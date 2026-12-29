# How Quarry is put together

The window is drawn anew from top to bottom whenever something happens. Every button, field and list is a call that draws it and says at once whether it was used. Nothing has to be kept in step with the screen.

| File | What is in it |
| --- | --- |
| `lib.rs` | start, loop, picture of the window |
| `window.rs` | everything that comes from SDL: window, events, clipboard, dialogs |
| `dialog.rs` | the file dialog of Windows |
| `paint/` | areas, lines, letters, icons, and `stage.rs` for lines and faces in the views |
| `look.rs`, `look/` | the colours of Classic, light and dark, the fixed colours of the views, and one file for each theme of the new window |
| `ui/` | the parts a window is made of |
| `commands.rs` | the one table of commands |
| `desk.rs` | the state that all parts share |
| `frame.rs`, `frame/docked.rs` | the layout of Classic, the layout of the new window, and the commands that only change the layout |
| `files.rs` | questions for a file |
| `settings.rs` | settings, safe saving, folders |
| `drive.rs` | [steps from a script](drive.md) |
| `doc/`, `plan/`, `live.rs`, `view/`, `tools/` | the mod, its maps and what one does with them: [Working on Quarry](https://github.com/AtmospheresDream/Nextural/blob/main/editor/README.md) |
| `parts/` | what fills the panes |

## A part

Each file in `parts/` holds one part, its own state, and a struct `Shared` with what the others may read. `Shared` is a field of `Desk`, so nobody has to change `desk.rs` to show something to another part.

```rust
pub trait Part {
    fn tick(&mut self, ui: &mut Ui, desk: &mut Desk, files: &mut Files) {}
    fn show(&mut self, ui: &mut Ui, area: Area, slot: usize, desk: &mut Desk) {}
    fn over(&mut self, ui: &mut Ui, desk: &mut Desk) {}
    fn order(&mut self, id: Do, ui: &mut Ui, desk: &mut Desk, files: &mut Files) -> bool { false }
}
```

`tick` runs before anything is drawn, also when the pane is closed. `show` draws into its area. `over` runs after all panes are drawn, for a window of its own on top of them. `order` gets each command: `true` means it is done, and nobody else is asked. A command that no part takes says "not built yet" in the status bar.

| Part | Area it gets | `slot` |
| --- | --- | --- |
| `work.rs` | none: opening, saving, undo, the facts in `desk.facts` | |
| `strip.rs` | the strip above the views | 0 |
| `flat.rs` | a view from above, the front or the side | place on the screen, 0 to 3. `desk.views[slot]` says which view |
| `space.rs` | the 3D view | the same |
| `column.rs` | the right column of Classic, or the inside of Properties | 0, or `PROPERTIES`, `TEXTURES`, `PIECES` |
| `toolbox.rs`, `explorer.rs` | the Toolbox and the Map Explorer | 0 |
| `home.rs` | the Start Page of the new window | 0 |
| `script.rs` | the script window. The text itself, what is known about it and the pieces are in [`code/`](https://github.com/AtmospheresDream/Nextural/blob/main/editor/README.md) | 0 |
| `checks.rs` | the strip below the views, with the faults | 0 |
| `log.rs` | the same strip, or below the script. `desk.log.begin(run, level)` starts it anew, `desk.log.add(line, most)` adds a line and counts the ones that repeat | 0 |
| `campaign.rs` | the campaign page, and its column | `PAGE` or `SIDE` |
| `play.rs` | none: starting the game | |
| `sample.rs` | the made-up content for `--sample` | |

The column holds parts of its own: `hand.rs` (the texture in hand), `values.rs` (the page of values), and below it `shelf.rs` with the Thing tool, `browser.rs` with the Texture tool, or `pieces.rs` with the script open. `Values` sets `desk.column.used` to the height it needs. The column scrolls when that is too much. The pieces stand at the foot of the column and take at most half of it, so they stay where they are when the page above grows.

`desk.facts` decides which commands are possible, the stars and names in the title, and the number of problems. `desk.status` holds the cells of the status bar. `desk.say` fills the first one. The words stay until the next change, selection, page or tool. With nothing to say, `desk.words` shows how the tool in hand is used.

A command that is worth a line in a menu gets a line in the table in `commands.rs`: name in the code, word for scripts and settings, name on the screen, key, menu and group, icon, and when it is possible. Menus, bar, hints, keys and the window for changing keys all read that table.

`work.rs` clears `desk.facts.unsaved` when everything is written. The frame asks "Save the changes?" before a file is opened or closed and before the window closes, and goes on only when nothing is unsaved. It asks after a field has given its value away, so closing with a half typed name asks too. `ui.answer(name)` gives the number of the button. Esc gives a number past the last button, which must change nothing.

`ui.drop_list` with more than 16 lines has a line for typing. `ui.drop_rows` takes whole rows, with `Row::head` for a heading and `pictured` for a picture: `ui.popup_wants(name)` says which ones are on the screen without one, `ui.popup_picture(tag, image)` gives it.

## Drawing

Sizes are in units. One unit is one dot on a plain screen and two on a 4K screen at double size. `ui.paint` rounds to whole dots, so lines stay sharp.

An `Area` is cut into rows and columns: `area.top(20.0)` takes 20 units from the top and returns them. In the views, `ui.port(area, ground)` clears the area and returns what `ui.stage` needs to draw a `Mesh` of lines or faces. A mesh stays on the graphics card, so moving a view sends nothing again. Anything drawn with `ui.paint` lies on top of it.

`Place` in `flat.rs` turns a spot of the map into a spot on the screen and back, `Shared` in `space.rs` does it for the 3D view and gives the ray through a spot.

`ui.touch(name, area)` makes an area usable by the mouse. It says what happens there: `over`, `press`, `held`, `drop`, `click`, `twice`, where the press began (`from`) and how far the mouse went since the last frame (`by`). The first part that asks gets the press. The names are also the names for scripts, so each must be the only one.

Tab goes through buttons, fields and lists in the order in which they are drawn, and from left to right within one line.

Fields hand over their value when they are left: with Enter, Tab, a click elsewhere or a command. Esc drops it, and closes the dialog around it. With `live: true` they hand it over with each letter. An event waits until the field has done that, so a typed number never ends up in the thing that was clicked next.

A click that opens something must not be lost or counted twice. `window.rs` drops the second copy of a press that X11 sends for a very short click, so parts need no guard of their own.

`ui.wake_in` asks for another frame later, `ui.again` for one at once. Without them the program sleeps. `Waker.wake()` in `window.rs` wakes it from another thread.

## Files

`files.ask(Ask { .. })` returns at once. The answer comes in a later `tick` from `files.take(name)`: `Some(Some(path))`, or `Some(None)` if the question was dropped. The file exists when it is opened, and when it is saved the ending is right and the question about replacing it was asked. If the system has no dialog, or it does not come up, a field for the path appears. On Windows `dialog.rs` opens the dialog on the main thread, because one from another thread often gets no keyboard. The window stands still until it is closed.

`settings::save(path, bytes, copies)` keeps the old file in `copies`, writes the new one beside it, and puts it in place in one step. A file with the same content is not touched.

Files of a mod are not written this way but through `desk.doc`, see [Working on Quarry](https://github.com/AtmospheresDream/Nextural/blob/main/editor/README.md).

## Icons and letters

The icons are our own. They are paths in `paint/icons.txt`, one part in each line, and are drawn anew for each scale. The letters are Arimo and DejaVu Sans Mono. They are fitted to whole dots in height, so small text is sharp without the font system of the computer.
