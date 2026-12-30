# Five lighting checks

This plan is for tests and guide pictures. Use the night sky. Each room opens onto the next at the back. Stand at the coordinates below and face north, looking level. For the game, use the X and Z values in the start point with Y zero. For Quarry use the drive command shown.

| Room | Camera | Look for on High |
| --- | --- | --- |
| Neon corridor | `eye 0 141 424 0 0` | Pink and cyan signs, red exit light between them |
| Moonlit hall | `eye 1536 141 544 0 0` | Two blue pools, skylight bars in the floor |
| Polished metal | `eye 3148 141 548 0 0` | Amber and blue panels and the little monitor |
| Pool | `eye 4608 141 438 0 0` | Two white strips on the water |
| Lava pit | `eye 6144 141 416 0 0` | Red streaks on the bridge |

Make four builds of the same plan with `lighting` set to `off`, `old`, `normal` and `high`. Match the MODS lighting choice to the build. Give the game three seconds for the opening fade and wait for the full bake in Quarry. Compare the central portion of the two views at the same scale.

For a separate check of the player setting, keep the High build and change only the MODS choice. The pools and shadows stay baked. The reflections become softer on Normal and disappear on Old style and Off.

The two sections of the neon corridor have the same wet finish. Walk between the lights and look back. Look for the pink and cyan strips under the dark backs, then step sideways. On High the front of the left lamp should have a bright centre and the right one a pink ring. Try the metal room at X 2960 and 3328. The amber and blue patches should stay below their lamps.

## Stores

Open [the store room](store/plan.json) and look from `eye 0 141 384 0 5`. Drag Ember away from the crates and watch the floor. In Play, walk into the ball or use it to pick it up. The blue lamp stays baked. The orange light moves. Try `light.set("Ember", 0)` to leave just the blue light.
