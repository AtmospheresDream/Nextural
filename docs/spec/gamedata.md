# Gameplay-data overrides

Mods change enemy, weapon, item, skill and player values with plain-text `.gd` files. The loader validates every value against a schema and writes the result into the game's own value tables at map load.

## Schema

The schema is built into the loader per game build, next to the address table (hook-points.md "Gameplay-data tables"). Each key has a section, a name, a type, a minimum, a maximum, the vanilla default, and the hook-table entry that locates it.

At start-up in modded mode the loader writes `mods/schema.txt` so authors can see every supported key:

```
# section.key type min max default
beast_brute.health  f32 1 100000 <default>
beast_brute.speed   f32 0 100 <default>
beast_brute.drops   drops 0 8 <default>
gun_shotgun.damage  i32 0 10000 <default>
skill.dominator.playerDmg f32 0 100 <default>
player.run_speed    f32 0 100 <default>
```

Which keys exist is decided when the values are located in the game. Until a key is located and verified, it is not in the schema and setting it gives an "unknown key" warning.

## Sections

- `beast_<name>`, `gun_<name>`, `item_<name>`, `ammo_<name>`, `armor_<name>`, `food_<name>`, `powerup_<name>`: the game's entity type strings, as used in map zone files.
- `skill.<name>`: one difficulty level. Key names are the game's skill table keys without their `skill_` prefix.
- `player`: player movement values.

## File syntax

```
# gamedata/ember.gd
[beast_brute]
health *= 1.5
speed  = 1.25
damage *= 2
drops  = item_healthkit:0.25 ammo_shell:0.5

[gun_shotgun]
damage = 14
clip = 8

[item_healthkit]
amount = 25

[skill.dominator]
playerDmg *= 0.8
bossHealthRatio = 1.5

[player]
run_speed = 10.5
jump_speed = 13.0
gravity_speed = 0.60
```

- UTF-8, optional BOM, LF or CRLF, `#` comments, at most 256 KiB and 10,000 lines per file, at most 16 files per mod.
- `[section]` headers as above. Section names are at most 48 bytes.
- `key = value` replaces. `key *= value` multiplies the value that is current at that point (vanilla, or as set by an earlier mod). `*=` is allowed only on number types.
- Types: `i32`, `f32` (finite decimal numbers), `bool` (`0` or `1`), and `drops`: up to 8 entries of `<type>:<chance>`, where `<type>` is a registered item type and `<chance>` is 0-1.
- An unknown section or key gives a warning and is skipped. A syntax error skips that line with a warning. Neither disables the mod.

## Resolution

For each key, starting from the vanilla value captured the first time the loader touches it:

1. Take every active mod that sets the key: global-scope mods, plus the active campaign's mod if it is campaign-scope.
2. Apply their operations in load order, and within one mod in file order.
3. Clamp the result to the schema's minimum and maximum, with a warning if clamped. An `i32` result is rounded toward zero after multiplication.

A key set by more than one mod is listed in `conflicts.log`. The last operation in order wins for `=`; `*=` operations compose.

## When values apply

- At every map load, before the map's entities spawn (hook-points.md `map.load_begin`), the loader writes the vanilla snapshot back to every key it has ever changed, then writes the resolved values for the now-active mods.
- Values never change during a map.
- In menu-only and vanilla modes nothing is written.

## Rules for the table entries

- The loader writes only addresses listed in the build's gameplay-data table, each with its expected type and size.
- Every write goes through the table: no script, file or packet ever supplies an address or offset.
- A table entry whose verification fails at start-up (hook-points.md) removes that key from the schema for the session.
