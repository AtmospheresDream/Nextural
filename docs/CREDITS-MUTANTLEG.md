# Parts by Mutantleg

Mutantleg made Zortch and its editor. These parts of Nextural follow his source, used with his permission.

| His file | Ours | What it does |
| --- | --- | --- |
| `zlightmap/main.cpp`, `main_drawtri.h` | `rust/nxmap/src/zlight.rs` | Light of a map: which lamps reach a face, how they fade, the shadows, the order of the faces and where the light is taken |
| `zlightmap/xRaw.cpp` | `rust/nxmap/src/zlight.rs` | Fills the gaps in the light picture and smooths it |
| `zlightmap/xLight.h` | `rust/nxmap/src/zlight.rs` | The kinds of lamp |
| `lightmap_old/xDrawLmap_thread.h`, `lightmap_old/xBleedTool.h`, his light program before zlightmap | `rust/nxmap/src/zlight.rs`, the rules called `MAPS` | What a map gets where the two programs differ: a hit less than 48 units from a face is no shadow, the way is followed from the lamp to 5 units above the face, two rounds of smoothing, no point darker than 1, and `ambient` as the least light. We took these rules from written notes about the two files, not from their code |

The code is written anew in Rust. What map authors set is in [levels.md](sdk/levels.md#three-kinds-of-light).

So the light of a map follows zlightmap in how it is worked out, and the older program in the rules above. The light differs from zlightmap in these points:

- The place of a point of light on a face is worked out in double precision, and a lamp is left out only if the box around a face is out of its reach. zlightmap loses lamps on long thin triangles, and our maps have many of those.
- A hit less than 48 units in front of a face is no shadow, if the lamp sees the place 48 units above that face. This fits the maps of the game better. The second half of the rule is ours. It keeps light from going through thin walls and closed doors.
- Two rounds of smoothing over the lit points, not four. No point is darker than 1 of 255. The maps of the game look that way.
- `ambient` is the least light and is not added to the lamps, as in the light we had before.
- A lamp has a strength, and the panel of a lamp throws no shadow.
- The floor, walls and ceiling of a doorway are cut in two under the middle of its door, and each half has a place of its own in the light picture. The smoothing cannot carry light from one side of a closed door to the other.
- The points of light lie closer together in small and middling maps than in large ones.

`rust/nxmap/src/zlight.rs` has the rules of zlightmap as well, for the tests `files_for_zlightmap` and `beside_zlightmap`. They write the files that his program reads and compare his picture with ours.
