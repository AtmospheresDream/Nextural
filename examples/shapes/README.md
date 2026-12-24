# Shapes

Two levels that show everything a plan can hold.

- `plan.json`: every shape. A yard under the sky, a hall with a pit and a bridge, a gallery, corridors that climb as a ramp, with an arch or a frame, windows, a bent tunnel, ramps, stairs at an angle, a wall with openings, pillars, trims, every prop and hanging lamps.
- `works.json`: every mechanism, one after the other. Swinging doors with one and two leaves, doors that stay open once opened, green and blue key doors, a force field with its switch and one that a generator feeds, turning wheels, a lift with three stops and a call button, a platform with its button on board, a platform that goes round, a drawbridge, breaking glass, a wall with an explosive barrel, a conveyor, a teleporter, a shaft of air, walls to climb, water, acid, lava, a secret, and an exit that a timer sets off. Six things stand in the first room, one for each difficulty.

The level files are not stored here. Build them in the unpacked download, then copy this folder into the game's `mods/`:

```sh
bin/nxmap build examples/shapes/plan.json examples/shapes/maps/map_shapes
bin/nxmap build examples/shapes/works.json examples/shapes/maps/map_works
```

[Make a level](../../docs/sdk/levels.md) describes the plan.
