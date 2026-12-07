# Mod folder layout and load order

## `mods/`

```
mods/
  active.txt            enabled mods and options (written by the menu)
  loadorder.txt         order, lowest priority first (written by the menu, may be hand-edited)
  loader.log            loader log, capped
  conflicts.log         generated: overridden paths and gameplay-data keys
  schema.txt            generated: supported gameplay-data keys
  startup.lock          present only during mod start-up
  _tainted/save/        saves made while tainted outside a mod campaign
  <mod_id>/
    mod.txt             manifest (required)
    scripts/            Luau source, *.luau only
    maps/map_<name>/    one folder per map, same file set as a game custom map
    assets/data/...     overrides for paths in the game's main archive
    assets/data3/...    overrides for sound
    assets/data5/...    overrides for music
    music/<name>.ogg    mod-only music
    sky/<name>/         mod-only skies
    mapskin/            map tile textures
    gamedata/*.gd       gameplay-data files
    save/<campaign>/    created by the loader
    store.dat           created by the loader (global-scope store)
    log.txt             created by the loader
```

- The loader reads only the folders above, and only files whose extension is on the VFS allowlist. Loose `.dll`, `.exe`, `.bat`, `.cmd`, `.lnk`, `.luauc` and any other extension are never opened.
- `save/`, `store.dat` and `log.txt` are written only by the loader. A mod that ships them has them ignored (and they are left out of the mod-set hash).
- A folder name that is not a valid mod id is skipped with a log line.
- Mods are folders only. Packed (ZIP) mods are not supported in v1.

## `active.txt`

Same syntax as a manifest, with no sections.

```
format = 1
enabled = base_tweaks
enabled = ember_station
last_campaign = ember_station:ember
allow_hash_mismatch = 0
```

| Key | Type | Meaning |
|-|-|-|
| `format` | integer | `1`. |
| `enabled` | list of id | Mods to load. A mod found in `mods/` but not listed is disabled. New mods start disabled. |
| `last_campaign` | `<mod_id>:<campaign>` | What "Continue" in the menu opens. |
| `allow_hash_mismatch` | `0` or `1` | Lets saves made with a different mod set load (saves-and-menu.md). Default 0. |

A missing or unreadable `active.txt` means no mod is enabled.

## `loadorder.txt`

One mod id per line, lowest priority first. `#` comments and blank lines are allowed. Unknown ids are ignored. Mods not listed sort after all listed mods, by id.

## Load order

1. Start from the enabled mods that parsed without error.
2. Disable any mod whose `requires` names a mod that is missing, disabled, or the wrong version. Repeat until nothing changes, so dependents of disabled mods are disabled too.
3. Build a graph with an edge A before B for every `B requires A` and every `B load_after A` where A is enabled.
4. Sort with Kahn's algorithm. When several mods are ready, take the one earliest in `loadorder.txt`, then by id (byte order).
5. Mods left in a cycle are disabled, with the cycle named in the message. Their dependents are disabled by step 2 again, and the sort reruns.
6. Apply `conflicts`: walk the sorted list; if a mod conflicts with an earlier enabled mod (in either direction of the declaration), disable the later one. Rerun from step 2 if anything changed.

The result is the load order. Later mods have higher priority: they win asset and gameplay-data conflicts, and their Luau handlers run after earlier mods' handlers.

Every disabled mod keeps a reason for the menu: parse error, missing dependency, version, cycle, conflict, or a runtime disable (sandbox.md).

## Scope

- `scope = global`: the mod's Luau handlers and gameplay data are active whenever the mod is enabled.
- `scope = campaign`: the mod's Luau handlers receive events, and its gameplay data applies, only while one of its own campaigns is the active campaign (campaigns.md "Active campaign"). The Luau state still exists the whole time.
- Asset overrides from `assets/` apply whenever the mod is enabled, whatever the scope.

## Conflicts

- **Assets.** One winner per virtual path: the highest-priority mod that has the file, with the active campaign's mod placed above all others (vfs.md). Every path that more than one source provides is written to `mods/conflicts.log`, with the winner first. The menu shows the count per mod.
- **Gameplay data.** Resolved per key, in load order (gamedata.md). A key set by more than one mod is logged in `conflicts.log`.
- **Maps and episodes.** Mod maps and episodes are always namespaced (campaigns.md), so they never clash. A mod that replaces a base map does it as an asset override and is flagged "replaces base map" in the menu.
- **Luau.** No conflicts: one state per mod. Handler order follows load order.

`conflicts.log` format, one line per conflict:

```
asset <virtual path> <winner_id> <loser_id> [<loser_id>...]
gamedata <section>.<key> <winner_id> <loser_id> [<loser_id>...]
```

## Mod-set hash

The mod-set hash identifies exactly which mods and files are active. Saves and multiplayer use it.

1. Take the enabled mods after load order is resolved, sorted by id (byte order).
2. For each mod, list every file the loader would read from it (allowlisted extension, inside a read folder, not `save/`, `store.dat` or `log.txt`), as normalised paths relative to the mod folder, sorted by byte order.
3. For each file, emit one record: `id NUL version NUL path NUL hex(SHA-256(file contents)) LF`, with lower-case hex.
4. The mod-set hash is SHA-256 over all records in order, written as 64 lower-case hex characters.

The loader carries its own SHA-256. The hash is computed once at start-up.
