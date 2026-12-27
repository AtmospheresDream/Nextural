# The numbers

Use the second column to size a level. `nxmap guide` fills it in and updates links on the rule pages. To refresh both, run these commands from the repository root.

```sh
make nxmap
build/tools/nxmap guide "/path/to/Zortch" docs/design
```

The last column shows how `nxmap guide` gets each value. Run `nxmap measure "/path/to/Zortch" numbers.json` for the raw measurements and their `definitions`.

These are the numbers of the game without mods. If your mod changes a weapon, a pick-up or how fast the player moves with [gameplay data](../sdk/gamedata.md), work out the lines that depend on it again.

- `summary` runs over the fifteen episode levels, e1m1 to e5m3. Each level gives one number, often a middle value such as the width of its middle door. The last statistic selects the middle value (`median`), the lower or upper tenth (`p10` or `p90`), or the maximum (`most`).
- A **room** needs at least 64 connected open floor cells, each 32 units square. Steps between cells can rise or fall by up to 96 units. Pillars can narrow the measured room. A corridor is at most 512 wide and at least twice as long as wide. It needs at least 8 cells, at least half with walls on both sides at eye height.
- `player` gives game values. `guide` adds enemy `health`, `pickup` values and `limits`. It sums the fifteen levels in `totals` and indexes `maps` by name without `map_`.
- `as grid` rounds to the nearest multiple of 16. `as side` takes the square root of an area before rounding to that grid. `as percent` turns a share into a percentage.
- Lengths are in units. The player walks with his eyes at the height below.

Copy a row and give it a new name, anchor and source. Leave a placeholder in the second column. Link to it from a rule, as in `[0](numbers.md#door-width)`. Run `guide` to replace both placeholders. Never edit generated values by hand.

## The player

| Name | Number | What it is | Measured as |
| --- | --- | --- | --- |
| <a id="player-width"></a>player-width | 64 | Width of the player | `player.width` |
| <a id="player-height"></a>player-height | 160 | Height of the player | `player.height` |
| <a id="player-crouched"></a>player-crouched | 96 | Height of the player when he crouches | `player.height_crouched` |
| <a id="eye"></a>eye | 141 | Height of his eyes above the floor | `player.eye` |
| <a id="step"></a>step | 96 | Highest step he walks up | `player.step` |
| <a id="jump-height"></a>jump-height | 145 | Highest ledge he can jump onto | `player.jump_height` |
| <a id="jump-length"></a>jump-length | 850 | Longest gap he jumps at walking speed | `player.jump_length` |
| <a id="jump-sprint"></a>jump-sprint | 1200 | Longest gap he jumps when he sprints | `player.jump_length_sprinting` |
| <a id="walk-speed"></a>walk-speed | 897 | Walking speed in units a second | `player.walk_speed` |
| <a id="sprint-speed"></a>sprint-speed | 1615 | Sprinting speed in units a second | `player.sprint_speed` |
| <a id="use-reach"></a>use-reach | 180 | Reach of the use key | `player.use_reach` |
| <a id="player-health"></a>player-health | 200 | Full health | `player.health` |

## Doors, corridors and stairs

