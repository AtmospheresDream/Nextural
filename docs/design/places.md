# The places

The stock examples that the rules point to. Everything here comes from looking at the game itself and from measuring the player's own copy.

**Position** is where the player's feet stand, as `x y z`. **Look** is the direction: `0` looks along −Z, `90` along −X, `180` along +Z and `-90` along +X. [Learn from the stock maps](stock-maps.md) says how to get there.

The last four columns are measured by `nxmap guide`; do not edit them. **Room** is the room around the position, shorter side by longer side. **Headroom** is the free height above it. **Light** is the middle brightness of its floor, from 0 to 1. **Enemies** counts all that are placed in the room, on every difficulty together.

| Place | Level | Position | Look | What to see there | Room | Headroom | Light | Enemies |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| <a id="middle-room"></a>The middle room | e1m1 | `-1264 0 -1250` | `0` | The room closest to the middle of all rooms with enemies. | 960 x 1536 | 2944 | 0.66 | 2 |
| <a id="plain-door"></a>The plain door | e5m1 | `3392 513 -545` | `0` | A door as most doors are, in a thick frame. | 640 x 1280 | 704 | 0.95 | 0 |
| <a id="plain-corridor"></a>The plain corridor | e1m1 | `3568 0 -6800` | `0` | A corridor of the middle size, with one lamp behind its far door. | 256 x 704 | 256 | 0.58 | 0 |
| <a id="long-corridor"></a>The long corridor | e1m1 | `-80 1536 -10600` | `0` | A corridor wide enough to fight in. | 512 x 1664 | 512 | 0.97 | 1 |
| <a id="plain-stairs"></a>The plain stairs | e1m1 | `-1072 0 -6400` | `0` | A flight of the middle size. | 1280 x 1472 | 960 | 0.89 | 1 |
| <a id="lift"></a>The lift | e5m2 | `-6976 -320 6800` | `0` | A platform with a striped edge at the foot of a tall shaft. | 320 x 384 | 352 | 0.4 | 0 |
| <a id="gym"></a>The gym | e1m2 | `700 0 0` | `90` | One plain box: a row of lamps, a painted court, a ball. You understand it in a second. | 3072 x 3072 | 1056 | 0.97 | 0 |
| <a id="cave-mouth"></a>The cave mouth | e1m2 | `-700 0 -9500` | `0` | A dark blue cave frames a warm, bright opening. Two enemies stand in front of it. | 5248 x 10,752 | 2824 | 0.73 | 6 |
| <a id="diner"></a>The diner | e1m2 | `-700 0 -12900` | `45` | A dark valley with one lit building: a row of windows and a red sign over the door. | 5248 x 10,752 | 2824 | 0.2 | 6 |
| <a id="diner-roof"></a>The roof of the diner | e1m2 | `-2600 1312 -15100` | `90` | A secret: a flame thrower and a first-aid kit beside the vents. | 3680 x 3968 | 3182 | 0.59 | 3 |
| <a id="lagoon"></a>The lagoon | e1m3 | `5000 -2368 -2300` | `-45` | Blue water against orange sand. | 6784 x 7424 | 3867 | 0.71 | 15 |
| <a id="shutter"></a>The shutter | e1m3 | `12432 -2273 -5400` | `180` | A wide steel shutter with enemies lined up before it. It opens when the player comes near. | 2304 x 2432 | 704 | 1 | 20 |
| <a id="dark-room"></a>The dark room | e1m3 | `-1648 512 -848` | `0` | A dim store room, with bright rock outside. | 1280 x 1568 | 576 | 0.2 | 2 |
| <a id="bright-room"></a>The bright gorge | e1m3 | `-1552 512 1136` | `180` | Orange rock under the open sky, close to the dim store room. Brutes walk in it. | 1248 x 1888 | 576 | 0.82 | 2 |
| <a id="field-key"></a>The key behind the field | e1m1 | `-1792 512 3200` | `180` | The red key stands in sight behind a force field. | 3104 x 4224 | 1152 | 0.95 | 11 |
| <a id="arena"></a>The arena | e2m2 | `1500 0 1500` | `45` | Pillars that carry lamps, and the same dark gates on every side. | 3712 x 3840 | 3616 | 0.49 | 0 |
| <a id="exit"></a>The exit | e3m2 | `5600 512 -48` | `-90` | A hatch in the wall of the hall, with a red EXIT sign over it. | 576 x 1024 | 512 | 0.53 | 0 |
| <a id="exit-room"></a>Behind the hatch | e2m2 | `0 0 -4300` | `0` | A hatch into a small red room: two signs and a glowing switch. | 7168 x 7936 | 3616 | 1 | 36 |
| <a id="slime-hall"></a>The slime hall | e2m3 | `-2800 -1568 9000` | `0` | A pool of glowing slime between the player and the stairs. | 3584 x 4608 | 1024 | 0.92 | 13 |
| <a id="warm-tunnel"></a>The warm tunnel | e3m1 | `1250 608 700` | `0` | A ramp out of a blue hall into yellow light. | 7552 x 8160 | 1024 | 0.68 | 24 |
| <a id="switch-hall"></a>The switch hall | e3m2 | `0 512 1500` | `0` | The middle of the level: a ramp, and a switch on each balcony. | 5632 x 5632 | 2080 | 0.93 | 14 |
| <a id="ring"></a>The ring | e3m2 | `-3000 1008 -3700` | `-90` | The corridor around the hall: wide steps, small wall lamps, the next room in sight. | 8256 x 9216 | 944 | 0.98 | 23 |
| <a id="barrel-yard"></a>The barrel yard | e4m1 | `4400 0 2100` | `90` | A steel gate frames the yard. Barrels in front, a tower behind. | 1664 x 4992 | 7680 | 0.46 | 0 |
| <a id="torch-hall"></a>The torch hall | e4m2 | `-1000 768 -2000` | `180` | One torch, and enemies who come out of the dark into its light. | 7936 x 8384 | 768 | 0.75 | 10 |
| <a id="trap-key"></a>The key with a trap | e4m2 | `-6600 768 -4096` | `90` | The red key lies high at the end of a dark hall. Whoever takes it calls three guards. | 4736 x 4864 | 1024 | 0.74 | 11 |
| <a id="hoop-tunnel"></a>The hoop tunnel | e5m1 | `4500 0 -7300` | `90` | Hoops of light that get smaller towards the end, with a bar at the side. | 9952 x 15,232 | 762 | 0.52 | 11 |
| <a id="machine-hall"></a>The machine hall | e5m1 | `-13000 352 -7600` | `180` | A long hall with crates as cover and a bright window at the far end. | 1280 x 2560 | 1536 | 0.31 | 2 |
| <a id="wreck"></a>The wreck | e5m2 | `15392 -1696 832` | `180` | The start: two guns with ammunition on the floor, and no enemy. | 1056 x 1536 | 704 | 0.91 | 0 |
| <a id="flat-hall"></a>The flat hall | cut3 | `19318 73 6906` | `90` | Rejected. No baked light: floor, rocks and walls are one and the same brown. | 2272 x 3584 | 3564 | 1 | 0 |
| <a id="black-exit"></a>The black exit | cut12 | `7677 321 9400` | `0` | Rejected. The hall with the exit in it. The screen stays black. | 1472 x 1792 | 1408 | 0 | 0 |
| <a id="empty-floor"></a>The empty floor | cut8 | `-5873 0 1389` | `0` | Rejected. A large bare floor, a pillar and a few lamps. Nobody is there. | 2304 x 4032 | 2560 | 0.83 | 0 |
| <a id="bare-corridor"></a>The bare corridor | cut2 | `2816 -896 4224` | `90` | Rejected. Straight brown walls, no lamp, and two enemies in a line. | 512 x 2048 | 320 | 0.43 | 2 |
