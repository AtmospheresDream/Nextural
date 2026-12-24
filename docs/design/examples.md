# Four examples

A good corridor fight, a good arena, a locked arena and a good secret. Each one is a finished plan. Build it, play it, then change one thing and play it again.

```sh
bin/nxmap build docs/design/arena.json maps/map_myarena
bin/nxmap check maps/map_myarena "/path/to/Zortch"
```

[Make a level](../sdk/levels.md) says how to put a built level into a mod. Give it a name of its own: the game already has a level called arena. The sizes are the stock ones from [the numbers](numbers.md).

## A corridor fight

[corridor.json](corridor.json): a quiet landing, one long corridor, a guard room at its end.

**It works because the player always sees his next safe spot.** Somebody shoots down the whole length of the corridor, so he cannot stay where he is, and a niche on each side is only a few steps on.

| Part | Why it is there |
| --- | --- |
| The corridor is [512](numbers.md#corridor-wide) wide, not [256](numbers.md#corridor-width) | He can step round an enemy and does not get stuck behind him. |
| A woman with a machine gun stands at the far end | She makes standing still a bad idea. She is missing on Visitor. |
| Two niches, one on each side, with a soda in each | They break her line of sight. The soda pulls him from the door into the first one. |
| Two hollows and two brutes come towards him | Weak ones first, strong ones behind. Together the enemies have about as much health as in a middle stock room, [670](numbers.md#room-health). |
| Three lamps in a row, and a warm room behind them | The lamps show how long it is, and the warm light says where it ends. |

Try it without the niches. The best plan is then to stay behind the door and shoot, and the corridor could be a wall.

Compare [the long corridor](places.md#long-corridor) in e1m1.

## An arena

[arena.json](arena.json): a square hall with four pillars, two closed gates, and a terrace at the back.

**It works because the player starts the hard part himself, and has a circle to run in when it comes.** The machine gun lies in the middle, in plain sight. Stepping up to it opens both gates.

| Part | Why it is there |
| --- | --- |
| Four pillars, all as high as the hall | He can run around each, and no enemy sees the whole floor. |
| Two flights of stairs to one terrace | Up on one side, down on the other: a second circle, on a second height. |
| A first-aid kit at the door | It tells him that something is coming. |
| Two brutes and a woman with a gun first, four more behind the gates | A small fight teaches him the room before the large one fills it. |
| Warm light in both cells, cold light in the hall | He sees at once which gates have opened. |
| The way out opens when the last enemy is dead | Every enemy `sends` a tag to one `toastcounter`, and that opens the door. No script is needed. |

Each of the seven enemies has about as much floor as in a stock room, a square [688](numbers.md#enemy-side) on a side. Take away two pillars and count how much more often he gets hit.

Compare [the arena](places.md#arena) in e2m2.

## A locked arena

[lockin.json](lockin.json): a landing, a hall with four pillars, and a small way out. A force field rises behind the player, and the gate opens when everybody is dead.

**It works because the lock is honest.** He sees the field rise, sees the closed gate on the other side, and reads how many enemies are left. Nothing else in the hall needs explaining.

| Part | Why it is there |
| --- | --- |
| An `energydoor` with `"set": {"exarg": 1}` and `"tag": 31` between landing and hall | The field starts switched off. Each time its tag is sent, it changes. |
| A `trig` box three player widths behind the door, with `"sends": 31` | The field rises when he is well inside. A box right in the doorway would shut him out, or let him step back. |
| Every enemy has `"sends": 41`, and a `toastcounter` listens to it | It shows `2 more to go` on the screen, and sends `32` when the last one is dead. |
| The gate to the way out has `"tag": 32`, and so has a `timed_trig` that sends `31` | One end of the fight does two things: the gate opens, and the field goes off again. |
| Shotgun, shells and a first-aid kit before the door, two sodas inside | He goes in armed. The sodas lie at the far wall, so he has to cross for them. |
| The first enemies stand far from the door | They do not reach the landing before he is in. Somebody who comes out through the door before the field rises is not locked in. |

If the enemies are fast or fly, put them into cells that the same `trig` opens, as in the arena above.

## A secret

[secret.json](secret.json): a plain fight room with a lit nest high above the door.

**It works because it can be seen, but only by somebody who turns around.** The nest lies above the wall he came in through. The first-aid kit in the far corner makes him look back, and there is a warm light where no lamp should be.

| Part | Why it is there |
| --- | --- |
| Warm light falls out of the nest | The trace. Nothing else in the hall has this colour. |
| Two crates, each [128](numbers.md#ledge) higher than the last | He can reach it with a plain jump, so finding it is the puzzle and not the climbing. |
| A soda on the first crate | It says that somebody meant him to climb here. |
| Armour in the nest | Something he notices for minutes afterwards. |
| The way out is on the other side | Nobody finds the nest by accident on the way through. |

Compare [the roof of the diner](places.md#diner-roof) in e1m2.