| Name | Number | What it is | Measured as |
| --- | --- | --- | --- |
| <a id="door-width"></a>door-width | 256 | Width of a door | `summary.doors.width.median.median as grid` |
| <a id="door-narrow"></a>door-narrow | 192 | Width of the narrow doors, a level's narrowest tenth | `summary.doors.width.p10.median as grid` |
| <a id="door-wide"></a>door-wide | 512 | Width of the wide doors, a level's widest tenth | `summary.doors.width.p90.median as grid` |
| <a id="door-height"></a>door-height | 256 | Height of a door | `summary.doors.height.median.median as grid` |
| <a id="door-thickness"></a>door-thickness | 32 | Thickness of a door | `summary.doors.thickness.median.median as grid` |
| <a id="door-seconds"></a>door-seconds | 0.42 | Seconds a door takes to open | `summary.doors.seconds.median.median` |
| <a id="door-people"></a>door-people | 4 | Player widths across a door | `summary.doors.width.median.median / player.width` |
| <a id="corridor-width"></a>corridor-width | 256 | Distance between the walls of a corridor | `summary.corridors.width.median.median as grid` |
| <a id="corridor-wide"></a>corridor-wide | 512 | The same for the wide corridors, a level's widest tenth | `summary.corridors.width.p90.median as grid` |
| <a id="corridor-height"></a>corridor-height | 480 | Headroom in a corridor | `summary.corridors.height.median.median as grid` |
| <a id="corridor-length"></a>corridor-length | 736 | Length of a corridor | `summary.corridors.length.median.median as grid` |
| <a id="stair-rise"></a>stair-rise | 30 | Rise of one stair | `summary.stairs.rise.median.median` |
| <a id="stair-run"></a>stair-run | 64 | Depth of one stair | `summary.stairs.run.median.median` |
| <a id="stair-width"></a>stair-width | 384 | Width of a flight of stairs | `summary.stairs.width.median.median as grid` |
| <a id="stair-steps"></a>stair-steps | 12 | Steps in a flight | `summary.stairs.steps.median.median` |
| <a id="ledge"></a>ledge | 128 | Height of a ledge that needs a jump | `summary.jumps.ledge.median.median` |
| <a id="gap"></a>gap | 128 | Width of a gap in the floor | `summary.jumps.gap.median.median` |
| <a id="gap-wide"></a>gap-wide | 576 | Width of the wide gaps, a level's widest tenth | `summary.jumps.gap.p90.median` |

## Rooms

| Name | Number | What it is | Measured as |
| --- | --- | --- | --- |
| <a id="room-short"></a>room-short | 480 | Shorter side of the open floor in any room | `summary.rooms.short_side.median.median as grid` |
| <a id="room-long"></a>room-long | 768 | Longer side of the open floor in any room | `summary.rooms.long_side.median.median as grid` |
| <a id="fight-short"></a>fight-short | 1024 | Shorter side of the open floor in a room with enemies | `summary.enemies.fights.short_side.median.median as grid` |
| <a id="fight-long"></a>fight-long | 1568 | Longer side of the open floor in a room with enemies | `summary.enemies.fights.long_side.median.median as grid` |
| <a id="fight-long-large"></a>fight-long-large | 5632 | Longer side of the large ones, a level's largest tenth | `summary.enemies.fights.long_side.p90.median as grid` |
| <a id="fight-height"></a>fight-height | 976 | Headroom in a room with enemies | `summary.enemies.fights.height.median.median as grid` |
| <a id="fight-height-low"></a>fight-height-low | 464 | Headroom in the low ones, a level's lowest tenth | `summary.enemies.fights.height.p10.median as grid` |
| <a id="fight-seconds"></a>fight-seconds | 0.97 | Seconds to sprint the longer side of a room with enemies | `summary.enemies.fights.long_side.median.median / player.sprint_speed` |
| <a id="fight-ways"></a>fight-ways | 2 | Ways out of a room with enemies | `summary.enemies.fights.ways.median.median` |
| <a id="fight-ways-large"></a>fight-ways-large | 10 | Ways out of the rooms with the most, a level's top tenth | `summary.enemies.fights.ways.p90.median` |

## Enemies

