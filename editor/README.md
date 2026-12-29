# Working on Quarry

[docs/editor](../docs/editor/README.md) says what Quarry is and how to build it, [frame.md](../docs/editor/frame.md) how the window is made, [drive.md](../docs/editor/drive.md) how a script uses it. This page is for people who add something to it: what is there, where a new thing goes, and which files belong together.

## Rules that everything rests on

- The files of the mod are the only truth. Quarry puts no files of its own into the mod. Other people and programs may change them at any time.
- Every change to a file goes through `desk.doc`. That gives undo, the star in the title, the safety copy and the rescue file for free. Nothing else writes into the folder of a mod, except new pictures, which go through `settings::save`. A name of a file that comes from a mod goes through `disk::inside`, which refuses everything outside of the mod.
- Work that takes longer than a frame runs on a thread of its own and calls `Waker.wake()` when it is done. A thread that gets several orders does only the last one.
- No comments in the code. What needs words stands here or in `docs/`.

## The modules

| Module | What is in it |
| --- | --- |
| `doc/` | the open mod: its files as they are now and as they are on the disk, undo and redo, the selection, what is hidden, saving, rescue |
| `doc/manifest.rs` | reads `mod.txt`, also a faulty one, and changes single lines of it: `set`, `put`, `arrange`, `drop_section` |
| `doc/disk.rs` | finds a mod and its plans, makes a new mod, copies one |
| `doc/starts.rs`, `starts/` | the eight maps to begin with (`ALL`), and `story.luau` |
| `doc/numbers.rs` | reads and writes `gamedata/numbers.gd` line by line |
| `make.rs` | builds the maps of a mod into a folder of Quarry's own (`Shelf`), for F9, the ZIP and publishing |
| `testbed.rs` | the copy of the game in which F9 and the film run: `ready` makes it or brings it up to date, `bring` adds the mods that this one needs. Only this copy is written to. Without `nextural.dll` beside the program `ready` gives the folder of the game itself |
| `doc/keeper.rs` | the thread that looks for changes on the disk and writes the rescue files. Each content goes into a new file, `about.txt` is replaced last and names the files that belong together, so a full disk or a kill leaves the state before |
| `plan/rows.rs` | everything one does to the rows of a plan: read, set, add, remove, move, copy, group |
| `plan/faces.rs` | textures in a plan: which are used, replace one, the picture of a side with shift, scale and turn, and `Few` with `hold`, which keep pictures on their walls when things move |
| `plan/patch.rs` | the difference between two plans, there and back, and where a row went |
| `plan/kinds.rs` | everything that can be placed: kind, name for people, group, one line about it (`KINDS`, `of`). The class of a row, its title, the difficulties (`LEVELS`) |
| `plan/size.rs` | the box of a row: `limits`, `fit` and `stretch` to a new box, `push` one side, `of_box` for a new row |
| `plan/turn.rs` | turning and mirroring rows |
| `plan/corners.rs` | adding and taking out corners of a room or a block, with the looks of the walls |
| `plan/near.rs` | what lies beside a room: the rock between, `link` for a door, `ledge` for stairs, `pins` to hold doors in place |
| `plan/fields.rs` | which values each row has: name, key, what kind of value, the usual one (`of`, `shared`) |
| `plan/links.rs` | connections: what sets off what, `connect`, `cut`, `count_all`, free numbers. Timers and counters that Quarry adds itself have a note `editor.link` and are left out of titles, lists and views (`kinds::is_helper`) |
| `plan/mend.rs` | the words for each problem, and the repairs |
| `live.rs` | the threads that build the shape of the map and look for faults, and what they found |
| `view/wire.rs` | the lines of the map for all views |
| `view/scene.rs` | the faces of the map for the 3D view |
| `view/skins.rs` | textures from the mod and from the installed game |
| `view/about.rs`, `view/textures.txt` | the words by which a texture is found. One line for each word, a number means `tileNUMBER` |
| `view/models.rs` | the models of enemies and things from the installed game, their pose, small pictures of them, and what a ray hits |
| `view/sky.rs` | the six sides of a sky with its clouds, as one picture around the map |
| `view/light.rs` | the light in the 3D view: the quick one after each change, the full one on request |
| `view/pick.rs` | what lies below the mouse, in a frame, or in the way of a ray |
| `view/mod.rs` | the measures of a flat view, `go`, `go_to` |
| `view/names.rs` | the names in the flat views. They are drawn last and go around everything in `ui.tags`: sizes, handles and other words. `ui.tag` and `ui.grip` enter themselves there |
| `code/` | scripts: `lex.rs` and `sheet.rs` read one, `pen.rs` changes the text, `host.rs` with `bridge.cpp` asks Luau for mistakes and names, on a thread, `faults.rs` says them in plain words, `complete.rs` sorts the names, `pieces.rs` writes the ready pieces, `help.rs` has a sentence for each function, `state.rs` keeps all scripts of the mod, and its `fresh` brings the names of every map up to date before each save, start of the game, ZIP and copy |
| `code/names.rs`, `code/helper.rs`, `code/helper/` | the names of the things of a map, and the two scripts that Quarry puts into a mod |
| `tools/` | one file for each tool on the left |
| `parts/` | one file for each pane |

