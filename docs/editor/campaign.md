# A whole mod: maps, story, playing, sharing

## Begin

The **Start Page** is the first tab of the window, and View, Start Page has it at any time. Click a plan under **Begin a new mod with one of these maps** to start a mod with it. **Recent mods** lists your last ones, the newest first. In Classic the first window has the same, and the list is called Open again. New mod (Ctrl+N) asks for a name, a folder and one of eight maps to begin with: Empty, One room, Two rooms, Key and door, Under the sky, Corridor fight, Arena, Locked in. All but the first can be played as they are. For an empty one with a tour through the first room there is Help, Make your first map. The folder is the one of your last mod, or `nextural-mods` in the home folder for the first one. Choose picks another.

If Zortch is not found, the Start Page says so and has a button to choose its folder. Tools, Folder of Zortch does the same later. Quarry also looks in the folders below and above the one you choose.

## More than one map

The Map Explorer at the right lists the maps of the mod in their order. The one that is open has bold letters.

| I want to | How |
| --- | --- |
| add a map | Right click on **Maps**, **New map**. File, New map does the same |
| open another map | Double click on its name |
| change the order | Right click on a map, **Earlier in the mod** or **Later in the mod** |
| take a map out | Right click on it, **Remove this map** |
| see all maps at once | The flag above the list, or Ctrl+M |

Classic has no Map Explorer. There the campaign page does all of this.

## The campaign page

Ctrl+M, or Map, All maps of this mod, shows the whole mod, and leads back to the map. In the new window it is a tab called **All maps**. Above are all maps from the top, in the order in which they are played, with a line from each exit to the next start. One row stands for each episode. Pull the drawing with the mouse, the wheel makes it larger. Two clicks open a map.

Below on the left is the list of maps. When the list is wide enough, the Script column shows the file as soon as you add a script. Choose a map and press F4 to open its script. Del removes the selected map.

- New map offers the same eight maps, and a copy of the chosen one. It comes after the chosen map.
- The small pictures beside **Maps** are New map, Add a map from a file, Earlier, Later and Remove this map. Hold the mouse over one and it says so. Earlier and Later move a map also into the next episode. When two maps share a folder or one folder contains the other, Quarry leaves the files in place. It also keeps plans that another map links to. If taking out a map would make another one open a different plan next time, Quarry tells you which map and leaves both alone.
- The last column says whether the map can be played. If not, it says what is wrong, and the small button at the end of the row goes there.

Properties has the title, author, version and text of the mod, and for the chosen map its title, music, sky, story, start and exit. The author is remembered for the next mod.

- Next map moves another map behind this one. With `ending` the episode ends here, and the maps after it become an episode of their own. In the list, `ending` marks the game’s end screen. The loader has no field for a closing text.
- Begin a new episode here cuts the row before the chosen map. Join with the one before puts two together.
- Story is shown on the screen when the map begins. Quarry keeps it in `ui/story/MAP.txt` and adds `scripts/story.luau`, which shows it, and one line in the main script. You may change both. If the mod has a `scripts/story.luau` of its own, Quarry leaves it alone and calls its script `shows_story.luau`. Below the name of the field stands how many lines the text has on the screen, and that there is room for 15. When Quarry adds the story script, it leaves room below those 15 lines for `map.say`. Quarry keeps longer text in full, but it may not fit. Existing story scripts stay as you wrote them.

Undo works for all of this, also for new and removed maps. The files on the disk change when you save, and a removed map is kept in `copies`.

## Files and numbers

Below on the right are the scripts, texts, music, sounds and pictures of the mod, with the maps that use them. The small folder beside **Files** copies a file into the right place: pictures to `mapskin`, music to `music`, sounds to `assets/data3/sound_dyn`. Two clicks open a script or a text in the script window.

If a file with that name is there already, Quarry asks: Replace, Keep both, which gives the new one a number, or Cancel. A replaced file changes on the disk when you save. The old one then goes to `copies`, and Undo brings it back.

**Numbers** is the tab beside Files, and a line at the end of the Map Explorer. It changes the enemies, the player and the difficulties for the whole mod, the enemies used in its maps first. One column shows the value of the game, the next one yours. Click there and type `45`, or `200%` for twice as much. An empty field goes back to the value of the game. The file is `gamedata/numbers.gd`, or the one that `mod.txt` names. Weapons and pick-ups are not in the list. [Write them into the same file by hand](../sdk/gamedata.md).

## Play

| Key | What it does |
| --- | --- |
| The green triangle | Play as the list beside it says: **From the start** of the map, or **From the camera** |
| F9 | Play from the camera: the game starts where you look in the 3D view |
| Menu Map | Play from the start of the map, Play the campaign. The list beside the triangle has the campaign too |
| Shift+F9 | Stop the game |

In Classic the button **Play** does what F9 does, and the arrow beside it has the rest.

The list beside the triangle also has the difficulty and Play with: weapons, armour and keys that you get at the start of the map, at the camera too, and at the start of every map when you play the campaign. Endless health fills your health up to 200 all the time, so you can look around in a fight. Only a single blow that takes all of it at once still kills. A test writes no saves, so use this and the camera to get to a place again. They are only in the copy for the game, not in your mod. A map that begins at the camera leaves its story text out. Nothing has to be saved first, the game gets the mod as it is on the screen. If the camera is inside a wall, you begin at the start of the map, and the status line says so.

The first start of a map takes a moment, because its light is computed. After that it is kept until the map changes. While the game runs, a changed script is read again after you save it. Faults of scripts stand in the log and are red in the script window.

The game runs in a copy that Quarry makes the first time, about 300 MB. The folder of Zortch, your saved games and your settings stay as they are. After an update of the game the files that changed are copied again. If your settings lie in the folder of Zortch, the copy begins with them, otherwise with a window of 1280 by 720. What you change in the options of the game stays in the copy. If the mod needs another one (`requires`), Quarry takes that from the `mods` folder of your game.

All this needs `nextural.dll` beside Quarry, as in the finished download. A Quarry without it plays in the folder of Zortch itself, which then needs Nextural, and puts back what it changed there.

## Make ZIP

File, Make ZIP builds all maps with the light of the game, runs the same check as `nextural-check`, and writes one file that others can install. If something is wrong, a list says what, and a click goes there. The file does not get the plans.

## Publish

**Uploading to nextural.dev is not open yet.** Until it is, the page Publish says so, sends nothing, and has the button Make ZIP. What follows is how it works once it is open.

File, Publish shows the page as others will see it, and checks the mod in the background. Back or Esc leads to the page before, and the work goes on meanwhile.

1. Make the film: a test player plays the level to the exit like a person and fights on the way. If he does not get there like that, his quickest run is filmed. He knows doors, keys, switches and lifts, but no scripts: if only a script opens the way, use Play it myself. That film ends with the level too. Or Publish without a film.
2. Watch the film. Pull the ends of the bar to choose the part that goes out.
3. Publish opens the page of nextural.dev in your browser. You sign in there, never in Quarry. The number on the page has to be the one in Quarry.
4. Then the mod is sent, and Open the page shows it.

A version can go out once. If it is public already, Quarry offers the next number. If the site does not answer, or takes no mods, the page says so. Everything else goes on working.

## Where it is kept

| What | Where |
| --- | --- |
| Built maps | `made` beside `copies`. It can be deleted at any time |
| The copy of the game | `game` beside `copies`. It can be deleted when no game runs, the next F9 makes it again |
| Notes about a test, and films | `nextural-mods` in the home folder if that is there, `runs` beside `copies` if not |
