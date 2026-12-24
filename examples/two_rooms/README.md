# Two Rooms

Two small levels written from plans, without the map editor.

- `plan.json`: two rooms, a door, stairs, a shotgun and ammunition, three enemies, food and a first-aid kit, and an exit button.
- `parts.json`: one of each other part: a corridor that climbs, a lift, glass, a switch that opens a door, a trigger that opens another, a secret and an exit zone.

The level files are not stored here. Build them in the unpacked download, then copy this folder into the game's `mods/`:

```sh
bin/nxmap build examples/two_rooms/plan.json examples/two_rooms/maps/map_rooms
bin/nxmap build examples/two_rooms/parts.json examples/two_rooms/maps/map_parts
bin/nxmap check examples/two_rooms/maps/map_rooms "/path/to/Zortch"
```

[Make a level](../../docs/sdk/levels.md) describes the plan.
