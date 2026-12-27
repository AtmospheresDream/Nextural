# Campaigns, episodes and levels

## Model

- A **map** is one level: a folder with the same file set as a game custom map.
- An **episode** is an ordered list of maps that ends with `ending`. This is the game's own unit: the game lists custom episodes and plays their maps in order.
- A **campaign** is a named group of episodes. It is a Nextural unit: the MODS menu shows one entry per campaign with its episodes under it, and saves are kept per campaign.

## Namespacing

Every mod map and episode gets the game-facing name `<mod_id>__<local name>`, for example `ember_station__ember_a`. Mod ids and local names cannot contain `__`, so a namespaced name splits back into exactly one mod and one local name. Names are at most 32 + 2 + 24 = 58 bytes. **(confirm)** the game's map-name buffer holds at least 58 bytes plus a terminator; if not, the local-name cap shrinks.

`ending` is never namespaced. It is the game's end-of-episode marker.

## Registration

The loader builds script text in memory and runs it through the game's own script interpreter, at the point where the game reads its custom episode scripts (hook-points.md `script.custom_episodes_loaded`). It never writes into the game's `custom/` folder. The text passes the same command filter as mod files.

If the startup callback missed discovery or the game did not read the virtual script, the first main-menu frame submits it. Once the interpreter reads it, the menu skips registration. The loader logs the registration source, the result of the New button's level-list lookup, and the map name at successful load completion.

The game's own custom scripts list every episode title first, then the map sequences. The generated text follows the same shape: all `ADDCUSTOMEP` lines for all enabled mods (in load order, then manifest order), then all `ADDMAP` sequences, then the per-map settings. For the example manifest:

```
ADDCUSTOMEP "Ember Station 1" "ember_station__ember_a"
ADDMAP ember_station__ember_a
ADDMAP ember_station__ember_b
ADDMAP ember_station__ember_boss
ADDMAP ending
SETMAPBGM ember_station__ember_a "zortch63"
SETMAPSKY ember_station__ember_a "canyon" plane
SETMAPSUN ember_station__ember_a 350.0 400.0 -33.0 1.0
SETMAPBGM ember_station__ember_boss "ember_station__ember_boss"
```

- The episode's first map in `ADDCUSTOMEP` equals its first `ADDMAP`.
- Numbers are written back in a fixed format (`%.4f`), never copied from the manifest text.
- `@music/<name>` becomes the namespaced music name; `@sky/<name>` the namespaced sky name (vfs.md).
- Map files resolve through the VFS: the game asks for `custom/map_<namespaced name>/...`, and the VFS serves the mod's `dir`.

Mod episodes also appear in the game's own custom-episode list, because they are registered the same way. Starting one from there counts as starting its campaign.

## Active campaign

The active campaign is decided at every map load:

- If the map's name is namespaced and the map belongs to an episode of campaign C of mod M, the active campaign is `M:C`.
- Otherwise (a base-game map, or `ending`) there is no active campaign. `ending` keeps the campaign of the map before it, so the end screen still counts as part of the campaign.

The active campaign drives:

- which `scope = campaign` mods receive Luau events and apply gameplay data;
- the first VFS layer (the active campaign's mod wins asset conflicts);
- where saves go (saves-and-menu.md);
- `last_campaign` in `active.txt`.

## Level order and branching

- Level order is the episode's `maps` list. The game advances through it on its own.
- A script can change the next map with `world.set_next_map(name)`. `name` is a local map name of the calling mod (the loader adds the namespace) or `ending`. The choice is stored and applied when the current map ends, through the game's next-map decision (hook-points.md `map.choose_next`). It is cleared at every map load.
- Only the mod that owns the active campaign can set the next map. A call from any other mod returns `false`.
- **(confirm)** how the game picks the next map and how `skiprow` behaves, before branching ships. Until then `world.set_next_map` returns `false`.

## Endless campaigns

A campaign with `endless = 1` has an episode whose first map is its entrance. The entrance is registered like any map and has no files. When the game begins to load it, the loader replaces the name with `<mod_id>__<seed>_<number>`: a seed of exactly eight lowercase hex digits from the system's random source, and the number 1. A name of this form belongs to the mod's endless campaign wherever the loader asks for the owner of a map: saves, scripts, next map and two players. A number has no leading zero and lies between 1 and 999,999. Any other form is an unknown map.

The files of `custom/map_<name>/` come from the generator that is linked into the loader, a pure function of seed and number, and pass the content checks of every mod file. The floor is made when the map begins to load, and the last two are kept. A mod's hash does not cover the generator, so a release that changes the floors must raise the version of every mod that ships with it and uses them.

### How a floor is made

The generator is `rust/nxmap/src/endless`. It draws every decision from one stream of random numbers that starts from the seed, the number and the attempt, so the same seed and number give the same rooms, things and events on every computer with the same version of Nextural. Only the rounding in the light picture and in texture places can differ between a loader for Windows and the 64-bit build that the tests use. Its decisions use whole numbers. Floats go into light, texture places and the angle at the start, which is rounded to steps of 15 degrees. The steps, in their order:

| File | What it does |
| --- | --- |
| `theme.rs` | Picks one of twelve places: skins, sky, music, lamp colours, what stands on the walls and on the roofs. A place lasts one or two floors and never follows itself |
| `layout.rs` | Sets the rooms and the ways between them. A floor is a chain, a chain with its arena near the start, a chain that goes down, or a hall with several ways out of it. Every fifth floor has a boss |
| `halls.rs` | Gives each corridor a look of its own from the list of the place: niches, a terrace under open sky, a window on a view, a skylight, water beside the path, light in the floor and others. What the walker faces at a bend stands in a lit niche. A window into the next room where one lies close |
| `outside.rs` | Builds what lies outside the rooms under open sky |
| `rooms.rs` | Builds the inside of each room from a list of recipes, the ones first that this floor has not used yet |
| `dress.rs` | Skins, lamps, furniture, landmarks and what stands on the horizon |
| `fights.rs`, `prizes.rs` | Enemies, waves, weapons, ammunition and health, counted against each other |
| `events.rs` | Small things that happen between the fights |

A finished floor goes through the same checks as a map that somebody drew, and through a walk from the start to the exit. A floor that fails is thrown away, and the next attempt gets another stream. After twelve failed attempts the floor cannot be made. `cargo test --release --test endless many_floors -- --ignored --nocapture` in `rust/nxmap` checks many floors at once and prints how often that happened, how long the way is and how many triangles there are. `SEEDS`, `FLOORS` and `THREADS` set how many, and `FIRST` the number of the first seed, so that several runs can share the work.

The number of the place is in the position of every `ambient` thing: its X is 1 to 12 more than a multiple of 32. The script of `examples/bottomless` reads it there and names the place in its message, and a test compares its list with `theme.rs`.

## Base-game episodes

Base-game episodes are untouched. A mod can still change a base map by overriding its files under `assets/data/...`; the menu flags such a mod "Replaces a map of the game".

## Limits

One episode has at most 64 levels, not counting `ending`. One mod has at most 64 campaigns, 256 episodes and 1,024 maps; `nextural-check` and the loader refuse a manifest with more. The last three numbers also count across all enabled mods. Over the limit, the later mods' campaigns are not registered and the menu says why. During parsing, each manifest has a 2,000-line budget for all sections and a cap of 1,024 explicit and implicit maps combined.
