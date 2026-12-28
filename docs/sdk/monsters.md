# Monsters on Warrior

We tried each monster once in Zortch on Warrior, one at a time on an open, flat field. The player stood still 1,200 units away. A hit of 0.1 woke the monster. Treat each result as a hint. Another try may turn out differently.

In [Quarry](editor.md) take **Thing** and type the name into the field with the magnifying glass. The list there does not have `spiderbomb` and `spiderfall`. In a plan or a script, write `beast_` in front of the name, for example `beast_dino`.

**First** is the time in seconds to the first hit. **Near** is the closest distance recorded in map units. **Speed** is in units per second on the way. Some melee hits came with a recorded distance of nearly 1,200. Do not use this column as attack range.

**Hits** and **Total** count hits on the player and damage over 11 seconds. **Max** is the strongest single hit we saw. A blank first hit means none landed in that time. Times are rounded to tenths, other figures to whole numbers.

## Mixing enemies

- Pair a brute with a raptor (`dino`) to make the player move out of cover. The brute stayed 765 units away while the raptor closed to 123.
- If the player needs time to find cover, try a launcher brute in place of a minibrute. The first hit came at 6.1 seconds instead of 2.6, but it did 110 damage.
- In a scripted fight, bodies and uncollected supplies count towards the 256 things a mod can place at once. Mix in enemies that leave no body. These include all robots, skulls, small and blue raptors, bloops, eyes, creeps, globules and the brain sucker boss. Watch for replacements. The blue raptor left three small raptors behind.

## Walkers with guns

| Monster | Health | First | Near | Speed | Hits | Total | Max | Damage |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `brute` | 170 | 1.9 | 765 | 69 | 8 | 248 | 31 | shot |
| `minibrute` | 380 | 2.6 | 1133 | 24 | 27 | 486 | 18 | shot |
| `greenbrute` | 190 | 9.9 | 1177 | 68 | 2 | 128 | 64 | blast |
| `shotbrute` | 250 | 2.7 | 980 | 73 | 8 | 72 | 9 | shot |
| `launchbrute` | 250 | 6.1 | 715 | 112 | 1 | 110 | 110 | blast |
| `flamebrute` | 230 |  | 587 | 180 | 0 | 0 | 0 |  |
| `fembrute` | 150 | 3.9 | 838 | 300 | 10 | 310 | 31 | shot |
| `femmach` | 150 | 10.7 | 949 | 281 | 1 | 31 | 31 | shot |
| `femrocket` | 230 | 9.4 | 773 | 326 | 4 | 384 | 128 | blast |
| `femhoming` | 150 | 8.0 | 1209 | 308 | 5 | 83 | 47 | shot |
| `femflame` | 150 | 5.2 | 1209 | 220 | 61 | 515 | 20 | fire |
| `feminvis` | 150 | 3.7 | 1011 | 303 | 10 | 310 | 31 | shot |
| `femshot` | 260 | 10.6 | 1183 | 278 | 6 | 54 | 9 | shot |
| `femlaunch` | 230 | 8.5 | 1003 | 302 | 4 | 440 | 110 | blast, shot |
| `jumpbrute` | 250 | 2.4 | 89 | 290 | 17 | 527 | 31 | shot |
| `jumpbruteinvis` | 250 | 2.3 | 443 | 331 | 19 | 589 | 31 | shot |
| `jumpbrutemach` | 250 | 1.2 | 362 | 342 | 5 | 155 | 31 | shot |
| `jumpbrutelaunch` | 230 | 10.7 | 48 | 376 | 1 | 110 | 110 | blast |
| `jumpbruteshot` | 260 | 1.6 | 507 | 343 | 7 | 63 | 9 | shot |
| `jumpbruteflame` | 260 |  | 648 | 378 | 0 | 0 | 0 |  |
| `lizard` | 380 | 9.0 | 1208 | 114 | 1 | 30 | 30 | blast |
| `lizardred` | 380 |  | 1208 | 116 | 0 | 0 | 0 |  |
| `creep` | 70 | 8.5 | 895 | 441 | 2 | 62 | 31 | shot |
| `creepboss` | 70 | 9.7 | 933 | 436 | 1 | 31 | 31 | shot |

## Biters

