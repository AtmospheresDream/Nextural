# Measuring large maps

See the [three-run results](large-map-results.md) for every example and the two stress cases.

Run on Linux, on the same machine, in the same power mode. Use the same processor set, driver, game copy and display size on both revisions. Keep the source plans unchanged. A full run builds each map three times, so allow space for three copies of all the output.

## Opening, edits and building

From the repository root, with SDL3 built as in the editor build notes, choose a new output directory. These commands use CPUs 22 to 29 on the test laptop.

```sh
work=$(mktemp -d)
export CARGO_TARGET_DIR="$work/target" SDL3_DIR="$PWD/build/sdl3"
cargo build --offline --locked --manifest-path editor/Cargo.toml --profile quick --example large_maps --bin quarry -j5
export PATH="$CARGO_TARGET_DIR/quick/examples:$PATH"
taskset -c 22-29 editor/tests/large-maps "$CARGO_TARGET_DIR/quick/examples/large_maps" "$work/results"
```

The test collects the plans under `$work/results/plans`. Each run writes its own copy under `$work/results/1`, `2` or `3`. Drain ×5 repeats the rooms and entities along X at 8,192 unit intervals. Drain ×20 stacks four such sets 6,144 units apart. Names and references move together. All copies share one start, exit, picture list and the original surface overrides. These disconnected stress cases test scale, not progression.

Read the columns of `times.tsv` in this order. Times are in milliseconds.

1. Name, document open including reading JSON, geometry, wire bodies, 3D batches.
2. Turn the start, undo that turn, change the first wall material, save that edit. These time document commands separately from preparing the next preview.
3. Peak resident KiB of the test process so far. This excludes the window, graphics driver and bake.
4. Build the original plan with Draft lighting through the last file write, static triangles, editor bodies, batches and status. A failed build measures time to rejection.

For final lighting, run `large_maps "$plan" "$newdir"` with a plan from `$work/results/plans` and a fresh output directory. Take the middle of the three values for each column. Compare all files of each successful map with `diff -r` against the same run on the base revision, with both output trees outside the mod.

## Window

Use a private Intel display at least 1280 × 720. Set `game` to the path of a private game copy and `plan` to a file under `$work/results/plans`. Set the audio driver to dummy. Run once per plan.

```sh
editor/tests/large-views "$plan" > "$work/drive"
env vblank_mode=0 taskset -c 22-29 /usr/bin/time -f 'RSS %M' "$CARGO_TARGET_DIR/quick/quarry" --game "$game" --drive "$work/drive"
```

The script uses Classic at 1280 × 720 and the opening camera. It enlarges Top first and 3D second. In each view discard the first report, which includes the layout change. Take the middle of the next three whole-frame medians. They include the window swap. RSS is peak resident KiB for the whole editor process.

## Game

Measure the actual game in a disposable copy with no account files. Work offline, with a private display, muted sound, OpenAL's null driver and no Steam. Use the native Foehn test host. To add the timer, copy the source tree into the scratch directory and run these commands there.

```sh
cp editor/tests/large-pages.inc foehn/src/
cp editor/tests/large-count.inc foehn/src/counts.inc
sed -i '/^const Export gl_exports/i #include "counts.inc"' foehn/src/gl.cpp
cat editor/tests/large-game.inc >> foehn/tests/drive.cpp
sed -i '/sdl.GL_SwapWindow(w->sdl);/a\    extern void sample_swap(); sample_swap();' foehn/src/user.cpp
make -C foehn -j3 build/foehn-test
```

