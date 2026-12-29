# Campaigns and episodes

An episode lists the maps the game plays in order. A campaign groups episodes and has its own save slots.

## In Quarry

In [Quarry](editor.md), Ctrl+M shows the whole campaign on one page. Above are all maps, with a line from each exit to the next start. Below is the list of maps. **Properties** at the right has the title, music, sky and story of the map you choose.

![The campaign page with three maps](pictures/campaign.png)

1. The small pictures beside **Maps** change the list. Hold the mouse over one to see its name. **New map** asks for a name and a plan, puts the map after the chosen one and opens it. Ctrl+M leads back to this page.
2. Two clicks on a map in the list open it. **Earlier** and **Later** change the order, **Remove this map** takes it out. A right click on a map in the **Map Explorer** has the same.
3. **Begin a new episode here** cuts the row before the chosen map. **Join with the one before** puts two episodes together.
4. Type a title and a story, and pick music and sky. The story is shown when the map begins.
5. Ctrl+S saves. In the list beside Play, **Play the campaign** starts it from the first map.

Quarry writes the lines in `mod.txt` that the rest of this page explains, and it keeps the ones that you add yourself. [A whole mod](../editor/campaign.md) has more about the page.

## In mod.txt

Add both sections after the mod keys in [`mod.txt`](manifest.md). This example uses the [Ember Station template](../../examples/ember_station).

```ini
[campaign ember]
title = Ember Station
episode = ember1

[episode ember1]
title = Ember Station
maps = ember_a ember_b ember_boss ending
```

- Give each campaign and episode a `title`. The optional campaign `description` appears in the menu.
- List one or more episode IDs in menu order, separated by commas. Each episode belongs to one campaign.
- List 1–64 real maps under `maps`, separated by spaces. Finish with `ending`. The limit of 1,024 distinct maps per manifest includes maps without settings.

Use each map ID only once in the mod. The game finds the first match by name, so a repeat could send the player round in circles. To revisit `yard`, copy its folder to `maps/map_yard_night`. List both `yard` and `yard_night`.

## Add the maps

