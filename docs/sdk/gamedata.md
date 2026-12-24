# Change gameplay data

Gameplay data can change the health of every monster, the damage of the ordinary brute, the values of each difficulty and the jump speed. It cannot change weapons, ammunition, items or how monsters move. The [key tables](../spec/gamedata.md) list everything, and [`check_mod`](../../sdk/README.md) finds a key that does not exist.

Start the game with a mod active and open `mods/schema.txt`. Copy the exact section and key spelling from a verified row. Each row gives its type, range and vanilla default. See the [v1 key tables](../spec/gamedata.md) for units, all seven presets and constructor HP.

List the files in manifest order.

```ini
gamedata = gamedata/ember.gd
```

For example, this file gives fresh ordinary brutes 255 HP, sets their base projectile damage to 35 and adjusts the Dominator difficulty.

```ini
[beast_brute]
health *= 1.5
damage = 35

[skill.dominator]
playerDmg *= 0.8

[player]
jump_speed = 15
```

Use `=` to replace and `*=` to multiply. Use finite decimals, integral values for integer assignments, and only `= 0` or `= 1` for booleans. Integer products round toward zero. Global mods apply in load order, and the mod of the campaign being played comes last, so its values win. The final result is clamped with a warning. Multiple contributors produce a [conflict line](assets.md#read-conflictslog).

Jump speed and the selected difficulty profile apply at map entry. Beast health applies only to a fresh, live spawn at its full positive starting HP. For the five ratio-scaled bosses, `*=` scales the constructor's difficulty-adjusted HP once and `=` gives final HP. Reloading a slot preserves saved actors, including damage already taken. Restored difficulty affects future uses and spawns.

Use UTF-8 with an optional BOM, LF or CRLF, and `#` comments. Section names fit 48 bytes. Each mod may list 16 files of up to 256 KiB and 10,000 lines each. Unknown sections, unknown keys and malformed lines are skipped, and the rest of the file counts. `mods/loader.log` and the mod's page name the file and the line, for example `gamedata/ember.gd line 4: unknown section`.