Use `SETSCREEN 1024 768 0`, `SETMUTE 1`, `VSYNC 0`, `SETMSAMP 0` and `SETFRAMEMODE 999` in the copy's settings.conf. Copy a successful build's map folder to a fresh `custom/map_fast1` in that copy and put the single word `fast1` in `samples.txt` in the game copy beside `Zortch.exe`. Run `vblank_mode=0 FOEHN_TEST=/dev/null foehn/build/foehn-test "$game/Zortch.exe"` three times, each time in a new process. Use a new short name for each map. Check the world record for the expected map, a player with health and a running game. A sample line contains the name, microseconds from map request to the first swapped frame with a player after the new world buffers have been allocated and drawn, median microseconds between 121 swaps after 30 warm-up frames, process peak resident KiB, median array and element draws, and median submitted array vertices and element indices. The last two counters exclude immediate mode. Take the median of each column across starts. This tests loose map files without campaign scripts, loader or menu setup. It does not measure reaching the exit.

## Seeing the work

With a themed layout, open Outskirts in Split. The line at the foot of the 3D view selects the room with the most static triangles and looks across it from above if there is a clear view. It appears from 2,500 triangles in one room and leaves out invisible surfaces. It counts triangles. A slow material can cost more than a large number of simple faces. To test it, use the drive from `editor/tests/large-detail "$plan"` on a copy of Outskirts. Check that the two eye positions differ, that canyon is selected and that undo restored the original map setting.

The editor groups adjoining triangles by room and material. It projects the overlap of neighbouring air volumes as a possible opening. Successive openings narrow the view. Multiple paths to the same room widen it. Opaque pieces go in near to far order. Other passes keep their order. Selected things remain available. The plan views keep lines and fills for an extra quarter of the visible width and height on every side. Panning past that margin refreshes that view.

This is conservative for ordinary rooms and doorways. Bounding boxes can let a piece through that an angled wall will hide. A closed moving door does not seal a passage for this test. Crossing the camera plane widens the opening. Outside the map, above 2,048 air volumes, above 32,768 links or after 16,384 visits the editor uses the camera view alone. The full map remains available for picking, collision, undo and checking.

## What gets saved

The JSON plan is still the source. Git, scripts, nextural-mcp and the game builder need no other input. Quarry keeps the most recent cut of each brush in its preview worker. It tests the ordered list of touching brushes and their shapes before reusing a cut. Moving a solid out of a room invalidates the old neighbours as well as the new ones. Changing a material can reuse a cut. Renumbering many objects can cause extra misses. Welding across a seam, making the final mesh and uploading it still run for the whole preview.

Quarry also keeps up to sixteen small files called `made/faces-xx.qtri` in its own data directory. They can be removed with the editor closed. A slot is chosen by map name. A clash only loses work. There is no file in the mod, no extra part in a ZIP and no game reader. The light worker keeps its own chart data. Reflections belong to the optional `map.nxr` file. Pictures and models stay with the asset cache.

Each file is at most 4 MiB. It starts with the eight ASCII bytes `QTRI0001`. At most 16,000 records follow, sorted by fingerprint. A 32 byte SHA-256 of the preceding bytes ends the file. Each record holds the following data.

* A 32 byte SHA-256 of the ordered corners of one welded face, each XYZ coordinate an IEEE 754 little-endian double. This fingerprints the part of the plan that decides that cut. Even a new point from a neighbouring wall changes it.
* One byte giving the number of triangles, 6 to 253.
* That many bytes, each the index of the corner to remove in the remaining ring. The two neighbours and that corner make one triangle.

The preview always gets positions, materials and object references from the plan. It checks file type, length, version, checksum, duplicate keys, every step against the shrinking ring, the corner count and triangle orientation. Broken data is a miss. A checksum detects damage and provides no authenticity. A game build never reads these files. The cache keeps only rings that replay exactly after the first cut. Bump the version if the ear selection rule changes.

Use `large_maps "$plan" "$newdir" --pieces` for the geometry passes. The columns give the plan, first preparation, opening with a saved file, changing a wall with the live cache and file bytes. The test compares the reopened result with the first and the edited result with an independent fresh build.

## In the game

**Optimise** is in the properties of the whole map. The JSON field is `compact`. Its absence means off. Quarry sets it on new templates and leaves it alone on copies. Disabling it keeps the old surface grouping and visibility rules. The separate `sectors` switch still disables subdivision.

