# Change health, damage and jumping

Gameplay data can change the health of every monster, the damage of the ordinary brute, the values of each difficulty and the jump speed. It cannot change weapons, ammunition, items or how monsters move. The [key tables](../spec/gamedata.md) list everything, and [`check_mod`](../../sdk/README.md) finds a key that does not exist.

Start the game with a mod switched on and open `mods/schema.txt`. It lists every section and key the way your file has to spell them, with the type, the range and the game's own value. The [key tables](../spec/gamedata.md) also have the units, all seven difficulties and the health that each monster starts with.

Name the file in `mod.txt`. If you name several, a later one wins over an earlier one.

```ini
gamedata = gamedata/ember.gd
```

This example gives the ordinary brute 255 health instead of 170 and his shots 35 damage instead of 31. The player does a fifth less damage on the difficulty Dominator and jumps higher.

```ini
[beast_brute]
health *= 1.5
damage = 35

[skill.dominator]
playerDmg *= 0.8

[player]
jump_speed = 15
```

`=` replaces a number and `*=` multiplies it. Write whole numbers for the type `i32`, and `= 0` or `= 1` for the type `bool`. When a whole number is multiplied, the part after the point is dropped. Mods apply in the order of the list under MODS, and the mod of the campaign you play comes last, so its values win. A result outside the range is moved to the nearest limit, and a warning says so. If two mods change the same number, [`mods/conflicts.log`](assets.md#read-conflictslog) names both.

Jump speed and difficulty change when a map starts. A monster gets its new health and damage when it appears, whether the map or a script puts it there. A monster from a save keeps what it had, and one that does not start with full health keeps its health.

Five bosses get their health from the difficulty: `beast_hunter`, `beast_frogboss`, `beast_brainprime`, `beast_brainsuckerboss` and `beast_largebloop`. There `*=` multiplies the number that the difficulty gives, and `=` replaces it.

Use UTF-8 with an optional BOM, LF or CRLF, and `#` comments. Section names fit 48 bytes. Each mod may list 16 files of up to 256 KiB and 10,000 lines each. Unknown sections, unknown keys and malformed lines are skipped, and the rest of the file counts. `mods/loader.log` and the mod's page name the file and the line, for example `gamedata/ember.gd line 4: unknown section`.
