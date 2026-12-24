# Learn from the stock maps

The game's own levels are the best teachers. Here is how to look at them, how to name a place, and what you may take.

## Which map for what

| You want to build | Look at | Why it is the good example |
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
| What to avoid | [the rejected levels](mistakes.md) | The same game without the care |

## Name a place

**Say the map, the position and the direction**, for example `e1m2`, `1400 0 0`, looking `90`. An angle of `0` looks along −Z, `90` along −X, `180` along +Z. [The places](places.md) are written this way, and every tool below understands it.

## Look one up

**Through the server.** An agent asks `nextural-mcp`. It reads the player's own copy and gives back measurements and names, never the files. The game does not have to run:

- `list_stock_maps` lists the levels with their sizes.
- `describe_map` with `{"map": "e1m2"}` describes one level: size, start, ways out, everything placed, triggers and textures.
- `describe_map` with `{"map": "e1m2", "at": [1400, 0, 0], "radius": 1024}` describes one place: floor and ceiling, the distance to the walls in eight directions, the light, the textures and the things around it.

**With `nxmap`.** `nxmap list` finds the levels in your copy, `nxmap read` lists what is in one, and `nxmap measure` prints its numbers.

**In the game.** Open the console and type `gomap e2m2`. Walk there and stand still. Ask three things: where do I look first, where can I go, and what would I miss if it were gone?

**Measure, then change one thing.** Copying a size teaches you more than copying a look. Build the box at the stock size, stand in it, and only then make it yours.

## What you may copy

**Study and measure as much as you like. Take no files.** A released mod carries no geometry, picture, sound or map file from the game, and no screenshot of one in its folder either.

| Allowed | Not allowed |
| --- | --- |
| Sizes, distances, counts, brightness | A stock mesh, or a part of one |
| The idea of a place: a ring around a hall | A stock map with a few things moved |
| The name of a stock texture, sound or enemy, which the player's own copy provides | The texture or sound file itself |
| Your own drawing of a floor plan | A floor plan traced from the map file |

`nxmap check` with the game folder tells you which textures neither the game nor your mod has. Use that instead of copying a file to be safe.