The builder groups opaque faces with the same texture and surface type in nearby small rooms. It preserves special passes, seams, texture coordinates and light charts. A 1,536 unit grid groups rooms by centre, excluding rooms larger than a cell on any axis. Very large groups would stay visible through too many different doors. Long horizontal visibility boxes are halved down towards 2,048 units while there is room. The old budget is 512 visibility boxes. New maps may use 1,024 with at most 15 face neighbours each, no overlap and at most 4,095 zone rows in total. The builder falls back to the previous split or one box if needed. See [the limits](../design/performance.md).

In a themed layout, when a room has at least 2,500 triangles, the 3D view shows **Go there**. Click it to see the room with the most triangles.

Do not page a stock level in by cutting its files apart. Surface ranges index one static mesh. Collision, vis boxes, movers, scripts and the lightmap refer to the whole level. Delaying reads of part of that mesh would also require changes to collision and references at run time. The game trials include stock models and pictures. They do not isolate texture or model reads and do not establish a saving from streaming either one.

## Paired trials

Keep a copy of the original editor and the original measurement binary. Run each plan in both builds on the same display. For the command comparison use the original first in rounds one and three, and the new build first in round two. Give each process its own scratch directory. For the window comparison run the three frame samples in the original window first, then repeat in the new one. The opening camera, pointer positions and view sizes must match.

For the game, build the unchanged plan and a scratch copy with `"compact": true` in Draft. Test each in a fresh process. Then close the editor and repeat the frame comparison with both versions in the same game process. Give the copies the names `adrain`, `bdrain`, `adrain5`, `bdrain5`, `aoutskirts` and `boutskirts`, where a is the original. Put all six names in that order in samples.txt for the first and third starts. Swap a and b within each pair for the second start. Take the middle frame time and draw counts for each name. Successive maps share loaded assets and process high water. Only compare loading and peak memory in fresh processes.

To time file reuse without keeping the first mesh in memory, use separate processes. Set `first` and `next` to two unused directory paths. Run once to make a reference file and then take three pairs in new scratch directories. Reverse the order in the second pair. The timing starts after document open and includes reading and checking the saved cuts in the second command.

```sh
large_maps "$plan" "$first" --first
large_maps "$plan" "$next" --reopen "$first/faces.qtri"
```

## Opening a large plan

From 64 rooms or 1,500 places Quarry starts at the saved eye or the player start. It takes up to 16 rooms within 1,200 units of the nearest room and includes nearby objects and doorways. Empty slots keep the original selection numbers. Both views mark this as a partial map. The plan remains editable. Finishing the map leaves the camera where the user put it.

The complete pass uses saved cuts. Checks take the same prepared model if the exact plan is still current. Hiding objects, changing the plan or simplifying non-ASCII names for display prevents that hand-off. In 3D each visible group has its own buffer. Groups can change order after an edit. A fingerprint locates the previous buffer and an exact corner comparison decides whether to reuse it. Light coordinates are fitted separately.

Use `large_maps "$plan" "$newdir" --near` on each stress plan. The output gives nearby objects and triangles, time to prepare them including bodies and draw groups, time for all geometry, then checks with the prepared model and with a fresh model. Both checks must agree. For the window run use `open-near PATH`, `eye`, `picture PATH`, `whole` and another `eye` and `picture PATH` in a drive file. The first time printed by the driver includes the open command and the first partial view.

To repeat the wall edit, use a new copy of Drain ×5 or ×20 for each run. Generate the drive file with `editor/tests/large-near "$copy" "$pictures" > "$work/near.steps"`. Use absolute paths and a new picture directory. Run the window test above with this drive file three times. Record the arrival time of each output line. Compare the two eye readings after moving the camera. Check the wall changes from tile336 to tile315 before loading finishes, then returns to tile336 after undo.

