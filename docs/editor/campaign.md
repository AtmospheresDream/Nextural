# A whole mod: maps, story, playing, sharing

## Begin

The **Start Page** is the first tab. You can return to it with View, Start Page. Click a plan under **Begin a new mod with one of these maps** or open an existing mod under **Recent mods**. The newest comes first. In Classic you'll find the same choices in the first window, with recent mods under Open again.

Choose New mod (Ctrl+N) and give it a name. Pick one of eight starting maps. Empty gives you a blank plan. You can play the others straight away (One room, Two rooms, Key and door, Under the sky, Corridor fight, Arena, Locked in). For a guided start on an empty map, choose Help, Make your first map.

Quarry suggests `nextural-mods` in your home folder for your first mod. After that it remembers the folder you last used. Click Choose to pick another.

If Zortch is not found, the Start Page says so and has a button to choose its folder. Tools, Folder of Zortch does the same later. Quarry also looks in the folders below and above the one you choose.

## More than one map

Map Explorer on the right lists maps in play order. The open map is in bold.

| I want to | How |
| --- | --- |
| add a map | Right click on **Maps**, **New map**. File, New map does the same |
| open another map | Double click on its name |
| change the order | Right click on a map, **Earlier in the mod** or **Later in the mod** |
| take a map out | Right click on it, **Remove this map** |
| see all maps at once | The flag above the list, or Ctrl+M |

In Classic, use the campaign page for all of these.

## The campaign page

Press Ctrl+M or choose Map, All maps of this mod to switch between your map and the campaign page. In the new window, look for the **All maps** tab.

At the top you'll see plans in play order, one row per episode. A line joins each exit to the next start. Drag to pan, use the wheel to zoom and double-click a map to open it.

Below on the left is the list of maps. When the list is wide enough, the Script column shows the file as soon as you add a script. Choose a map and press F4 to open its script. Del removes the selected map.

- New map offers the same eight maps, and a copy of the chosen one. It comes after the chosen map.
- The small pictures beside **Maps** are New map, Add a map from a file, Earlier, Later and Remove this map. Hover over an icon to see its name. Earlier and Later can move a map across episode boundaries. When two maps share a folder or one folder contains the other, Quarry leaves the files in place. It also keeps plans that another map links to. If taking out a map would make another one open a different plan next time, Quarry tells you which map and leaves both alone.
- The last column says whether the map can be played. If not, it says what is wrong, and the small button at the end of the row goes there.

Properties has the title, author, version and text of the mod, and for the chosen map its title, music, sky, story, start and exit. The author is remembered for the next mod.

- Next map moves another map behind this one. With `ending` the episode ends here, and the maps after it become an episode of their own. In the list, `ending` marks the game’s end screen. The loader has no field for a closing text.
- Begin a new episode here cuts the row before the chosen map. Join with the one before puts two together.
- Story is shown on the screen when the map begins. Quarry keeps it in `ui/story/MAP.txt` and adds `scripts/story.luau`, which shows it, and one line in the main script. You may change both. If the mod has a `scripts/story.luau` of its own, Quarry leaves it alone and calls its script `shows_story.luau`. The count under the field name tells you how many of the 15 lines you've used. When Quarry adds the story script, it leaves room below those 15 lines for `map.say`. Quarry keeps longer text in full, but it may not fit. Existing story scripts stay as you wrote them.

You can undo all of these changes, including adding or removing a map. The files on the disk change when you save, and a removed map is kept in `copies`.

## Files and numbers

Below on the right are the scripts, texts, music, sounds and pictures of the mod, with the maps that use them. The small folder beside **Files** copies a file into the right place: pictures to `mapskin`, music to `music`, sounds to `assets/data3/sound_dyn`. Two clicks open a script or a text in the script window.

If the name is taken, choose Replace, Keep both or Cancel. Keep both adds a number to the new file's name. A replaced file changes on the disk when you save. The old one then goes to `copies`, and Undo brings it back.

Open **Numbers** beside Files or in the Map Explorer. Pick **Enemies**, **Weapons**, **Pick-ups**, **Player** or a difficulty. Things used in this campaign come first. Hover over a name to see what the number does. The middle column shows the value before this mod, including changes from required mods. Enter a value such as `45` or `200%` in **In this mod**. Clear it to remove your change. Quarry writes `gamedata/numbers.gd` or the [file named in mod.txt](../sdk/gamedata.md).

Quarry looks for the mods in `requires` under the game's `mods` folder. It follows their requirements and checks versions. The Files tab shows the main scripts. You can edit your own script. Run the map to see what scripts create or change during play.

## Play

The game fills the map area. Choose **Game and plan** to follow your position on the plan. Click the picture to play. **F10** gives the mouse back to Quarry. **Esc** opens the game menu. Choose **Stop** to see your map again. **Go to player** in the status bar moves the camera to your last position on this map. Press Play again to try an edit without saving.

