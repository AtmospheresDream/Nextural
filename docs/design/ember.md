# Ember Station: the plan for one campaign

This page is no rule. It settles what the three maps of `examples/ember_station` share, so that three builders can work at the same time. The rules on the other pages apply to all three.

## The place

Ember Station is a power station in the wall of an orange canyon. Its reactor has lost its cooling, so every map is hotter than the last. Everything stands around the reactor tower. The player sees it whole from the landing deck and walks to its foot, sets the coolant works below it running, climbs into the hall beneath it, and ends on its roof, looking down at the deck where he began.

## The look

| Part | Use |
| --- | --- |
| Walls | `tile514`, rusty riveted plate. Frames and pillars: `tile315`, scale `256` |
| Floors | `tile356`, dark hexagons. Outdoor decks: `tile137`. Ceilings: `tile192`. All scale `256` |
| Canyon | Rock `tile515`, sand `tile17`, scale `1024` |
| Doors | `closedoor`, [256](numbers.md#door-width) wide, panel `tile339`. Heat Exchange takes `bigdoor13`, because `tile339` has a blue bar and blue belongs to its key. Gates: `512` by `384`, panel `bigdoor8`. Frames: `tile315` |

Each light colour means one thing:

- Cold `[0.55, 0.75, 1.0]`, lamp `lightile04`: the station as it should be. Every room has it.
- Amber `[1.0, 0.62, 0.28]`, lamp `lightile03`: the way on. It hangs over each door that leads forward and nowhere else.
- Red `[1.0, 0.2, 0.05]`, no lamp: heat that hurts. Never over anything safe.
- Strong blue `[0.25, 0.42, 1.0]`, lamp `doorlight1`: the blue key and its door, nothing else.

The shape that comes back is the ring: an eight-sided column with lit collars and a flat side towards the player. Make it from `pillars` with `"sides": 8` and no `turn`. A collar stands at a multiple of its own height. It glows through a `surfaces` box of exactly its size with `"side": "wall"`, `"spec": "unlit"`, texture `light14` and its height as `scale`. Each map has one large ring in its main room.

Heat is a pit [128](numbers.md#ledge) deep, so that he can jump out, with red lights and a `lava` box up to `40` below the rim. The box draws its own glow and takes `26` health a second. The texture called `lava` is a placeholder: do not use it.

A secret is a `usedoor` with the panel `tile231`, a vent plate, on a wall without other vents. The first map teaches it.

## How the maps join

The first two maps end in a room called `lock`, and the next map starts in the same room: eight corners, `768` across, `480` high, one cold lamp, amber over the door. The exit button is beside that door. In Heat Exchange the amber lamp hangs over the button, because that door never opens.

| Map | Title | Exit button | Guns he brings |
| --- | --- | --- | --- |
| `ember_a` | Landing Deck | `go down` | none |
| `ember_b` | Heat Exchange | `open the reactor` | pistol, shotgun |
| `ember_boss` | Reactor Core | `leave` | also sub-machine gun, launcher |

Lay the guns he brings in the first room again with `skill` `1279`: only somebody who starts on that map finds them.

## Landing Deck, about five minutes

| Room | What happens | Enemies |
| --- | --- | --- |
| `pad` | Start indoors, pistol within [2](numbers.md#first-gun) seconds, one gate | none |
| `overlook` | The gate opens on the whole tower, about `5000` away. A railed deck, quiet | none |
| `tunnel` | Down through the rock | `1` hollow |
| `bunks` | First fight, shotgun on the far side | `2` hollows, `1` brute |
| `stores` | Two ways round. A window shows the tower, now close. The secret, with `armor_low` | `2` brutes, `1` femmach |
| `yard` | The canyon floor at the foot of the tower, boulders as cover. The lever stands beside the gate, so that he sees the bridge fall. Then the largest fight: one group comes out of the tower over the bridge, a second out of a gate in the rock behind him | `3` hollows, `3` brutes, `3` jumpbrutes, `2` femmachs |
| `lock` | Inside the foot. The group from the tower waits here until the bridge falls | none of its own |

The tower has radius `1664` and height `3840`, in `tile514`. Its collars have radius `1856` and height `160`, at `960`, `1920` and `2880`. For the sky use `"sun": [1.0, 0.72, 0.45]`, `"angle": -85`, `"height": 49`.

## Heat Exchange, about eight minutes

| Room | What happens | Enemies |
| --- | --- | --- |
| `lock` | Start | none |
| `well` | The hub: a ring in a heat pit, a lift, the blue door in sight on the upper walk. First fight | `3` hollows, `2` brutes, `1` gunbot |
| `west cell` | Opens when he takes the sub-machine gun, and makes the first fight longer | `2` hollows, `1` sawbot, `1` brute |
| `south cell`, `east cell` | Open when he comes back into the `well` after the valve. The east one is beside the lift | `2` hollows, `2` sawbots, `2` femmachs, `2` brutes, `1` gunbot |
| `pumps` | The cold way, knee-deep in coolant (`topwater`). A secret with `armor_low` | `3` sawbots, `1` femmach |
| `furnace` | The hot way, over heat pits. A secret with `armor_med` | `2` flamebrutes, `1` brute |
| `valves` | Both ways meet. Second fight, then the valve, the blue key and the launcher | `3` sawbots, `2` gunbots, `1` minibloop |
| `foot` | Behind the gate that the valve opens | `2` brutes |
| `gallery` | Rest: health, a window, a drop back into the `well` | none |
| `heatlock` | Behind the blue door, third fight | `1` bloop, `1` minibloop, `2` flamebrutes, `2` gunbots |
| `lock` | Exit | none |

The two gunbots and the minibloop on the dais hold the bars in front of the valve: when the last of them is dead, the game says `Sector secure!` and the bars rise. The sawbots on the floor below do not count, so nobody has to look for a straggler. Either way alone leads to `valves`, and a six-pack lies on the landing before each of its two doors. The valve cools the hub: coolant falls down the ring, and a crust closes its heat pit. It also lifts the bars in front of the blue key, so nobody can leave with the key and miss the valve. The lift is a `vator`, [384](numbers.md#lift-side) wide, at [262](numbers.md#lift-speed) a second. The key is `item_bluekey`, its door `keydoor_blue` with the lamp `bluelight1`. No red key: red means heat.

## Reactor Core, about six minutes

| Room | What happens | Enemies |
| --- | --- | --- |
| `lock` | Start | none |
| `stair` | Two flights of [12](numbers.md#stair-steps) steps, redder as he climbs. The group at the top comes down both sides of the pit while two shooters hold the edge above it. Two cold lamps behind the shooters keep them in sight from the landing, and low walls there give cover | `8` hollows, `1` femmach, `1` flamebrute |
| `armoury` | Quiet. Supplies, and the boss seen through a barred window, dark against the light in his cage | none |
| `core` | The fight. A field shuts behind him | `beast_hunter` |
| `shaft` | A lift, `2048` up in about eight seconds | none |
| `deck` | The roof in daylight, the canyon below, the button. The floor is `tile153`, because `tile137` looks like dusk under this sky. A rail and a lit edge stand round the open shaft | none |

`core` has eight corners, is `5120` across and `2048` high. In its middle, in a heat pit `1920` across, stands a column of radius `448`. Its collars have radius `576` and height `96`, at `384`, `960` and `1536`. The boss waits on the far side, in a cage beside the column, so that he is in sight from the window and from the door. The box that lifts the gate also wakes him (`alertmonst`) and runs his sled out into the hall (`destpathvator_trig`), so that he comes whichever way the player turns. The way out lies behind him.

- Cover: four eight-sided pillars, radius `192`, height `288`, at `1600` to the sides and `900` before and behind the middle. They stop rockets, but he can jump onto them.
- Danger: his rockets trail smoke, and a hit takes `64` to `83` of the player's [200](numbers.md#player-health) health. So no fog, no dark corner, and no helpers below Dominator. Only red floor hurts as well.
- Supplies: ammunition for at least `3.5` times his `13000` health, as in the stock boss maps, `3` first-aid kits, and a `lowammozone` over the hall. Spread them along the walls, so that he keeps moving.
- The way out: an `energydoor` stands in the hall, just in front of the frame to `shaft`, so that it shows from the whole hall. An `energydoor` in the opening itself hides the room behind it. The plan sets `"sectors": false`, because the shaft was black when seen from the hall through two openings.
- The end: the boss sends one tag. The ground shakes (`trigquake`), coolant falls down all eight sides of the column (an `addmover` pillar linked to a `destpathvator_trig`), a crust closes the pit, the top collar lights up cold (`antilight`), and the field before `shaft` goes out.

If the hunter fails in the finished hall, use `beast_frogboss` with `3300` health.

## Counts

The tables count all difficulties together. Of every six enemies give three `skill` `255`, one `252` and two `248`. That is near the stock share for Warrior, [64%](numbers.md#on-warrior).

A brute has `255` health in this campaign, not [170](numbers.md#brute), and `nxmap` does not know it. So aim for `1.8` where it prints ammunition for each enemy health, not [1.5](numbers.md#ammo-ratio).

## Files

Each builder adds one file, the plan `examples/ember_station/<map>.json`, and builds it into `examples/ember_station/maps/map_<map>`, which git ignores. Heat Exchange and Reactor Core paint two pictures of their own there with [`pictures`](../sdk/levels.md): the coolant and its light on the floor. `mod.txt` already holds titles, music and sky. Leave every other file of the example alone.

`tools/pack-ember` builds all three and writes the archive for players.
