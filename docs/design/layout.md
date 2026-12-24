# Layout and flow

How the rooms join up, so that the player knows where to go and wants to go there.

## The start

**Start in a small, quiet room and put a gun within [2](numbers.md#first-gun) seconds of walking.** The nearest enemy stands [3.6](numbers.md#first-enemy) seconds away. The player gets a moment to look, then a gun, then a target. [The wreck](places.md#wreck), where e5m2 starts, has two guns with ammunition on the floor and no enemy in the room.

**Show the level early.** [The barrel yard](places.md#barrel-yard) lies right beside the start of e4m1. A gate frames it, with barrels in front and a tower behind. The player sees where he will go before the first fight.

## The way on

**Let the player see the next place before he gets there.** Use a gate, a window or a cave mouth as a picture frame. [The cave mouth](places.md#cave-mouth) in e1m2 is a dark blue cave with a warm, bright opening at its end. Nobody turns around in it.

**Build around one place that he comes back to.** e3m2 is the clearest example. [The switch hall](places.md#switch-hall) lies in the middle and [the ring](places.md#ring) runs around it. Three sets of four switches, one after the other, open the next stage each time. The player always knows where he is.

**Give a room [2](numbers.md#fight-ways) ways out.** The rooms with the most have [10](numbers.md#fight-ways-large) or more, ledges he can drop from included. A loop keeps him moving, and a dead end makes him walk back through an empty room. [The middle room](places.md#middle-room) in e1m1 has two.

**Change the size from room to room.** A quiet stock room is [768](numbers.md#room-long) long, a room with enemies [1568](numbers.md#fight-long), a large one [5632](numbers.md#fight-long-large). A big room feels big when a small one comes before it. In e1m2 the player leaves [the diner](places.md#diner), one small room, and stands in the whole valley again.

## Length

**Aim for [22](numbers.md#route) seconds of walking from the start to the exit.** That is the shortest way, without keys, fights or detours. The longest levels have [40](numbers.md#route-long). e2m3 is the level in the middle. Playing takes many times longer. `nxmap measure` and `build_map` give yours as `route_seconds`. It takes every door for open, so in a level with switches compare the time of a walk-through as well.

**Opinion: scale the numbers of a whole level down for a small map, and keep the numbers of a room.** The counts of enemies, secrets, lights and textures and the length of the way are those of a full level. A map of one to four rooms has its own: one to three fights, one secret, and a way as short as it needs to be. A map of about eight rooms plays well with a quarter of a stock level: `35` to `40` enemies, three fights that differ, two or three secrets and `60` to `70` lights. For a map "half as long" as a stock one, halve the way of that level and not its count of enemies alone: e1m3 has [202](numbers.md#enemies-many) enemies, and a place of half its length was full with `80`. What holds for one room holds in every map: its size, its headroom, its light, its ways out, and the health and floor of its enemies.

**Opinion: write down what gets worse.** Give each fight one thing the last one did not have: more enemies, a stronger kind, less light, no way back. Put a quiet room between two fights, and end with something other than one more fight, such as [a run](movers.md#a-run-or-a-flood).

## Keys

**Use [1](numbers.md#keys) key, and never more than [3](numbers.md#keys-most).** Each key has its own colour, and there are only three. e1m1 has one, behind [the field](places.md#field-key).

**Guard the key, or make it the trap.** In e4m2 the red key lies on [an altar](places.md#trap-key) in a quiet hall. Picking it up wakes three brainsuckers, one of them the big kind.

**Show the key before the player can have it.** In e1m1 the red key stands [behind a force field](places.md#field-key). He sees it, and starts to look for the way to switch the field off.

**Opinion: let the player see the locked door before he finds the key.** Then the key is an answer, not a riddle. `nxmap check` finds a key that lies behind its own door, as `key-locked`.

## Secrets

**Put in [7](numbers.md#secrets) secrets, each with something in it.** Together they hold [9](numbers.md#secret-pickups) pick-ups in a stock level. [The roof of the diner](places.md#diner-roof) in e1m2 holds a flame thrower and a first-aid kit. [secret.json](examples.md#a-secret) is a finished one.

**Hide them just beside the main way.** On [the roof of the diner](places.md#diner-roof) in e1m2 lie a flame thrower and a first-aid kit, right above the building that catches every player's eye. Opinion: leave a trace, such as a light behind a grate or a ledge that is a little too low to be there by chance.

## The exit

**Give the exit its own small room, and mark the door.** In e3m2 [the exit](places.md#exit) is a hatch with a red sign. Behind [the hatch](places.md#exit-room) of e2m2 are only a short red room, two signs and a glowing switch. e1m2 ends the same way, so the player knows the sign and nobody leaves by accident.