While a single map runs inside Quarry, **From the player** keeps your place and the direction you face. If there is no room, you begin at the map start. The level starts afresh, including the enemies. Quarry restarts the game if it needs to change other files, mods or play settings.

Tick **Follow my changes** above the game to reload after you let go of a thing on the plan or finish typing a property. It starts off. A large map may take a while to build and light.

To test one sentence, choose **View → Rules** before Play. While playing inside Quarry, press **F10** and open the **Script** tab. Click **Try it** beside the rule. Click the game to continue. The steps run once, skipping the event and condition. This writes no script and adds nothing to the next Play.

For full screen, tick **In a window of its own** beside Play. Quarry remembers the choice. Classic and the guided first map use a separate window. On Linux the game needs Foehn and an X11 or XWayland display to play inside Quarry. If it needs its own window, the status bar says why.

| Key | What it does |
| --- | --- |
| The green triangle | Use **From the start**, **From the camera** or **From the player** |
| F9 | Play from the player when selected, otherwise from the camera |
| Menu Map | Play from the start of the map, Play the campaign. The list beside the triangle has the campaign too |
| F10 inside Quarry | Release the mouse |
| Shift+F9 | Stop the game |

In Classic the button **Play** does what F9 does, and the arrow beside it has the rest.

Use the list beside the triangle to choose the difficulty. Under Play with, pick the weapons, armour and keys to start with. You get them even when starting at the camera or moving on to the next map in a campaign. Endless health keeps topping your health up to 200 so you can look round during a fight. A single hit can still kill you if it takes all 200 at once.

Test games don't write saves. Use the camera and Play with to get back to a fight. These settings only affect the test copy. You can play the mod as it stands without saving first. Starting at the camera skips the story. If the camera is inside a wall, the game uses the map start and Quarry tells you in the status bar.

The game view shows what Quarry is building, how far the lighting has got and when the game is starting. Click **Stop** below the bar or press **Shift+F9** to cancel.

Play uses the finished light from the 3D view. If Quarry is still working on it, Play waits for the same job. A rough preview is only for editing. Changing the map can mean another wait.

The Outposts examples come with their light already worked out. Quarry checks the plan and the saved light before using it. If either has changed, Quarry lights the map again. Reflections use pictures from your game and the mod.

Save a script while playing and the game reloads it. Errors appear in the log and in red in the script window.

The first time you play, Quarry makes a test copy of Zortch, about 300 MB. It leaves the original folder, your saves and your settings alone. After a game update, Quarry copies the changed files again.

If Zortch keeps its settings in the game folder, the test copy starts with those settings. Otherwise its own window starts at 1280 by 720. Inside Quarry the picture fits the view and changes to the game options are discarded when you stop. If your mod needs another mod (`requires`), Quarry takes it from the game's `mods` folder.

For a separate test copy you need `nextural.dll` beside Quarry, as in the download. Without it, Quarry runs tests in your actual Zortch folder and restores its changes afterwards. In that case you'll need Nextural installed there.

## Make ZIP

File, Make ZIP builds every map with the game's lighting and runs the same checks as `nextural-check`. Click a problem in the list to go to it. The ZIP leaves out the plans and other mods. Quarry lists the mods and versions your friends also need. They can look in **Get Mods** or ask the maker for a copy.

## Publish

Sign in with Steam to share your work on [nextural.dev](https://nextural.dev). Read the [upload rules](https://nextural.dev/rules) first. Your mod becomes public after automatic checks. The security review is not finished. Mods here can come from strangers, so only use those from people you trust.

File, Publish shows the page as others will see it, and checks the mod in the background. Back or Esc leads to the page before, and the work goes on meanwhile.

1. Choose Make the film to record a test player fighting through the level. If the player can't finish that way, Quarry records the quickest run. The test player understands doors, keys, switches and lifts. If a script opens the only way through, choose Play it myself. Recording stops when you finish the level. You can also choose Publish without a film.
2. Watch the film. Drag the ends of the bar to trim the film.
3. Publish opens the page of nextural.dev in your browser. You sign in there, never in Quarry. Check that the number on the page matches the one in Quarry.
4. Then the mod is sent, and Open the page shows it.

You can publish each version once. If it's already public, Quarry suggests the next number. If the site doesn't respond or isn't accepting mods, Quarry tells you. You can keep working.

## Where it is kept

| What | Where |
| --- | --- |
| Built maps | `made` beside `copies`. It can be deleted at any time |
| The copy of the game | `game` beside `copies`. It can be deleted when no game runs, the next F9 makes it again |
| Notes about a test, and films | `nextural-mods` in the home folder if that is there, `runs` beside `copies` if not |
