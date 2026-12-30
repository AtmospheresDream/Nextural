# Build Outposts

Each file here is the plan of one level. [Make a level](../../../docs/sdk/levels.md) describes the format.

All 37 pictures in `../mapskin` were drawn for Outposts. Five cover lamps, glass, slime and foam. The other 32 are walls and signs for Red Ward. Run both commands to build the levels and pack the archive.

```sh
make tools nxmap
tools/pack-outposts "/path/to/Zortch"
```

The packer writes `build/nextural-1.1.0-beta.11-outposts.zip`. It stops if a level has an error or a file matches a game file, inside or outside the game's archives. It skips the comparison for files up to 36 bytes because every level without moving parts has the same empty path file (a header with no entries).
