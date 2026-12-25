# Build Outposts

Each file here is the plan of one level. [Make a level](../../../docs/sdk/levels.md) describes the format.

The repository holds text only, so the 37 pictures of the mod are not here. Five are lamps, glass, slime and foam, the other 32 are the walls and signs of Red Ward. All were drawn for this mod. Take them from the folder `mapskin` of the released archive, then build the levels and the archive with one command:

```sh
make tools nxmap
tools/pack-outposts "/path/to/unpacked/outposts/mapskin" "/path/to/Zortch"
```

It writes `build/nextural-1.1.0-beta.2-outposts.zip`. It stops if a level has an error, or if a file has the same content as a file of the game, inside its archives or beside them. Files of up to 36 bytes are left out of that comparison: a level where nothing moves has a path file with a header and no entry, and that is the same in every such level.
