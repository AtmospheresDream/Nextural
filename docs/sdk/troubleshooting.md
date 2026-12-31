# Troubleshooting a mod

If you built the map in [Quarry](editor.md), start there. Press F7 to see the problems Quarry found. You can [fix some of them](../editor/things.md#problems) there. Press F8 for the log from the last run. The messages below come from the game.

Open **MODS** and click the mod to see the first problem. If your mod is missing, check **Not loaded**.

For discovery and build messages, open `mods/loader.log` (up to 1 MiB). If something blocks it, look for `loader-2.log` through `loader-4.log` in the same folder. On each start the loader tries to archive the previous `loader.log` as `mods/loader-<date>-<time>Z.log`. The timestamp is the last write time in UTC. It keeps the nine newest archives. If two logs have the same time, the second gets `.01` after `.log`, the next `.02` and so on.

Foehn keeps the game's own messages in `~/.local/state/foehn`. Look in `last.log` for the latest run. Each `last-<date>-<time>Z.log` holds the last 1 MiB of an earlier run.

For script output, open `mods/<id>/log.txt`. Each entry includes the time and level. The limits are 1 KiB per line and 256 KiB per file. A final notice explains why the log stops.

| Message or symptom | What to check |
| --- | --- |
| `mods/mod.txt: this mod needs a folder named <id>, …; skipped` | The mod was unpacked straight into `mods/`. Make the folder `mods/<id>` and move `mod.txt` and the folders that came with it, such as `scripts` and `assets`, into it. |
| `no mod.txt in this folder; skipped` | The folder is not a mod, or its `mod.txt` lies elsewhere. It belongs at `mods/<id>/mod.txt`. |
| `mod.txt:2: error: id: the folder must have the same name, <id>` | 2 is the number of the line. Give the folder the name after `id =`, or change the `id`. An error in `mod.txt` keeps the mod off. |
| `unknown key ignored` | Check spelling and whether the key belongs before or after a section header. |
| No **MODS** button | The loader is not installed, or the game build is unknown to it. Run the installer again and read `mods/loader.log`. |
| “This Windows is too old …” | Vista doesn't include TLS 1.2, which nextural.dev needs for a secure connection. Microsoft's update [KB4056564](https://www.catalog.update.microsoft.com/Search.aspx?q=KB4056564) for Windows Server 2008 may add it, but nobody has tried that yet. The [README](../../README.md#windows-vista-and-windows-7) says what works without it and how to do the rest by hand. |
| “Online play needs the program curl.” | On Linux without Wine, Foehn uses the program `curl` for everything that goes to nextural.dev. Install it. If it is there, an older Nextural runs in a newer Foehn, and the next line helps. |
| “Nextural and Foehn do not fit together.” | The versions don't match. Start the game with `tools/play`. If that does not help, run `tools/nx-install install` from the newer download and start the game with `tools/play` from that same download. |
| `the text is not saved as UTF-8` | The editor saved the file in another encoding. In Notepad before Windows 10 choose **Save As** and set **Encoding** to UTF-8. |
| “Mods are off: the mods folder cannot be written” | The loader needs to write into `mods/`. Allow writing there, or close another copy of the game that is still running. |
| “Mods are off: the mods folder is a link to another place” | The loader follows no links, so that no mod can lead it out of the game folder. Replace the link with a real folder named `mods` and move your mods into it. |
| “Not saved: the save folder is read-only” | The game would crash if it tried, so the loader stops the save. Allow writing in the game folder, where modded saves go into `modsaves/`, and save again. A save file that is a link is refused too. |
| A mod is not in the list | See **Not loaded** on the MODS page, or lines in `mods/loader.log` that end in `skipped`. |
| `mod.txt:13: error: map <map> has no folder maps/map_<map>` | An episode lists a map whose folder is missing. Put the map there, or take it out of the line `maps =`. |
| `map <map> cannot be played, maps/map_<map>/map.mdx4 is missing` | The map folder is incomplete. Choose **File, Make ZIP** in Quarry to build all the files. If you're building by hand, see [the files of a map](without-the-editor.md#the-files-of-a-map). The same goes for `map.zone` and `map.surf`. |
| `map <map> is silent, music/<name>.ogg is missing` or `the game has no music <name>` | With `@music/` in front of the name the file comes from the mod, without it from the game. See [Campaigns](campaigns.md). For a sky the message ends the same way. |
| `map <map>: no picture <name>.png for its walls` | Put the file into the folder of the map or into `mapskin/`, or name a picture that the game has. |
| `never used: the loader does not read this folder` | The file lies where nothing looks for it, for example in `sounds/`. [Folders of a mod](manifest.md) lists the right ones. One file is named for each folder. |
| `never used: wav belongs in assets/data3, …` | The game asks for sounds only under `data3` and for music only under `data5`. See [Replace a picture, a sound or another file](assets.md). |
| `needs <mod>, …` | Install the mod that is named, in the version that is named, and switch it on. Then restart. |
| `conflicts with <mod>; switch one of them off` | One of the two says in its `mod.txt` that they do not work together. The earlier one in the order stays on. |
| `dependency/order cycle: …` | The mods in this list wait for each other. Take one of the lines `requires` or `load_after` out of their `mod.txt`. |
| `game_build differs from running build` | The mod targets another build. This manifest warning alone does not disable it. |
| “This game build is not fully supported” | Nextural did not find everything it needs in this version of the game, so only the menu works. If it does not know the game's program at all, the game starts without mods and the log has its hash. |
| “not supported on this game build” | A feature needed by this API is unavailable. Check the menu for disabled features. |
| `unknown key` in gameplay data | Check the generated `mods/schema.txt` from this build. Unknown keys are skipped. |
| `player.jump_speed becomes 25: it can be 0 to 25` | The value you set was out of range, so the nearest one that is allowed is used. |
| Asset missing or wrong in game | Check the allowed extension, normalised path, content warning and winner in `mods/conflicts.log`. A rejected file falls through to the next source. Map textures belong in the map's own folder or in `mapskin/`. |
| `ui.image cannot use <path>` | The path is relative to the mod folder. The file must be a PNG with at most 8 bits per channel, in `ui/` or another folder the loader reads. Look for a content warning above this line. |
| `<path>: not loaded again, the game keeps its own copy` | The game read this sound or font before mods started and a second read failed. For sounds this is normal on a computer without a sound device. |
| `the game has already read its own copy and keeps it` | This kind of file cannot be replaced. See [files the game loads before mods](assets.md#files-the-game-loads-before-mods). |
| `not in a map` or `not in ui_draw` | Move the call into the matching event. Register handlers in the main chunk. |
| “<mod title>: script stopped (<reason>)” | Read the traceback or budget warning in `mods/<id>/log.txt`. The reasons are CPU budget, memory cap, error rate, damaged file (it cannot be read or has a syntax error) and error at start (for example a function that this version of Nextural does not have). “memory cap, see memory_mb in mod.txt” means that this script reached its own limit, “memory cap of all mods together, 128 MB” that all scripts together did and this one held the most. The campaign stays available unless the mod sets `script_required = 1`. Fix the script and restart. |
| “<id> disabled: it cannot run without its script. …” | The manifest has `script_required = 1`, so the whole mod is off. The rest of the line names the reason. |
| `net not declared` | Add `net = host_authority` and restart. |
| Join refused | The Multiplayer page gives the reason. If the mods differ, try **Join with these mods**. If a version is missing from the lists, ask the host for its ZIP. The host sees who could not join and why, on the same page and in `mods/loader.log`. In a script, `net_session_end` gets one word. `build`, `mods`, `schema`, `version` and `order` indicate a mismatch. `order` means the same mods in an order that matters. Choose **Use the host's order** if offered. `schema` means the message definitions differ. Both players should restart. If it happens again, check that the mod defines the same messages in the same order at every start. `signed` means the host accepts only signed-in players. Open **Multiplayer → Account** to sign in. `full` means no place is free. For `busy`, try again in a moment. `banned` refers to a ban by the host, who can lift it under **Banned players**. `flood` and `bad_packets` mean that the host threw the player out for what his game sent. `host_flood` and `host_bad_packets` mean that the player's own game hung up on the host for the same thing. `elsewhere` means that the same nextural.dev account joined the session from another game. |
| "You both need the same version" of Nextural | At join, the games use different versions of the handshake. In an endless campaign such as Bottomless, the loaders can also disagree about how to build a floor. Install the newer Nextural on both computers. |
| “Mods changed since this save: …” | The message names what is missing or additional, for example `needs hello_6 1.0.0`. Any mod that is added, removed, switched on or off or updated changes the set, and so does any edit to a file of a mod that is on, even one letter in a script. The order of the mods does not matter. The slot's `.mod` file records the old set. Restore the mods and restart. The author of an updated mod can [keep older saves working](campaigns.md#update-a-mod-without-losing-saves). `allow_hash_mismatch = 1` in `mods/active.txt` loads the save anyway, with a warning. Use it for your own test saves while you work on a mod. “It has no record of its mods” means that the `.mod` file is missing or damaged. |
| A script finds its store empty | The save was made before the mod had stored anything, or `store.dat` was damaged. In that case the damaged file is called `store.dat.bad` now, and `mods/loader.log` says so. |

## Trace assets and episode startup

For a missing asset, set `trace_vfs = 1` in `mods/active.txt`, restart with the mod enabled and search `mods/loader.log` for the filename. Each path is logged once for every way the game looks for it, with the first result. After 2,000 different paths no more are logged. `save.path` in such a line stands for a picture under `data/` that the game reads as a loose file. A line with `_game` in `mods/conflicts.log` only says that the game has a file of this name. The game may still ask for another name. Remove the key or set it to 0 to disable tracing.

If New reports “Episode is unavailable”, look for `episode.find_level map=<name> result=<index>`. 0 means that the game does not know the map. Check the episode in `mod.txt`, and look in the log whether `nxep.script` was read. With a number above 0 the game knows the map. Then look in the log for files that were refused, for requests under `custom/map_<name>/` and for `map.load_end`.

## Recover from a startup crash

If `mods/startup.lock` is still there at a start, the last one ended before the main menu was on the screen and every script had started. The loader then removes the file and starts in safe mode, if it knows this version of the game. Open the MODS list, disable the suspect mod and restart. Safe mode loads manifests for the menu and leaves achievements and vanilla saves available. It lasts for one start: mods that are still marked `[on]` load again the next time. If the menu says that `mods/startup.lock` is in the way, something other than the loader put a folder or a link there. Delete it yourself.

For a vanilla start, add `-nomods` to the game's launch arguments. It skips mods and hooks, including the MODS menu. Remove the flag to use the menu again. Whenever you switch a mod on or off or change the order, restart the game. As long as no mod is on, Nextural only adds its menu.

If an achievement pops up while a mod is on, it is only the picture. The loader could not switch the pop-ups off in this version of the game, but Steam gets no achievement and no changed numbers. Progress with mods goes into files of its own. There may be a file with achievement progress that we do not know yet.