A plan is a `serde_json::Value`, just as in the file, so that keys which Quarry does not know stay as they are. A thing is named by its `Place`: `Place::row("rooms", 3)`, `Place::whole("start")`. It prints as `rooms[3]`, the same as in the messages of `nxmap`.

## Read the map

```rust
desk.doc.plan()               // the plan as it is shown now, an Arc<Value>
desk.doc.row(&place)          // one row of it
desk.doc.chosen()             // the chosen things, the main one last
desk.doc.chosen_sides()       // or chosen sides: (Place, "north"), never both at once
desk.title(&place)            // "Gunbot 3", "Door to last lock"
desk.live.shape               // what was built of it: bodies, geometry, titles
desk.live.faults              // what is wrong with it
```

The shape comes from a thread. On a large map it is a little behind the plan. `desk.live.is_fresh(&desk.doc)` says whether it is up to date. A place that was taken from the shape has to go through `desk.now(place)`, which says where the row is by now, or `None` if it is gone. A `Body` in `shape.bodies` is a thing with its box, its lines and its class.

## An undoable change

```rust
desk.doc.change("Colour of the light", |plan| {
    if let Some(row) = rows::row_mut(plan, &place) {
        row["color"] = json!([1, 0.5, 0.5]);
    }
});
```

That is all. The words stand in the Edit menu after "Undo". A change that changes nothing makes no step. The selection and hidden things follow by themselves when rows come or go. `rows::number` writes a number the way the plans have them: whole, or with at most three decimals.

`change_on` is for things that come in small steps, such as the wheel over a number: steps with the same words within a second are one step for undo.

While the mouse is still dragging, nothing is a change yet:

```rust
desk.doc.sketch(&[place], |plan| resize(plan, &place, to));   // in each frame, always from the kept plan
desk.doc.keep("Size of the room");                            // when the mouse is let go
desk.doc.drop_sketch();                                       // Esc
```

The views, the values and the numbers all show the sketch. The things named in the first argument are drawn at once, on any map, without waiting for the thread. For a new thing that is `rows::next(plan, "rooms")`, the place it will get. Moving the chosen things has a way of its own that also works for a whole map at once: `desk.doc.slide([64.0, 0.0, 0.0])`, then `keep`.

Other files are texts:

```rust
desk.doc.text("scripts/main.luau")?                            // Option<Arc<str>>, None if there is no such file
desk.doc.write("Typing", true, "scripts/main.luau", &words)?   // true: small steps, as above
desk.doc.write_all("New map", false, &[("mod.txt", Some(&a)), ("maps/map_b/plan.txt", Some(&b))])?
desk.doc.plan_in("plans/other.json")?                          // the plan of a map that is not shown
```

`None` instead of a text deletes the file, and undo brings it back. Undo has one history for the whole mod. When a step belongs to another map, that map is shown.

Nothing is written to the disk before Save. To run or pack the mod as it stands on the screen, `desk.doc.copy_to(folder)` writes a copy with all unsaved changes in it.

## A command

1. Add a line to the table in `commands.rs`, at the end of its group in the menu: name in the code, word, name on the screen, key, menu and group, icon, and when it is possible. Menus, keys, hints and scripts read that table. A test says if a key or a word is there twice.
2. Do it in `order` of the part or tool it belongs to and return `true`. The parts are asked in the order of `Parts::all`, first of all the tool in hand.

