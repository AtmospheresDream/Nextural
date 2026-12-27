# Scale and movement

Sizes that feel right, because the player moves the way he does in Zortch. All lengths are in units.

## The grid

**Put floors, walls and doors on multiples of [64](numbers.md#player-width).** That is the player's width. A texture repeats every [512](numbers.md#texture-repeat) units and doors are [256](numbers.md#door-width) wide, so everything built on this grid lines up without cut textures. In [the hoop tunnel](places.md#hoop-tunnel) the floor plates, the wall panels and the lamps all follow the same steps.

## Doors

**Make a door [256](numbers.md#door-width) wide and [256](numbers.md#door-height) high.** [4](numbers.md#door-people) players fit through side by side, so nobody gets caught on the frame in a fight. Go down to [192](numbers.md#door-narrow) for a side room and up to [512](numbers.md#door-wide) for a gate. [The plain door](places.md#plain-door) in e5m1 has exactly the middle size.

**Make the door [32](numbers.md#door-thickness) thick and give it a frame.** A door in a wall as thin as itself looks like paper. The frame also hides the edge where two textures meet. The gate of [the barrel yard](places.md#barrel-yard) is a frame of heavy beams.

## Corridors

**Make a corridor [256](numbers.md#corridor-width) wide between the walls and about [736](numbers.md#corridor-length) long.** The player can pass one enemy in it, but he cannot hide there for long. [The plain corridor](places.md#plain-corridor) in e1m1 is close to this size. A corridor for a fight is [512](numbers.md#corridor-wide) wide, like [the long corridor](places.md#long-corridor) next to it.

**Keep the ceiling at [480](numbers.md#corridor-height) or more.** The player is only [160](numbers.md#player-height) high. The extra height keeps the view open and gives lamps a place. [The ring](places.md#ring) is a good corridor: wide, high, and with the next room in sight.

**Opinion: use a crawl space only for secrets and short cuts.** It needs [96](numbers.md#player-crouched) of height. A crouching player cannot get out of the way.

## Stairs

**Let a stair rise [30](numbers.md#stair-rise) and run [64](numbers.md#stair-run).** Never let one rise more than [96](numbers.md#step), or it needs a jump. A stock flight has [12](numbers.md#stair-steps) steps and is [384](numbers.md#stair-width) wide, wider than the door above it. The player runs up it while he shoots. [The plain stairs](places.md#plain-stairs) in e1m1 are as good as the middle flight. [The ring](places.md#ring) shows shallow stairs with a clear end.

## Jumps

**Make a ledge that needs a jump [128](numbers.md#ledge) high.** The player gets onto [145](numbers.md#jump-height) at most. Up to [96](numbers.md#step) he simply walks. Close to the top a jump feels like luck.

**Keep a gap on the main way far below [850](numbers.md#jump-length).** That is the longest jump at walking speed, and [1200](numbers.md#jump-sprint) is the longest when he sprints. With kicks in the air he gets much further and higher, see [How the player moves](movement.md). The middle stock gap is [128](numbers.md#gap). The wide ones are [576](numbers.md#gap-wide). Keep anything wider for secrets.

**Take off a third where the far side is a ledge.** A gap that ends [128](numbers.md#ledge) higher can be only about `530` wide at the walk and `750` in a sprint, and one that ends lower may be wider. The [table](../sdk/levels.md#units) has the steps between.

**Opinion: give a jump a run-up.** From a standstill the player covers less than half of [850](numbers.md#jump-length). So leave `200` units of floor before the edge, and `400` before a gap that needs a sprint. Slabs that are smaller than that have to lie closer together.

**Opinion: give the player a way out of every hole, or let the fall kill him at once.** A pit without a ramp, a ladder or a lift locks him in, and he has to load a save. On a course of jumps, send him back to the last safe place instead: [a pit that sends back](../sdk/levels.md#the-plan) needs no script.

## Reach and sight

**Put what matters at eye height, [141](numbers.md#eye) above the floor.** Opinion: that goes for signs, switches and windows. A window sill above it shows only sky.

**Leave the floor free for [180](numbers.md#use-reach) in front of a switch.** That is how far the use key reaches. In [the switch hall](places.md#switch-hall) every switch has a whole balcony in front of it.

## Distance

**Do not make the player run for long with nothing to see.** He sprints [1615](numbers.md#sprint-speed) units a second, so the middle room with enemies takes [0.97](numbers.md#fight-seconds) seconds to cross, and even the large ones, [5632](numbers.md#fight-long-large) long, take only a few. Opinion: more than about five seconds of empty floor is too much.
