# Per-campaign saves and the in-game menu

## Save redirection

The game keeps numbered save slots and their thumbnails in `save/`, a temporary save, a global progress file, and demos. The vanilla `save/` folder is synced by Steam Cloud.

Rule: **whenever the process is tainted, the loader redirects every game write and read of these files** (hook-points.md `save.path`):

| Active campaign | Redirect target |
|-|-|
| A mod campaign `M:C` | `modsaves/M/C/` |
| None (base-game maps while tainted) | `modsaves/_tainted/` |

- Redirected: the `save/` prefix, the temporary save, the global progress file, and `demo/`. The file names inside the target stay the game's own.
- Reads are redirected the same way, so a tainted process never reads vanilla saves. The one exception is the progress file: the game reads its own before it loads the loader. At start-up the loader therefore adds the furthest level and the records of the campaign levels from `modsaves/_tainted/globsave.save` to what the game has read, the better value of each. Levels opened in the normal game stay open with mods on, and levels opened with mods on are open again after a restart with mods on. Nothing goes back into the normal game's file.
- With no mod active there is no redirect and no extra file. Vanilla saves are never touched.
- Target folders are created on first write. A redirected path that would leave the target folder is refused (vfs.md path rules apply to the game's file name too).

This keeps modded saves out of Steam Cloud, keeps vanilla progress away from modded play, and keeps each campaign's slots apart.

### The game's save list

The Save and Load pages do not read the folder. They show arrays of nine entries that the game fills when it starts and again after each save: `save.titles` holds `empty` or the map title and level time, `save.notes` holds the date and skill, and the bytes at `save.used` say which slots have a save. The Load page does nothing for a slot whose byte is 0. Without help, a campaign would therefore show the slots of the last folder that was listed, and offer to overwrite a save that is not in its own folder.

The loader fills all three from the current redirect target at every `map.load_begin`, which includes the scene behind the main menu. It reads the first 256 bytes of each `slotN.sav`: a save starts with the two texts, with `<desc>` between them and a zero byte after them. It also sets `save.picture` to -1. The pages keep one slot picture and read `slotN.png` only when the pointer is over a slot with another number, so a slot would otherwise keep the picture of the last campaign. The addresses and this layout were found by watching the running game's files and memory. No game code was read for them.

A slot button has room for 13 letters beside the level time, less than the end screen has in a wide window. While the game writes a save, the loader therefore gives it a title of at most 13 letters, ending in `...` when it was cut, and puts the longer one back afterwards.

With a mod enabled, saves made in the normal game are not listed, because the normal episodes then save to `modsaves/_tainted/`. They are listed again as soon as no mod is enabled.

## Sidecar files

Every slot save written while tainted gets two loader files next to it:

- `slotN.mod`, text, manifest syntax:

  ```
  format = 1
  campaign = ember_station:ember
  modset = <64 hex characters>
  game_build = 2008
  mod = base_tweaks 1.2.0
  mod = ember_station 1.0.0
  ```

  A save on a floor of an endless campaign also has `floor = <64 hex characters>`, the SHA-256 of the names and contents of the floor's files without the baked light.
- `slotN.mst`, the Luau store snapshot of every mod with a store, in the store format below with one block per mod.
- `slotN.gdb`, the gamedata skill baseline for the slot, written by the gamedata module. See [gamedata](gamedata.md).

Each of these saves also gets `slotN.rows`. It says which row of the map each object came from, so that players still share glass, crates and switches after the host has loaded the save. It holds for that save and that map alone. If it is missing, damaged or does not fit, the save loads as usual and each player keeps his own breaks until the next map.

All are written to a temporary name and renamed into place after the game's save write succeeds.

Loading a slot:

- If `slotN.mod` is missing or unreadable, or its `modset` differs from the running mod-set hash, the load is refused. The message starts with "Mods changed since this save:" and names the mods that are missing or additional, taken from the `mod` lines, or says that the file has no record or that only files differ. It stands on the page where the player chose the slot, on the game's own Load page and in `loader.log`. `allow_hash_mismatch = 1` in `active.txt` turns the refusal into a warning.
- The load is not refused when every difference between the `mod` lines and the running mods is another version of a mod that names the saved version in its `saves_from`. A mod speaks for itself only. The save, the stores and the gameplay baseline then go through the same checks as in any other load. The old mod-set hash cannot be checked in this case, so a change in the files of another mod whose version stayed the same goes unnoticed. If the versions are the same and only files differ, `saves_from` does not help.
- A save of an endless campaign is not refused either when the campaign's own mod has another version. If `floor` in `slotN.mod` is missing or is not the hash of the floor that the loader makes now, the player keeps his weapons and starts that floor from its beginning, with the message "This floor has changed since you saved, so it starts from the beginning."
- When the game has loaded the saved map, and before scripts get `map_start`, look up each mod in `slotN.mst`. A valid block replaces that mod's current store. A missing block means an empty store. If the block is present but corrupt, keep the current store and log a warning for that mod. Other mods can still load their valid blocks.
- If the snapshot framing is corrupt, block membership cannot be established. Keep the current stores and log a warning.
- Fire `load(slot)` after the load has succeeded, which is after `map_start`.

**New** starts with an empty store for the campaign's mod. A global store is kept. The same holds for every other way into a campaign from outside it that does not load a save, such as the game's own Custom Map list. A player who joined a session keeps his store.

Before the game writes a save, the loader opens the slot and the temporary save for writing. If one cannot be written, the save is refused with a message, because the game would crash on it. The same holds in menu-only mode for the game's own save folder. The picture of a refused save goes nowhere, so the picture of an older save in that slot stays, and the game's own "Game saved" line does not appear. Any other file that the game cannot open for writing is written to nowhere, because the game does not check.

## Store files

Each mod has one store per context. The context is the active campaign's id for a campaign-scope mod, or `_global` for a global-scope mod.

| Context | File |
|-|-|
| Campaign `C` of the mod's own | `modsaves/<id>/C/store.dat` |
| `_global` | `modsaves/<id>/store.dat` |

The live store is written at map end, after a save, and at exit, always to a temporary file that is then renamed over the old one.

Store format (little-endian):

```
magic     4 bytes  "NXS1"
count     u32      number of entries, at most 4,096
entries   count ×  entry
entry:
  keylen  u8       1-64
  key     keylen bytes, UTF-8
  value   value
value:
  type    u8       1 false, 2 true, 3 number, 4 string, 5 table
  number  f64      (type 3) finite
  string  u32 len, len bytes, len at most 16,384   (type 4)
  table   u16 n, n × (key value, scalar value)     (type 5) n at most 256
          a table key is a string or number value; a table value is false, true, number or string
```

A `.mst` file is a sequence of blocks: `u8 idlen, id, u32 bodylen, body`, where body is one store in the format above.

Reading validates every length against the bytes left before using it. A missing `store.dat` starts the mod with an empty store. If a `store.dat` is there but cannot be opened or read, for example because another program holds it or its rights changed, log a warning, start the mod with an empty store and do not write this store until it is loaded again: the file on disk is the only copy. If an existing `store.dat` fails to decode, log a warning, start the mod with an empty store and rename the original to `store.dat.bad`, replacing any older backup of that name. If the rename fails, report the failure and suspend writes to this store path until the original has been preserved.

## The MODS menu

A new **MODS** entry on the main menu (hook-points.md `menu.main_build`). Its screens are drawn with the game's own menu art and fonts through the game's draw calls, and use the game's menu input.

1. **Mod list.** Every mod found in `mods/`, with enabled state, title, version, and a mark for a warning or an error. **Not loaded** lists files and folders in `mods/` that are no mod, with what to do. The MODS button is on the main menu and on the page after a finished episode, also when no mod is found.
2. **Detail.** Title, author, version, description, scope, net use, error messages with line numbers, a **Conflicts** page that names the winner of each file and key, "replaces a map of the game" flag, why the script was stopped or the mod disabled. Controls: enable, disable, move up, move down.
3. **Campaigns.** One entry per campaign of the enabled mods. For each: New (pick an episode and skill), Continue (the newest slot in that campaign's save folder), and the slot list with level, date and skill. New, Continue and a slot ask first when a game is running. The page names a map without files.
4. **Host and Join** (net.md "Sessions").
5. **Get mods.** The mods of nextural.dev with their state, and a page for each with one button. Installs and updates beside the running game ([get-mods.md](get-mods.md) "The page"). Missing in a build without a key.
6. **Updates.** Whether Nextural and the mods are kept up to date by themselves, and what is out or ready. The question comes once by itself, over the first main menu ([update.md](update.md) "What the player sees"). Missing in a build without a key and in a version with a word behind it.

Changes to the enabled set or order write `active.txt` and `loadorder.txt` and show "Restart to apply". The loader never reloads mods in a running process in v1, because assets, gameplay data and Luau states are built at start-up. The one exception is a test run in which the author plays: it can read the scripts again (layout-and-load-order.md "The author plays").

Menu text from mods is shown only after replacing control and non-ASCII characters, and is cut to the width of its box.

## Safe mode

- `-nomods` on the command line: vanilla mode (overview.md "Modes"). No hooks, no MODS entry.
- Crash safe mode: if `mods/startup.lock` exists at start, the previous start crashed between writing the lock and the first main-menu frame. The loader deletes the lock and starts in menu-only mode. The main menu and the MODS list show "The game crashed while loading mods, so they are off now. Mods marked [on] load again next time." The mod list works, so the player can disable the bad mod and restart.
- Read-only `mods/` folder: menu-only mode with "Mods are off: the mods folder cannot be written. Allow writing, or close the other running game."
- A `mods` folder that is itself a link, also a Unix symbolic link under Wine: nothing is read or written through it. Menu-only mode with "Mods are off: the mods folder is a link to another place. Put a real folder there, then start again."
- A `mods/startup.lock` that the loader cannot delete or write, for example a folder with files in it or a link: menu-only mode with "Mods are off: mods/startup.lock is in the way or cannot be written. Delete it, then start again." The loader never made such a thing. It removes an empty folder of that name itself, and one named `loader.log`, and starts as usual.
- If a read-only file, an open file, a non-empty folder or a link blocks `loader.log`, the loader tries `loader-2.log` through `loader-4.log`. If all four names are blocked, the game starts in menu-only mode. Free any one of the four names and start again.
- In all these cases of menu-only mode no mod content loads, nothing is tainted, and achievements work as normal.