Commands in the table that nobody does yet say "not built yet" in the status bar.

## A tool

Each tool has its file in `tools/` already, and is known to the views, the keys and the strip. Fill in what it needs of `Hand`:

```rust
pub trait Hand {
    fn tick(&mut self, ui, desk) {}                    // once a frame, before anything is drawn: keys
    fn flat(&mut self, ui, view, touch, desk) {}       // the mouse in a flat view
    fn flat_over(&mut self, ui, view, desk) {}         // draw over a flat view
    fn space(&mut self, ui, view, touch, desk) {}      // the mouse in the 3D view
    fn space_over(&mut self, ui, view, desk) {}        // draw over the 3D view
    fn order(&mut self, id, ui, desk) -> bool { .. }   // a command, before the parts get it
    fn drop(&mut self, desk) {}                        // another tool was taken: let go of everything
}
```

`flat` runs before the view is drawn, so what it does is on the screen in the same frame. `view.to_map(spot)` and `view.to_view(place)` turn places of the map into places on the screen and back. `view.kind.axes()` says which two axes the view shows. The third number of `to_map` is the middle of the view, so take the depth from somewhere else. `desk.snapped(value)` makes a number whole, and puts it on the grid if the magnet keeps to the grid. A tool that moves or draws something asks the magnet instead, see below. `view.port` is there in the two `_over` functions, for drawing own lines with `ui.stage`. Moving the view, zoom, flying and the menu on the right button are done by the views themselves.

`tools/select.rs` is a full example. It is also where `choose(desk, place, more)` lives, which takes the whole group of a thing.

A tool that puts something down chooses it and sets `desk.put = desk.doc.picks()`. The Connect tool then knows that nobody clicked it yet. `tools/stands.rs` keeps things on the floor when they are moved, and finds those that hang above it.

### New things and handles

A thing that is drawn but not kept is a draft. `draft::begin(desk, "blocks", row)` starts or replaces it. The row lies in `desk.column.fresh`, where the right column changes it as well, and `desk.draft.more` holds the rows that come with it, such as the door of a room. The plan shows the draft as a sketch, so all views draw it. Enter, Esc, undo and the change of the tool are handled in `tools/mod.rs`.

Three files make the handles for all building tools, for a draft and for what is selected. They get the mouse before the tool does.

- `tools/grips.rs` says which handles there are (`flat_all`, `space_spots`) and what a thing can do: `goes` for moving, `turn::can_turn` for turning, `frame` and `free` for the size.
- `tools/handles.rs` knows the modes and how a handle looks. `Sight` is one of the four views. It gives the length of one dot of the screen at a place, so handles have the same size at every distance. `hot` finds the handle under the pointer, `draw` paints all of them with `ui.paint`, which is the same in OpenGL 2.1.
- `tools/pull.rs` is one drag. A `Track` turns the way of the mouse into units, degrees or a factor, `go` changes the plan from the kept one in each frame. For pieces it asks `nxmap` whether the new row is allowed, and keeps the last good one if not. A second turn of the same things starts from the plan before the first one (`Spin`), so a ring that comes back gives the old numbers. `breaks` names the doors that a move leaves without a place.

A new kind of row needs an arm in `size::limits` and `size::fit`, and one in `size::frame` and `size::reshape` if it can stand at an angle. `size::bounds` has the smallest and largest size. `spots` lists rows that have points instead of a box, `stops` the way of a moving part. In a script the handles are called `@hand.3d.across`, `@hand.top.ring-up`, `@hand.top.look`, `@hand.front.top` and so on, `list hand` prints them.

Two rules keep it quick. A tool calls `ui.again()` or changes a sketch only if something is different from the frame before, otherwise the program never rests. What has to be known about all things of a map is counted once for each state of the plan, see `Around`.

`tick` can take Esc with `ui.key(keys::ESC)`. If it does not, Esc goes back to Select.

### The magnet

`tools/magnet.rs` finds the parts of other things that are near. It gives the whole answer: the click, the grid and the rounding to whole units. A tool calls one of these in each frame of a drag, always with what was there when the drag began:

