# Without the editor

You can write a map as a text file and build it in a terminal. This page starts with nothing and ends with the same small map as [Make a map](make-a-map.md): two rooms, a door, a shotgun and three enemies, and an exit that opens when all three are dead. You need no programming, only a text editor and a terminal.

This is the longer way. [Quarry](editor.md) draws the same map with the mouse and writes the same file. The text file is good to know if you want to write maps with a program of your own, or if Quarry does not run on your computer. You can change over at any time: in Quarry choose **File, Open** and take the `mod.txt` of your mod.

[Install Nextural](../../README.md#install) first. Open a terminal in the unpacked download, the folder that holds `bin`, and tell it once where the game is:

```sh
GAME="/path/to/Zortch"
```

On Windows use PowerShell, write `$GAME = "C:\path\to\Zortch"`, and leave out `mkdir -p`: `mkdir` alone does the same. All other commands on this page are the same there. Windows Vista has no PowerShell of its own. There, use the command prompt: write `set GAME=C:\path\to\Zortch`, then `%GAME%` in place of `$GAME`, and start the programs with a backslash, `bin\nxmap` and `bin\nextural-check`. Save the texts with WordPad as plain text, or with Notepad.

## 1. A folder for the mod

A map belongs to a campaign, and a campaign belongs to a mod. Make the folder of the mod right where the game looks for it, with a folder for the map inside:

```sh
mkdir -p "$GAME/mods/my_map/maps/map_yard"
```

Save this as `mod.txt` in the folder `my_map`. The folder and the `id` must have the same name.

```ini
format = 1
id = my_map
title = My Map
version = 1.0.0

[campaign main]
title = My Map
episode = one

[episode one]
title = My Map
maps = yard ending

[map yard]
title = The Yard
```

`maps` lists the maps in the order of play. This campaign has one, `yard`. Its folder is called `map_yard`. Every list closes with the word `ending`.

## 2. Draw the rooms

A map is written as a plan: a text file that says where the rooms are and what stands in them. Save this as `plan.txt` in the folder `map_yard`. It is written in JSON: watch the brackets, and put a comma between two things but none after the last one.

```json
{
  "start": {"at": [0, 0, 640], "angle": 0},
  "exit": {"at": [0, 0, -1664], "angle": 180, "label": "leave"},
  "rooms": [
    {"name": "landing", "min": [-256, 0, 0], "max": [256, 448, 768]},
    {"name": "yard", "min": [-832, 0, -1728], "max": [832, 768, -64]}
  ],
  "doors": [
    {"from": "landing", "to": "yard"}
  ],
  "lights": [
    {"at": [0, 384, 384], "lamp": "lightplate1"},
    {"at": [-416, 704, -896], "radius": 2000, "lamp": "lightplate1"},
    {"at": [416, 704, -896], "radius": 2000, "lamp": "lightplate1"}
  ]
}
```

A place is always three numbers, `[x, y, z]`. `y` is the height, and the floor of these rooms is at 0. A room is a box between two corners, `min` and `max`. The player is 64 wide and 160 high, so the first room is 8 players wide. `angle` 0 looks towards smaller `z`, 180 towards larger `z`. The two rooms are 64 apart: that is the wall between them, and `doors` cuts an opening with a door through it.

## 3. Build and check

```sh
bin/nxmap build "$GAME/mods/my_map/maps/map_yard/plan.txt" "$GAME/mods/my_map/maps/map_yard"
bin/nxmap check "$GAME/mods/my_map/maps/map_yard" "$GAME"
bin/nextural-check "$GAME/mods/my_map"
```

`build` writes the map beside its plan. `nxmap check` walks through it and says what is wrong with it, for example an exit that nobody can reach. It prints `[]` when it finds nothing. `nextural-check` looks at the mod as a whole and ends with `PASS`. Before that it prints the names of the wall pictures that have to come from the game, because it does not look into the game. `nxmap check` has done that. A mistake in the plan is named with its place, and then nothing is written.

## 4. Play it

1. Start the game and choose **MODS**. Click **My Map**, then **Enable**.
2. Close the game and start it again. Mods are loaded only when the game starts.
3. Choose **MODS → Campaigns → My Map**, then **New**. A click on **Skill** changes the difficulty.

You stand in the small room. Walk up to the door, which opens by itself, and cross the yard to the button on the far wall. Stand right in front of it until the word `LEAVE` appears, and press the use key, normally E. The map ends. If **My Map** is not in the list, look at **Not loaded** on the same page.

The mod stays enabled from now on. To change the map, close the game, build again and start it: the game looks at the files of a mod only when it starts.

## 5. Enemies, and an exit that opens when they are dead

Two changes in `plan.txt`. Give the exit a `tag`:

```json
  "exit": {"at": [0, 0, -1664], "angle": 180, "label": "leave", "tag": 7},
```

An exit with a `tag` is locked until something sends that number. Then put things into the rooms. Add this after the `]` that closes `lights`, with a comma between the two:

```json
  "actors": [
    {"kind": "gun_shotgun", "at": [0, 0, 384]},
    {"kind": "ammo_shell", "at": [128, 0, 256]},
    {"kind": "food_soda", "at": [-128, 0, 256]},
    {"kind": "beast_brute", "at": [-512, 0, -1408], "angle": 180, "sends": 6},
    {"kind": "beast_brute", "at": [512, 0, -1408], "angle": 180, "sends": 6},
    {"kind": "beast_brute", "at": [0, 0, -1408], "angle": 180, "sends": 6},
    {"kind": "toastcounter", "at": [0, 0, -960], "tag": 6, "sends": 7}
  ]
```

This is the chain: every brute sends 6 when it dies. The `toastcounter` listens to 6 and counts. When no enemy that sends 6 is left, it shows `Sector secure!` and sends 7, and 7 unlocks the exit. Any other whole numbers from 1 to 1,000,000 do as well, as long as they match.

Close the game, build and check again with the three commands of step 3, start the game and choose **New** once more. The button does nothing until the third brute is dead.

## Other goals

| The exit opens when | What to write |
| --- | --- |
| A switch is pressed | `{"kind": "switch_1", "at": [-768, 0, -896], "angle": -90, "sends": 7}` in `actors`. It goes on the wall behind it. |
| The player gets to a place | `"triggers": [{"kind": "trig", "min": [-832, 0, -1728], "max": [-512, 256, -1408], "sends": 7}]` |
| Your script says so | `world.trigger("7")` in the script of the mod. See [scripting](scripting.md). `nxmap check` does not read scripts, so it says that nothing sends the tag. `check_mod`, Quarry and the check before publishing do read them. |
| All enemies are dead and the player is locked in with them | The plan [lockin.json](../design/examples.md#a-locked-arena) |

## The files of a map

`nxmap build` writes all of them. A map from elsewhere needs the same ones in its folder:

| File | What is in it | Without it |
| --- | --- | --- |
| `map.mdx4` | Walls, floors and ceilings | The map cannot be played |
| `map.surf` | Which picture is on which wall | The walls have no pictures |
| `map.zone` | Start, exit, enemies, things, doors, triggers | No start point, no weapon, no exit |
| `lmap_big.png` or `lmap.png` | The baked light | Everything is evenly bright |
| `moverData.mdv4`, `mover.script`, `*.pbin` | Doors, lifts and other moving parts, if the map has any | They are missing |

A row of `map.surf` names its picture with `skin="tile157"`, without `.png`. The game looks for `tile157.png` in the folder of the map, then in `mapskin/` of the mod, then among its own pictures. A name that is nowhere gives walls without a picture. The page of the mod under **MODS** and `mods/loader.log` name it, and so does `nxmap check`.

The game has a map editor of its own, `editor/xed.exe` with the manual `editor/xed.html` in the folder of the game. Copy the files that it exports into `maps/map_<name>/`. `nxmap check` reads the maps of both.

## Next steps

- [Make a level](levels.md): stairs, windows, lifts, keys, sky, textures and everything else a plan can hold.
- [One good room](../design/room.md): what makes a room fun, with a finished plan to change.
- [Campaigns and episodes](campaigns.md): more maps, music and sky.
- [Quarry, the map editor](editor.md): the same files, drawn with the mouse.