| Name | Number | What it is | Measured as |
| --- | --- | --- | --- |
| <a id="enemies"></a>enemies | 145 | Enemies in a level, all difficulties together | `summary.enemies.count.median` |
| <a id="enemies-few"></a>enemies-few | 45 | The same in the emptiest levels | `summary.enemies.count.p10` |
| <a id="enemies-many"></a>enemies-many | 202 | The same in the fullest levels | `summary.enemies.count.p90` |
| <a id="room-enemies"></a>room-enemies | 2 | Enemies in a room that has any | `summary.enemies.per_room.median.median` |
| <a id="room-enemies-large"></a>room-enemies-large | 11 | Enemies in the fullest rooms, a level's top tenth | `summary.enemies.per_room.p90.median` |
| <a id="room-health"></a>room-health | 670 | Enemy health in a room that has any | `summary.enemies.fights.health.median.median` |
| <a id="room-health-large"></a>room-health-large | 6000 | Enemy health in the rooms with the most enemy health, a level's top tenth | `summary.enemies.fights.health.p90.median` |
| <a id="enemy-area"></a>enemy-area | 484,011 | Floor for each enemy in such a room, in square units | `summary.enemies.fights.area_each.median.median` |
| <a id="enemy-side"></a>enemy-side | 688 | Side of a square with that floor | `summary.enemies.fights.area_each.median.median as side` |
| <a id="first-enemy"></a>first-enemy | 3.6 | Seconds of walking from the start to the nearest enemy | `summary.enemies.first_seconds.median` |
| <a id="on-visitor"></a>on-visitor | 43% | Share of a level's enemies on Visitor | `summary.enemies.share_on.visitor.median as percent` |
| <a id="on-pushover"></a>on-pushover | 56% | The same on Pushover | `summary.enemies.share_on.pushover.median as percent` |
| <a id="on-warrior"></a>on-warrior | 64% | The same on Warrior | `summary.enemies.share_on.warrior.median as percent` |
| <a id="on-dominator"></a>on-dominator | 76% | The same on Dominator | `summary.enemies.share_on.dominator.median as percent` |
| <a id="on-subjugator"></a>on-subjugator | 88% | The same on Subjugator | `summary.enemies.share_on.subjugator.median as percent` |
| <a id="e2m2-pushover"></a>e2m2-pushover | 18% | The same in e2m2 alone, on Pushover | `maps.e2m2.enemies.share_on.pushover as percent` |
| <a id="hollow"></a>hollow | 60 | Health of a hollow | `health.hollow` |
| <a id="brute"></a>brute | 170 | Health of a brute | `health.brute` |
| <a id="jumpbrute"></a>jumpbrute | 250 | Health of a jumping brute | `health.jumpbrute` |
| <a id="minibloop"></a>minibloop | 490 | Health of a mini bloop | `health.minibloop` |
| <a id="bloop"></a>bloop | 1100 | Health of a bloop | `health.bloop` |
| <a id="floater"></a>floater | 2300 | Health of a floater | `health.floater` |
| <a id="undead"></a>undead | 300 | Health of an abomination | `health.undead` |
| <a id="brainsucker"></a>brainsucker | 2900 | Health of a brainsucker | `health.brainsucker` |

## Pick-ups

| Name | Number | What it is | Measured as |
| --- | --- | --- | --- |
| <a id="pickups"></a>pickups | 85 | Pick-ups in a level | `summary.supplies.pickups.median` |
| <a id="first-gun"></a>first-gun | 2 | Seconds of walking from the start to the nearest gun | `summary.supplies.first_gun_seconds.median` |
| <a id="pickups-guarded"></a>pickups-guarded | 31% | Share of the pick-ups that lie in a room with enemies | `summary.supplies.in_rooms_with_enemies.median as percent` |
| <a id="ammo-ratio"></a>ammo-ratio | 1.5 | Damage in the ammunition of a level for each point of enemy health | `summary.supplies.ammunition_per_enemy_health.median` |
| <a id="ammo-ratio-low"></a>ammo-ratio-low | 1.2 | The same in the leanest levels | `summary.supplies.ammunition_per_enemy_health.p10` |
| <a id="health-ratio"></a>health-ratio | 5 | Health to pick up for each hundred points of enemy health | `summary.supplies.health_per_100_enemy_health.median` |
| <a id="health-ratio-low"></a>health-ratio-low | 1.7 | The same in the leanest levels | `summary.supplies.health_per_100_enemy_health.p10` |
| <a id="shell-box"></a>shell-box | 2340 | Damage that one box of shells does when every pellet hits | `pickup.ammo_shell` |
| <a id="first-aid"></a>first-aid | 100 | Health in a first-aid kit | `pickup.item_healthkit` |
| <a id="soda"></a>soda | 20 | Health in a can of soda | `pickup.food_soda` |
| <a id="armour"></a>armour | 600 | Armour in a level | `summary.supplies.armour.median` |
| <a id="secrets"></a>secrets | 7 | Secrets in a level | `summary.counts.secrets.median` |
| <a id="secret-pickups"></a>secret-pickups | 9 | Pick-ups in or beside the secrets of a level | `summary.secrets.pickups.median` |
| <a id="keys"></a>keys | 1 | Keys in a level | `summary.counts.keys.median` |
| <a id="keys-most"></a>keys-most | 3 | Keys in the levels with the most | `summary.counts.keys.most` |

## Light and textures