```rust
magnet::moved(desk, old, anchor, by, &places)      // how far these things go. An axis with 0 stays
magnet::carried(desk, old, anchor, by, &places, copy)   // the same for a drag with the mouse in the view
magnet::sized(desk, old, ways, by, &places)        // the box when the sides in ways are pulled
magnet::drawn(desk, list, limits, &[a, b])         // a new box
magnet::put(desk, list, at, around, &[a, b], &marks, &places)   // one point, marks are points it may line up with
magnet::says(desk)                                 // ", side of Block 3" for the status bar
magnet::clear(desk)                                // Esc
```

The lines and words are drawn by `tools/mod.rs`. If a tool changes the box after that, `magnet::checks(desk, limits)` drops the lines that are no longer true. `magnet::rock(desk)` says how much rock a room has to keep, for `near::keeps`.

Things that touch click from 8 dots away. Lining up with something farther off starts at 3 dots, so that a drag stays free. The parts are collected once for each state of the plan. On a map with 2,000 things one step of a drag takes less than a millisecond.

`desk.snaps()` is the state, `desk.snap_to(Snap::Parts)` sets it. `desk.grid.loose` is true while Ctrl is held in a drag.

## A panel

A panel is a `Part`, see [frame.md](../docs/editor/frame.md). What others may read or set goes into its `Shared`, which is a field of `Desk`. To ask the person for a thing or a place in the views, as the small arrows beside a value do:

```rust
desk.aim_at("values.link", Want::Thing);                       // or Want::Spot
if let Some(Aimed::Thing(place)) = desk.aimed("values.link") { .. }   // in a later frame
```

`view::go(desk, &[place])` shows a thing in all views. `view::go_to(desk, at)` does it for a place. `desk.skins.image("tile514")` gives a texture once it is loaded, and loads it otherwise. `desk.skins.tile` is a small one for lists, `desk.skins.size` the real size, and `desk.models.picture("beast_brute")` a small picture of a model.

`desk.strikes(from, ray)` says what a ray in the 3D view hits. It knows the real models, unlike `pick::space`, which knows only walls and boxes.

To ask for a texture, call `browser::pick(desk, "your.field")`, and in later frames `browser::picked(desk, "your.field")`, which gives the name once.

`ui.ask` puts a question whose first button has the keyboard. It is for what the person has just begun. A question that comes by itself, or that can throw work away, is `ui.ask_calmly`: Enter and Space do nothing until Tab chooses a button. Before it opens, `ui.hands_rest()` says whether nobody types.

## Things and connections

A new kind of thing is one line in the table of `plan/kinds.rs`. The list of things, the names in the views, Find and the page Selected take it from there. A new value is one line in `plan/fields.rs`.

Connections are never written by hand. `links::connect(plan, &from, to, &told)` leaves every other connection as it is, and says why if two things do not go together. `told` are the numbers that scripts use, `tools::connect::told(desk)` has them. Whoever removes rows goes through `rows::remove`, which takes the timers and counters along. Whoever moves or turns rooms asks `rows::with_inside(plan, &rooms, &but)` once, before the first change: it gives the rooms and everything that stands in them, without what is in `but` because it moves on its own. `desk.doc.slide` does it by itself.

Everybody who checks a plan calls `live::faults(plan, &sent, &textures)`, never `nxmap::inspect`, and shows `mend::sentence(plan, &problem)`. `sent` are the numbers that scripts set off: `desk.script.code.sent()` for the open map, `desk.script.code.sent_on(&desk.doc, file)` for any map. Then a door that only a script opens is right on every page: Problems, Campaign, Make ZIP and Publish.

`parts/map_sheet.rs` draws the page of a map for any plan file of the mod: `show(ui, name, area, desk, file)` returns its height.

## Which files belong together

