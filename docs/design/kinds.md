# Kinds of map

What to do when somebody asks for a kind of map, such as a tiny course against the clock, a haunted house, or "something like the third level, but my own". The other pages say how to build it well. This page says what to build.

## Turn the wish into something you can check

**Opinion: write down the length, the one thing the player does, and the one thing he will tell somebody about.** Then compare the finished map with these three. A map that has everything but the third is one that nobody remembers.

| Words in the wish | What they mean here (opinion) |
| --- | --- |
| tiny | One to four rooms, under a minute. No key, no secret needed |
| small, short | About eight rooms, with a quarter of the enemies of a stock level |
| a level | Fifteen rooms or more, [22](numbers.md#route) seconds of walking on the shortest way, [145](numbers.md#enemies) enemies |
| half as long as a stock level | Half the `route_seconds` that `describe_map` gives for it, and half its enemies or fewer |
| one long corridor, one big scare | Exactly one. A second one takes the weight from the first |

**Name the place, and let the player read it in the first picture.** [The diner](places.md#diner) in e1m2 is a diner because of its windows and its sign. Opinion: three things are enough to say what a place is: a sign, the furniture, and the light. The game has no pictures for most places, so draw the sign yourself. [Where a picture lies](../sdk/levels.md#where-a-picture-lies) says how to hang it.

## A course against the clock

**Opinion: teach a jump over solid floor, then ask for it over the pit.** After that, change one thing at a time: a wider gap, a higher ledge, a turn, a sprint. Put the two hardest together at the end, and only once.

**Stay well inside what the player can do.** A gap of [850](numbers.md#jump-length) is the longest at the walk, and [1200](numbers.md#jump-sprint) the longest in a sprint. The usual stock gap is [128](numbers.md#gap), the wide ones [576](numbers.md#gap-wide). Opinion: use `600` as the normal hop of a course and go above `1000` once at most. [Scale](scale.md#jumps) has the rules for ledges and run-ups.

**Opinion: a fall costs time and nothing else.** Send the player back to the last safe slab with [a pit that sends back](../sdk/levels.md#the-plan). Whoever has to load a save stops playing.

**Opinion: start the clock with the first step off the start slab, not with the map.** Then nobody loses time while he looks around. Stop it at the finish, show the best time beside the new one, and keep it with [`zt/store`](../sdk/scripting.md). Put a pad next to the exit that leads back to the start, so that a second try takes one step.

**Opinion: keep the clock small and at the edge of the screen.** A large one in the middle covers the next slab, or the sign over the way out. Look at the picture of the exit with the clock running.

**Opinion: make the slabs the brightest thing on the screen, and give the space around them a shape.** Slabs in one plain texture in front of an empty sky look unfinished, however good the jumps are. Pillars that rise out of the pit, a far wall with windows, or a large thing that comes closer with every jump show the player how fast he is and how far he has come.

## A map that frightens

**Opinion: show the place in order first.** The player has to know how it was before he can see that something is wrong. A clean corridor that he walks a second time, in red light and with the doors open, frightens more than ten dark rooms.

**Keep even the dark parts above [0.05](numbers.md#seen-dark) on the screen, and stand one lamp at the end.** [The torch hall](places.md#torch-hall) in e4m2 has one torch, and enemies come out of the dark into its light. In full black the player sees only his own gun and turns the brightness up.

**Opinion: change the light while he looks.** The box [`antilight`](../sdk/levels.md#the-plan) is black until a tag lights it. Several in a row, each on a tag of its own, light a corridor towards the player or away from him. It works once and in one direction only: a room cannot go dark that way.

**Opinion: build up to one big scare, and let the player set it off.** He takes a key, reads a sign or opens the last door. Before it, let him hear or see small things that turn out to be nothing: a noise behind a wall, a body that was not there. After it, give him something to do at once, and room to run. In e4m2 [the key](places.md#trap-key) wakes its guards in the same way.

**Use few enemies and strong ones.** An abomination, `beast_undead`, has [300](numbers.md#undead) health and hits for `57`. The player has [200](numbers.md#player-health), so the fourth blow kills him. Opinion: let him see it come from far away, and leave him a second way out. One that stands behind him when he turns is a cheap trick, and he dies without knowing why.

**Opinion: keep the hands of the player out of the picture.** A first-aid kit that he picks up right before the scare hides much of the view.

**Opinion: use silence.** A `nosoundzone` turns off the hum of the level. Then one `trigsound` is enough.

## After a map that somebody likes

**Take the feeling, not the plan.** [The lagoon](places.md#lagoon) is what people remember of e1m3: blue water against orange rock, a wide view after narrow rooms. Look at the level with `describe_map`, then stand in it. Write down its two colours, the order of its small and large rooms, its light, its enemies and the one place it is built around. Build your own place from that list. [What you may copy](stock-maps.md#what-you-may-copy) has the limits.

**Opinion: change the story of the place.** If the stock level goes down to the water, let yours start at the bottom and climb. If you can lay your map over the other one, begin again.

**Opinion: put its best moment in, once, in a new form.** For a wide view that is a door, a dark passage and then the view. Compare the picture of your view with that of theirs, side by side.