Quarry makes the folder of a map and builds the files in it. By hand, put [each map's files](without-the-editor.md#the-files-of-a-map) in `maps/map_<id>/`. For Ember Station, follow the instructions in each folder and build all three maps before playing. [Without the editor](without-the-editor.md) starts from an empty folder. [Make a level](levels.md) describes what a plan can hold.

| What's missing | What happens |
|---|---|
| A map folder | The mod stays off. Its page gives the line and reason. In `mods/loader.log` look for a message like `mod.txt:13: error: map yard has no folder maps/map_yard`. |
| `map.mdx4` | The mod loads with a warning in the mod list. Look for the map name on the campaign page, the mod page or in `mods/loader.log`. **New** refuses to start if the episode's first map lacks this file. |

Map settings are optional. Add a section such as `[map ember_a]` to change them. Music, sky and sun default to the game's settings.

| Key | What to put in `mod.txt` |
|---|---|
| `dir` | Another [safe path](assets.md#choose-paths-and-formats) relative to your mod, such as `maps/deck`. |
| `title` | The level title. The default is the map ID. |
| `bgm` | A game track such as `zortch63`, or `@music/<name>` for your own `music/<name>.ogg`. |
| `sky` | A game sky or `@sky/<name>` for your own `sky/<name>/`. Add `plane` for moving clouds, as in `sky = canyon plane`. |
| `sun` | Four numbers. Give `x y z` then brightness, as in `sun = 350 400 -33 1`. A brightness of zero or less becomes 1. |

Music and sky names use 1–32 lower-case ASCII letters, digits or underscores. The loader rejects `__` and device names such as `con`. Your own names must start with a letter or digit.

The sun casts no light. You can only see it where the map shows the sky. For a night map, rebuild the plan with less `ambient`, a different `sky` and new `lights`.

The end screen shows `END OF` and the title in capitals. About 13 characters fit on a 4:3 screen, more on a wider one. The loader shortens long titles with `...`. New saves show at most 13 characters.

## Keep the exit shut until a goal is reached

An exit button with no tag ends the map as soon as it is pressed.

In Quarry, choose what has to happen first, for example all enemies, click **Connection** in the Toolbox (Shift+C) and then the exit. [Make a map](make-a-map.md#5-enemies-and-an-exit-that-opens-when-they-are-dead) shows it with pictures.

By hand, to lock it until something sends tag 7, add `"tag": 7` to `exit` in your plan. In the game's own map editor, put `tag="7"` on the `exitbutton` and give it no `dtag`, or it works as a switch instead of an exit.

- **Kill every enemy.** Give each enemy `"sends": 6`. Add `{"kind": "toastcounter", "at": [0, 0, -960], "tag": 6, "sends": 7}` to `actors`. The counter sends 7 when the last enemy dies. [Without the editor](without-the-editor.md#5-enemies-and-an-exit-that-opens-when-they-are-dead) shows how.
- **Press a switch or enter a place.** Give a `switch_1` or a `trig` box `"sends": 7`.
- **Meet a goal in a script.** Call `world.trigger("7")` when the player reaches it.

## Start and finish an episode

Choose your campaign under **MODS → Campaigns**. Set **Episode** and **Skill**, then press **New**. Mod episodes also appear in the game's custom episode list.

The game sees names like `ember_station__ember_a`. It plays the maps in order. The marker `ending` keeps the last campaign active for the end screen.

To skip to the boss, call `world.set_next_map("ember_boss")` from your mod's script before the player leaves. To end the episode, call `world.set_next_map("ending")`.

Only the mod that owns the active campaign can choose. You can use a local map ID from any campaign in that mod. The call returns `true` on success and `false` for an unknown map or another mod's request. Loading a map clears the choice.

Across enabled mods, the loader accepts up to 64 campaigns, 256 episodes and 1,024 maps. If a later mod would exceed a limit, the loader disables that mod.

## A campaign without an end

Add `endless = 1` to your campaign section. Give it one episode with `maps = floor ending`. The map `floor` is the entrance and needs no folder. See [Bottomless](../../examples/bottomless) for a complete mod.

**New** picks a random seed and the loader builds floor 1. Each exit takes you down one floor. Floor 999,999 leads back to floor 1. Scripts cannot choose the seed.

In `89abcdef_12`, the first eight lower-case hex digits are the seed. After `_` comes the floor number without leading zeroes. The game and `map_start` see `bottomless__89abcdef_12`. Saves show the entrance title and floor number.

- The same ID gives the same floor in one version of Nextural. If an update changes the layout, loading a save restarts that floor with your weapons. A message explains why.
- Both players need the same version of Nextural. Otherwise the session ends when the host enters a floor. The screen says why.
- If the loader cannot build a floor, it tries the next one. The player gets a message and `mods/loader.log` gives the reason. After eight failures in a row the game shows **MAP NOT FOUND**. Press Escape to open the menu and load a save or start again.

## Update a mod without losing saves

Raise `version` with every release. If older saves still work, list up to 16 versions in `mod.txt`, separated by commas.

```ini
version = 1.0.1
saves_from = 1.0.0
```

List a version only if play can resume anywhere.

- Saves keep the positions of monsters, items, doors and lifts. Keep the same map IDs, floors, walls, doors and lifts. If you move a wall or door, leave the old version out. A player could load inside a wall.
- The updated mod supplies rooms, lighting, textures, sounds, scripts and gameplay data. New colours, lighting, sounds and script fixes are fine. Check that each script can read its saved store.

The loader checks `mod.txt` and each enabled mod's indexed files by default.

- If the files change but all versions stay the same, the loader refuses the save.
- Adding or removing a mod also breaks compatibility. Each updated mod must accept its saved version. The mod that owns an endless campaign does this automatically for that campaign.
- Nextural 1.0.0 loads the mod but warns about the unknown key and refuses older saves.

## Find saves

For `ember_station:ember`, look in `modsaves/ember_station/ember/`. For a base map played with mods, look in `modsaves/_tainted/`. The loader redirects reads and writes for slots, thumbnails, temporary saves, progress and demos.

- **New** clears the campaign store and leaves saves alone. Starting from **Custom Map** on the main menu does the same. Global stores carry over.
- **Slots** starts empty. It shows each save's level, date and skill, with a separate row for the quick save.
- **Continue** loads the most recent save in that campaign.

When copying `slot1.sav`, keep its modification time and copy the matching files.

| File | What it holds |
|---|---|
| `slot1.mod` | The mods, campaign and game build used for the save |
| `slot1.mst` | Each script's [store](scripting.md#keep-state-between-maps) at the time of the save |
| `slot1.gdb` | The game's original difficulty values. The loader checks the game build and the time on `slot1.sav` before using them. |
| `slot1.rows` | Which row of the map each object came from, for playing together |
| `slot1.png` | The thumbnail, if present |

The loader restores each store before `map_start` and sends `load` afterwards. A mod with no saved entry gets an empty store. If the saved values are damaged, the script keeps its current values and `mods/loader.log` says why. If the save will not load, [look up the message](troubleshooting.md).
