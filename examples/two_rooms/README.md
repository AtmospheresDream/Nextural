# Two Rooms

Build these two levels from text plans without the map editor.

- `plan.json`: two rooms, a door, stairs, a shotgun and ammunition, three enemies, food and a first-aid kit, and an exit button.
- `parts.json`: a rising corridor, a lift, glass, a switch that opens a door, a trigger that opens another, a secret and an exit zone.

The download contains the plans only. Run these commands there, replacing `/path/to/Zortch` with the game folder.

```sh
bin/nxmap build examples/two_rooms/plan.json examples/two_rooms/maps/map_rooms
bin/nxmap build examples/two_rooms/parts.json examples/two_rooms/maps/map_parts
bin/nxmap check examples/two_rooms/maps/map_rooms "/path/to/Zortch"
```

The last command checks the first map. For the second, replace `map_rooms` with `map_parts`. Copy `examples/two_rooms/` into the game's `mods/` once both maps are ready.

[Make a level](../../docs/sdk/levels.md) describes the plan.
