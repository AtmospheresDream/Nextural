# Limits

Every numeric limit in v1, in one place. The loader keeps them in one header; `SECURITY.md` repeats this table with the enforcing code. When a value here and in another spec file disagree, this table wins and the other file is a bug.

| Area | Limit | Value | Enforced by |
|-|-|-|-|
| Manifest | File size | 64 KiB | manifest parser |
| Manifest | Lines | 2,000 | manifest parser |
| Manifest | Line length | 1,024 B | manifest parser |
| Manifest | Mod id | `[a-z][a-z0-9_]{1,31}`, no `__` | manifest parser |
| Manifest | Local name | `[a-z0-9][a-z0-9_]{0,23}`, no `__` | manifest parser |
| Manifest | Title | 1-48 B printable ASCII, no `"` or `\` | manifest parser |
| Manifest | Text value | 512 B | manifest parser |
| Manifest | Maps per episode | 64 | manifest parser |
| Campaigns | Campaigns / episodes / maps, all mods | 64 / 256 / 1,024 | campaign registry |
| VFS | Path length | 240 B | path validator |
| VFS | Folder depth per mod | 16 | VFS index |
| VFS | Files per mod | 10,000 | VFS index |
| VFS | File size | 128 MiB | VFS index and reader |
| VFS | Total per mod | 1 GiB | VFS index |
| VFS | PNG width, height | 8,192 each | content check |
| VFS | PNG decoded size | 256 MiB | content check |
| VFS | Audio channels / rate | 1-2 / 8,000-192,000 Hz | content check |
| VFS | XML depth / elements | 64 / 1,000,000 | content check |
| Script filter | Text size / lines / line length | 1 MiB / 20,000 / 512 B | script filter |
| Gameplay data | File size / lines / files per mod | 256 KiB / 10,000 / 16 | `.gd` parser |
| Gameplay data | Drop entries | 8 | `.gd` parser |
| Luau | Memory per mod | 32 MiB default, 64 MiB max | allocator |
| Luau | Memory all mods | 128 MiB | allocator |
| Luau | Main chunk | 200 ms | interrupt |
| Luau | One handler call | 20 ms | interrupt |
| Luau | All calls per mod per tick | 2 ms | interrupt |
| Luau | Strikes before disable | 3 in 10 s | sandbox |
| Luau | Handler errors before disable | 50 in 10 s | event dispatch |
| Luau | API calls per mod per tick | 2,000 | API layer |
| Luau | Spawns per mod per tick | 16 | API layer |
| Luau | Live spawned entities per mod | 256 | API layer |
| Luau | Queued events per frame | 256 | event dispatch |
| Luau | Pattern subject / pattern | 4 KiB / 256 B | string wrappers |
| Luau | `string.rep` result | 1 MiB | string wrappers |
| Luau | `world.find` results | 256 | API layer |
| UI | Draw calls per mod per frame | 512 | API layer |
| UI | Text length | 256 B | API layer |
| UI | Messages | 128 B, 4/s per mod | API layer |
| UI | Images per mod | 64, 64 MiB decoded | API layer |
| Store | Key | 1-64 B | store |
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
| Net | Message names per mod | 16 | schema |
| Net | Short string | 128 B | schema |
| Net | Peer name | 24 printable ASCII | session |
| Net | Sync variables per mod | 64 | sync |
| Net | Sync entity rate | 1-30 /s | sync |
| Net | HELLO minimum size | 512 B | handshake |
| Net | HELLO rate per source | 5/s | handshake |
| Net | Pending joins | 16 | handshake |
| Net | Cookie time slot | 10 s (current and previous) | handshake |
| Net | Replay window | 32 | receive path |
| Net | Reliable in flight / out of order | 64 / 64 | reliable channel |
| Net | Outbound per mod per peer | 60 msg/s, 8 KiB/s | token bucket |
| Net | Inbound per peer | 256 msg/s, 32 KiB/s | token bucket |
| Net | Sustained excess before kick | 3 s | token bucket |
| Net | Bad packets before kick | 100 in 10 s | receive path |
| Net | Datagrams read per frame | 64 | socket poll |
| Net | Idle timeout | 10 s | session |
| Net | Join code length | 64 | join-code parser |
