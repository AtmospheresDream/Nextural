# Combat

## How much

**Add up enemy health before you count heads.** The stock medians are [2](numbers.md#room-enemies) enemies and [670](numbers.md#room-health) health per occupied room. See [the middle room](places.md#middle-room) in e1m1. Among rooms with enemies, the top tenth by health have [6000](numbers.md#room-health-large) or more, and the fullest tenth have [11](numbers.md#room-enemies-large) enemies or more.

| Enemy | Health | Use it as (opinion) |
| --- | --- | --- |
| `beast_hollow` | [60](numbers.md#hollow) | One of a crowd. It gets up again after a few seconds, until its body is destroyed |
| `beast_brute` | [170](numbers.md#brute) | The normal enemy |
| `beast_jumpbrute` | [250](numbers.md#jumpbrute) | A brute that jumps towards you |
| `beast_minibloop` | [490](numbers.md#minibloop) | The strong one in a group |
| `beast_bloop` | [1100](numbers.md#bloop) | A fight of its own |
| `beast_undead` | [300](numbers.md#undead) | A slow terror that kills up close. Each blow takes `57` health. A player who stands still dies in about four seconds |
| `beast_floater` | [2300](numbers.md#floater) | A guard in the air |
| `beast_brainsucker` | [2900](numbers.md#brainsucker) | The guard of a key |

Compare [the monster trials](../sdk/monsters.md) to see how quickly each one reached or hit a player who stood still.

**Make most fights small and a few large.** A typical stock level has [145](numbers.md#enemies) enemies, the quiet ones [45](numbers.md#enemies-few) and the crowded ones [202](numbers.md#enemies-many). Half the rooms with enemies have [2](numbers.md#room-enemies) or fewer. Those are the breaks. The large fight, such as [the shutter](places.md#shutter) in e1m3, counts because the player has not just had one.

## Room to fight

**Give each enemy about [484,011](numbers.md#enemy-area) square units, a square [688](numbers.md#enemy-side) on a side.** [The arena](places.md#arena) in e2m2 builds a whole level around one wide floor. Players can run round the pillars as enemies come through gates on all sides.

**Give cover to both sides.** Pillars and crates as high as the player stop shots. In [the machine hall](places.md#machine-hall) of e5m1, rows of crates cut a long floor into short sight lines. Without them the first enemy with a gun decides the fight. A [corridor niche](examples.md#a-corridor-fight) breaks the sight line too.

**Mix who comes close and who stays away.** Before [the shutter](places.md#shutter) in e1m3 brutes walk at the player, others jump at him, and a woman with a machine gun shoots from the side. He cannot stand still for the one or run straight for the other.

## Where they stand

**Let the player get into the room first.** The nearest enemy to a start is [3.6](numbers.md#first-enemy) seconds of walking away. Opinion: keep the same distance behind each door.

**Tie an ambush to something the player does.** In e4m2 [the key](places.md#trap-key) wakes its guards. In e3m2 strong enemies appear as the player approaches a machine gun. In both cases the player knows what set off the ambush.

**Opinion: warn him, and leave him room to run.** A door that opens with a noise is a warning. An enemy that appears behind him in silence only teaches him to save more often.

**Opinion: leave no perch in a room that must be cleared.** Jumping and flying enemies get onto beams, crates and the tops of walls. When the way out waits for the last of them, one that sits out of sight stops the player for good. Fill the space above a beam up to the ceiling, or let a `timed_trig` open the way as well.

**Opinion: keep the player off the edge while he is shot at.** Shots push him. Where he has to stand still, at a switch or on a lift, put a rail or a wall between him and a drop.

**Opinion: meet a new enemy yourself before you place ten of it.** Health says little about how hard one hits. In a test a `beast_greenbrute` took `130` health from the player at once.

**Opinion: give a boss a large room and few helpers.** The player should see him whole, and have a way around him. A small room makes even a slow boss unfair. He blocks the exit and leaves no second route round him.

**Opinion: end a boss map with the boss.** In four of the five stock boss maps the boss sends a tag straight to the exit on death. Set `"sends": 9` on the boss and use `"exit": {"kind": "tag", "tag": 9}`. The exit then needs no room of its own, but a word on the screen helps. For a gate that opens instead, send the tag to an `energydoor`. Search `list_entities` for `boss` to see stock health values.

**Opinion: when you lock the player in, do it once, and show the lock.** A field that rises behind him says at once what it wants. Lay ammunition and health inside, because he cannot go back for them. [lockin.json](examples.md#a-locked-arena) is a finished one.

## Difficulty

**Remove enemies on easier settings.** Set `skill` on enemies and pick-ups. Trigger boxes and movers ignore it. Add the bits for the settings where each should appear. `255` stands for all of them. The rooms stay the same on every setting. e2m2 goes furthest. On Pushover only [18%](numbers.md#e2m2-pushover) of its enemies appear.

| Setting | Bit | Median share of enemies present |
| --- | --- | --- |
| Visitor | `1` | [43%](numbers.md#on-visitor) |
| Pushover | `2` | [56%](numbers.md#on-pushover) |
| Warrior | `4` | [64%](numbers.md#on-warrior) |
| Dominator | `8` | [76%](numbers.md#on-dominator) |
| Subjugator | `16` | [88%](numbers.md#on-subjugator) |

| Usual mask | Where the enemy appears |
| --- | --- |
| `255` | Always |
| `254` | All but Visitor |
| `252` | Warrior and above |
| `248` | Dominator and above |
| `240` | Subjugator and above |
| `224` | Above Subjugator |

**Build and test on Warrior, then thin out.** Opinion: when an easy setting feels empty, take out strong enemies before weak ones.
