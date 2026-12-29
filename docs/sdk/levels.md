# Make a level

[Quarry](editor.md), the map editor, writes this file for you while you draw. If you have never built a map, start with [Make a map](make-a-map.md). You need this page when you write or change a plan by hand, when a script or an agent of yours does, or when you want to know what a value in Quarry stands for. Quarry keeps every key that it has no field for, so you can add one by hand and go on drawing.

This page explains everything a plan can hold. A plan is a JSON file with rooms, slopes, doors, lights and things. `nxmap` builds the level from it: the walls, collision, movers and baked light. The same command reads, checks and measures any level.

```sh
bin/nxmap build plan.json mods/my_mod/maps/map_first
bin/nxmap check mods/my_mod/maps/map_first "/path/to/Zortch"
```

`nxmap` is in the `bin` folder of the download. In a checkout, `make nxmap` builds it as `build/tools/nxmap`.

[Without the editor](without-the-editor.md) goes through a first map this way. Add the level to an episode as described in [campaigns](campaigns.md). [Two Rooms](../../examples/two_rooms) has two small plans, [Shapes](../../examples/shapes) one of every shape and one of every mechanism.

## Units

- Y is up. An `angle` of 0 looks along −Z, 90 along −X, 180 along +Z.
- The player is 64 wide and needs 160 of height, or 96 crouched. He walks up steps of 96, jumps 145 high and reaches 180.
- He crouches by himself where he already stands under a low ceiling, and has to press the key to get into such a place.
- Only a drop of 2,500 units or more hurts, by 10 health. Falling into water never does.

How wide a gap a running jump covers, measured from edge to edge. It may go in any direction, also from corner to corner. `nxmap check` and the test player use the same numbers.

| The other side is | From a walk | From a sprint |
| --- | --- | --- |
| 300 lower | 1240 | 1500, as far as the check looks |
| Level | 850 | 1200 |
| 64 higher | 720 | 1020 |
| 96 higher | 640 | 910 |
| 128 higher | 530 | 750 |
| More than 132 higher | none | none |

A jump from a standstill covers about 390. So leave about 200 units of floor for the run-up to a jump at the walk, and 400 for a sprint.
- Things, stairs and exits are placed by the floor below them. The writer adds each thing's own height.

## The plan

`start`, `exit` and at least one room are required. Everything else has a default. A mistake is named with its place, for example ``doors[0]: unknown key `widht` ``, and nothing is written. Every mistake is found in one go. The first 20 are printed, with the number of the rest.

A level is air cut out of solid. Rooms, corridors, tunnels and pits are air, and where they overlap or touch they become one space. Blocks, stairs, ramps, walls, pillars and props are solid pieces put back into it. What you see is also what you bump into.