| Area | Files |
| --- | --- |
| Tools and views | `tools/select.rs`, `stands.rs`, `room.rs`, `door.rs`, `block.rs`, `lift.rs`, `light.rs`, `cut.rs`, `draw.rs`, `draft.rs`, `grips.rs`, `handles.rs`, `pull.rs`, `magnet.rs`, `turning.rs`, `go.rs`, `plan/size.rs`, `plan/turn.rs`, `plan/corners.rs`, `plan/near.rs`, `parts/flat.rs`, `parts/space.rs`, `parts/strip.rs`, `view/wire.rs`, `view/pick.rs`, `view/mod.rs` |
| One side of a room or a block | `tools/sides.rs`: `all` lists the sides with their words, `choose` and `go` take one, `read` and the `set_` functions are its texture. `tools/pull.rs` pushes, `parts/sides.rs` is the page on the right |
| Toolbox, Map Explorer, Properties and faults | `parts/toolbox.rs`, `parts/explorer.rs`, `parts/column.rs`, `parts/values.rs`, `parts/shelf.rs`, `parts/checks.rs`, `parts/find.rs`, `parts/map_sheet.rs`, `parts/sides.rs`, `parts/stock.rs`, `parts/ties.rs`, `tools/thing.rs`, `tools/connect.rs`, `view/links.rs`, `plan/kinds.rs`, `plan/fields.rs`, `plan/about.rs` (the sentence for each row), `plan/links.rs`, `plan/mend.rs` |
| Textures, models and light | `view/scene.rs`, `view/skins.rs`, `view/about.rs`, `view/models.rs`, `view/sky.rs`, `view/light.rs`, `plan/faces.rs`, `parts/hand.rs`, `parts/browser.rs`, `tools/texture.rs`, and the part for `Tool::Texture` in `parts/strip.rs` |
| Scripts | `code/`, `luau.rs`, `parts/script.rs`, `parts/pieces.rs`, `parts/log.rs` |
| Campaign, start and sharing | `parts/campaign.rs`, `survey.rs`, `fresh.rs` (new mods and maps, the start page of Classic), `home.rs` (the Start Page of the new window), `last.rs` (what was open last, with its picture), `papers.rs`, `story.rs`, `share.rs`, `reel.rs`, `play.rs`, `doc/disk.rs`, `doc/manifest.rs`, `doc/starts.rs`, `doc/numbers.rs`, `make.rs`, `starts/` |
| Looks, first start and tour | `look.rs`, `frame/`, `ui/skin.rs`, `parts/first.rs`, `parts/tour.rs` and `parts/tour/`. The plans are in [docs/editor/looks.md](../docs/editor/looks.md) and [docs/editor/tour.md](../docs/editor/tour.md) |
| Used by all of them | `doc/mod.rs`, `doc/keeper.rs`, `live.rs`, `plan/rows.rs`, `plan/patch.rs`, `parts/work.rs`, `desk.rs`, `commands.rs`, `frame.rs`, `lib.rs`, `ui/`, `paint/` |

A few places where areas meet:

- Turning and mirroring rows is in `plan/turn.rs`, textures of sides are in `plan/faces.rs`. `plan/rows.rs` stays small.
- Every move, copy and paste goes through `rows::shift_all`. Its last argument says whether textures stay on their walls. `desk.doc.lock` is the button for it.
- Things of the game are boxes in `live.rs` (`half_size`), for the flat views and for things without a model. The 3D view draws the model where there is one.
- The light goes on top of the faces as a second set of places in a picture (`Mesh::set_lit`). A face that is newer than the light gets the mean light of its thing until the next one is ready. The full light goes through `make::Shelf`, which keeps finished maps, so F9 and the ZIP find it there.
- Whoever starts the game calls `desk.log.begin(run, level)` and `desk.log.add(line, most)`. The log pane shows it. `desk.play.errors` has the lines of scripts that failed.
- `code::fresh(desk)` writes `scripts/map.luau` and the names of the maps if a script needs them. It stands before each save, run, ZIP and copy.
- `desk.script.go = Some((file, line))` opens the script window at a line. `desk.script.faults` has the mistakes in all scripts, for the list of problems. `code::about(desk, &place)` says in words what the scripts do with a thing.
- A new function of Nextural for scripts needs three lines here: its type in `sdk/nextural.d.luau` as before, a sentence in `code/help.rs`, and in `code/faults.rs` what it cannot do.
- `desk.campaign.trip = Some(Trip { file, place, at })` opens a map and goes to a thing or a point in it, also from another page.
- `campaign::write(desk, words, |text| ...)` is an undoable change of `mod.txt`. `Doc::bring` changes, adds and removes several files in one step. A removed file stays on the disk until Save, `doc.gone()` names those that wait. Whoever lists a folder of the mod leaves them out. A file that takes the place of another one waits for Save too, `doc.has(file)` says whether a file is there once everything is saved.
- `papers::open(desk, file)` opens a file of the mod in the script window.
- `map_sheet::names(sheet, name, &row, desk)` draws the rows title, music and sky, on the page Map and on the campaign page.
- The pages are `Page::{Map, Campaign, Publish}`. Ask for `== Page::Map`, not for `!= Page::Campaign`. While `desk.campaign.films` is true the game belongs to the film, and Play waits.
- Publishing goes through the crate `nextural-publish`. `--site http://127.0.0.1:PORT` lets Quarry talk to a site on this computer, for tests. With `--drive` it never asks nextural.dev.
- `quarry --watch` is the guard that `nxrun` needs beside a running game.
- `parts/sample.rs` holds made-up content for `--sample`. The tests of the window use it.

