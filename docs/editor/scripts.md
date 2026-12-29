# Scripts in Quarry

F4, or View, Script, opens the script. In the new window it is a tab beside the map. The two tabs at its foot, **Script** and **Beside the map**, give it the whole width or half of it. On the campaign page F4 opens the script of the selected map. What it writes are ordinary scripts of the mod, the ones that [Script a mod in Luau](../sdk/scripting.md) describes. They work without Quarry too.

## Without writing code

With the script open, the Toolbox has the group **Script** at its top. These are ready pieces. In Classic they are in the right column. F4 takes the Pointer for that. Choose a thing in a view, click when it should happen ("is used", "dies", "someone comes near") and then what should happen:

| Piece | What it does |
| --- | --- |
| show a message | large words in the lower middle of the screen. Type to replace them |
| open something | a door, gate or force field. Pick it from the list, or click it in a view |
| let an enemy appear | choose the enemy, then click the place |
| give something | a weapon, ammunition, food, armour |
| start a sound | a sound, an earthquake, an explosion |

With nothing chosen the pieces are for the start of the map. Each piece is one step for undo. Several pieces after each other go into the same place, in the order of the clicks.

Properties says under "In the script" what the script does with it. A click there shows the lines.

Some pieces need a small change on the map, and make it in the same step:

- "open something" gives the thing a number if it has none. A door that opens by itself becomes one that waits for a signal, as with a connection.
- "is used" needs a sign that a script can see, because the game tells no script about a button. Quarry puts a tiny lift into the solid ground below it, which moves when the button is used. It is not drawn, and it goes when the button goes.

## Three places

| Tab | File |
| --- | --- |
| This thing | the script of the map, `scripts/MAP.luau`, with the lines of the chosen thing in front and the rest pale. A map whose name is taken by another script (`map`, `main`, `story`) has it in `scripts/maps/MAP.luau` |
| This map | the same file |
| Whole mod | the `script` of `mod.txt`, or `scripts/main.luau` |

When the script has the whole width, a list at its right has every script of the mod with its events. The Map Explorer has them too, under **Scripts**. A file comes into being with the first letter that is typed. The line in `scripts/main.luau` that loads the script of a map is written with it.

## Writing

- Colours and line numbers. Brackets, quotes and `end` close themselves.
- Names while typing: every function of Nextural, the events, the kinds of enemies and things, the maps, and the things of this map by the names they have in Quarry. Enter or Tab takes one, Ctrl+Space asks for them.
- What a function wants, while its values are typed.
- Mistakes are underlined about half a second after the last letter, in words. They also stand in Problems. Quarry checks more than the game does: names that are not on the map, functions that do nothing in some events, a door that no script can open. Repair, beside the words, puts in the right name, or changes the thing on the map so that the script works.
- Click a name to see the thing in the views. When you rename it, Quarry changes calls such as `map.thing("Hollow")` in the same undo step. It leaves names made by code, such as `"Hollow" .. " 2"`, alone. If another program puts the things of a map in another order, the names stay with their things.
- If two maps use the same plan, renaming a thing changes its name in both map scripts. This also works when one plan is a link to the other.
- Cut a thing and paste it back into the same map to take its script with it. If its name is taken, Quarry gives it a free name. Undo Paste and you can paste it again. Undo Cut and the script stays with the original.
- **Name** and **Place** above the text: the next click in a view puts a name or a place there. A cross in the views marks a place written as `vector.create(x, y, z)` with three numbers. Each view shows up to 60 places and any on the current line. The label gives the line number. In a narrow window only their pictures are there, an arrow and a cross.
- While you type, the bottom bar shows the line and column. A tab goes to the next multiple of four spaces.
- Help, Script functions has all functions with a sentence each. A click puts one into the script.

| Key | |
| --- | --- |
| Ctrl+F, Enter, Shift+Enter | find, next, previous |
| Ctrl+Space | names that fit here |
| Ctrl+/ | turn lines into a note, and back |
| Tab, Shift+Tab | move lines right or left |
| Ctrl+Z, Ctrl+Y | the same history as for the map |
| Esc | closes the list, then the hint, then leaves the text |

[Keys and mouse](keys.md#in-the-script-window) has the rest.

"Open in another program", the last picture above the text, gives the file to the editor of the system. Quarry takes in what is saved there.

## The helper

Scripts made here start with this line:

```lua
local map = require("map")("hall")
```

`scripts/map.luau` is a small script that Quarry puts into the mod. `scripts/names/hall.luau` holds the names, places and numbers of the things of that map, and is written anew with each save, each start of the game and each ZIP. That also covers changes that another program made to the plan: Ctrl+S brings the names up to date even when nothing is unsaved. Both belong into the mod and into its ZIP. If a mod has a `scripts/map.luau` of its own, Quarry leaves it alone and offers no names.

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

**Script output** at the bottom of the window has what the scripts said in the last run: `print`, `log.info`, warnings and every error, while the game is still running. In Classic it stands below the text. The Log beside Problems has the whole run, with the lines of the game. Lines that repeat are counted. A click on an error goes to its line, and that line keeps a red number until the next run. A click on the name of a thing shows the thing. A script that is saved while the game runs is read again by the game at once.
