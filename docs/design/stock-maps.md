# Learn from the stock maps

## Which map for what

| You want to build | Look at | What to look for |
| --- | --- | --- |
| A plain room | [the gym](places.md#gym) in e1m2 | One box, one door, one ball |
| An arena | [the arena](places.md#arena) in e2m2 | The whole level is one fight |
| A hub with keys and switches | [the switch hall](places.md#switch-hall) in e3m2 | Everything leads back to the middle |
| A corridor | [the ring](places.md#ring) in e3m2 | Steps, side lights and a view ahead |
| A long tunnel | [the hoop tunnel](places.md#hoop-tunnel) in e5m1 | Lamps show how long it is |
| A start | [the wreck](places.md#wreck) in e5m2 | Two guns, ammunition, no enemy |
| A first view | [the barrel yard](places.md#barrel-yard) in e4m1 | A gate frames the level |
| An outdoor place | [the lagoon](places.md#lagoon) in e1m3 | Two colours, one landmark |
| A building in a landscape | [the diner](places.md#diner) in e1m2 | It glows, and you can look in |
| A dangerous floor | [the slime hall](places.md#slime-hall) in e2m3 | The danger is the brightest thing in the room |
| A dark place | [the torch hall](places.md#torch-hall) in e4m2 | Dark, but the enemies come into the light |
| A large hall with cover | [the machine hall](places.md#machine-hall) in e5m1 | Crates cut it into short views |
| A key | [the key with a trap](places.md#trap-key) in e4m2 | Taking it starts the fight |
| A key you see first | [the key behind the field](places.md#field-key) in e1m1 | In sight, but out of reach |
| An exit | [the exit](places.md#exit) in e3m2 | A marked hatch, seen from the hall |
| What to avoid | [the rejected levels](mistakes.md) | How lighting and layout can hide the route |

## Name a place

**Record the map, position and direction.** For example, use `e1m2`, `1400 0 0`, looking `90`. An angle of `0` looks along −Z, `90` along −X, `180` along +Z. [The places](places.md) use this format. `describe_map` takes the position and checks eight directions itself.

## Look one up

**Through the server.** Agents can ask `nextural-mcp` while the game is closed. These calls return measurements and names from the player's copy. Game files stay on the computer.

- `list_stock_maps` lists the levels with their sizes.
- `describe_map` with `{"map": "e1m2"}` reports the size, start and exits. It counts placements by type and lists up to `80` triggers and areas. It shows up to `30` textures.
- `describe_map` with `{"map": "e1m2", "at": [1400, 0, 0], "radius": 1024}` checks the floor and ceiling. It looks for walls in eight directions and reports floor light, nearby textures and objects.

**With `nxmap`.** Run `nxmap list <game folder>` for level names and paths. Use a returned path in `nxmap read <level folder>` for contents or `nxmap measure <level folder>` for measurements.

**In the game.** Open the console and type `gomap e2m2`. Walk there and stand still. Where do you look first? Where can you go? What would you miss if it were gone?

**Measure, then change one thing.** Copying a size teaches you more than copying a look. Build the box at the stock size, stand in it, and only then make it yours.

## What you may copy

**Study and measure as much as you like. Take no files.** A released mod carries no geometry, picture, sound or map file from the game, and no screenshot of one in its folder either.

| Allowed | Not allowed |
| --- | --- |
| Sizes, distances, counts, brightness | A stock mesh, or a part of one |
| A layout idea such as a ring around a hall | A stock map with a few things moved |
| The name of a stock texture, sound or enemy, which the player's own copy provides | The texture or sound file itself |
| Your own drawing of a floor plan | A floor plan traced from the map file |

Run `nxmap check <level folder> <game folder>` to find missing textures. It looks in the game and for PNG files in the level folder. Leave stock files where they are.
