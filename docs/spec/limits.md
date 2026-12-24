# Limits

Every numeric limit in v1, in one place. `SECURITY.md` repeats the most important ones. When a value here and in another spec file disagree, this table wins and the other file is a bug.

| Area | Limit | Value | Enforced by |
|-|-|-|-|
| Manifest | File size | 64 KiB | manifest parser |
| Manifest | Lines | 2,000 | manifest parser |
| Manifest | Line length | 1,024 B | manifest parser |
| Manifest | Mod id | `[a-z][a-z0-9_]{1,31}`, no `__` | manifest parser |
| Manifest | Local name | `[a-z0-9][a-z0-9_]{0,23}`, no `__` | manifest parser |
| Manifest | Title | 1-48 B printable ASCII, no `"` or `\` | manifest parser |
| Manifest | Text value | 512 B | manifest parser |
| Mods | Discovered mod records | 256, requested folders first, then by folder id | discovery |
| Manifest | Campaign and episode sections | Each array bounded by the 2,000-line cap on the entire manifest | manifest parser |
| Manifest | Maps per manifest | 1,024, including implicit maps | manifest parser |
| Manifest | Maps per episode | 1–64 real maps followed by `ending` | manifest parser |
| Campaigns | Campaigns / episodes / maps, all mods | 64 / 256 / 1,024 | campaign registry |
| VFS | Path length | 240 B | path validator |
| VFS | Folder depth per mod | 16 | VFS index |
| VFS | Files per mod | 10,000 | VFS index |
| VFS | File size | 128 MiB | VFS index and reader |
| VFS | Total per mod | 1 GiB | VFS index |
| VFS | PNG width, height | 8,192 each | content check |
| VFS | PNG decoded size | 256 MiB | content check |
| VFS | PNG decoded size of all mod pictures in one map, with the growth of replaced art | 1 GiB | file hook, `nextural-check` |
| VFS | Time for checking the files of all mods before the menu | 3 s, the rest is checked when the game asks for it | start of the game |
| VFS | Ogg decoded size | 256 MiB of 16-bit samples (25 minutes of stereo at 44,100 Hz) | content check |
| VFS | Ogg code tables | 1,048,576 values each, 4,194,304 together | content check |
| VFS | Audio channels / rate | 1-2 / 8,000-192,000 Hz | content check |
| VFS | XML depth / elements | 64 / 1,000,000 | content check |
| VFS | Mover meshes per `mdv4`, paths per `pbin` | 1,024 each | content check |
| VFS | Mover triangles / vertices per file | 131,072 / 262,144 | content check |
| VFS | Triangles / vertices per `mdx4` | 131,072 / 262,144 | content check |
| VFS | Bones / vertices per `xskb` | 256 / 4,095 | content check |
| VFS | Bones / frames / poses per `xska` | 256 / 4,096 / 65,536 | content check |
| VFS | Mover collision cells / cells × triangles per file | 262,144 / 16,777,216 | content check |
| VFS | Level collision cells, added up over the triangles | 16,777,216 (stock at most 829,618) | content check |
| VFS | `vis` rows per `zone` | 512 (stock at most 292); with more, all are left out | row filter |
| VFS | Area of all `sandbox` boxes per `zone` | 16,384 × 16,384 units; a box above it is left out | row filter |
| VFS | Sum of `value` in all `zonedebris` rows per `zone` | 1,000 pieces; a row above it is left out | row filter |
| VFS | Path frames per path / per file | 4,096 / 65,536 | content check |
| VFS | Mover and path coordinates | ±65,536 | content check |
| Script filter | Mover mesh / skin name | 31 B / 64 B | script filter |
| Script filter | Mover skin slots per mesh | 32 | script filter |
| Script filter | Text size / lines / line length | 1 MiB / 20,000 / 512 B | script filter |
| Gameplay data | File size / lines / files per mod | 256 KiB / 10,000 / 16 | `.gd` parser |
| Gameplay data | Drop entries | 8 | `.gd` parser |
| Luau | Memory per mod | 32 MiB default, 64 MiB max | allocator |
| Luau | Memory all mods | 128 MiB in use | allocator |
| Luau | Main chunk | 200 ms of its own running time | interrupt |
| Luau | All calls per mod per event or frame outside the tick | 20 ms of their own running time | interrupt |
| Luau | All calls per mod per tick | 2 ms of their own running time | interrupt |
| Luau | All calls per mod per frame for network messages | 2 ms of their own running time, then the messages wait | net layer |
| Luau | Any single call, waiting included | 2 s | interrupt |
| Luau | Time inside one script, less the time outside it | 5 s | sandbox |
| Luau | Comparisons of names and numbers while one file is compiled, and again while it is loaded | 8,388,608 | compiler |
| Luau | Strikes before the script is stopped | 3 in 10 s | sandbox |
| Luau | Handler errors before the script is stopped, without those that messages of other players cause | 50 in 10 s | event dispatch |
| Luau | API calls per mod per tick | 2,000 | API layer |
| Luau | Spawns per mod per tick | 16 | API layer |
| Luau | Spawned entities per mod still in the level, corpses included | 256 | API layer |
| Luau | Queued events per frame | 256 | event dispatch |
| Luau | Pattern subject / pattern | 4 KiB / 256 B | string wrappers |
| Luau | `string.rep` result | 1 MiB | string wrappers |
| Luau | `string.split` separator / string read as a number | 256 B / 1,023 B | string wrappers |
| Luau | Source file / source loaded per mod | 256 KiB / 2 MiB | `require` |
| Luau | `world.find` results | 256 | API layer |
| UI | Draw calls per mod per frame | 512 | API layer |
| UI | Text length | 256 B | API layer |
| UI | Messages | 128 B, 4/s per mod | API layer |
| UI | Images per mod | 64, 64 MiB decoded | API layer |
| Store | Key | 1-64 B of UTF-8 without a zero byte | store |
| Store | Value | 16 KiB serialised | store |
| Store | Table entries | 256 | store |
| Store | Total per mod per context | 256 KiB | store |
| Store | Entries per file | 4,096 | store reader |
| Assets | `assets.read_text` | 1 MiB | API layer |
| Log | Line / file | 1 KiB / 256 KiB | log writer |
| Loader log | File | 1 MiB | log writer |
| Net | Peers | 4 default, 8 max | session |
| Net | Datagram | 1,200 B | receive path |
| Net | Payload | 1,100 B | receive path |
| Net | Message | 1,024 B, 32 fields | schema |
| Net | Entities from `sync.entity` | 1,024; one mod at most as many as are still free | host |
| Net | Message names per mod | 16 | schema |
| Net | Short string | 128 B | schema |
| Net | Peer name | 24 printable ASCII | session |
| Net | Sync variables per mod | 64 | sync |
| Net | Sync entity rate | 1-30 /s | sync |
| Net | HELLO minimum size | 512 B | handshake |
| Net | HELLO rate per source | 5/s | handshake |
| Net | JOIN rate per source | 8, then one every 2.5 s | handshake |
| Net | Used client nonces remembered | 64 | handshake |
| Net | Pending joins | 16 | handshake |
| Net | Cookie time slot | 10 s (current and previous) | handshake |
| Net | Replay window | 32 | receive path |
| Net | Reliable in flight / out of order | 64 / 64 | reliable channel |
| Net | Outbound per mod per peer | 60 msg/s, 8 KiB/s | token bucket |
| Net | Inbound per peer | 256 msg/s, 32 KiB/s | token bucket |
| Net | Sustained excess before kick | 3 s | token bucket |
| Net | Bad packets before kick | 100 in 10 s | receive path |
| Net | System receive buffer | 256 KiB requested | socket |
| Net | Waiting datagrams per player | 64 | socket reader |
| Net | Waiting datagrams from strangers | 64 for all, 4 per address slot and frame | socket reader |
| Net | Time for handling datagrams per frame | 4 ms | session poll |
| Net | Memory for waiting datagrams | 680 KiB, allocated at the start of a session | socket reader |
| Net | Idle timeout | 20 s | session |
| Net | Join code length | 64 | join-code parser |
| Net | Steam ticket validation wait | 5 s | handshake |
| Net | Ban records / file size / IP ban lifetime | 1,024 / 128 KiB / 86,400 s | host ban store |
| Co-op | Monsters followed at once | 512 | co-op layer |
| Co-op | Monsters added on a client per level | 256, one per tick | co-op layer |
| Co-op | Switch and key uses kept for a late joiner | 1,024 per level, 4 per object, only objects of the host's map | co-op layer |
| Co-op | Lift messages that the host passes on | 12 per second for each sender, only for lifts and doors of the host's map | co-op layer |

## Reading the socket

The first version read at most 64 datagrams per frame, shared by all senders. One sender at 8,000 small datagrams a second used up that share and delayed every other player by seconds.

Reading more per frame on the game's main thread did not solve it. Under Proton one read of the socket costs 50 to 80 microseconds inside the running game, about fifty times the cost on Linux itself. A quarter of a frame then empties only 3,000 to 5,000 datagrams a second. In a measured run at 8,000 a second the second player's messages took 1.1 s in the median and 2.3 s at worst.

So one thread per session reads the socket all the time, and the main thread never does. The thread looks only at the address, the port and the type byte:

- A joined player's datagram goes into that player's box. A box holds 64 datagrams, which is 15 times the 256 messages a second that a player may send, at 60 frames a second. If the box is full, the new datagram is dropped, and only that player loses something.
- HELLO and JOIN from any other address go into one box for strangers. An address slot (one of 256, chosen by a salted hash) may put in 4 per frame. This is enough for an honest joiner, who sends one at a time.
- Everything else is dropped at once. This covers unknown and kicked senders, and banned addresses apart from their HELLO and JOIN. No tag is computed for it.

Once per frame the main thread takes the datagrams that were waiting when the frame began, one from each box in turn, and checks them. It stops after 4 ms, which is a quarter of a frame at 60 frames a second. What is left stays in its box, and the next frame goes on with the next box in turn. The limit is checked after each datagram, so a frame always handles at least one.

The nine boxes are one block of fixed size. A flood cannot make it grow.

### What remains

On the slow cores of the test machine the thread read 13,000 to 21,000 datagrams a second under Proton, depending on what else the machine did. Above that rate the system's receive buffer fills, and the system drops datagrams without looking at the sender. Honest messages are then lost and sent again, so they arrive late. At the highest rate one machine could send to itself (80,000 to 200,000 datagrams a second), the second player stayed connected, but messages took 0.3 to 1.9 s in the median and up to 3.7 s. A new player needed 1 to 8 s to join, and the join times out after 10 s. The game cannot prevent this from inside. The host's main thread used 2.1 to 4.3 ms of processor time per frame at every rate, against 2.1 to 2.3 ms without a flood, and its memory grew by at most 0.3 MiB.

`tests/accept/README.md`, "Flood during a two-player game", describes the measurement.
