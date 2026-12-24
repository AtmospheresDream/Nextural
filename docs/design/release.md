# Before you release

Go through the list from top to bottom. Each line links to the page that says why.

## The level

- [ ] `nxmap check` with the game folder shows no error, and you have read each warning. [Make a level](../sdk/levels.md)
- [ ] You have played from the start to the exit on Pushover and on the hardest setting you support. [Combat](combat.md)
- [ ] You have opened every locked door with its key. The check looks for a key behind its own door, but it can miss a way on a large level. [Layout](layout.md)
- [ ] You have fallen into every pit and come out again, or died at once. [Scale](scale.md)
- [ ] You have ridden every lift and sent it away without you. [Movers](movers.md)
- [ ] You have counted all secrets in the game, and each holds something. [Layout](layout.md)

## The numbers

Run `nxmap measure` on the level. Know the reason for each number that is far off.

- [ ] `enemies.count` lies between [45](numbers.md#enemies-few) and [202](numbers.md#enemies-many) for a full level. [Combat](combat.md)
- [ ] `supplies.ammunition_per_enemy_health` is [1.2](numbers.md#ammo-ratio-low) or more. [Pick-ups](pickups.md)
- [ ] `supplies.health_per_100_enemy_health` is [1.7](numbers.md#health-ratio-low) or more. [Pick-ups](pickups.md)
- [ ] The middle of `light.floors` is near [0.64](numbers.md#floor-light). [Light](light.md)
- [ ] `counts.triangles` is below [30,804](numbers.md#triangles-most). [Performance](performance.md)

## The mod

- [ ] It holds no file from the game: no map, picture or sound, and no screenshot of the game's own levels. [What you may copy](stock-maps.md#what-you-may-copy)
- [ ] It works as the only mod that is on, in a clean copy of the game. [The manifest](../sdk/manifest.md)
- [ ] `mods/loader.log` and your mod's own log show no error and no warning after a whole game.
- [ ] Saving and loading in the middle of the level works.
- [ ] If it says `net = host_authority`, two players have finished it together. [Multiplayer](multiplayer.md)
- [ ] The text in `mod.txt` says what it is, and names everybody whose work is in it.

## A last look

**Let somebody play it who has never seen it, and say nothing.** Opinion: this finds more than all the lines above. Note each time they stop, turn around or open the menu. Those are the places to change.
