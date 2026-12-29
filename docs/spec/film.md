# The film of a test run

A test run with `film = 1` ([test runs](layout-and-load-order.md#test-runs)) films the level. This page has the form of the pieces that the loader writes and of the packed file `.nxf`. The crate `nxfilm` reads and writes both.

**From the loader to the program.** The loader gives the window 1280 x 720 once the menu is there, also when the player has full screen. What the game wants to write to `settings.conf` during this run goes to `mods/test_film_settings.conf`, so his settings stay as they are. It takes the finished picture, gun and display included, every second step, lets the graphics card make it 960 x 540, with black edges if the window has another shape, and writes it as YUV 4:2:0, 8 bits, BT.709, limited range. When the game does several steps between two pictures, the last one is written again, so the film always has 30 pictures for 60 steps, also on a slow computer. The film ends with the level: after that the game shows only a black page with numbers.

The run in the film is played by the test player as a person would play it (`hand`, see `rust/nxrun/README.md`), and its length is the time of that run. A quicker try is not named anywhere.

30 pictures are a piece: `mods/test_film_<n>.yuv`, 23,328,002 bytes, written as `.part` and renamed. `n` starts at 1 and goes on when the run begins again. After the pictures come two bytes. The first is a sum: 1 for the first piece of a run, 2 for the last one, 4 if the player was changing his gun at the first picture, 8 if the second is dull, 16 if its first picture is calm and shows the room. Dull means that for more than half of it a wall, a closed door or the floor was within 200 units in front of his eyes, that he stood still and hit nothing, or that for more than a third of it an enemy was so near that it covers the picture. A picture shows the room when the view rests, is about level, has 520 units of free way in front and half of that to both sides, and no enemy covers it. The second byte is how often an enemy was hit in this second. The packer reads each piece, deletes it, and throws away what it has when a first piece comes. While four pieces lie there, the loader holds the game. After ten seconds of that it stops the film. The last piece is filled up with its last picture. If the game is closed before the end of the level, there is no last piece, and the whole seconds before it count. The packer deletes leftovers when it starts and when it ends.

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

**The reader** treats the file as hostile: sizes and head are checked before memory is taken, memory is two pictures, every movement stays inside the picture or is refused, the coder reads zeros after its end and the group then fails, work per block has a fixed most. A wrong group is a fault and never a panic. Reading everything must take exactly all bytes.