| Name | Number | What it is | Measured as |
| --- | --- | --- | --- |
| <a id="floor-light"></a>floor-light | 0.64 | Brightness of the floor, 0 to 1 | `summary.light.floors.median.median` |
| <a id="floor-dark"></a>floor-dark | 0.24 | Brightness of a level's darkest tenth of the floor | `summary.light.floors.p10.median` |
| <a id="floor-bright"></a>floor-bright | 0.97 | Brightness of its brightest tenth | `summary.light.floors.p90.median` |
| <a id="seen-light"></a>seen-light | 0.1 | Estimated floor brightness after texturing, 0 to 1 | `summary.light.seen.median.median` |
| <a id="seen-dark"></a>seen-dark | 0.05 | The same in the darkest levels | `summary.light.seen.median.p10` |
| <a id="seen-bright"></a>seen-bright | 0.14 | The same in the brightest levels | `summary.light.seen.median.p90` |
| <a id="fight-light"></a>fight-light | 0.7 | Brightness of the floor in a room with enemies | `summary.enemies.fights.light.median.median` |
| <a id="fight-dark"></a>fight-dark | 0.31 | The same in the dark ones, a level's darkest tenth | `summary.enemies.fights.light.p10.median` |
| <a id="room-dark"></a>room-dark | 0.2 | Brightness of the darkest tenth of all rooms | `summary.light.rooms.p10.median` |
| <a id="room-bright"></a>room-bright | 0.94 | Brightness of the brightest tenth of all rooms | `summary.light.rooms.p90.median` |
| <a id="lights"></a>lights | 153 | Lights in a level | `summary.counts.lights.median` |
| <a id="texture-repeat"></a>texture-repeat | 512 | Units that one repeat of a texture covers | `summary.textures.units_per_repeat.median.median` |
| <a id="texture-fine"></a>texture-fine | 128 | The same for small detail, the finest tenth | `summary.textures.units_per_repeat.p10.median` |
| <a id="textures"></a>textures | 78 | Different textures in a level | `summary.textures.count.median` |

## Movers and triggers

| Name | Number | What it is | Measured as |
| --- | --- | --- | --- |
| <a id="movers"></a>movers | 33 | Moving parts and glass in a level | `summary.counts.movers.median` |
| <a id="lift-speed"></a>lift-speed | 262 | Speed of a lift in units a second | `summary.lifts.speed.median.median` |
| <a id="lift-side"></a>lift-side | 384 | Shorter side of a lift | `summary.lifts.side.median.median as grid` |
| <a id="lifts"></a>lifts | 2 | Lifts in a level | `summary.lifts.count.median` |
| <a id="triggers"></a>triggers | 6 | Triggers in a level | `summary.counts.triggers.median` |
| <a id="triggers-many"></a>triggers-many | 11 | Triggers in the levels with many | `summary.counts.triggers.p90` |
| <a id="all-glass"></a>all-glass | 190 | Breakable panes in the fifteen levels | `totals.movers.glass` |
| <a id="all-opened"></a>all-opened | 89 | Movers that a tag starts | `totals.movers.destpathvator_trig` |
| <a id="all-energydoor"></a>all-energydoor | 65 | Force fields | `totals.movers.energydoor` |
| <a id="all-swingdoor"></a>all-swingdoor | 54 | Swinging doors | `totals.movers.swingdoor` |
| <a id="all-closedoor"></a>all-closedoor | 48 | Doors that open by themselves | `totals.movers.closedoor` |
| <a id="all-usedoor"></a>all-usedoor | 13 | Doors that open with the use key | `totals.movers.usedoor` |
| <a id="all-trig"></a>all-trig | 88 | Triggers that fire once | `totals.zones.trig` |
| <a id="all-trig-multi"></a>all-trig-multi | 14 | Triggers that fire each time | `totals.zones.trig_multi` |

## Size of a level

| Name | Number | What it is | Measured as |
| --- | --- | --- | --- |
| <a id="route"></a>route | 22 | Shortest way from the start to the exit, in seconds of walking | `summary.walk.route_seconds.median` |
| <a id="route-long"></a>route-long | 40 | The same in the longest levels | `summary.walk.route_seconds.p90` |
| <a id="triangles"></a>triangles | 19,510 | Triangles in a level | `summary.counts.triangles.median` |
| <a id="triangles-most"></a>triangles-most | 30,804 | Triangles in the level with the most | `summary.counts.triangles.most` |
| <a id="surfaces"></a>surfaces | 576 | Surfaces in a level | `summary.counts.surfaces.median` |
| <a id="surfaces-most"></a>surfaces-most | 847 | Surfaces in the level with the most | `summary.counts.surfaces.most` |
| <a id="rows"></a>rows | 823 | Rows of the level's list: things, lights, movers, zones | `summary.counts.rows.median` |
| <a id="rows-most"></a>rows-most | 1278 | Rows in the level with the most | `summary.counts.rows.most` |
| <a id="vis"></a>vis | 154 | Vis boxes in a level | `summary.counts.vis_boxes.median` |

