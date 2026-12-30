# Limits

Limits for the loader and SDK. `SECURITY.md` repeats the most important ones. If another spec file gives a different value, use this table and report the discrepancy as a bug.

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
| Manifest | Campaigns / episodes per manifest | 64 / 256 | manifest parser |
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
| VFS | PNG compressed data that is read | twice the unpacked size and 64 KiB | content check |
| VFS | PNG compressed blocks with code tables of their own | one for every 120 unpacked bytes, and 64 | content check |
| VFS | All mod pictures in one map, each with its decoded size or the size of its file if that is larger, with the growth of replaced art and with damaged pictures | 1 GiB | file hook, `nextural-check` |
| VFS | All sounds of mods in one map, each with its size as 16-bit samples or the size of its file if that is larger. Sounds that replace one of the game's own count in every map. Music does not count, because the game reads it bit by bit | 512 MiB | file hook |
| VFS | Time for checking the files of all mods before the menu | 3 s, also in the middle of a picture, a sound or a text file; the rest is checked when the game asks for it | start of the game |
| VFS | Time for looking for missing files of all maps before the menu | 1 s, and up to 2 s more to finish a `map.surf` of the largest size; the rest is not looked for | start of the game |
| VFS | Time for the fingerprint of the enabled mods, which players compare and saves record | no limit of its own. Every file is read once, about 5 s for 1 GiB, and a mod has at most 1 GiB | start of the game |
| VFS | Faults of maps in the log per mod / rows of `map.surf` that are looked at | 100 / 8,191, as many as the game keeps | start of the game; the rows also in `nextural-check` |
| VFS | Ogg decoded size | 256 MiB of 16-bit samples (25 minutes of stereo at 44,100 Hz) | content check |
| VFS | Ogg code tables | 1,048,576 values each, 4,194,304 together | content check |
| VFS | Audio channels / rate | 1-2 / 8,000-192,000 Hz | content check |
| VFS | XML depth / elements | 64 / 1,000,000 | content check |
| VFS | `map.nxr` | 9,519,632 B in NXR3, 1,903,112 B in earlier versions. Up to 64 cube pictures and 8,192 triangles. NXR3 allows 512 grids with 32 sources per grid, 65,536 samples in total and up to 256 shared shapes. Each shape holds four 32×32 RGBA pictures (16,384 B in total). Positions within ±65,536. | content check, `nextural-check` |
| VFS | Mover meshes per `mdv4`, paths per `pbin` | 1,024 each | content check |
| VFS | Mover triangles / vertices per file | 131,072 / 262,144 | content check |
| VFS | Slice beam per marked mover | 4 wisps and up to 36 lit sections. 16–160 vertices in groups of four, two triangles per group. Pane count 1–8, quality 1–3, projected intervals inside 0–1. | content check and renderer |
| VFS | World triangles / vertices in `map.mdx4` | 393,216 / 786,432 | content check |
| VFS | Other `mdx4` triangles / vertices | 131,072 / 262,144 | content check |
| VFS | Surfaces / zone rows | 8,191 / 4,095 | content check |
| VFS | Bones / vertices per `xskb` | 256 / 4,095 | content check |
| VFS | Bones / frames / poses per `xska` | 256 / 4,096 / 65,536 | content check |
| VFS | Mover collision cells / cells × triangles per file | 262,144 / 16,777,216 | content check |
| VFS | Level collision cells, added up over the triangles | 16,777,216 (stock at most 829,618) | content check |
| VFS | `vis` rows per `zone` | 1,024. Above 512 require separate boxes with at most 15 neighbours each. Otherwise all are left out | row filter |
| VFS | Area of all `sandbox` boxes per `zone` | 16,384 × 16,384 units, where a side counts as at least 512; a box above it is left out | row filter |
| VFS | `sandbox` coordinates | ±65,536; a box outside is left out | row filter |
| VFS | Sum of `value` in all `zonedebris` rows per `zone` | 1,000 pieces; a row above it is left out | row filter |
| VFS | Path frames per path / per file | 4,096 / 65,536 | content check |
| VFS | Mover and path coordinates | ±65,536 | content check |
| Script filter | Mover mesh / skin name | 31 B / 64 B | script filter |
| Script filter | Mover skin slots per mesh | 32 | script filter |
| Script filter | Text size / lines / line length | 1 MiB / 20,000 / 512 B | script filter |
| Gameplay data | File size / lines / files per mod | 256 KiB / 10,000 / 16 | `.gd` parser |
| Gameplay data | Section name / key name | 48 B each | `.gd` parser |
| Gameplay data | Drop entries in the generic parser | 8, no drop keys in build 17658549 | `.gd` parser |
| Luau | Memory per mod | 32 MiB default, 64 MiB max | allocator |
| Luau | Memory all mods | 128 MiB in use | allocator |
| Luau | Main chunk | 200 ms of its own running time | interrupt |
| Luau | All calls per mod per event or frame outside the tick | 20 ms of their own running time | interrupt |
| Luau | All calls per mod per tick | 2 ms of their own running time | interrupt |
| Luau | All calls per mod per frame for network messages | 2 ms of their own running time, then the messages wait. While all scripts and messages together take more than half of the time, the messages of all mods together have 2 ms a frame. They also wait when charged network time exceeds other time by 50 ms | net layer |
| Luau | Any single call, waiting included | 2 s | interrupt |
| Luau | Running time between two checks before the script is stopped at once | 500 ms | interrupt |
| Luau | Time inside all scripts together, less the time outside them. The script with the largest share is stopped. Time that other players cause has an account of its own with the same limit, and counts as time outside here | 5 s | sandbox |
| Luau | Time in which all scripts together make the picture stand still for 100 ms or longer, less a twentieth of the time outside them. The script with the largest share is stopped | 5 s | sandbox |
| Luau | Comparisons of names and numbers while one file is compiled, and again while it is loaded | 8,388,608 | compiler |
| Luau | Strikes before the script is stopped. A `spawn`, `damage`, `death`, `pickup`, `pickup_taken`, `zone_enter` or `secret_found` handler that other players or other mods set off, and that was only cut short because the budget was shared, is no strike | 3 in 10 s | sandbox |
| Luau | Handler errors before the script is stopped, without those that other players or other mods can cause | 50 in 10 s | event dispatch |
| Luau | API calls per mod per tick | 2,000 | API layer |
| Luau | Spawns per mod per tick, `player.give` included | 16 | API layer |
| Luau | `hurt`, `kill` and `push` together per mod per tick | 64 | API layer |
| Luau | `hurt` amount | Above 0 and at most 1,000,000 | API layer |
| Luau | Successive orders from `damage` handlers in one chain | 3 | API layer |
| Luau | `world.raycast` length | 32,768 units per line | API layer |
| Luau | Things skipped because they contain the start of a ray | 8 besides the supplied entity | engine adapter |
| Luau | `world.raycast` per mod per tick | 64 calls and 262,144 units in total | API layer |
| Luau | Spawned entities still in the level, corpses and given pickups included | 256 per mod, 512 for all mods together | API layer |
| Luau | Queued events per tick or frame | 256 | event dispatch |
| Luau | Deaths per batch / orders waiting across all mods | 256 / 512 | engine adapter |
| Luau | Pattern subject / pattern | 4 KiB / 256 B | string wrappers |
| Luau | `string.rep` result | 1 MiB | string wrappers |
| Luau | `string.split` separator / string read as a number | 256 B / 1,023 B | string wrappers |
| Luau | Source file / source loaded per mod | 256 KiB / 2 MiB | `require` |
| Luau | `world.find` name and entity list | 64 bytes including any final `*`, 65,536 slots | API layer and engine |
| UI | Draw calls per mod per frame | 512 | API layer |
| UI | Text length | 256 B | API layer |
| UI | Messages | 128 B, 4/s per mod | API layer |
| UI | Images per mod | 64, 64 MiB in total, counting the larger of file size and decoded size for each | API layer |
| Store | Key | 1-64 B of UTF-8 without a zero byte | store |
| Store | Value | 16 KiB serialised | store |
| Store | Table entries | 256 | store |
| Store | Total per mod per context | 256 KiB | store |
| Store | Entries per file | 4,096 | store reader |
| Assets | `assets.read_text` | 1 MiB | API layer |
| Log | Line / file | 1 KiB / 256 KiB | log writer |
| Test run | Film of a run | 10 minutes, 4 seconds waiting on the disk (93 MB), 10 seconds of waiting for a reader | film |
| Loader log | File / older copies of `loader.log` | 1 MiB / 9 | log writer |
| Net | Peers | 25 by default, including the host. The host can pick 2 to 25 | session |
| Net | Datagram | 1,200 B | receive path |
| Net | Payload | 1,100 B | receive path |
| Net | Message | 1,024 B, 32 fields | schema |
| Net | Entities from `sync.entity` | 1,024; one mod at most as many as are still free | host |
| Net | Entities that a joiner creates for `sync.entity` | ordinary monsters only, one in a tick, 256 in a map. [None on this build](net.md#sync-helpers-ztsync) | joiner |
| Net | Message names per mod | 16 including RPCs, each name up to 32 B | schema |
| Net | Mod slots | 256 including `_coop` when present | session |
| Net | Short string | 128 B | schema |
| Net | Peer name | 24 printable ASCII characters | session |
| Net | Sync variables per mod | 64 | sync |
| Net | Sync entity rate | 1-30 /s | sync |
| Net | HELLO minimum size | 512 B | handshake |
| Net | HELLO rate per source | 5/s | handshake |
| Net | Steam ticket in JOIN | 730 B | handshake |
| Net | JOIN rate per source | 8, then one every 2.5 s | handshake |
| Net | Used client nonces remembered | 64 | handshake |
| Net | Pending joins | 25 | handshake |
| Net | Details in a refusal | 1,000 B, titles 32 B | handshake |
| Net | Refusals told to the host | 4, then one every 5 s, the same one every 30 s; for one address 4, then one a minute; a banned address one in 10 min; `version` 4, then one every 30 s | session |
| Net | Refusals in `loader.log` | 50 per session, and 50 for `version` and `banned` | net adapter |
| Net | Cookie time slot | 10 s (current and previous) | handshake |
| Net | Replay window | 32 | receive path |
| Net | Reliable in flight / out of order | 64 / 64 | reliable channel |
| Net | Upload above four players, host total | 468,000 B/s for play and 12,000 B/s for replies and goodbyes | session |
| Net | Upload above four players, each guest | 19,500 B/s | session |
| Net | Outbound per mod per peer | 60 msg/s, 8 KiB/s | token bucket |
| Net | Outbound per peer for all mods | 160 msg/s, 24 KiB/s, plus the co-op allowance on the host | token bucket |
| Net | Co-op slot, host to each guest / guest to host | 240 msg/s, 72 KiB/s / 120 msg/s, 16 KiB/s | token bucket |
| Net | Inbound per peer | 256 msg/s, 32 KiB/s, plus the host co-op allowance on a guest | token bucket |
| Net | Sustained excess before kick | 3 s | token bucket |
| Net | Bad packets and messages before kick | more than 100 in 10 s | receive path |
| Net | System receive buffer | 256 KiB requested | socket |
| Net | Waiting datagrams per player | 64 | socket reader |
| Net | Waiting datagrams from strangers | 64 for all, 4 per address slot and frame | socket reader |
| Net | Time for handling datagrams per frame | 4 ms | session poll |
| Net | Memory for waiting datagrams | 1,964 KiB, allocated at the start of a session | socket reader |
| Net | Idle timeout | 20 s | session |
| Net | Join code length | 64 | join-code parser |
| Net | Steam ticket validation wait | 5 s | handshake |
| Net | Ban records / file size / IP ban lifetime | 1,024 / 128 KiB / 86,400 s | host ban store |
| Co-op | Monsters followed at once | 512, corpses included. When the host gives the number of a corpse again, the corpse goes from the client's map | co-op layer |
| Co-op | Monsters that a client makes because its map does not have them | 4 per frame, no more than the 512 it follows at once | co-op layer |
| Co-op | Things that dead monsters throw in a client's map | no more while 512 of them lie there, counted every 30 steps | co-op layer |
| Co-op | Switch and key uses kept for a late joiner | 1,024 per level, 4 per object, only objects of the host's map | co-op layer |
| Co-op | Part of a player's allowance that must be free before a joiner's message is passed on to him | 50 %, up to 90 % for a busy sender | co-op layer |
| Co-op | Door messages that the host passes on | 12 per second for each sender, only for doors of the host's map | co-op layer |
| Get mods | List / mods / releases of a mod | 65,536 bytes / 64 / 8 | list reader |
| Get mods | Archive / one file / all files unpacked | 67,108,864 / 67,108,864 / 268,435,456 bytes | list reader, archive reader |
| Get mods | Files in an archive / folders deep | 10,000 / 16 | archive reader |
| Get mods | Life of a list / clock may be behind by | 400 days / 2 days | list reader |
| Get mods | Room that stays free on the disk | 16 MiB | installer |
| Updates | Archive of the loader or of Foehn / the program in it | 16,777,216 / 33,554,432 bytes | archive reader |
| Updates | Time between two looks at the list | 1 hour, 5 minutes after an offline check, at once on request | loader |
| Updates | Starts without the main menu before the old version runs again | 2 | starter, `nextural-update` |

## Reading the socket

The first version read at most 64 datagrams per frame, shared by all senders. One sender at 8,000 small datagrams a second used up that share and delayed every other player by seconds.

Reading more per frame on the game's main thread did not solve it. Under Proton one read of the socket costs 50 to 80 microseconds inside the running game, about fifty times the cost on Linux itself. A quarter of a frame then empties only 3,000 to 5,000 datagrams a second. In a measured run at 8,000 a second the second player's messages took 1.1 s in the median and 2.3 s at worst.

So one thread per session reads the socket all the time, and the main thread never does. The thread looks only at the address, the port and the type byte:

- A joined player's datagram goes into that player's box. A box holds 64 datagrams, which is 15 times the 256 messages a second that a player may send, at 60 frames a second. If the box is full, the new datagram is dropped, and only that player loses something.
- HELLO and JOIN from any other address go into one box for strangers. An address slot (one of 256, chosen by a salted hash) may put in 4 per frame. This is enough for an honest joiner, who sends one at a time.
- Everything else is dropped at once. This covers unknown and kicked senders, and banned addresses apart from their HELLO and JOIN. No tag is computed for it.

Once per frame the main thread takes the datagrams that were waiting when the frame began, one from each box in turn, and checks them. It stops after 4 ms, which is a quarter of a frame at 60 frames a second. What is left stays in its box, and the next frame goes on with the next box in turn. The limit is checked after each datagram, so a frame always handles at least one.

The 26 boxes are one block of fixed size. A flood cannot make it grow.

### What remains

On the slow cores of the test machine the thread read 13,000 to 21,000 datagrams a second under Proton, depending on what else the machine did. Above that rate the system's receive buffer fills, and the system drops datagrams without looking at the sender. Honest messages are then lost and sent again, so they arrive late. At the highest rate one machine could send to itself (80,000 to 200,000 datagrams a second), the second player stayed connected, but messages took 0.3 to 1.9 s in the median and up to 3.7 s. A new player needed 1 to 8 s to join, and the normal wait for CHALLENGE is 10 s. The game cannot prevent this from inside. The host's main thread used 2.1 to 4.3 ms of processor time per frame at every rate, against 2.1 to 2.3 ms without a flood, and its memory grew by at most 0.3 MiB.

[Flood during a two-player game](https://github.com/AtmospheresDream/Nextural/blob/main/tests/accept/README.md#flood-during-a-two-player-game) describes the measurement.
