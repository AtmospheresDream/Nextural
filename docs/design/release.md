# Before you release

## The level

- [ ] Run `nxmap check <level folder> <game folder>`. Fix every error and read every warning. [Make a level](../sdk/levels.md)
- [ ] Play from the start to the exit on Pushover and on the hardest setting you support. [Combat](combat.md)
- [ ] Open every locked door with its key. The check looks for a key behind its own door, but it can miss a way on a large level. [Layout](layout.md)
- [ ] Fall into every pit. Check that you can get out or die at once. [Scale](scale.md)
- [ ] Ride every lift. Send it away without you and check that you can get it back. [Movers](movers.md)
- [ ] Count the secrets in the game. Check that each holds something. [Layout](layout.md)

## The numbers

Run `nxmap measure <level folder>`. Check why any figure falls far outside these stock values.

- [ ] `enemies.count` lies between [45](numbers.md#enemies-few) and [202](numbers.md#enemies-many) for a full level. [Combat](combat.md)
- [ ] `supplies.ammunition_per_enemy_health` is [1.2](numbers.md#ammo-ratio-low) or more. [Pick-ups](pickups.md)
- [ ] `supplies.health_per_100_enemy_health` is [1.7](numbers.md#health-ratio-low) or more. [Pick-ups](pickups.md)
- [ ] `light.floors.median` is near [0.64](numbers.md#floor-light). [Light](light.md)
- [ ] `counts.triangles` is below [30,804](numbers.md#triangles-most). [Performance](performance.md)

## The mod

- [ ] Remove all game files, including maps, pictures and sounds. Leave out screenshots of stock levels. [What you may copy](stock-maps.md#what-you-may-copy)
- [ ] Test on a clean copy of the game with only your mod enabled. [The manifest](../sdk/manifest.md)
- [ ] After a full game, check `mods/loader.log` and any `mods/<id>/log.txt` for errors and warnings. Resolve each one.
- [ ] Save halfway through the level and load that save.
- [ ] If `mod.txt` sets `net = host_authority`, finish the level with two players. [Multiplayer](multiplayer.md)
- [ ] Describe the mod in `mod.txt` and credit everyone whose work it includes.

## A last look

**Let somebody play it who has never seen it, and say nothing.** Opinion: this finds more than all the lines above. Note each time they stop, turn around or open the menu. Those are the places to change.
