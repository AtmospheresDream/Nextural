# Movers and scripts

## Doors

**Use a door that opens by itself, unless you want the player to stop.** The fifteen levels have [48](numbers.md#all-closedoor) of them (`closedoor`), [13](numbers.md#all-usedoor) that need the use key (`usedoor`) and [54](numbers.md#all-swingdoor) that swing open when he pushes them (`swingdoor`). In a fight nobody wants to look for a handle. [The plain door](places.md#plain-door) in e5m1 opens by itself.

**Open it in [0.42](numbers.md#door-seconds) seconds.** A slower door makes the player wait and holds the enemies in a queue behind it.

**Use a tag when something else opens the way.** [89](numbers.md#all-opened) stock movers start this way (`destpathvator_trig`), such as [the shutter](places.md#shutter) in e1m3. The [65](numbers.md#all-energydoor) force fields (`energydoor`) also show the player what lies behind them. See [the key behind the field](places.md#field-key).

## Lifts

**Move a lift at [262](numbers.md#lift-speed) units a second, on a platform [384](numbers.md#lift-side) wide.** A typical level has [2](numbers.md#lifts). [The lift](places.md#lift) in e5m2 has a striped edge, so nobody takes it for the floor. Opinion: give a longer ride something to look at.

**Give the player a way to get the lift back.** A stranded lift can block the route. [The lift](places.md#lift) in e5m2 starts when he steps on it and comes down by itself soon after he has left it. In e1m1 a switch calls the lift as well. A `vator` starts when the local player stands on it, even with a `tag`. It returns by itself. A switch can call it with `togg`. A `trig` box sends `open`, which a `vator` ignores. For a one-way ride that only a tag starts, use `destpathvator_trig`.

## Glass

**Use glass to show a place before the player gets in.** There are [190](numbers.md#all-glass) breakable panes in the fifteen levels, more than any other moving part. The front of [the diner](places.md#diner) in e1m2 is a row of windows. He sees the room and its light, and picks how to go in.

## Triggers

**Use few triggers.** A level has [6](numbers.md#triggers), the busiest [11](numbers.md#triggers-many). One is enough for [the shutter](places.md#shutter) in e1m3. Across the fifteen levels, [88](numbers.md#all-trig) `trig` boxes fire once and [14](numbers.md#all-trig-multi) `trig_multi` boxes fire repeatedly.

**Let the player see or hear what a trigger or a switch does.** Opinion: put the switch in sight of the thing it moves. In [the switch hall](places.md#switch-hall) of e3m2 a switch stands on each balcony, all in sight from the floor. If that is not possible, add a sound or a message.

**Send a tag that something listens to.** In e1m3 a trigger in front of [the shutter](places.md#shutter) sends one, a timer passes it on, and the shutter opens. `nxmap check` reports `tag-unheard` for a tag with no listener, except `1900`, `1901`, `17000` and `18000`.

## A run or a flood

**Opinion: chase the player with something he can see.** A wall of water, a rising floor of slime or a row of doors that shut behind him says "run" without a word. Let him see it start, and hear it.

**Opinion: give him half as much time again as you need.** Measure the way with the test player, which runs straight and knows it. Then add half of that. Keep the floor of the run free of enemies that block it, and light its end. A player who stumbles once should get out with a scratch.

**Opinion: build the wave on one mover.** Use a `destpathvator_trig` with the path of the wave and several `addmover` sheets linked to it. A `trig` box starts it. When the way has a corner, start a second one there from a box of its own, so that the wave keeps up with a fast player.

A `nuke` box stays put and hurts from the start. To move the danger with the wave, have a script track time since the player entered the trigger. Calculate the wave's position and compare it with the player's. [Make a level](../sdk/levels.md#the-plan) has the kinds.

**Opinion: put the start of a run after a safe spot.** Whoever fails plays it again, and the fight before it should not come with it.

## Scripts

**Use a tag before you use a script.** A door, a lift, an ambush or a locked exit needs no script. The fifteen stock levels use tags for surprises such as [the key trap](places.md#trap-key). In [the arena example](examples.md#an-arena) the last kill opens the exit. Use `toastcounter` to count kills and `timed_trig` to wait. Write a script for more complex counts, timing, dialogue or memory.

**Opinion: do little on each tick.** React to `map_start`, `zone_enter`, `pickup` or `secret_found` instead. Repeated overruns can disable the mod. Slower computers reach the limit sooner. The [limits](../spec/limits.md) are in one table.

**Test the level with the script switched off.** Opinion: the player should still be able to finish it. A script can be stopped in the middle of a level, so whatever it locks must open without it. Let a script hold a field up again and again for a few seconds with the help of a `timed_trig`, instead of raising it once and promising to lower it.