| Key | What it holds |
| --- | --- |
| `floor`, `wall`, `ceiling`, or `texture` for all three | Texture names, without folder or extension. Every part can set its own. Default `tile157` (grey stone), `tile514` (rusty riveted metal), `tile124` (metal panels). See [Textures](#textures). |
| `scale` | Units one repeat of a texture covers. Default 512. [Where a picture lies](#where-a-picture-lies) says where a repeat starts. |
| `scales` | The same for single textures: `{"tile17": 1024}`. |
| `pictures` | Textures of your own that `build` paints into the folder of the level, so no picture file has to travel with the plan. A plan has at most 64. `name` is the texture name to use in the plan: small letters, digits and `_`. `kind` `fall` is falling water, streaks from `dark` to `bright`, and needs `waterfall` in its name to move. `kind` `spot` is a soft pool of light in the color `bright`, and its middle lies where a repeat starts. Both are for `addmover` pieces. |
| `lighting` | How the light is worked out: `zlightmap`, `game` or `quarry`, see [Three kinds of light](#three-kinds-of-light). New maps in Quarry use `zlightmap`. A plan without this key gets `quarry`, as before. |
| `ambient` | Light everywhere, `[red, green, blue]` from 0 to 1. Default 0.12 each. |
| `lightmap` | Side of the baked image: 128 to 4096, a power of two. Default 1024, with `zlightmap` 2048. A small level gets a smaller one than you ask for, once every 16 units have a point of light of their own. With `zlightmap` a point covers 16 units on most faces, 4 or 8 on small ones and 32 or 64 on very large ones, as long as the picture is no larger than 1024. The points of larger maps cover up to twice as much, and only then the picture grows to 2048. |
| `sky` | Light from outdoors: `light` (the colour of the sky), `sun` (its colour), `angle` (the side the sun stands on: at 0 over −Z, so shadows fall towards +Z, and at 90 over −X), `height` 50 (degrees above the ground), `soft` 2 (degrees; larger blurs the edge of the shadows; only with `quarry`), `facing` (only with `zlightmap`: `true` gives less sun to a face that is turned away from it). |
| `sectors` | `false` keeps the level in one piece for drawing. Default `true`, see [Speed](#speed). |
| `draft` | `true` bakes a coarse light in a fraction of the time: one ray for each lamp, fewer bounces, no light from the open sky besides the sun. The Bottomless campaign uses it. It changes nothing with `game` and `zlightmap`, which are quick already. Default `false`. |
| `start` | `at`, `angle`. |
| `exit` | `kind` `button` (default): `at`, `angle`, `label`, and a `tag` if it is locked until something sends that tag. The button goes on the wall behind it, which must be within 512 units. `zone`: a box, `min` and `max`. `tag`: ends the level when something sends that `tag`. |
| `editor` | An object with notes of a level editor: groups, hidden parts, cameras, a word to the next person. The build ignores it, whatever it holds, up to 256 KiB. Each row of a list can have an `editor` of its own, up to 4 KiB. |

**Spaces.** A shape seen from above is either a box, `min` and `max`, or `corners` (3 to 32 pairs `[x, z]` around it) with `bottom` and `top`.

| Key | What it holds |
| --- | --- |
| `rooms` | `name`, a shape, and `sky`: from this height above the floor on, walls and ceiling show the sky. 0 makes everything but the floor sky. |
| `corridors` | `from`, `to`, `width` 320, `height` 320, `across`, `step` 32. Joins two rooms whose walls face each other along X or Z. When their floors differ it climbs in steps, or as a ramp with `slope`. `across` is the middle of the opening along the shared wall, as a coordinate of the map and not as a distance from the corner. The least height is 176. `arch` rounds the top by that much. `frame` puts a raised frame around both ends: `width` 32, `depth` 16, `texture`. |
| `doors` | As corridors, with `width` 256 and `height` 256, plus `kind`, `panel` (the texture), `opens` `up`, `down` or `side`, `leaves` 1 or 2, `hinge` `left` or `right`, `thickness` 32, `seconds` 0.4, `light`, `tag`, `sends` and `set`. Both floors must be level. The game shows everything that moves at full brightness, however dark the room is. `light` from 0 to 1 makes a door darker, for example a secret one in a dark wall. |
| `windows` | As corridors, with `width` 256, `height` 160, `sill` 72, `glass` and `sends`. The pane sends when shot through. `"glass": "none"` leaves the opening empty. |
| `tunnels` | `points`, 2 to 64 of them along the floor, `width` 256, `height` 256. Bends in any direction, climbs and falls. |
| `pits` | A shape cut into the floor. Overlap a room with its `top`. |

**Solid parts.**

| Key | What it holds |
| --- | --- |
| `blocks` | A shape, and `turn` in degrees. A face without a texture of its own takes the one of the room around it: the floor's on top, the wall's at the sides. |
| `stairs` | `from` the foot, `to` the top edge, `width` 256, `step` 32. Any direction. |
| `ramps` | `from` the foot, `to` the top edge, `width` 256. Without `thickness` it is solid down to its foot, with one it is a sloping slab. |
| `walls` | `from`, `to`, `height` 256, `thickness` 32, at any angle, with `openings`: `at` (distance from `from` to the middle), `width` 192, `height` 208, `sill`, `arch`. |
| `pillars` | `at`, `height`, `radius` 64, `top` (radius at the top), `sides` 3 to 24, `turn`. |
| `hulls` | `points`: the smallest straight-sided solid around 4 to 64 points. With `"flat": true` points that nearly lie in one plane, less than a hundredth of a unit off, make one side together. Use it when the points are no whole numbers. |
| `props` | `kind`, `at`, `angle`, `size` `[wide, high, deep]`, `texture`, `edge` (the texture of legs and rims). See [Props](#props). |
| `trims` | A raised strip along the walls of a `room`: `at` (height above the floor, or below the ceiling when negative), `height` 24, `depth` 12. It stops at openings. |

**One side by itself.** Rooms, pits, blocks, stairs, ramps, pillars, walls, hulls and props take `faces`: the name of a side, and what is different there.

```json
{"min": [0, 0, 0], "max": [256, 192, 32], "faces": {
    "south": {"texture": "tile12", "shift": [32, 0], "turn": 15},
    "top": {"texture": "lightsquare", "fit": 1, "glows": true}
}}
```

| Key | What it does |
| --- | --- |
| `texture` | The texture of this side. |
| `shift` | Moves the picture, `[right, up]` in units, as you see it when you stand before the side. On a floor or a ceiling right is +X; up is north on a floor and south on a ceiling. |
| `scale` | Units one repeat covers on this side: one number, or `[across, up]`. Fractions count. |
| `turn` | Turns the picture against the clock, in degrees from -360 to 360. |
| `fit` | Fits the picture to the side: `1` shows it once, `[3, 1]` three times across and once upwards. It keeps fitting when the thing changes its size. It takes the place of `scale`. |
| `glows` | `true` makes the side glow like a lamp, `false` takes the glow away. |

| Thing | Its sides |
| --- | --- |
| A room or a pit from `min` and `max` | `floor`, `ceiling`, `north` (−Z), `east` (+X), `south` (+Z), `west` (−X) |
| A block from `min` and `max` | `top`, `bottom`, `north`, `east`, `south`, `west`. They turn along with the `turn` of the block. |
| Anything from `corners` | `wall0` from the first corner to the second, `wall1` from the second to the third, and so on, with `floor` and `ceiling` or `top` and `bottom` |
| Ramp | `top`, `bottom`, `left`, `right`, `start`, `end`, as you see them on the way from `from` to `to` |
| Stairs | `treads`, `risers`, `left`, `right`, `end`, `bottom`. A picture fits each single step. |
| Wall | `left`, `right`, `start`, `end`, `top`, `bottom`, and `openings` for the insides of all openings |
| Pillar | `side0`, `side1` and so on, `top`, `bottom` |
| Prop | `front`, `back`, `left`, `right`, `top`, `bottom`. A barrel has `side0` to `side9`, `top` and `bottom`, a pipe `side0` to `side7`, `left` and `right`, a console also a `screen`. |
| Hull | The numbers of the points on that side, counted from 0, smallest first: `0-1-4-5` |

A side keeps its name when the thing moves or changes its size. A name that the thing does not have is a mistake, and the message lists the ones it has. A piece of a mover takes no `faces`: a mover has one texture for all of it. A box in `surfaces` with a texture or a scale of its own wins over `faces`. All rules and the way the numbers are worked out are in [the sides of a level](../spec/level-sides.md).

**Looks, things and movement.**

| Key | What it holds |
| --- | --- |
| `surfaces` | Changes the look inside a box: `min`, `max`, `side` (`any`, `floor`, `wall`, `ceiling`), `texture`, `scale`, `spec`. `"spec": "unlit"` makes it glow like a lamp, `"spec": "nocol"` lets everybody walk through. |
| `lights` | `at`, `color`, `radius` 1200, `size` 48 (softer shadows when larger), `power` 1, `flare` (size of a star at the light, in the game's colour nearest to its own; try 64), `lamp` (a texture: puts a glowing panel of `size` on the ceiling above the light, with one whole picture on it), `facing` (only with `zlightmap`: `true` gives less light to a face that is turned away from the lamp). |
| `actors` | `kind`, `at`, `angle`, `lift` (height above the floor, if the usual one is wrong), `tag`, `sends`, `wait` (enemies only), `skill`, `link` (the `name` of a mover it rides on), `set`. |
| `movers` | `kind`, a box or `parts` (any of the solid parts), `texture`, `path`, `pivot` (the point it turns about), `angle` (the way it faces), `axis` (for `rotate`), `name`, `link`, `tag`, `sends`, `set`. |
| `triggers` | `kind`, `min`, `max`, `tag`, `sends`, `set`. They stay where they are: a trigger takes no `link`. |

`set` passes any other attribute of the row to the game: `{"value": 1}`.

**Lamps.** Give each light a `lamp`, such as `bluelight1` (a round blue one), `lightsquare` (a warm tube), `lightplate1` (a round white grille) or `lightile03` (a caged amber one). A lamp painted with `surfaces` shows a cut picture unless its box lies on multiples of its `scale`. The panel keeps its own colour, so choose it by the colour of the light:

| Light | Lamps |
| --- | --- |
| White, warm white | `lightplate1`, `roundlight5`, `lightsquare`, `lightile14` |
| Amber, orange | `lightile03`, `orangelight`, `lightile10`, `light14`, `lightile18` |
| Red | `ovenlight`, `redlight`, `light12` |
| Blue | `bluelight1`, `bluelight3`, `lightile04`, `light5` |
| Green | `light18`, `lightile12`, `light7` |
| Violet, pink | `lightile11`, `lightile19`, `light19` |

### Three kinds of light

| `lighting` | What you get |
| --- | --- |
| `zlightmap` | Light as in the maps that come with Zortch. It follows zlightmap, the light program by Mutantleg, used with his permission. A lamp gives its colour at its centre and fades in a straight line to nothing at its `radius`. All lamps and the sun are added up. Shadows have a slightly soft edge. |
| `game` | An older form of that light, kept for the maps that were made with it. Lamps fade in the same way, and shadows have harder edges. |
| `quarry` | Light that bounces off walls, soft shadows by the `size` of a lamp, and light from the open sky. |

With `zlightmap` these settings count:

| In the plan | What the light makes of it |
| --- | --- |
| `at`, `radius` of a light | The place of the lamp and how far it reaches. Most lamps in Zortch reach 1024. |
| `color` × `power` | The brightness at the lamp. `power` 2 is twice as bright everywhere, and white is the end of the scale, so a strong lamp gets a white middle. |
| `facing` | Leave it out. Nearly all lamps in Zortch light a wall in the same way from the side as from the front. With `true` the light goes down with the angle between the face and the way to the lamp. |
| `size`, `flare`, `lamp` | Nothing. `size` is still the size of the panel, and `flare` that of the star. |
| `sun`, `angle`, `height` of `sky` | The sun shines wherever nothing stands in its way, at the same strength on every face. With `facing` a face gets three quarters of it at most, and less when it is turned away. |
| `light`, `soft` of `sky` | Nothing. Give a yard more `ambient` or a large lamp instead. |
| `ambient` | The least light there is, also in the shade. It adds nothing where the lamps give more. |

A face throws a shadow unless its texture is `sky` or its `spec` contains `noshad`, `novis` or `blend`. A door throws one from the middle of its leaf, so that both sides of the sill belong to their rooms. Other parts that move throw none, and neither do the panel of a `lamp` and the glowing part of a prop. A face that glows is always white.

Small things in front of a face, such as a trim, a step or a pipe less than 48 units away from it, throw no shadow on it. That is how the maps of the game look. A closed door keeps the light out, and so does a wall 32 units thick. Behind a thinner wall a faint edge of light can show along its foot, and in very large maps behind one of 32 units as well.

The picture is the same on each computer. Compared with 39 maps of the game, using the lamps and shapes saved with them, 92 of 100 points away from the edges of a face come out within 16 of 255 of the picture in the game. With the rules of zlightmap itself it is 88.

**Things.** Enemies are `beast_…`, guns `gun_…`, ammunition `ammo_…`. Food is `food_soda` or `food_burger`, armour `armor_low`, `armor_med` or `armor_high`, a first-aid kit `item_healthkit`, keys `item_redkey`, `item_greenkey` and `item_bluekey`. `item_scuba`, `item_nightvision` and `item_boot` refill the diving gear, the night vision and the boots that keep lava from hurting. `nxmap read` on a stock level lists what it uses. A first-aid kit is not used up at once: the player carries it. When he picks it up it comes into his hands in place of the gun, large and green, until he chooses a gun again. So lay no kit right before a place that has to look good.

**Doors and other ways that open.** Use these as the `kind` of a door, or of a mover you shape yourself.

| Kind | How it opens |
| --- | --- |
| `closedoor`, `fastdoor` | By itself when somebody comes near, and shuts again. |
| `keepdoor` | The same, and it stays open. Give it no `tag`: with one it never opens. |
| `usedoor`, `usedoorstay` | With the use key, or when somebody walks right up to it. The second one stays open. |
| `swingdoor`, `wooddoor`, `rotdoor` | Swings away from whoever uses or pushes it. `leaves` and `hinge` say how it hangs. |
| `keydoor_red`, `keydoor_green`, `keydoor_blue` | When the player comes near with that key. |
| `energydoor` | A force field, green whatever its texture. Its `tag` switches it: off when it is on, and on when it is off. With `"set": {"exarg": 1}` it starts off. A switch whose `link` is its `name` switches it too. A field without a tag gets its power from the generator `xgen`: destroy that, and every such field in the level goes off. |
| `destpathvator_trig` | When something sends its `tag`: it runs its path once and stays there. |
| `glass` | Breaks when shot, and a `sends` goes off with it. |
| `explowall` | Breaks in an explosion, not from bullets. Stand an `explobarrel` next to it. |

A `tag` does not lock a door that opens by itself or with the use key. When something sends it, the door opens from afar and shuts again. To lock a way until a switch is pressed or an enemy is dead, use an `energydoor` or a `destpathvator_trig`. To shut the player in until all enemies are dead, start from [lockin.json](../design/examples.md#a-locked-arena).

**Tags.** Whatever has `sends` 5 sets off everything with `tag` 5. These send: `trig` (a box, once), `trig_multi` (each time), the switches `switch_1`, `switch_3`, `switch_6`, `switch_7` and `switch_8`, an enemy when it dies, a thing when it is picked up, the generators `xgen` (550 high, 150 health; it blows up a while after the last hit) and `wgen` (140 high, 20 health) when they are destroyed, and `timed_trig`, which waits `{"value": 300}` steps of 1/60 second, here 5 seconds, after its own `tag`. Two things count:

| Kind | Sends when | On the screen |
| --- | --- | --- |
| `toastcounter` | Every enemy that `sends` its `tag` is dead. It counts the ones that are there on the difficulty being played. | `2 more to go`, then `Sector secure!` |
| `trigcounter` | Everything that `sends` to its `tag` has gone off once, or after `{"value": 3}` messages. For switches, breakables and triggers. | How many are left |

On Maxed every monster gets up again about eight seconds after it lies still, and a `beast_hollow` does so on all difficulties until its body is destroyed. Each counts as dead the first time.

Several things may listen to one tag, and a sender has one `sends`. To set off two things with different tags, let a `timed_trig` listen to the first tag and send the second. In co-op it also goes off when a partner sent the first tag, unless it has [`"set": {"wname": "own"}`](multiplayer.md#what-the-loader-already-shares).

A `trig_multi` can count twice. Leave the box and allow 30 steps for it to reset before entering again. A `trig` box with a `tag` of its own sleeps until something sends that tag, and goes off when the player walks in after that. In [Heat Exchange](../../examples/ember_station/ember_b.json) one covers the hub, so a second wave comes out when he returns with the valve turned. A `trig` box always `sends`. One without opens every tagged door and mover near it in the game, so `build` gives it the unused tag 18000, and `check` reports `trigger-loose` in a level made elsewhere.

**Switches.** Place one by the floor in front of a wall, no farther than 512 units, with `angle` looking away from the wall.

| Kind | What it looks like |
| --- | --- |
| `switch_1` | A box with a lever. |
| `switch_3` | A clear lever, 128 high. |
| `switch_6` | A valve wheel. |
| `switch_7` | A small dark box that is easy to miss, 128 high. |
| `switch_8` | A push button. |

A script gets no event from a switch. For a plate to stand on, use a `trig_multi` box: it sends its tag, and a script gets [`zone_enter`](scripting.md#pick-an-event) with the middle of the box as `zone.pos`.

**Enemies that wait.** Put the same number in the caller's `sends` and the enemy's `tag`. This red key brings out two brutes. When the second dies the counter sends 44.

```json
"actors": [
  {"kind": "item_redkey", "at": [0, 0, 640], "sends": 42},
  {"kind": "beast_brute", "at": [-480, 0, 0], "wait": "hidden", "tag": 42, "sends": 43},
  {"kind": "beast_brute", "at": [480, 0, 0], "wait": "hidden", "tag": 42, "sends": 43},
  {"kind": "toastcounter", "at": [0, 0, 320], "tag": 43, "sends": 44}
]
```

- Omit `wait` for an ordinary enemy. A tag alone lets the player meet it straight away. Its own `sends` goes off on the first death.
- `"wait": "hidden"` writes `value` 7. An open or toggle makes it appear. It still has to notice the player. Avoid the game's own tag 1900.
- `"wait": "asleep"` leaves it in the room. A call wakes it. Sight, damage or an alert nearby can wake it early. The builder clears bits 128 and 4096 of `skill`, so it misses Not That Maxed. Use hidden if it must wait or must appear on that difficulty.

Give a waiting enemy a caller on each difficulty where it appears. The check follows keys and counters separately on each difficulty. A switch with `"set": {"exarg": 3}` sends close and cannot reveal a hidden enemy.

Leave `value` and `skill` out of `set` with either choice. On an ordinary enemy `"set": {"value": -9}` starts a corpse. Argument `exarg` 10 makes an ally and 50 a prisoner. A call removes a prisoner.

A `trigcounter` counts every switch that sends to it, whatever its `exarg`. A pane of `glass` sends when it breaks. The sliding doors `closedoor`, `fastdoor`, `keepdoor`, `usedoor`, `usedoorstay` and the three key doors can have `sends` too. They call when they open. On a double door only the first leaf sends. Remove `set.dtag` from an old door before adding `sends`. A gate of kind `destpathvator_trig` needs a caller of its own. To bring out an enemy with the gate, give them the same tag.

**Jump nodes.** Add `{"kind": "jumpnode", "at": [0, 128, -640], "lift": 96}` to `actors` for a landing on a ledge 128 high. The node is a cube 128 across. Quarry puts its centre 96 above the floor. A monster jumps from where it stands. For jumps both ways put a node at each end. Leave out `tag` and `sends`.

Jumpbrutes use them, as do lizards, dinosaurs and the saw, gun, rocket, grenade, plasma and flame bots. The monster looks for a free node 400 to 2000 units away across the floor. `set.value` adds to that distance and to the score near the target. Leave it at zero to start with. Keep the landing within 768 units of the player's height. A search keeps up to 64 candidates. There can be more nodes in a level. Crowded landings can be busy for 90 steps, and a jumper reserves its choice for 100 steps or 160 on some bots.

Keep the line between centres clear 128 higher up. The game tests four straight sections of a curve, with 16 units to spare. Its middle control point lies 55% of the way along, raised 700 units. For a climb over 700 it lies 250 above the destination instead. `nxmap check` samples approaches and checks clearance against the level. Test moving platforms and the monster's choice in play.

A node with `link` rides a named mover. `jumpnode_autolink` looks for one at the start, from 16 above the node to 256 below it.

**Movers.** `path` is a list of stops: `by` is the distance from where the mover began, `turn` the angles in degrees it has turned by then, `seconds` the time to get there and `wait` the seconds it rests there.

| Kind | What it does |
| --- | --- |
| `vator` | A lift. Starts when somebody steps on it, visits every stop and comes back by itself. With a `tag` a switch can call it too. It hears no other sender. |
| `destpathvator_trig` | Goes to its last stop once: a platform with its switch on board, a drawbridge, a trapdoor, a wall that sinks, a flood. |
| `pathvator` | Goes round for ever. Let the last stop end where it began. |
| `vator_backforth`, `pathvator_backforth` | Goes to and fro for ever. A cabin with `vator_backforth` took 7.4 seconds in the game for a stop with `seconds` 3.6, and its `wait` was right. So give about half the time, and measure it. |
| `rotate` | Turns for ever about `axis` through `pivot`. `{"speed": 2}` is twice as fast. |
| `conveyor` | Carries whoever stands on it the way `angle` points. |
| `airplank` | A floating plank that dips under the player. |
| `boxmover` | An unseen box. With `{"exarg": 1}` it is a shaft of air that throws the player up as long as he is inside, as high as the box. With a `link` to another mover it pushes him along with that one. |
| `teleport` | Moves whoever touches it to a `zone` with the `tag` it sends. He keeps looking the way he looked. |

These stand still, unless they have a `link` to a mover:

| Kind | What it is |
| --- | --- |
| `harddeco` | A solid piece that holds. The gaps in a texture of bars show black. |
| `maskmover` | Solid bars, nets and fences that hold. One sees through the gaps of textures such as `rustdecomask` and `rustfencemask`. |
| `maskdeco` | The same, but it breaks from kicks and shots. The way through it counts as open. |
| `hardglass` | A pane that holds. `{"alpha": 0.4}` sets how clear it is, for `glass` too, and for no other kind. |
| `fakemover` | Solid to look at, and everybody walks through. For a false wall. |
| `addmover` | A glow that everybody walks through and sees through. Black parts of the texture are clear. With the texture `waterfall` it is a curtain of falling water that moves by itself, in a very bright blue. A picture of your own, a `fall` from [`pictures`](#the-plan) with `waterfall` in its name, is darker and looks more like foam. A flat sheet just above the floor with a `spot` passes for light from the water: give its `wall` the texture `fullblack`, or its edges shine. |
| `deco` | Breaks into shards. |
| `decorock` | A rock or a cracked wall that breaks into chunks. |
| `waterplank` | A solid plank. |
| `camview` | A screen with the view from somewhere else in the level. |
| `toggdeco`, `energydoor_hidden` | Showed nothing. |

A thing with `link` rides on the mover of that `name`. The exception is a switch linked to an `energydoor`, which switches the field. A mover can have a `link` as well: it moves along with the other one, and its own `path` adds to that. Write the mover that is ridden on first, because the game wants it in an earlier row.

**Waterfalls, floods and gas.** A waterfall is an `addmover` with the texture `waterfall` and the actor `waterfall` at its foot. For water that rises or a flood that follows the player, link `addmover` pieces to a `destpathvator_trig` that a `trig` box starts. A box that hurts, such as `nuke` or `lava`, cannot ride along, so let a script compare the player's place with that of the mover. [A run or a flood](../design/movers.md#a-run-or-a-flood) has the rules.

A sliding panel that ends inside a wall needs a wall thicker than itself. In one of the same thickness both faces lie in one place and flicker. `doors` see to that themselves.

**Boxes.** The `kind` of a trigger can also be one of these, or another one that `nxmap read` lists:

| Kind | What it does |
| --- | --- |
| `secret` | Counts as a secret when the player finds it. |
| `topwater`, `water` | Water with a surface at the top of the box, and water without one. The colours `rc`, `gc` and `bc` do not change it. |
| `topfogwater` | Murky, dark red-brown water nobody sees through: `{"alpha": 0.7, "wname": "water"}`. |
| `nuke`, `lava` | They hurt, 26 health a second. |
| `nograv` | The player floats. |
| `telezone` | As `teleport`, without a pad. |
| `zone` | A place to arrive at. |
| `antilight` | Makes the light change, once. The surfaces in the box start black, and light up for good when something sends its `tag`. The edges are soft, and a lamp inside turns grey while it is dark. |
| `rain` | Rain. |
| `makething` | When its `tag` is sent, a thing appears there: `{"wname": "food_burger", "value": 10}`. Seen with food only. For an enemy use `"wait": "hidden"` on the enemy itself. |
| `nosoundzone` | Silences the level's ambient sound inside. |
| `smokebox`, `mirrorzone` | Showed nothing in a plain room. |

**Water.** The player wades where the water is less than about 105 deep and swims where it is deeper. From the surface he climbs out onto a bank up to about 120 higher, however deep the pool is. A bank higher than that needs a `ladderwall`, stairs or a ramp under water. A `topwater` box that ends 76 above the floor makes a ford. Things on the bottom can be fetched by diving. `nxmap check` counts deep water as a way.

**A pit that sends back.** For a course of jumps, put a `telezone` into the pit and a `zone` where the player starts again. Nothing is lost by a fall, and no script is needed. `check` knows that nobody walks through such a box, and the test player reports `sent` when he falls in.

```json
"triggers": [
  {"kind": "telezone", "min": [-512, -400, -3000], "max": [512, -300, -600], "sends": 40},
  {"kind": "zone", "min": [-64, 0, -160], "max": [64, 160, -32], "tag": 40}
]
```

**Sounds and effects.** These are actors that go off with their `tag`: `trigsound` plays the sound named in `wname`, `setbgm` changes the music to `wname`, `trigexplo` explodes and `trigquake` shakes the ground. `ambient` plays `wname` all the time, as far as `rad`. `list_sounds` has the names of the game's own sounds, and `build_map` warns when it knows none of that name. A sound of your own is a `.wav` file in the folder `assets/data3/sound_dyn` of the mod, under a name the game does not use. The music and the sky of a map are lines in the [manifest](manifest.md). `list_stock_maps` tells which ones each stock map has. A sky of your own is a folder of six square PNG files: `sky_up`, `sky_dn`, `sky_rt`, `sky_lt`, `sky_bk` and `sky_ft`. The actor `spec_darkfog` fills the distance with black, complete at 5,000 units.

These actors work all the time and need no tag:

| Kind | What it shows |
| --- | --- |
| `waterfall` | A small spray of foam with a splash, for the foot of a waterfall. |
| `smokegen` | A column of grey smoke. |
| `fountsmoke` | White smoke that creeps over the floor. |
| `bubblegen` | Small bubbles, for under water. |
| `sparker` | Sparks from a broken wire. |
| `torchfire`, `torchfirebig` | A flame. Give it a stand from a prop and a light. |
| `firebarrel` | A burning barrel. |
| `firegen` | A jet of flame to the side. It hurts. |
| `fakeflare` | A small yellow star. |
| `coil` | A tall coil with an electric arc. |
| `crategen` | Drops one crate after another, and they pile up. |

**Scenery.** These actors stand around:

| Kind | What it is |
| --- | --- |
| `crate`, `trashcrate`, `emptycrate`, `hardcrate`, `trashbag`, `oil` | Crates, a bag and a metal drum that break. |
| `explocrate`, `explobarrel` | They blow up when shot. |
| `vending`, `vending2`, `vending3` | Bright vending machines. |
| `vent`, `ventrust` | Air ducts. |
| `plant` | Ferns, for a floor of sand or rock. e1m3 has 64 of them. |
| `officechair`, `brainjar`, `statue`, `decocam`, `cadaver`, `smallpalm`, `tallpalm` | A blue chair, a brain in a jar, a large creature, a camera under a mount, a dead body and two palms. |

`post`, `roadblock`, `toilet`, `trashcan`, `standtorch`, `skulltorch`, `ladder` and a few more show nothing in a level made from a plan, so `build` refuses them.

**Climbing.** The player climbs every wall with the texture `ladderwall` by looking up and walking into it, in water too. Paint a strip with `surfaces`.

**Difficulty.** `skill` adds up the difficulties a thing appears on: 1 Visitor, 2 Pushover, 4 Warrior, 8 Dominator, 16 Subjugator, 32 Maxed, 128 Not That Maxed. Default 255, always.

**Saving.** The game has no checkpoint to place. The player saves when he likes, the game keeps his progress at each change to the next level, and whoever falls out of a level returns to the last safe place.

### Change the music with a tag

Suppose your mod has `id = ember` and a file `music/theme.ogg`. To start the map with that track, put `bgm = @music/theme` in its `[map first]` section in `mod.txt`. To switch to it during play, start with a different track and add this entry to `actors` in the plan.

```json
{"kind": "setbgm", "at": [0, 0, -256], "tag": 8, "set": {"wname": "ember__theme"}}
```

Give a switch or trigger `"sends": 8`. The game looks up `mod_id__track` with two underscores and no extension. `nxmap check` warns if `wname` starts with `@music/`.

## Textures

`list_entities`, `show_textures` and the [stock maps](../design/stock-maps.md) show what the game has. `show_textures` finds textures by name, and most are called `tile` and a number. Look for stone or wood on its sheets with `on`, not with `search`.

Sets that fit together, seen in the game:

| Place | Floor | Wall | Ceiling |
| --- | --- | --- | --- |
| Rusty works | `tile157`, `tile187` (stone slabs), `tile137` (dark grating), `tile107`, `tile326` (tread plate) | `tile514` (rusty, riveted), `tile315` (studded metal, for frames) | `tile124`, `tile138`, `tile91` (panels) |
| Old building | `tile153`, `tile135` (stone tiles) | `tile336` (brick), `tile155` (corrugated) | `tile124` |
| Cave or desert | `tile17` (sand) | `tile18` (rock) | `tile18` or the sky |

A PNG of your own is named in the plan without `.png`. Put it into the level's folder, next to `map.mdx4`, or into the mod's `mapskin/` folder when several levels share it. `build_map` of the [agent server](agents.md) copies the ones a plan uses from `mapskin/` into the level. `nxmap check` knows only the level's own folder, so it reports the ones that lie in `mapskin/` alone.

### Where a picture lies

A picture starts at a known place, and [`faces`](#the-plan) moves, turns, stretches or fits it on one side:

- On a floor or a ceiling it starts at multiples of its `scale` along X and Z.
- On a wall it starts at multiples of its `scale` sideways. Upwards it starts at the foot of that wall, which is the floor of its room, or the lower edge of its block. So the picture stands on the floor of the room, however high that floor lies.
- On a door panel, a lamp, a crate and a console it is fitted to the piece, and `scale` and `scales` do not count. Each leaf of a door with two `leaves` shows the whole picture. A sign across both leaves needs two pictures, or a block over the door. In `faces` a crate or a console can still get another `fit`.

For a sign, hang a thin block before the wall and give its front `{"texture": "exitsign", "fit": 1}` in `faces`. `exitsign` has its sign in the top half only, so make the block twice as wide as high and use `"fit": [1, 0.5]`: a picture that is fitted starts at the upper left corner. Or paint a box of one `scale` on the wall with `surfaces`: sideways on multiples of that `scale`, upwards a multiple of it above the floor.

A picture of your own is a PNG with 8 bits a colour, with or without transparency. Make its sides powers of two, such as 256 by 256. The game has no pictures for some places, for example no hospital signs. Then draw a few of your own: one sign that says where the player is does more for a room than another texture.

A block with `nocol` that stands on the floor takes away the floor below it. Let it hang a little above, or use a `fakemover`.

## Props

`texture` and `edge` replace the two default textures. Small parts repeat a texture every 128 units at most.

| Kind | Wide, high, deep | Texture, edge |
| --- | --- | --- |
| `crate` | 96, 96, 96 | `tile305` |
| `barrel` | 64, 96, 64 | `tile320`, `tile332` |
| `table` | 160, 80, 80 | `tile218`, `tile124` |
| `bench` | 160, 48, 48 | `tile104`, `tile124` |
| `shelf` | 160, 208, 48 | `tile104`, `tile124` |
| `couch` | 208, 96, 88 | `tile125`, `tile94` |
| `console` | 128, 112, 56 | `targcomp` |
| `rail` | 256, 96, 12 | `tile218`, `tile124` |
| `pipe` | 256, 40, 40 | `tile325`, `tile94` |
| `beam` | 512, 48, 48 | `tile315` |
| `lamp` | 48, 208, 48 | `lightsquare`, `tile124` |

## What check finds

`nxmap check` ends with code 1 if there is an error. With the game folder it also looks for missing textures. `nxmap build` prints the two warnings that only the plan can show, `unknown-kind` and `solid-outside`, as `problems`. The level is written all the same. A finding about a plan names its row, such as `actors[3]`, under `place`, and the setting that is wrong under `key`.

| Code | Meaning |
| --- | --- |
| `file` | The loader would refuse the file, or it cannot be read. |
| `script-line` | The loader drops this line. |
| `missing-file`, `no-lightmap` | Movers without their meshes. No baked light. |
| `limit` | More surfaces, rows or vis boxes than the game keeps, or too far from the middle. Over 512 vis boxes, the loader leaves them all out. |
| `surface-range`, `uncovered`, `covered-twice` | Triangles without a surface are neither drawn nor solid. |
| `texture` | Neither the game nor the level has this texture. |
| `mover-mesh`, `mover-path`, `link` | A mover without its mesh or path, or with a path that starts somewhere else than the mover stands, so it jumps there when it is used. A link to a row that does not come earlier. |
| `enemy-uncalled`, `enemy-unreached` | No caller, or no way to reach one. Check whether killing the waiting enemy is the only way to get to its caller. |
| `enemy-wall`, `enemy-overlap`, `enemy-close` | No room to appear, a risk of appearing inside the player or a clear view from the call within 200 units. |
| `jump-space`, `jump-overlap`, `jump-nowhere` | A blocked landing, two overlapping nodes or no clear approach found. |
| `tag-unheard`, `exit-locked` | A tag nobody listens to. An exit that nothing unlocks. |
| `setbgm-name` | A `setbgm` actor uses `@music/`. Give it the [game name](#change-the-music-with-a-tag) of the track. |
| `trigger-loose` | A `trig` box that sends no tag. In the game it opens every tagged door and mover near it. |
| `door-low`, `door-narrow` | The player does not fit through the opening. |
| `no-start`, `two-starts`, `start-blocked`, `start-low` | The start is missing, doubled, inside a wall or too low. |
| `no-exit`, `exit-unreachable` | There is no way out, or the player cannot get to it. |
| `hole`, `no-floor` | One can see or fall out of the level. |
| `thing-outside`, `thing-unreachable` | A thing without a floor below it, or a pick-up nobody can get to. |
| `does-nothing` | The game has this kind, but nothing happens: `jumppad`, the box `ladder`, a `boxmover` with neither `link` nor `exarg`, and a `keepdoor` with a `tag`. |
| `unknown-kind` | No level of the game has a thing of this kind and this guide does not name it, so it is most likely a slip of the pen. |
| `solid-outside` | Only for a plan: a solid part that no room touches. The level is solid there already, so nothing of the part is to be seen. |
| `key-missing`, `key-locked`, `exit-behind-lock` | A door without its key, a key behind its own door, and the lock that keeps the player from the exit. |
| `key-unreached` | The check finds no way to the key, or to the generator, even with every door open. |
| `lift-deaf`, `lift-call`, `lift-gone` | A lift that never hears its tag, one that nothing calls, and one that leaves without the player for good. |
| `jump-far` | Something lies beyond a gap wider than the player jumps from a walk, 850. He reaches 1200 from a sprint. |
| `ammo-short` | The guns and ammunition before a fight add up to less than 0.7 of the enemies' health. Finished stock levels have 0.75 and more, all but e3m2 and e4m3, and a median of 1.5. The check puts fights and pickups in the order of their walking distance from the start, so guns that lie farther away than the first enemies do not count for those enemies. |

The check plays the level through: it opens a door only once the player has the key or has set off the tag. Some warnings also appear on the game's own levels, for example `hole` where an opening lies out of the player's sight. No finished stock level has an error.

## Measure

`nxmap measure <level folder>` prints the numbers for one level. `nxmap measure "/path/to/Zortch" numbers.json` reads every level in your copy of the game, writes them all to the file and prints a short table. The file defines each number under `definitions` and gives the spread over the fifteen episode levels under `summary`. With the game folder as a second argument, a single level gets `light.seen` as well: how bright its floor looks on the screen.

`enemies.waiting` counts the waiting enemies within `enemies.count`. The estimate for the first fight and the warning about ammunition allow for the walk to the caller. They cannot predict a player waking a sleeper early.

`route_seconds` is the time for the shortest walk from the start to the exit when every door is open. A detour for a key or a switch is not in it, a force field counts as open, and so does everything that breaks. In a level with switches, compare the time of a walk-through instead. `build_map` also gives `seconds_from_start` for each room of the plan, so the rooms in that order show the way that the number stands for.

## Speed

The writer cuts a level into parts for drawing, one per room and doorway or more, and tells the game which parts touch. The game then draws only what can be seen through them. Nothing has to be planned for it. `"sectors": false` turns it off.

Turn it off when a doorway is black from afar and the room behind it appears only when the player stands in the doorway. The game hides too much where a part with open sky, or an upper room, lies over a room and reaches out over one of its doorways. Look through every doorway from 400 to 900 units away to find out.

Small levels do not need it. Measured on an Intel integrated graphics chip at 1024×768, a level with thirty rooms:

| Triangles | In parts | In one piece |
| --- | --- | --- |
| 42,000 | 0.7 to 1.0 ms per frame | 0.7 to 1.2 ms |
| 113,000 | 0.6 to 0.8 ms | 0.6 to 1.2 ms |

At most places both cost the same. The parts saved about 0.3 ms where the player looks along a row of rooms. A frame may take 16.7 ms at 60 pictures a second, so the number of triangles is hardly ever what makes a level slow. The largest level of the game has 30,804.

The loader takes at most 131,072 triangles, and `build` says so before it bakes the light. Round pillars, arches, trims and props use the most.

## What it cannot make

- Curved ground and smooth round shapes. Pillars and arches are made of straight pieces.
- Overhanging shapes with dents in one piece. A `hull` has no hollows, so put several together.
- New models, monsters or textures. It uses those of the game and the ones your mod brings along.
- Light that moves or flickers. All light is baked, and only an `antilight` box can change it once, from black to lit.
- A way that only a script opens. `build` cannot see it and says that the player cannot finish. Open it with a tag as well, for example by a `timed_trig`.
