# Pick-ups

Ammunition, health, guns and armour: how much, and where.

## Guns

**Put the first gun within [2](numbers.md#first-gun) seconds of the start.** In e4m1 a pistol, a machine gun and a launcher lie around [the gate](places.md#barrel-yard) where the player begins.

**Do not count on a gun from the level before.** The game has a level select, so the player may come with nothing. Every one of the fifteen levels has guns of its own, like [the wreck](places.md#wreck). Put down what your level needs. Add `1024` to a gun's `skill` mask if it should lie there only for somebody who starts with this level.

**Opinion: show a new gun, then give it a room that suits it.** A flame thrower wants a crowd in a corridor. A launcher wants a group far away.

## Ammunition

**Put in ammunition for [1.5](numbers.md#ammo-ratio) times the health of all enemies.** e3m2 is the level in the middle, and the leanest ones have [1.2](numbers.md#ammo-ratio-low). This counts every shot as a hit, so with [1.2](numbers.md#ammo-ratio-low) the player is close to running dry. `nxmap measure` prints yours as `ammunition_per_enemy_health`.

**Match it to the guns that lie in the level.** In [the wreck](places.md#wreck) grenades lie beside the launcher and shells beside the shotgun.

## Health

**Put in [5](numbers.md#health-ratio) points of health for each hundred points of enemy health.** The leanest levels have [1.7](numbers.md#health-ratio-low). A brute has [170](numbers.md#brute) and the player [200](numbers.md#player-health), so the kits alone never make up for standing still. He is meant to dodge.

**Put a first-aid kit before a hard fight.** e2m2 has just one, at the door to [the arena](places.md#arena). It tells the player what is coming.

## Armour

**Keep armour rare.** A level has [600](numbers.md#armour) points in all. In e1m2 all of it lies in two secrets. Opinion: it is the best reward for one, because the player notices it for minutes afterwards.

## Where

**Put about [31%](numbers.md#pickups-guarded) of the pick-ups into rooms with enemies.** The rest lie between the fights, like the two guns in [the wreck](places.md#wreck) of e5m2. A stock level has [85](numbers.md#pickups) in all.

**Opinion: show it at the door, and make him do something for it.** He sees the pick-up when he comes in. To get it, he crosses the floor, climbs the crates or takes the long way round the pillar.

**Put something into every secret.** The secrets of a level hold [9](numbers.md#secret-pickups) pick-ups together. [The roof of the diner](places.md#diner-roof) in e1m2 has a flame thrower and a first-aid kit.
