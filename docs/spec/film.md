# The film of a test run

Set `film = 1` in [test runs](layout-and-load-order.md#test-runs) to record the level. The `nxfilm` crate reads and writes both the loader's files and the packed `.nxf` file.

**From the loader to the program.** When the menu appears, the loader sets the window to 1280 x 720, even in full screen. It redirects writes to `settings.conf` to `mods/test_film_settings.conf` to preserve the player's settings.

Every second step, the loader captures the finished frame, including the gun and display. The graphics card scales it to 960 x 540 with black borders if the aspect ratio differs. The loader writes 8-bit YUV 4:2:0, BT.709, limited range. If the game runs several steps between frames, the loader repeats the last frame to keep 30 frames per 60 steps, even on a slow computer. Recording ends with the level. After that the game only shows numbers on a black screen.

The run in the film is played by the test player as a person would play it (`hand`, see `rust/nxrun/README.md`), and its length is the time of that run. A quicker try is not named anywhere.

Each piece contains 30 frames and two trailing bytes. The loader writes 23,328,002 bytes to a `.part` file and renames it to `mods/test_film_<n>.yuv`. Numbering starts at `n` = 1 and continues across restarts of the run.

Add the following flags to get the first byte.

| Value | Meaning |
|-|-|
| 1 | First piece of a run |
| 2 | Last piece of a run |
| 4 | Player changing weapons in the first frame |
| 8 | Dull second |
| 16 | Calm first frame showing the room |

A second counts as dull if a wall, closed door or floor was within 200 units straight ahead for more than half the second, the player stood still and hit nothing, or an enemy filled the view for more than a third of the second. A frame shows the room if the view is steady and roughly level, with 520 units clear ahead, half that on each side and no enemy blocking the view. The second byte counts hits on enemies during that second.

The packer deletes each piece after reading it. A new first piece discards the previous run. With four pieces waiting, the loader pauses the game. After ten seconds of waiting it stops recording. The loader pads the last piece by repeating its final frame. If the player closes the game before finishing the level, there is no last piece and only the preceding whole seconds count. The packer clears leftovers at startup and on exit.

**`.nxf`**, for the recording and for the part. Little-endian.

| Bytes | |
|-|-|
| 8 | `NXFILM1\n` |
| 2, 2, 1, 1 | width 960, height 540, 30 pictures a second, quality 1 to 31 |
| 2 | zero |
| 4 | number of groups G |
| 4 × G | for each group its size in 24 bits, at most 8 MiB. Above it 5 bits for the hits in this second, 1 bit for a first picture that shows the room, 1 bit for a dull second and 1 bit for a gun that is being changed |
| the rest | the groups, without gaps, to the last byte of the file |

A group is one second: the first picture stands alone, the other 29 are made from the one before. So a part is cut by copying groups, and threads can work on several groups at once. The code of a picture is the usual one: blocks of 16 x 16 with a movement in quarters of a pixel that must stay inside the picture, blocks of 8 x 8 through a DCT, one quality for all, and an adaptive range coder. One description of the code writes and reads, and a test holds the sum of a decoded example, so every computer gets the same pictures.

The recording has a fixed fine quality and at most 600 groups. `part` packs again with the finest quality with which `run.nxf` stays below 26,214,400 bytes and 90 groups.

**The reader** treats the file as hostile. It checks the header and sizes before allocating memory for two frames. It rejects motion outside the frame and bounds the work per block. If the coder reads past the end, it reads zeros and the group fails. A malformed group must return an error without panicking. Decoding must consume the file exactly.