Measure from `begin` to `changed` and `finished`. The driver waits for geometry and automatic light at `whole`. For undo measure from the last whole frame report before undo to `back`. The following report covers frames during that wait. Checks can still be running. Automatic lighting keeps its previous budget of 131,072 triangles. Above this the editor skips the automatic bake.

While geometry is pending, Explorer and the other views share one table of names for the current plan. Renaming or undoing invalidates it. The complete view has its own table. Explorer also refreshes when the full room list arrives without a change to the document.

## World buffers

**Load in parts** is the plan field `stream`. New templates select it. Existing maps need an explicit change. When the level exceeds both 32,768 vertices and 65,536 indices, the builder adds `stream="1"` to the root of `map.surf`. This optional attribute leaves the game file layout intact. The renderer follows the game's visibility lists. There is no distance cut that can lose a distant floor, reflection or skyline. Players can add `-fullworld` to the command line to load all surfaces at once.

The game still reads the complete CPU mesh. Collision builds a separate triangle grid. Doors, shots, actors and other players still have the whole world. Build 2008 keeps surface ranges, materials, collision, vis links, movers and lightmaps resident. Level saves have no GPU state. Each client starts again on map load. Stock maps, other builds, absent GL functions and ordinary maps use their existing uploads.

Nextural allocates a 1 MiB vertex buffer and a 256 KiB index buffer for the marked world. A draw copies the referenced vertex interval and rebases the indices. Further passes with the same range reuse it. Every 120 frames the renderer checks for unused ranges. It releases the old storage at the next world draw and fills visible ranges again. A range too large for the window, a second rollover within 16 frames, a graphics error or a game write such as a surface colour change restores the regular full buffers. Game arrays outside the world buffer pair keep their original drawing path.

Up to 393,216 triangles and 786,432 vertices are accepted in the world mesh. The cell-work budget remains 16,777,216. The game clamps one extra surface and zone row to 8,191 and 4,095 respectively. The complete ×20 plan still exceeds the row budget. Its first view and checks are useful editor tests. The game test below uses a separate fixture.

When the map exceeds 131,072 triangles, 262,144 vertices or 512 vis boxes, the builder marks `large="1"` in the same root. Quarry writes `format = 2` to the built mod. This requires Nextural 1.1.0-beta.11. For a standalone build set this in the mod's manifest before distribution. The old loader says the mod needs a newer Nextural.

### Repeating the round trip

Build the test host above, the loader DLL and the ordinary ×5 Draft map. Make the larger fixture from the output directory containing `map.mdx4`.

```sh
rustc --edition 2024 editor/tests/large-limit.rs -o "$work/limit"
"$work/limit" "$work/results/1/drain5/map" "$work/limit-map"
```

Use the test copy with the loader as `wsteam.dll`. Create a campaign called `sizes` with two maps, `five` and `max`. Use format 2. Copy the ×5 map and the fixture into their respective map directories. Enable only this mod. In the game copy, put `format = 1` and `enabled = sizes` on separate lines in `mods/active.txt`. Use `sizes__five` or `sizes__max` in samples.txt. Set the first line of the corresponding map.surf to `<vecsurf stream="1">` for the paged run and `<vecsurf stream="0">` for the control. The fixture is already inside a format 2 mod.

Set `MEASURE_PAGES=1` on the test host for 301 frames. For ×5 also set `JUMP=1`. The test moves both body and walking position 8,192 units on X after frame 59, then back after frame 235. Area masks 4 and 8 are the starting copy and its neighbour. The resident mask should go from 4 to c, then 8 and back to c. The wall and flat counters count X-constant and Y-constant triangles in the second copy. The write timer measures CPU time in buffer writes. Check the frame intervals on arrival too. Run three alternating pairs and take the middle of each set. Run `make test-world-pages` for rebasing, release, return and fallback checks without a window.

For a change of map, enable streaming on five, disable it on max and put `sizes__five sizes__max sizes__five` in samples.txt. Leave `JUMP` unset. The middle map should make two full uploads and the last one should return to the smaller buffers.
