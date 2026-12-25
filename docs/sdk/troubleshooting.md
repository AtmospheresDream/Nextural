# Troubleshooting a mod

Open the **MODS** page and click the mod: its page shows the first problem. A mod that is not in the list stands under **Not loaded**. Look in `mods/loader.log` for discovery and build messages. It is capped at 1 MiB. Script output goes to `mods/<id>/log.txt` with time and level, up to 1 KiB per line and 256 KiB per file. After the cap, a final notice explains why later lines are dropped.

| Message or symptom | What to check |
| --- | --- |
| `mods/mod.txt: this mod needs a folder named <id>, …; skipped` | The mod was unpacked straight into `mods/`. Make the folder `mods/<id>` and move `mod.txt` and the folders that came with it, such as `scripts` and `assets`, into it. |
| `no mod.txt in this folder; skipped` | The folder is not a mod, or its `mod.txt` lies elsewhere. It belongs at `mods/<id>/mod.txt`. |
| `mod.txt:2: error: id: the folder must have the same name, <id>` | 2 is the number of the line. Give the folder the name after `id =`, or change the `id`. An error in `mod.txt` keeps the mod off. |
| `unknown key ignored` | Check spelling and whether the key belongs before or after a section header. |
| No **MODS** button | The loader is not installed, or the game build is unknown to it. Run the installer again and read `mods/loader.log`. |
| “Mods are off: the mods folder cannot be written” | The loader needs to write into `mods/`. Allow writing there, or close another copy of the game that is still running. |
| “Mods are off: the mods folder is a link to another place” | The loader follows no links, so that no mod can lead it out of the game folder. Replace the link with a real folder named `mods` and move your mods into it. |
| “Not saved: the save folder is read-only” | The game would crash if it tried, so the loader stops the save. Allow writing in the game folder, where modded saves go into `modsaves/`, and save again. A save file that is a link is refused too. |
| A mod is not in the list | See **Not loaded** on the MODS page, or lines in `mods/loader.log` that end in `skipped`. |
| `mod.txt:13: error: map <map> has no folder maps/map_<map>` | An episode lists a map whose folder is missing. Put the map there, or take it out of the line `maps =`. |
| `map <map> cannot be played, maps/map_<map>/map.mdx4 is missing` | The folder is there, but the map in it is not complete. See [the files of a map](make-a-map.md#the-files-of-a-map). The same goes for `map.zone` and `map.surf`. |
| `map <map> is silent, music/<name>.ogg is missing` or `the game has no music <name>` | With `@music/` in front of the name the file comes from the mod, without it from the game. See [Campaigns](campaigns.md). For a sky the message ends the same way. |
| `map <map>: no picture <name>.png for its walls` | Put the file into the folder of the map or into `mapskin/`, or name a picture that the game has. |
| `never used: the loader does not read this folder` | The file lies where nothing looks for it, for example in `sounds/`. [Folders of a mod](manifest.md) lists the right ones. One file is named for each folder. |
| `never used: wav belongs in assets/data3, …` | The game asks for sounds only under `data3` and for music only under `data5`. See [Override an asset](assets.md). |
| Disabled dependency, version, cycle or conflict | Check enabled IDs, required versions and ordering hints. Remove cycles. For a declared conflict, only the earlier mod stays enabled. Restart after changes. |
| `game_build differs from running build` | The mod targets another build. This manifest warning alone does not disable it. |
| “This game build is not fully supported” | Core features failed verification. The loader starts menu-only. An unknown executable instead starts vanilla and logs its hash. |
| “not supported on this game build” | A feature needed by this API is unavailable. Check the menu for disabled features. |
| `unknown key` in gameplay data | Check the generated `mods/schema.txt` from this build. Unknown keys are skipped. |
| `player.jump_speed becomes 18: it can be 0 to 18` | The value you set was out of range, so the nearest one that is allowed is used. |
| Asset missing or wrong in game | Check the allowed extension, normalised path, content warning and winner in `mods/conflicts.log`. A rejected file falls through to the next source. Map textures belong in the map's own folder or in `mapskin/`. |
| `ui.image cannot use <path>` | The path is relative to the mod folder. The file must be a PNG with at most 8 bits per channel, in `ui/` or another folder the loader reads. Look for a content warning above this line. |
| `<path>: not loaded again, the game keeps its own copy` | The game read this sound or font before mods started and a second read failed. For sounds this is normal on a computer without a sound device. |
| `the game has already read its own copy and keeps it` | This kind of file cannot be replaced. See [files the game loads before mods](assets.md#files-the-game-loads-before-mods). |
| `not in a map` or `not in ui_draw` | Move the call into the matching event. Register handlers in the main chunk. |
| “<mod title>: script stopped (<reason>)” | Read the traceback or budget warning in `mods/<id>/log.txt`. The reasons are CPU budget, memory cap, error rate, damaged file (it cannot be read or has a syntax error) and error at start (for example a function that this version of Nextural does not have). “memory cap, see memory_mb in mod.txt” means that this script reached its own limit, “memory cap of all mods together, 128 MB” that all scripts together did and this one held the most. The campaign can still be played, without the script. Fix the script and restart. |
| “<id> disabled: it cannot run without its script. …” | The manifest has `script_required = 1`, so the whole mod is off. The rest of the line names the reason. |
| `net not declared` | Add `net = host_authority` and restart. |
| Join refused | The Multiplayer page shows the reason as a sentence, and when the mods differ it lists which ones only one side has. The host sees who could not join and why. In a script, `net_session_end` gets one word. `build`, `mods`, `schema` and `version` indicate a mismatch, where `schema` means the same mods in another order. `full` or `busy` refers to capacity. `banned` refers to a ban by the host, who can lift it under **Banned players**. `flood` and `bad_packets` mean that the host threw the player out for what his game sent. `host_flood` and `host_bad_packets` mean that the player's own game hung up on the host for the same thing. |
| "You both need the same version" of Nextural | Two versions of Nextural build different floors of an endless campaign such as Bottomless. Install the newer one on both computers. A player with 1.0.0 only reads that he does not have the host's map. |
| “Mods changed since this save: …” | The message names what is missing or additional, for example `needs hello_6 1.0.0`. Any mod that is added, removed, switched on or off or updated changes the set, and so does any edit to a file of a mod that is on, even one letter in a script. The order of the mods does not matter. The slot's `.mod` file records the old set. Restore the mods and restart. The author of an updated mod can [keep older saves working](campaigns.md#update-a-mod-without-losing-saves). `allow_hash_mismatch = 1` in `mods/active.txt` loads the save anyway, with a warning. Use it for your own test saves while you work on a mod. “It has no record of its mods” means that the `.mod` file is missing or damaged. |
| Store unexpectedly empty | A missing snapshot block restores an empty store. A corrupt block preserves the current store and logs a warning. An invalid live `store.dat` starts empty. Check the mod log for its backup path. |

## Trace assets and episode startup

For a missing asset, set `trace_vfs = 1` in `mods/active.txt`, restart with the mod enabled and search `mods/loader.log` for the filename. Each hook reports its first result for a path. The trace covers up to 2,000 distinct paths. A `save.path` image read under `data/` uses the loose-file decoder. A `_game` conflict alone tells you the packed or loose base file exists, even if the decoder requested a different name. Remove the key or set it to 0 to disable tracing.

If New reports “Episode is unavailable”, look for `episode.find_level map=<name> result=<index>`. A positive index means the game found the map in its episode list. If it did, check for file rejections, requests under `custom/map_<name>/`, and a matching `map.load_end`. A zero result directs you to the registration source and the read of `nxep.script`.

## Recover from a startup crash

A leftover `mods/startup.lock` means startup did not reach the first main-menu frame with all main chunks finished. On a supported build the loader removes the lock and enters safe mode. Open the MODS list, disable the suspect mod and restart. Safe mode loads manifests for the menu and leaves achievements and vanilla saves available. It lasts for one start: mods that are still marked `[on]` load again the next time. If the menu says that `mods/startup.lock` is in the way, something other than the loader put a folder or a link there. Delete it yourself.

For a vanilla start, add `-nomods` to the game's launch arguments. It skips mods and hooks, including the MODS menu. Remove the flag to use the menu again. Changes to the enabled set and order always need a restart. An empty session or one with every mod disabled at discovery stays menu-only on a supported build.

If achievements appear during modded play, the game-side pop-up hook may be unavailable. The wrapper still blocks achievement and stat changes. Modded progress is redirected. Confirmation that every game achievement-progress file is known is still pending.
