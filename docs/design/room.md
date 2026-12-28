# Make one room

Open a copy of [one_room.json](one_room.json) in [Quarry](../sdk/editor.md) and change it, or start with an empty box. Visit [the middle room](places.md#middle-room) in e1m1 for a similar floor plan, light, two enemies and two ways out. Its ceiling is much higher than usual.

## The box

- **Give it [1024](numbers.md#fight-short) by [1568](numbers.md#fight-long) of open floor, and [976](numbers.md#fight-height) of height.** These are the stock medians for rooms with enemies. A narrow strip between a pillar and a wall is not open floor, so make the room wider by the strips. The player sprints its long side in [0.97](numbers.md#fight-seconds) seconds, so he can always leave a bad spot. For a quieter room try the overall medians of [480](numbers.md#room-short) by [768](numbers.md#room-long).
- **Give it [2](numbers.md#fight-ways) ways out.** With one way out the player backs into the door and shoots from there.
- **Make a door [256](numbers.md#door-width) wide, [256](numbers.md#door-height) high and [32](numbers.md#door-thickness) thick.** A corridor is [256](numbers.md#corridor-width) wide between its walls and [480](numbers.md#corridor-height) high. See [the plain door](places.md#plain-door) in e5m1.
- **Put floors, walls and doors on multiples of [64](numbers.md#player-width).** Then textures and parts line up.

A painted floor makes [the gym](places.md#gym) recognisable in a plain box. See [scale](scale.md).

## The floor

- **Break the floor up with something as high as the player.** Two or four pillars or stacks of crates are enough. They stop bullets and give him a circle to run. See the pillars of [the arena](places.md#arena).
- **Use two heights.** Stairs rise [30](numbers.md#stair-rise) for every [64](numbers.md#stair-run). The player walks up [96](numbers.md#step) units. A [128](numbers.md#ledge) ledge needs a jump. A normal jump reaches [145](numbers.md#jump-height). See [the plain stairs](places.md#plain-stairs) in e1m1.
- **Leave [464](numbers.md#fight-height-low) of headroom or more where enemies fight.** Many of them jump or fly.

See [scale](scale.md), [layout](layout.md).

## The light

- **Light the floor to about [0.7](numbers.md#fight-light) on a scale from `0` to `1`.** Keep even a dark fight above [0.31](numbers.md#fight-dark), so that enemies can be seen. After texturing, aim for the stock `light.seen` estimate of [0.1](numbers.md#seen-light).
- **Show the lamp.** Place each light at a visible source such as a window or fire. See [the torch hall](places.md#torch-hall).
- **Make the way out the brightest or the warmest spot.** The player walks towards it without a sign. See [the warm tunnel](places.md#warm-tunnel).

See [light](light.md).

## The surfaces

- **Let one repeat of a texture cover [512](numbers.md#texture-repeat) units**, and [128](numbers.md#texture-fine) for small things such as lamps and signs.
- **Opinion: use one texture for the floor, one for the walls, one for the ceiling and one for everything built in**, such as pillars, frames and steps. A room reads well when each texture has one job, and when the floor fits the walls.
- **Opinion: put beams, lamps or a strip on a large ceiling.** A bare one is the emptiest thing in the room.

See [light and textures](light.md).

## The enemies

- **Add up enemy health.** Stock medians are [2](numbers.md#room-enemies) enemies and [670](numbers.md#room-health) health. Four brutes at [170](numbers.md#brute) each come close. One bloop at [1100](numbers.md#bloop) already exceeds that. The top tenth starts at [6000](numbers.md#room-health-large).
- **Give each enemy a square of floor [688](numbers.md#enemy-side) on a side.** A tighter room turns into a push at the door.
- **Opinion: do not let them see the door.** Turn them away from it or set them to the side. The player should get in and look around first.
- **Leave some out on the easy difficulties.** Set `skill` so that Pushover sees about [56%](numbers.md#on-pushover) of them. The [masks](combat.md#difficulty) are on the combat page.

See [combat](combat.md). Three larger fights are ready to build in [the examples](examples.md).

## The pick-ups

- **Count supplies across the whole level.** The stock levels give ammunition for [1.5](numbers.md#ammo-ratio) times the enemies' health, and [5](numbers.md#health-ratio) points of health for each hundred points of it.
- **One room needs very little.** A box of shells does [2340](numbers.md#shell-box) damage when every pellet hits, so the box or the gun itself is enough for one room. A first-aid kit gives [100](numbers.md#first-aid) health and a can of soda [20](numbers.md#soda). One or two cans are right for this room, and a kit is right for a harder one.
- **Opinion: lay the most useful pick-up where the player has to cross the room for it.** Then he moves instead of standing still.

See [pick-ups](pickups.md).

## The check

In the SDK folder, copy `docs/design/one_room.json` to `plan.json` and edit it. The example uses one brute and two jumping brutes for [670](numbers.md#room-health) health on Warrior. Build it and check the result.

```sh
bin/nxmap build plan.json maps/map_room
bin/nxmap check maps/map_room "/path/to/Zortch"
bin/nxmap measure maps/map_room "/path/to/Zortch"
```

1. Fix every error that `check` prints, and read every warning.
2. Compare `enemies.fights`, `supplies` and `light.floors` with this page.
3. Run through without shooting. Can you get round the enemies? Then fight. Do you have to move? Do the shells last?

If the room feels wrong, check [the usual mistakes](mistakes.md).

[Building a map](../editor/building.md) shows how to draw all this in Quarry. [Make a level](../sdk/levels.md) lists every key of the plan.
