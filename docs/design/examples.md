# Four examples

Play one of these plans, change one thing and play again. In [Quarry](../sdk/editor.md) open a copy of the file with **File, Open** and play it with `F9`. Without Quarry, build it in a terminal:

```sh
bin/nxmap build docs/design/arena.json maps/map_myarena
bin/nxmap check maps/map_myarena "/path/to/Zortch"
```

[Make a level](../sdk/levels.md) says how to put a built level into a mod. Choose a new name. The game already has a level called arena. The sizes are the stock ones from [the numbers](numbers.md).

## A corridor fight

[corridor.json](corridor.json) leads from a quiet landing down a long corridor to a guard room.

**Keep the next safe spot in sight.** On Pushover and above, a gunner covers the whole corridor. A niche on either side puts cover a few steps away.

| Part | Why it is there |
| --- | --- |
| The corridor is [512](numbers.md#corridor-wide) wide, not [256](numbers.md#corridor-width) | He can step round an enemy and does not get stuck behind him. |
| A woman with a machine gun stands at the far end | She makes standing still a bad idea. She is missing on Visitor. |
| Two niches, one on each side, with a soda in each | They break her line of sight. The soda pulls him from the door into the first one. |
| Two hollows and two brutes come towards him | The weaker enemies come first. The second brute appears from Warrior up. All five enemies have `610` health between them, close to the stock median of [670](numbers.md#room-health). |
| Three lamps in a row, and a warm room behind them | The lamps show how long it is, and the warm light says where it ends. |

Try it without the niches. The best plan is then to stay behind the door and shoot, and the corridor could be a wall.

Compare [the long corridor](places.md#long-corridor) in e1m1.

## An arena

[arena.json](arena.json) builds a square hall with four pillars, two closed gates, and a terrace at the back.

**Let the player start the hard fight and leave room to run in a circle.** The machine gun lies in the middle, in plain sight. Stepping up to it opens both gates.

| Part | Why it is there |
| --- | --- |
| Four pillars, all as high as the hall | He can run around each, and no enemy sees the whole floor. |
| Two flights of stairs to one terrace | Run up one side and down the other for a second loop at a different height. |
| A first-aid kit at the door | It tells him that something is coming. |
| On Dominator and above, two brutes and a gunner first, four more behind the gates | A small fight teaches him the room before the large one fills it. |
| Warm light in both cells, cold light in the hall | He sees at once which gates have opened. |
| The way out opens when the last enemy is dead | Every enemy `sends` a tag to one `toastcounter`, and that opens the door. No script is needed. |

Visitor has three enemies, Pushover four and Warrior six. Even with seven, the hall gives each more than the usual square of [688](numbers.md#enemy-side) units a side. Take away two pillars and count how much more often he gets hit.

Compare [the arena](places.md#arena) in e2m2.

## A locked arena

In [lockin.json](lockin.json) a landing leads into a hall with four pillars and a small way out. A force field rises behind the player, and the gate opens when everybody is dead.

**Show the player what unlocks the gate.** As the field rises behind him, he can see the closed gate ahead. The counter tells him how many enemies remain.

| Part | Why it is there |
| --- | --- |
| An `energydoor` with `"set": {"exarg": 1}` and `"tag": 31` between landing and hall | The field starts switched off. Each time its tag is sent, it changes. |
| A `trig` box three player widths behind the door, with `"sends": 31` | The field rises when he is well inside. A box right in the doorway would shut him out, or let him step back. |
| Every enemy has `"sends": 41`, and a `toastcounter` listens to it | It shows messages such as `2 more to go` and sends `32` when the last one is dead. |
| The gate to the way out has `"tag": 32`, and so has a `timed_trig` that sends `31` | The last kill opens the gate. The timer switches off the field. |
| Shotgun, shells and a first-aid kit before the door, two sodas inside | He goes in armed. The sodas lie at the far wall, so he has to cross for them. |
| The first enemies stand far from the door | They do not reach the landing before he is in. Somebody who comes out through the door before the field rises is not locked in. |

If the enemies are fast or fly, put them into cells that the same `trig` opens, as in the arena above.

## A secret

[secret.json](secret.json) hides a lit nest high beside the entrance to a plain fight room.

**Reward the player for looking back.** The first-aid kit in the far corner draws him across the hall. When he turns round, a warm light on the entrance wall gives away the nest.

| Part | Why it is there |
| --- | --- |
| Warm light falls out of the nest | The trace. Nothing else in the hall has this colour. |
| Two crates, each [128](numbers.md#ledge) higher than the last | He can reach it with a plain jump, so finding it is the puzzle and not the climbing. |
| A soda on the first crate | It says that somebody meant him to climb here. |
| Armour in the nest | The protection lasts beyond the climb. |
| The way out is on the other side | Nobody finds the nest by accident on the way through. |

Compare [the roof of the diner](places.md#diner-roof) in e1m2.
