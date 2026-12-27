# Layout and flow

## The start

**Start in a small, quiet room and put a gun within [2](numbers.md#first-gun) seconds of walking.** The nearest enemy stands [3.6](numbers.md#first-enemy) seconds away. The player gets a moment to look, then a gun, then a target. [The wreck](places.md#wreck), where e5m2 starts, has two guns with ammunition on the floor and no enemy in the room.

**Show the level early.** [The barrel yard](places.md#barrel-yard) lies right beside the start of e4m1. A gate frames it, with barrels in front and a tower behind. The player sees where he will go before the first fight.

## The way on

**Let the player see the next place before he gets there.** Use a gate, a window or a cave mouth as a picture frame. [The cave mouth](places.md#cave-mouth) in e1m2 is a dark blue cave with a warm, bright opening at its end. The light draws the player forward.

**Build around one place that he comes back to.** e3m2 is the clearest example. [The switch hall](places.md#switch-hall) lies in the middle and [the ring](places.md#ring) runs around it. Three sets of four switches, one after the other, open the next stage each time. The player always knows where he is.

**Give a room [2](numbers.md#fight-ways) ways out.** The rooms with the most have [10](numbers.md#fight-ways-large) or more, ledges he can drop from included. A loop keeps him moving, and a dead end makes him walk back through an empty room. [The middle room](places.md#middle-room) in e1m1 has two.

**Change the size from room to room.** Across all stock rooms the typical long side is [768](numbers.md#room-long) units. In rooms with enemies it reaches [1568](numbers.md#fight-long), or [5632](numbers.md#fight-long-large) in large fights. A big room feels big when a small one comes before it. In e1m2 the player leaves [the diner](places.md#diner), one small room, and stands in the whole valley again.

## Length

**Aim for [22](numbers.md#route) seconds of walking from the start to the exit.** That is the shortest way, without keys, fights or detours. The longest tenth take [40](numbers.md#route-long) seconds or more. e2m3 is the level in the middle. Playing takes many times longer. Read `walk.route_seconds` in `nxmap measure` or under `numbers` in `build_map`. With several exits it uses the farthest. It assumes open doors, so time a walk-through too if you use switches.

**Opinion: scale down the level totals for a small map.** Shorten the route and reduce enemy, secret, light and texture counts. Keep each room's size, headroom, light and ways out. Allow the same health and floor space per fight.

| Map | Starting point |
| --- | --- |
| One to four rooms | One to three fights, one secret and as short a route as you need |
| About eight rooms | A quarter of a stock level. Try `35` to `40` enemies, three distinct fights, two or three secrets and `60` to `70` lights |
| Half a stock level | Halve the route. Cutting the enemy count alone leaves too much space. e1m3 has [202](numbers.md#enemies-many) enemies. A map half its length felt full with `80` |

**Opinion: write down what gets worse.** Give each fight one thing the last one lacked. Try more enemies or a stronger kind. Dim the lights or cut off the retreat. Put a quiet room between two fights, and end with something other than one more fight, such as [a run](movers.md#a-run-or-a-flood).

## Keys

**Use [1](numbers.md#keys) key, and never more than [3](numbers.md#keys-most).** Each key has its own colour, and there are only three. e1m1 has one, behind [the field](places.md#field-key).

**Guard the key, or make it the trap.** In e4m2 the red key lies on [an altar](places.md#trap-key) in a quiet hall. Picking it up wakes three brainsuckers, one of them the big kind.

**Show the key before the player can have it.** In e1m1 the red key stands [behind a force field](places.md#field-key). He sees it, and starts to look for the way to switch the field off.

**Opinion: let the player see the locked door before he finds the key.** Then he knows where to use it. `nxmap check` finds a key that lies behind its own door, as `key-locked`.

## Secrets

**Put in [7](numbers.md#secrets) secrets, each with something in it.** Together they hold [9](numbers.md#secret-pickups) pick-ups in a stock level. Try the finished [secret.json](examples.md#a-secret) plan.

**Hide them just beside the main way.** On [the roof of the diner](places.md#diner-roof) in e1m2 lie a flame thrower and a first-aid kit, right above the building that catches every player's eye. Opinion: leave a trace, such as a light behind a grate or a ledge that is a little too low to be there by chance.

## The exit

**Give the exit its own small room, and mark the door.** In e3m2 [the exit](places.md#exit) is a hatch with a red sign. Behind [the hatch](places.md#exit-room) of e2m2 are only a short red room, two signs and a glowing switch. e1m2 ends the same way, so the player knows the sign and nobody leaves by accident.
