# Multiplayer

Zortch has no multiplayer levels, so nothing here is measured. **The rules on this page are opinion**, built on the single-player numbers and on how [Nextural's sessions](../sdk/multiplayer.md) work.

## What the players share

**Plan for what is not shared.** Each player runs his own copy of the level on his own machine. There is no common world behind it. A door, a pick-up, an enemy or another player is the same for everybody only if the loader or your mod sends it. [The multiplayer guide](../sdk/multiplayer.md) says what the installed version shares by itself. Read it first, write down what else has to be the same, and send only that.

**Let the host decide.** Waves, scores and doors that matter belong to the host. The clients show what he sends.

**Do not hang the way on from one key.** The player who has it may be far behind, or gone. Open the way for all with a message from the host, or do without keys.

**Lock nobody out.** A door that shuts behind the first player shuts in front of the second. Use an `energydoor` that starts off and a `trig` box for it, as in [the locked arena](examples.md#a-locked-arena): the loader shuts it only for the player who walked in, and the others can follow. It does nothing of the kind for a gate that falls (`destpathvator_trig`), so do not lock a fight with one.

## The space

**Make everything one size wider.** A door of [256](numbers.md#door-width) lets [4](numbers.md#door-people) players through side by side, which is right for a group that runs. Take [512](numbers.md#door-wide) for a gate they will all use at once. Make corridors at least [512](numbers.md#corridor-wide) wide.

**Start from a large single-player fight.** Take a room [5632](numbers.md#fight-long-large) long with [10](numbers.md#fight-ways-large) ways out. [The arena](places.md#arena) in e2m2 is the best stock example: the same view from every side, cover in the middle, gates all round.

**Give everybody a place to start.** All players begin at the level's one `start`. Make that room large enough for all of them, and do not let enemies see into it.

## A gate for two

Two players press two buttons at the same time, or one holds the door while the other walks through. This is the first thing people ask for in a co-op map.

**Show both places from each other.** Put the two buttons on two sides of one hall, with a window, a gap or a low wall between them. Each player must see that his partner stands ready. Give each side its colour, in the lamp, on the wall and in the words on the screen.

**Make it impossible for one, without a dead end.** Two buttons that both count within `1.5` seconds must be farther apart than anybody can run in that time: at a sprint that is more than [1615](numbers.md#sprint-speed) units a second. A player alone, or one whose partner has left, needs another way. Let the two presses count one after the other when nobody else is there.

**Let the host judge.** Each game tells the host when its player pressed. The host compares the times and tells everybody that the gate is open. Send the state again and again, not only the change, so that a lost message or a late partner does no harm. A press as a counter that goes up survives a lost message as well.

**Use a plate or a lift to feel the press.** A script gets no event from a switch. A `trig_multi` box in front of the button gives it `zone_enter`. A small `vator` out of sight that a `switch_8` calls works too: the script sees it move.

**Give the gate a tag that the level can send as well.** The map check cannot read scripts, and refuses a level whose only way on needs one. For a player alone, two switches and a `trigcounter` open the same gate, and the check follows that. Between switch and counter stands a `timed_trig` with [`"set": {"wname": "own"}`](../sdk/multiplayer.md#what-the-loader-already-shares), so the counter hears only what this player pressed himself. Without it two late presses of two players open the gate too. While a partner is there, the script also puts a force field in front of the far button.

**Say what is missing.** A line on the screen for each side, such as `ready`, `pressed` and `on the way`, saves both players from guessing. If the loader does not show the partner, move a glowing thing to where he stands.

**Keep enemies away from the buttons.** Shots push the player, and he has to stand still there. Clear the room first, then let them press.

## The fight

These rules are for enemies that are the same for everybody. Where each player fights his own, keep the single-player numbers.

**Add enemies for each player, not health.** More targets give everybody something to do. One enemy with more health makes everybody shoot at the same thing.

**Double the ammunition and the health with the number of players**, or let the host give them out. The stock share is [1.5](numbers.md#ammo-ratio) times the enemies' health.

## Test it

Play it with two machines, or with two copies of the game on one. The test runs of the [agent server](../sdk/agents.md) are for one player only. They show that one player alone can finish, and nothing about a session. In [Horde Co-op](../../examples/horde_coop), have the host hold **USE** to start a run. Let one player fall and stand beside them until they get up. Disconnect a guest during a wave and join again. Check that both screens agree on the wave and team score.