## Test it

`make test-editor` runs the checks of the code and the tests without a window. Anything that works on a plan, a text or numbers gets a test beside it. `doc/mod.rs` has a bench with a mod in a temporary folder.

`make test-editor-window` uses the real window on a display of its own. Each file `editor/tests/<name>.txt` is one run, with the steps from [drive.md](../docs/editor/drive.md). Names that start with `map-` get a real mod in the folder `rooms`, a copy of the example Two Rooms. The others run with `--sample`. A file `NAME.sh` is started with the path of the program, for tests that need two programs or a crash. All of them run at the same time, each with its own home folder.

```
size 1920 1080
open rooms
until Opened rooms
click 1251,232
drag 1251,232 by:49,28
see across +448
do edit.undo
picture after.png
```

A step waits until the shape and the textures are up to date. The faults come half a second after the last change, so wait for them with `until , checked`.

The test displays have no game, so textures are plain there. To see them, name the folder of the game. It is only read:

```bash
editor/tests/stage 1920x1080 build/editor/quarry --game /path/to/Zortch --drive steps.txt
```

`play-tour` is the only test that plays. It begins on the page of the first start and takes the look that is named at the end, or Classic. Then it goes through the whole tour with the real mouse and keyboard: it clicks what is in the red frame until the note says what to do in the map. It plays the first map in the game until the end screen comes, builds the second room, plays through the door that opens when the monster is dead, and makes the ZIP. The program has to lie in an unpacked package, with Foehn and Nextural beside it. It needs `openbox`, `xdotool`, ImageMagick and `unzip`, has no network and no sound, and takes about two minutes. The pictures are put into `play-tour-classic`, where you start it.

The Windows program goes through the same test if a script that starts it in Wine stands in the place of `quarry`. The script has to make `$XDG_DATA_HOME/quarry` a link to `AppData/Local/quarry` of its Wine folder, because the test reads the log of the game there. Wine 11 can hang while the window opens, because `stage` asks for drawing without a graphics card. The value `UseEGL` with `N` in `HKEY_CURRENT_USER\Software\Wine\X11 Driver` helps.

```bash
editor/tests/play-tour quarry-linux/quarry /path/to/Zortch classic
```

The Windows program can be tried in Wine with the same steps. Give Wine a prefix of its own. On the display of `stage`, which draws without a graphics card, Wine 11 hung before the window opened. It worked with a display that uses the integrated graphics, without `LIBGL_ALWAYS_SOFTWARE`, and with a virtual desktop set in Wine. Without the virtual desktop it needs a window manager on that display, like `openbox`.

The game that Play starts there needs a sound output, or `ALSOFT_DRIVERS=mmdevapi` with a silent device behind it. A PipeWire of its own is enough: start `pipewire` with a null sink in its configuration, `wireplumber -c policy.conf` and `pipewire-pulse` on the display of `stage`, and set `Audio` to `pulse` in `HKEY_CURRENT_USER\Software\Wine\Drivers`. With `ALSOFT_DRIVERS=null` it crashes as soon as a monster makes a sound, because of the OpenAL library that comes with the game. [Testing online play](../docs/spec/online.md) has the reason. The same library still crashes when the game closes. Put `winedbg.exe=d` into `WINEDLLOVERRIDES`, or the crash window of Wine keeps the game open and Quarry waits.

In Wine Quarry fills the screen itself (`Window::spread`). Wine gives a maximised window without a frame a second title bar and a wrong size when a window manager of Linux is running. On Windows and Linux the system does it.