| Monster | Health | First | Near | Speed | Hits | Total | Max | Damage |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `dino` | 490 | 2.7 | 123 | 537 | 5 | 281 | 61 | melee |
| `dinosmall` | 130 | 8.0 | 101 | 687 | 3 | 52 | 26 | melee |
| `dinoblue` | 340 | 8.4 | 1187 | 659 | 1 | 61 | 61 | melee |
| `dinoshade` | 490 | 9.7 | 1165 | 624 | 1 | 37 | 37 | melee |
| `monsthand` | 350 | 4.2 | 594 | 425 | 16 | 824 | 69 | blast, shot, melee |
| `monsthandleft` | 350 | 7.3 | 1139 | 734 | 17 | 873 | 69 | blast, shot, melee |
| `undead` | 300 | 8.7 | 843 | 709 | 5 | 285 | 57 | melee |
| `unclimb` | 300 | 6.8 | 1190 | 566 | 18 | 1026 | 57 | melee |
| `globule` | 93 | 8.8 | 377 | 577 | 2 | 38 | 19 | melee |

## Fliers

| Monster | Health | First | Near | Speed | Hits | Total | Max | Damage |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `skull` | 190 | 6.4 | 973 | 836 | 2 | 173 | 90 | blast, melee |
| `wasp` | 13 | 8.8 | 1125 | 639 | 1 | 19 | 19 | melee |
| `invader` | 280 | 4.4 | 106 | 630 | 20 | 620 | 31 | shot, melee |
| `bat` | 190 | 3.5 | 97 | 265 | 5 | 155 | 31 | shot |
| `bigeye` | 800 | 4.7 | 485 | 202 | 4 | 188 | 47 | shot |
| `smalleye` | 150 | 6.5 | 271 | 933 | 3 | 69 | 23 | shot |
| `floater` | 2300 | 6.1 | 346 | 775 | 2 | 132 | 68 | shot, blast |

## Robots

| Monster | Health | First | Near | Speed | Hits | Total | Max | Damage |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `sawbot` | 110 | 8.4 | 855 | 502 | 13 | 507 | 39 | melee |
| `gunbot` | 120 | 7.0 | 1019 | 204 | 16 | 272 | 17 | shot |
| `flamebot` | 150 | 8.3 | 975 | 204 | 25 | 213 | 20 | fire |
| `rocketbot` | 250 | 6.8 | 1141 | 512 | 1 | 130 | 130 | blast |
| `launchbot` | 300 | 4.3 | 1200 | 0 | 6 | 512 | 128 | blast |
| `plasmbot` | 120 |  | 678 | 204 | 0 | 0 | 0 |  |
| `orbbot` | 360 | 6.0 | 828 | 491 | 20 | 620 | 31 | shot |
| `turret` | 90 | 2.6 | 1200 | 0 | 18 | 288 | 16 | shot |
| `spiderbomb` | 220 |  | 1209 | 359 | 0 | 0 | 0 |  |
| `spiderfall` | 220 |  | 1209 | 48 | 0 | 0 | 0 |  |

## Big ones

| Monster | Health | First | Near | Speed | Hits | Total | Max | Damage |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `bloop` | 1100 | 7.9 | 1200 | 120 | 4 | 156 | 39 | shot |
| `minibloop` | 490 | 7.3 | 126 | 477 | 6 | 186 | 31 | shot |
| `largebloop` | 11500 | 7.1 | 683 | 218 | 66 | 2046 | 31 | shot |
| `rocketslug` | 1900 | 5.2 | 1203 | 65 | 2 | 60 | 30 | blast |
| `rocketslug_small` | 700 | 6.1 | 1203 | 146 | 3 | 125 | 60 | shot, blast |
| `hunter` | 13000 | 3.1 | 641 | 206 | 25 | 2086 | 128 | shot, blast |
| `frogboss` | 3300 |  | 1014 | 288 | 0 | 0 | 0 |  |
| `brainsucker` | 2900 |  | 1070 | 157 | 0 | 0 | 0 |  |
| `brainsuckinv` | 2900 |  | 807 | 288 | 0 | 0 | 0 |  |
| `brainprime` | 13500 | 2.4 | 876 | 206 | 24 | 1381 | 64 | shot, blast |
| `brainsuckerboss` | 5170 | 7.9 | 1215 | 661 | 7 | 399 | 57 | melee |
| `waspbrute` | 5950 |  | 218 | 419 | 0 | 0 | 0 |  |

## Left out

`jelly` gave no valid distance. `splaser` and `zombiecow` never moved or hit the player, and both were still alive after the death test. The `hollow` test still had other undead on the field, so we cannot tell whose hits they were. The dry field gave no useful test of `fishy` or `deepmine`.