## The rejected levels

`rejected` counts map names containing `cut`. The stock set includes cut0 to cut16, cutmap1 and hangarcut.

| Name | Number | What it is | Measured as |
| --- | --- | --- | --- |
| <a id="rejected"></a>rejected | 19 | Rejected levels in the game | `rejected.levels` |
| <a id="rejected-no-light"></a>rejected-no-light | 7 | Levels with every sampled floor at full brightness | `rejected.no_light` |
| <a id="rejected-no-gun"></a>rejected-no-gun | 9 | Levels with no reachable gun in the walk test | `rejected.no_gun` |
| <a id="rejected-one-setting"></a>rejected-one-setting | 15 | Levels with every enemy on Pushover | `rejected.one_setting` |
| <a id="rejected-no-secret"></a>rejected-no-secret | 17 | Those without a secret | `rejected.no_secret` |
| <a id="cut8-enemies"></a>cut8-enemies | 39 | Enemies in cut8 | `maps.cut8.enemies.count` |
| <a id="cut8-ammo"></a>cut8-ammo | 0 | Damage in the ammunition of cut8 | `maps.cut8.supplies.ammunition_damage` |
| <a id="cut2-ammo"></a>cut2-ammo | 0.26 | The same in cut2, for each point of enemy health | `maps.cut2.supplies.ammunition_per_enemy_health` |

## Limits

| Name | Number | What it is | Measured as |
| --- | --- | --- | --- |
| <a id="limit-triangles"></a>limit-triangles | 131,072 | Triangles the loader accepts in a level mesh | `limits.triangles` |
| <a id="limit-surfaces"></a>limit-surfaces | 8191 | Surfaces the game keeps | `limits.surfaces` |
| <a id="limit-rows"></a>limit-rows | 4095 | Rows the game keeps | `limits.rows` |
| <a id="limit-vis"></a>limit-vis | 2047 | Game limit for vis boxes. The loader drops all above 512 | `limits.vis_boxes` |
| <a id="limit-distance"></a>limit-distance | 32,000 | Farthest a level may reach from the middle, on each axis | `limits.coordinate` |

## Checked by eye

These checks compare the tool with pictures from the game. The vertical field of view is 60 degrees. Use distance and pixel height to estimate a length.

| Number | Where | Seen in the picture |
| --- | --- | --- |
| Door, [256](#door-width) wide and [256](#door-height) high | [The plain door](places.md#plain-door) | 258 wide, 262 high |
| Eye height, [141](#eye) | The same picture | 144 |
| Corridor, [256](#corridor-width) wide | [The plain corridor](places.md#plain-corridor) | 257 |
| Wide corridor, [512](#corridor-wide) | [The long corridor](places.md#long-corridor) | 516 |
| Stairs, [64](#stair-run) deep and [384](#stair-width) wide | [The plain stairs](places.md#plain-stairs) | 69 deep, 393 wide |
| Rise of a stair, [30](#stair-rise) | The same stairs, which measure 32 | 34 |
| Steps of the same stairs, which measure 16 | The same picture | 15 |
| Room size and headroom | [The gym](places.md#gym) | 3180 wide, 1033 high |
| Light of two neighbours | [The dark room](places.md#dark-room) and [the bright room](places.md#bright-room) | Dark blue, then bright orange |
| Enemies at the start: none, and two guns | [The wreck](places.md#wreck) | None, and two guns |
| Things in a secret: two | [The roof of the diner](places.md#diner-roof) | A first-aid kit and a flame thrower |
| Switches in one set: four | [The switch hall](places.md#switch-hall) | One lit panel on each of four balconies |
| No light at the exit | [The black exit](places.md#black-exit) | Black |

The tool counts the ground under water and lava as floor, so the largest rooms of cut3 and cut7 are a lake and a lava field. Look at a place before you believe its row.
