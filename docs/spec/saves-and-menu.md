# Per-campaign saves and the in-game menu

## Save redirection

The game keeps numbered save slots and their thumbnails in `save/`, a temporary save, a global progress file, and demos. The vanilla `save/` folder is synced by Steam Cloud.

Rule: **whenever the process is tainted, the loader redirects every game write and read of these files** (hook-points.md `save.path`):

| Active campaign | Redirect target |
|-|-|
| A mod campaign `M:C` | `mods/M/save/C/` |
| None (base-game maps while tainted) | `mods/_tainted/save/` |

- Redirected: the `save/` prefix, the temporary save, the global progress file, and `demo/`. The file names inside the target stay the game's own.
- Reads are redirected the same way, so a tainted process never reads vanilla saves or progress either. The game sees an empty save list the first time a campaign runs.
- With no mod active there is no redirect and no extra file. Vanilla saves are never touched.
- Target folders are created on first write. A redirected path that would leave the target folder is refused (vfs.md path rules apply to the game's file name too).

This keeps modded saves out of Steam Cloud, keeps vanilla progress away from modded play, and keeps each campaign's slots apart.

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

- `slotN.mst`, the Luau store snapshot of every mod with a store, in the store format below with one block per mod.

Both are written to a temporary name and renamed into place after the game's save write succeeds.

Loading a slot:

- If `slotN.mod` is missing or unreadable, or its `modset` differs from the running mod-set hash, the menu shows "Mods changed since this save" and refuses the load. `allow_hash_mismatch = 1` in `active.txt` turns the refusal into a warning.
- After the game's load succeeds, each mod's store is replaced by its block from `slotN.mst` (a missing block means an empty store), then the `load(slot)` event fires.

## Store files

Each mod has one store per context. The context is the active campaign's id for a campaign-scope mod, or `_global` for a global-scope mod.

| Context | File |
|-|-|
| Campaign `C` of the mod's own | `mods/<id>/save/C/store.dat` |
| `_global` | `mods/<id>/store.dat` |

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

Reading validates every length against the bytes left before using it. Any error makes that store start empty; the bad file is renamed to `store.bad` and the mod gets a log line.

## The MODS menu

A new **MODS** entry on the main menu (hook-points.md `menu.main_build`). Its screens are drawn with the game's own menu art and fonts through the game's draw calls, and use the game's menu input.

1. **Mod list.** Every mod found in `mods/`, with enabled state, title, version, and a status mark (ok, warning, disabled with a reason). Controls: enable, disable, move up, move down, open detail.
2. **Detail.** Title, author, version, description, scope, net use, error messages with line numbers, conflict count, "replaces base map" flag, runtime disable reason.
3. **Campaigns.** One entry per campaign of the enabled mods. For each: New (pick an episode and skill), Continue (the newest slot in that campaign's save folder), and the slot list.
4. **Host and Join** (net.md "Sessions").

Changes to the enabled set or order write `active.txt` and `loadorder.txt` and show "Restart to apply". The loader never reloads mods in a running process in v1, because assets, gameplay data and Luau states are built at start-up.

Menu text from mods is shown only after replacing control and non-ASCII characters, and is cut to the width of its box.

## Safe mode

- `-nomods` on the command line: vanilla mode (overview.md "Modes"). No hooks, no MODS entry.
- Crash safe mode: if `mods/startup.lock` exists at start, the previous start crashed between writing the lock and the first main-menu frame. The loader deletes the lock and starts in menu-only mode. The MODS entry shows "Mods were turned off because the game crashed while loading them." The mod list works, so the player can disable the bad mod and restart.
- In both cases no mod content loads, nothing is tainted, and achievements work as normal.
