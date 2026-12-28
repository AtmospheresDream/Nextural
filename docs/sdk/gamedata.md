# Change health, weapons and movement

A gameplay data file can change weapons and pick-ups, how you move and take damage, monster health, the ordinary brute’s shot damage and the difficulty settings.

For enemies, the player and the difficulties you do not have to write it. In [Quarry](editor.md), Ctrl+M shows the campaign page, and **Numbers** there lists the values with the ones of the game beside them. Choose **Enemies**, **Player** or a difficulty in the list. Type `45`, or `200%` for twice as much. Quarry writes the file `gamedata/numbers.gd` and the line in `mod.txt`.

Weapons and pick-ups are not in that list. Write them by hand, as the rest of this page shows. If Quarry has made the file already, you can add your lines to it.

## Make a slower, stronger shotgun

Add this line to your mod’s [`mod.txt`](manifest.md) before any sections.

```ini
gamedata = gamedata/shotgun.gd
```

Save this as `gamedata/shotgun.gd` inside the mod folder.

```ini
[gun_shotgun]
damage = 13
wait = 24
double_wait = 55
pump = 78
magazine = 8
loaded = 8
spread *= 0.9
```

Enable the mod in **MODS**, restart and pick up a shotgun on a fresh map. It holds eight shells. Each pellet does 13 damage before difficulty applies. After two singles or one double, the last wait ends and the pump starts. A step is 1/60 of a second. The [Heavy Shotgun example](../../examples/heavy_shotgun) also cuts the shells you find.

`=` sets a value. `*=` multiplies the current value, so the last line narrows a single shot sideways by 10%. For `i32`, set a whole number. Multiplication drops any fractional part. For `bool`, use `= 0` or `= 1`.

## I want …

Start the game with a mod enabled. `mods/schema.txt` lists each available key with its description, type, limits and stock value. Write `gun_pistol.damage` as `damage` under `[gun_pistol]`.

| I want … | What to change |
|---|---|
| A stronger pistol | Raise `gun_pistol.damage` |
| A faster reload | Lower `gun_pistol.reload` or raise `gun_shotgun.reload_rate` |
| More ammunition from pick-ups | Raise `ammo_pistol.amount` for rounds or `gun_shotgun.ammo` for shells |
| A bigger magazine | Raise `gun_subgun.magazine` and set `gun_subgun.loaded` for the first pick-up |
| To run faster | Raise `player.walk_speed` or `player.sprint_factor`. The game stops at 30 units per step |
| A higher jump | Raise `player.jump_speed` |
| Less gravity | Lower `player.gravity` |
| No fall damage | Set `player.fall_damage` to 0 |
| More health at the start | Set `player.start_health` and `player.drain_above` to 250 so the extra health stays |
| A kick that throws enemies further | Raise `kick.push` |
| Longer power-ups | Raise `powerup_damage.time` or `powerup_bucket.time` |
| A grenade that goes off sooner | Lower `gun_launcher.fuse` |

## When changes take effect

The loader follows the **MODS** list, then applies the active campaign’s mod last. Files in one mod run in the order listed. A later `=` replaces earlier changes. [`mods/conflicts.log`](assets.md#read-conflictslog) names mods that change the same key. In co-op everyone needs the same mods. If the order changes the result, the game asks the guest to [use the host's order](multiplayer.md#host-and-join).

The numbers apply at map start and when you load a save. New shots use them. Saved ammunition and monsters keep their state. Fresh monsters get the new health if they start at full health. For the five bosses marked **B** in the [tables](../spec/gamedata.md#monster-health), `*=` scales the health the difficulty gives them.

## If a line does nothing

Check the mod’s page or `mods/loader.log` for the file and line. `unknown section` or `unknown key` means the loader skipped that entry. Check the spelling in `mods/schema.txt`. If a value “becomes” another number, the loader used the nearest limit after combining the mods.

Use UTF-8 and `#` for comments. See the [file limits and key tables](../spec/gamedata.md) or run [`nextural-check`](../../sdk/README.md) to check your mod.
