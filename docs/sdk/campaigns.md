# Campaigns and episodes

A campaign groups episodes and has its own save slots. An episode lists the maps the game plays in order. Put both records in `mod.txt`, after the mod keys. Give each campaign a title and at least one `episode`. The optional campaign `description` appears in the menu.

```ini
[campaign ember]
title = Ember Station
episode = ember1

[episode ember1]
title = Ember Station 1
maps = ember_a ember_b ember_boss ending
```

List episode IDs in menu order. Each episode belongs to one campaign. Separate map IDs with spaces and finish with `ending`. Each map can be listed only once in the whole mod: the game finds the next map by the name of the last one, so a map that comes back would send the player round in a circle. To let the player return to a place, copy its folder under a second name, for example `maps/map_yard_night`, and list both. Give 1–64 real maps, followed by the final marker. A manifest may name up to 1,024 distinct maps, including maps with no settings section.

Put each complete map in `maps/map_<id>/`. [Make a map](make-a-map.md) leads from an empty folder to a finished one, and lists [the files](make-a-map.md#the-files-of-a-map) it needs. [Make a level](levels.md) describes everything a plan can hold. If a map that the episode lists has no folder, the mod is not loaded, and its page and the log say for example `mod.txt:13: error: map yard has no folder maps/map_yard`. If the folder is there but holds no `map.mdx4`, the mod loads, the list of mods marks it with a warning, and the campaign page, the mod page and `mods/loader.log` name the map. The campaign does not start while its first map is missing. The [Ember Station template](../../examples/ember_station) provides named directories and placement instructions. Add all three maps before starting its episode.

A `[map <id>]` section is optional. Set `dir` to another safe mod-relative directory, `title` to a level title, `bgm` to a track name, or `sky` to a sky name with optional `plane`. Set `sun` to four finite numbers: where the picture of the sun stands in the sky (`x y z`) and how bright it is. It is only a picture and lights nothing, so it is seen only where the map shows the sky. For a night version of a map, build it again from its plan with less `ambient`, another `sky` and other `lights`. The default title is the map ID. The end screen shows `END OF` and the title in capitals, and cuts it with `...` when it does not fit: about 13 characters on a 4:3 screen, more on a wider one. New save slots show at most 13 characters of it. Music, sky and sun default to the game settings. For your own music or sky, use `@music/<name>` or `@sky/<name>`. Music and sky names match `[a-z0-9_]{1,32}`.

## Keep the exit shut until a goal is reached

Give the exit button a `tag`. It then does nothing until something sends that tag. In a plan write `"exit": {…, "tag": 7}`, in a map from the game's own map editor put `tag="7"` on the `exitbutton`. Without a `tag` the button always ends the map. Three things can send the tag:

- **All enemies are dead.** Give every enemy `"sends": 6` and add `{"kind": "toastcounter", "at": […], "tag": 6, "sends": 7}`. [Make a map](make-a-map.md) does this step by step.
- **A switch or a place.** Give a `switch_1` or a `trig` box `"sends": 7`.
- **Anything a script can count.** Call `world.trigger("7")`.

## Start and finish an episode

Choose **MODS → Campaigns → New**, then an episode and skill. Mod episodes also appear in the game's custom episode list. The game sees names like `ember_station__ember_a`. The literal `ending` keeps the preceding campaign for the end screen.

The game plays the maps in the order of the list. To branch, call `world.set_next_map("ember_boss")` or `world.set_next_map("ending")` from the campaign's own script before the player leaves the map. It returns `true` when the choice is accepted, and `false` for a map that is not in the campaign. Across enabled mods, the limits are 64 campaigns, 256 episodes and 1,024 maps. Excess campaigns from later mods stay unregistered.

## A campaign without an end

Put `endless = 1` into a `[campaign]` section, and the loader makes the maps itself while the game runs. Give the campaign one episode with one map, for example `maps = floor ending`. This map needs no folder: it is the entrance. **New** picks a random seed and starts at floor 1, each exit leads one floor down, and the last floor, 999,999, leads back to the first.

A floor's map ID is the seed as eight hex digits, `_` and the number, for example `89abcdef_12`, and the game knows it as `bottomless__89abcdef_12`. The same ID always gives the same floor in one version of Nextural, and `map_start` hands it to your script. A newer version may build that floor differently: then a save from it starts the floor from its beginning, with the weapons that the player had, and says so. The title in the save list is the entrance's title and the number. Two players who go down together need the same version of Nextural. If they have different ones, the session ends when the host enters a floor, and the screen says why. A script cannot choose the seed. If a floor cannot be made, the player gets the next one and a message, and `mods/loader.log` says why. After eight failures in a row the game shows its MAP NOT FOUND screen with a line that sends the player to the menu. [Bottomless](../../examples/bottomless) is the whole of such a mod.

## Update a mod without losing saves

A save belongs to the exact files of the mods it was made with, so after an update the loader refuses it. Name the older versions in `mod.txt` when their saves still fit:

```ini
version = 1.0.1
saves_from = 1.0.0
```

A save holds the monsters, things, doors and lifts with their places, and the stores of the scripts. Rooms, light, textures, sounds, scripts and gameplay data come from the new version. So name a version only if a player can go on from any point of it: the maps have the same IDs, floors and walls are where they were, the doors and lifts are the same ones, and your script can read what the old one stored. New colours, light, sounds and repaired scripts are fine. After moving a wall or a door, leave the version out, or a player may stand inside the wall.

- Raise `version` with every release. A save made with other files of the same version is always refused.
- The key speaks only for your mod. If another mod was added, removed or updated too, the save is refused as before, unless that mod names its older version as well.
- Nextural 1.0.0 loads a mod with this key, warns about an unknown key and refuses the older saves.

## Find saves

For campaign `ember_station:ember`, look in `modsaves/ember_station/ember/`. For a base map played with mods, look in `modsaves/_tainted/`. The redirect covers reads and writes for slots, thumbnails, temporary saves, progress and demos. A campaign that was never played has an empty slot list. **New** starts with an empty campaign store and leaves the saves alone, and so does a start from the game's own Custom Map list. **Slots** shows the level, date and skill of each save, and the quick save has a row of its own. **Continue** opens the newest slot for that campaign.

If you copy a save, take the files with the same name and the endings `.mod`, `.mst` and `.gdb` too. `.mod` says which mods, which campaign and which version of the game the save was made with. `.mst` holds what the scripts had in their [store](scripting.md#keep-state-between-maps) at that moment, and `.gdb` the game's own values of the difficulty. A script has its store back before `map_start`, and gets `load` after it. If the save holds nothing for a mod, its store is empty. If the saved values of a script are damaged, the script keeps the ones it has now, and `mods/loader.log` says so. If a save does not load at all, look at [the messages](troubleshooting.md).
