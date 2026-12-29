# Scripts in Quarry

Press F4 or choose View, Script. In the new window, the script opens in a tab beside the map. Use **Script** at the bottom for the full width or **Beside the map** for half. On the campaign page, F4 opens the selected map's script.

Quarry writes ordinary mod scripts like the ones in [Script a mod in Luau](../sdk/scripting.md). They work without Quarry too.

## Without writing code

F4 selects the Pointer and shows ready-made pieces under **Script** at the top of the Toolbox (right column in Classic). Select a thing in a view. Click an event such as "is used", "dies" or "someone comes near", then choose what happens.

| Piece | What it does |
| --- | --- |
| show a message | large words in the lower middle of the screen. Type to replace them |
| open something | a door, gate or force field. Pick it from the list, or click it in a view |
| let an enemy appear | choose the enemy, then click the place |
| give something | a weapon, ammunition, food, armour |
| start a sound | a sound, an earthquake, an explosion |

If nothing is selected, the pieces run at the start of the map. Add several in a row and they run in the order you clicked them. You can undo each one separately.

Look under "In the script" in Properties to see how the script uses the selected thing. Click to jump to the lines.

Some pieces also change the map when you add them.

- "open something" gives the thing a number if it has none. A door that opens by itself becomes one that waits for a signal, as with a connection.
- The game doesn't tell scripts when someone presses a button. For "is used", Quarry hides a tiny lift in the solid ground below the button. The script can detect the lift moving when you press the button. Delete the button and the lift goes too.

## Three places

| Tab | File |
| --- | --- |
| This thing | The map script, `scripts/MAP.luau`. Quarry highlights the lines for the selected thing and dims the rest. If another script already uses the map name (`map`, `main`, `story`), look in `scripts/maps/MAP.luau` |
| This map | the same file |
| Whole mod | the `script` of `mod.txt`, or `scripts/main.luau` |

In the full-width view, the list on the right shows all the mod's scripts and their events. You'll also find them under **Scripts** in Map Explorer. When you start typing, Quarry creates the file and adds a line to `scripts/main.luau` to load the map script.

## Writing

- Colours and line numbers. Brackets, quotes and `end` close themselves.
- Quarry suggests Nextural functions, events, enemy and thing types, map names and the names you've given things on this map. Press Enter or Tab to accept a suggestion. Ctrl+Space brings up the list.
- As you type a function call, Quarry shows the arguments it expects.
- Pause for about half a second and Quarry underlines mistakes. You'll see an explanation there and in Problems. Quarry can spot errors the game misses, such as a name that isn't on the map, a function that does nothing in this event or a door no script can open. Click Repair beside the message to correct the name or change the thing on the map.
- Click a name to see the thing in the views. When you rename it, Quarry changes calls such as `map.thing("Hollow")` in the same undo step. It leaves names made by code, such as `"Hollow" .. " 2"`, alone. If another program puts the things of a map in another order, the names stay with their things.
- If two maps use the same plan, renaming a thing changes its name in both map scripts. This also works when one plan is a link to the other.
- Cut a thing and paste it back into the same map to take its script with it. If its name is taken, Quarry gives it a free name. Undo Paste and you can paste it again. Undo Cut and the script stays with the original.
- **Name** and **Place** above the text: the next click in a view puts a name or a place there. A cross in the views marks a place written as `vector.create(x, y, z)` with three numbers. Each view shows up to 60 places and any on the current line. The label gives the line number. In a narrow window only their pictures are there, an arrow and a cross.
- While you type, the bottom bar shows the line and column. A tab goes to the next multiple of four spaces.
- Choose Help, Script functions for a short description of each function. Click one to insert it in your script.

| Key | |
| --- | --- |
| Ctrl+F, Enter, Shift+Enter | find, next, previous |
| Ctrl+Space | names that fit here |
| Ctrl+/ | turn lines into a note, and back |
| Tab, Shift+Tab | move lines right or left |
| Ctrl+Z, Ctrl+Y | the same history as for the map |
| Esc | closes the list, then the hint, then leaves the text |

[Keys and mouse](keys.md#in-the-script-window) has the rest.

"Open in another program", the last icon above the text, opens the file in your system editor. Save there and Quarry picks up your changes.

## The helper

Scripts made here start with this line:

```lua
local map = require("map")("hall")
```

Quarry adds `scripts/map.luau` to the mod. For this map, `scripts/names/hall.luau` lists the name, position and number of each thing. Quarry rebuilds that list when you save, start the game or make a ZIP. If you edited the plan in another program, press Ctrl+S to update the names even if Quarry shows no unsaved changes.

Include both files in your mod and its ZIP. If the mod already has its own `scripts/map.luau`, Quarry leaves it alone and doesn't offer names.

```lua
map.on("map_start", function()
    map.say("Find the lever.")
end)

map.thing("Lever"):when("used", function()
    map.thing("Gate"):open()
end)

map.thing("Guard"):when("near", function()
    world.spawn("beast_gunbot", vector.create(0, 0, 640))
end, 400)
```

| Line | What it does |
| --- | --- |
| `map.on(event, run)` | like `on`, but only while this map runs |
| `map.say(words)` | shows the words large in the lower middle of the screen, for three seconds and longer the more there is to read. "Show a message" writes this. `ui.message` is a small line at the top left that is gone after two seconds |
| `map.thing(name)` | a thing of the map |
| `thing:when(what, run, distance)` | `dies`, `taken`, `used`, `entered`, `near`, `moves` or `returns`. The distance is for `near`, 300 if there is none |
| `thing:open()`, `thing:start()` | sets it off. In `map_start` it waits for the first ticks, because the game does not hear it earlier |
| `thing.alive`, `thing.moved` | is it still there, has it left its place |
| `thing.at` | where it stands on the map |
| `thing.entity` | the thing in the running game, or `nil` |

## The last run

Watch **Script output** at the bottom of the window while you play. In Classic it's below the script. You'll see `print` and `log.info` output from the latest run, along with warnings and errors. For the full log including game messages, open Log beside Problems. Repeated lines have a count.

Click an error to jump to its line. The line number stays red until the next run. Click a thing's name to see it on the map. Save the script while playing and the game reloads it straight away.
