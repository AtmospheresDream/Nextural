# Net: UDP transport, sessions and the `net` message layer

Use `nx_net.h` for the [network protocol](../../docs/spec/net.md). C99 manages UDP sessions, peers, handshakes, kicks, timeouts, rate limits and the message layer. Rust decodes incoming packets and checks keyed tags. The transport has no Luau headers. `src/luau/net.c` binds the API to `net` and `zt/sync`.

The loader calls `nx_net_poll(n, now)` once per frame on the session thread. It pumps Steam callbacks, finishes pending joins and processes queued datagrams with a 4 ms budget. It then handles resends, pings, timeouts and deferred actions before flushing. Call `nx_net_flush(n)` to send queued records early. Loading bans at host startup and changing bans both use synchronous file I/O.

## Files

| File | Contents |
|-|-|
| `nx_net.h` | Public API, limits, callbacks and value types |
| `net_decode.h` | Wire constants, packet and payload structs, and every decoder of received bytes |
| `rust/src/net/mod.rs`, `ffi.rs` | Pure decoders: frame header and tag check, handshake payloads, DATA records, message, var, snapshot, delta and system bodies, join-code parsing, name and UTF-8 checks |
| `net_int.h` | Session state, peers, buckets, queues and internal limits |
| `wire.c` | Encoders, the replay window, token buckets, join-code formatting |
| `registry.c` | Message definitions per mod and the net-schema hash |
| `session.c` | Host and join, the handshake state machine, the receive path, reliable channel, rate limits, kicks, bans, timeouts, map changes, the public send API |
| `upload.c` | Shared upload budget, each connection’s share and congestion checks |
| `reader.c` | The reader thread's loop, the address filter, the boxes and taking datagrams from them in turn |
| `lines.c` | Lines: players on a hidden way, through Steam or a relay |
| `nx_steam.h`, `steam_way.c` | The table of the Steam way, and its functions for Windows and Foehn |
| `steam_types.h` | Valve's structures in our own words, with checks of their sizes |
| `steam.c`, `steam.h` | Optional SteamUser flat API and the function table used by the native test fake |
| `bans.c`, `rust/src/bans/` | Host ban matching, file I/O and menu access in C, bounded line parsing in Rust |
| `sync.c` | `zt/sync` vars and entities: snapshots, deltas, keyframes, late-joiner snapshot |
| `sock_posix.c` | UDP socket, clock, random bytes, and the reader's thread and lock for Linux (native tests) |
| `sock_win32.c` | The same for Windows: Winsock 2, `GetTickCount64`, `BCryptGenRandom`, `CreateThread`, slim locks, `WSAEventSelect` |

## Reader thread

- `nx_net_host` and `nx_net_join` start the reader after opening a socket or reuse a prepared reader. `reader.c` drains the socket into one fixed box per peer and one for strangers. The session stops it and waits for its end before it closes the socket, on the caller's thread.
- One lock covers the boxes, the table of player addresses and the drop counters. The thread holds it only to file one datagram, never during a socket call.
- `peer_link` puts a player's address into the table before WELCOME is sent, and `peer_reset` takes it out and empties the box. A kicked player is a stranger from that moment.
- Tests using `nxn_set_tap` need no socket or thread. They feed packets through `nxn_receive`.
- `test_fair_reader` in `tests/net/test_net.c` checks the shares, the order and the time limit over real loopback sockets.

## A socket from before the session

Online play needs the public address before a session starts. `nx_net_prepare` opens the socket and starts the reader. `nx_net_host` or `nx_net_join` takes over the prepared socket and key, plus the client nonce when joining.

The reader puts STUN replies from queried addresses and valid 45-byte OPEN packets in a separate box. Only the `src/online/online.c` thread reads it. That thread can send up to 64 bytes with `nx_net_send_small`. Sessions with a forwarded port need no preparation.

## Three ways to a player

`docs/spec/ways.md` has the whole design. In this folder a player on a hidden way is a peer like any other. His address is a pretended one from 240.0.0.0/4 (`nxn_hidden`), and `raw_send` and `nx_net_send_small` look up his line.

- **Direct** is off until `nx_net_direct(n, 1)`. The answer stays until the next call. With it off the reader drops every datagram that is neither from a relay server nor an answer to a STUN question of ours, and `nx_net_join` to a real address returns `NX_NET_E_ARG`.
- **Steam** goes through the table that `nx_net_steam` gets. The main thread takes box 0 in `nx_net_poll`, the online worker box 1 in `nx_net_take_small`. In front of each datagram stand the first two bytes of the guest's nonce, so an attempt of the same player from before is told apart.
- **Relay** is the same socket with four bytes in front: channel and length. `nx_net_relay` names the servers, `nx_net_line_add` gives a line its channel and server.

`nx_net_line_add` returns the pretended address and port. `nx_net_join` takes them like a real pair. The same line gives the same pair again.

`steam_way.c` never loads a library. `nx_steam_get` first looks for `FoehnSteamLook` in `kernel32.dll`, then for the functions of a `steam_api.dll` that the game has loaded. One missing name means that there is no Steam. Then `look` does its work on the main thread:

1. It gets the three interfaces. Without them Steam does not run, and the next call tries again.
2. It asks for the name of setting 104, sets it to 0 and reads it back. This switches off direct connections inside Steam. If one of the three steps fails, Steam is not used until the game starts again.
3. It starts the relay network and the sign-in, and afterwards only asks how far they are. No call waits.

A connection that shows an address (`SEEN`) switches the Steam way off until the game starts again. While a session is not up yet, one datagram a second goes out for each player, because Steam may keep such datagrams and send them all later. `nx_steam_why` says what is missing in one sentence, and `nx_steam_news` gives the lines with Steam's own numbers for the log.

`nx_net_peer.person` is the SteamID that Steam has proven, or 0. It comes with every datagram on the Steam way, so nobody needs a ticket there.

## Port boundary for `nxparse`

`rust/src/net/` implements the decoders declared in `net_decode.h`. Each takes a pointer and length. DATA also uses the read-only message table. No decoder reads a socket, clock or session state. The reader checks OPEN separately with `nxn_dec_open`.

1. The session calls `nxn_parse(key, buf, len, &h)`. It returns 0 on success. Errors are 1 for size, 2 for header, 3 for exact length and 4 for tag, checked in that order.
2. It dispatches by type to `nxn_dec_hello`, `nxn_dec_challenge`, `nxn_dec_join`, `nxn_dec_welcome`, `nxn_dec_reject`, `nxn_dec_ctl` (ACK, PING, BYE) or `nxn_dec_data`.
3. It decodes DATA records with `nxn_decode_msg` (schema-checked messages and RPCs), `nxn_dec_var`, `nxn_dec_snap`, `nxn_dec_delta` or `nxn_dec_sys`.

Source, session id, epoch and replay checks, the reliable window and the buckets stay in `session.c`, because they need peer state. The Rust implementation exports the same symbols and C layouts. It borrows input bytes for returned packet and string pointers, uses bounded stack storage, and calls `rust/src/crypto` for HMAC and constant-time comparison. Outputs are only valid on successful decoding. The reader cursor and sticky error flag are updated on failed reads as before.

## Wire choices

Both directions use the same Rust tag function. It takes the first 8 bytes of HMAC-SHA256 over bytes 0 through 20+len−1. The receiver compares tags in constant time.

| Packet | Key |
| --- | --- |
| HELLO, CHALLENGE, JOIN, REJECT | 16-byte session key |
| WELCOME | Key derived from the connection secret |
| DATA, ACK, PING, BYE | Directional connection key for the current sequence turn |

`share` combines the session key with the X25519 secret from both key pairs. In `session.c`, `link_key` uses that secret, direction, sequence turn, client nonce and host salt.

- `peer_link` sets both keys for turn 0. `send_pkt` advances when `seq` wraps. `parse_linked` selects the receive turn and tries the next one after a gap over 32,768 datagrams.
- With only a session key, reflected DATA could advance a player's replay window and cause a timeout. Repeated old packets could cause a ban. See `test_connection_keys`, `test_sequence_turn` and `test_sequence_gap`.
- CHALLENGE, WELCOME and REJECT start with the client nonce. The client ignores mismatches. After CHALLENGE, REJECT must also match its session ID.
- If WELCOME gets lost, another JOIN from the admitted peer with the same nonce prompts a resend at most once every 200 ms.

`nx_net_schema_hash` returns all 32 bytes of the SHA-256. JOIN carries the first 16. `registry.c` hashes the version line first. For each enabled mod in ID order, followed by the co-op slot if present, it hashes its number, ID and network setting, even without definitions. A mod list that shifts numbers changes the hash. The load order is not in it. `nx_net_order_set` gives the order and what it decides, and `on_join` compares both ([load order](../../docs/spec/net.md#load-order)). `registry.c` hashes each definition in slot order with its kind, slot, name and reliable flag, then field names and types sorted by field name. Messages use that field order on the wire. RPCs always use the reliable channel.

The packet header stays at version 1. HELLO carries handshake version 12. All integers use little endian.

| Handshake | Change |
| --- | --- |
| 2 | CHALLENGE adds the host's SteamID64 (u64). JOIN adds a claimed SteamID64 (u64), ticket length (u16) and up to 937 ticket bytes. |
| 3 | CHALLENGE echoes the client nonce. WELCOME adds the host salt. Subsequent packets use connection keys. |
| 4 | JOIN adds an optional 110-byte account statement. Tickets shrink to 826 bytes. Adds the `signed` rejection and `PROOF` system record. |
| 5 | CHALLENGE and JOIN carry session public keys. A 64-byte signature follows the statement. Tickets shrink to 730 bytes. Both key pairs contribute to connection keys and the WELCOME key. |
| 6 | Co-op players wait at the exit and load the next map together. |
| 7 | HELLO adds the version of Nextural and the player name. JOIN cuts the schema hash to 16 bytes and adds the order tag and the clash tag. Mods are numbered by ID. Adds the `order` rejection. `mods`, `order` and `version` carry details in REJECT. |
| 8 | The packets are those of 7. Both games run the script events for hits and deaths, and a player can be down without being dead. |
| 9 | Things are matched by their row in the map file. A player who comes late gets the whole state. |
| 10 | The packets are those of 9. Players can meet through Steam or a relay. Older games refuse with the sentence about the version. |
| 11 | Co-op adds reliable text chat in slot 16. Mods still have 16 slots, numbered 0 to 15. |
| 12 | Up to 25 players, five-bit monster targets and one byte for the limit when full. |

Before version 5 a guest could present the host's statement or a host could reuse a guest's statement with another host. `test_stolen_statement` covers both cases. Rust checks the entire length before borrowing a ticket. The session receives an empty ticket for a well-framed oversized one.

On Windows, `steam.c` looks up the already-loaded `steam_api.dll` with `GetModuleHandleA` and resolves the v023 SteamUser flat API with `GetProcAddress`. The game owns Steam initialisation. The session thread obtains the client ticket once, bound to the host's Steam networking identity. The identity has type 16, an 8-byte value and a 128-byte storage area. The client keeps the handle through retransmissions and cancels it on failure or disconnect. A missing export, null interface or logged-out user permits offline play. Native tests inject the same function table with separate host and client contexts. See [Valve's identity layout](https://github.com/ValveSoftware/GameNetworkingSockets/blob/master/include/steam/steamnetworkingtypes.h)

Zortch itself never calls `SteamAPI_RunCallbacks`. Two places do. `nx_steam_tick` runs once per frame from the first `look` on. A session with tickets also pumps for itself in `nx_net_poll`, because it can exist without the Steam way. Both are on the main thread, and a second call in a frame finds nothing to do. Tickets belong to the direct way only. The net layer registers callback 143 with `SteamAPI_RegisterCallback` and unregisters the same object on teardown. The C object uses the i686 MSVC layout and GCC `thiscall`. MSVC places the call-result overload in vtable slot 0, the ordinary callback in slot 1 and the size getter in slot 2. Steam sets an 8-byte packing ceiling on Windows callbacks. Its byte-packed CSteamID members put the result at offset 8 and the owner at offset 12, giving callback 143 a size of 20 bytes. See [Steamworks SDK declarations](https://github.com/ValveSoftware/Proton/tree/proton_9.0/lsteamclient/steamworks_sdk_158)

A synchronous OK starts a five-second wait. Only a successful callback for the pending account verifies it. A Family Sharing ticket verifies the borrower. Failure or timeout ends the auth session and admits or rejects using the source IPv4. Revocation also drops verification and checks the address again. A retry from the same endpoint and nonce shares the wait. A second endpoint claiming an account in use goes through unverified admission. Each successful begin has one matching `EndAuthSession`, including pending requests at shutdown. See [Steamworks ticket validation](https://partner.steamgames.com/doc/api/ISteamUser#BeginAuthSession)

## Rate limits and kicks

Above four players, `upload.c` divides the [session upload](../../docs/spec/net.md#rate-limits) among all linked guests. `nx_net_budget` gives the co-op target in bytes per second for one recipient. `nx_net_payload` gives the number of bytes of a single unreliable blob that fit now, after allowing for a new packet if needed. The ordinary sender and mod limits still apply. `nx_net_throttled` tells the host when the rate has dropped or a send has been limited recently.

| Bucket | Rate | Burst |
|-|-|-|
| Outbound per mod per peer | 60 messages/s, 8 KiB/s | 1 s |
| Outbound co-op slot at host | 240 messages/s, 72 KiB/s | 1 s |
| Outbound co-op slot at guest | 120 messages/s, 16 KiB/s | 1 s |
| Outbound per peer, all mods | 160 messages/s, 24 KiB/s, plus the host co-op allowance at the host when enabled | 1 s |
| Inbound per peer | 256 messages/s, 32 KiB/s, plus the host co-op allowance at the guest when enabled | 1 s |
| HELLO per source IP (host) | 5/s | 5 |
| JOIN per source IP (host) | 1 every 2.5 s | 8 |

`caller` finds the slot of an address for both handshake limits. It reuses a slot for another address only after its JOIN allowance refills. `spent` keeps the nonces of the last 64 admitted players. Before the limit, 60 joins and leaves per second from one address produced 971 notices for another player and a timeout after nine seconds (`test_join_rate`).

Message and byte buckets refill continuously up to one second's allowance. Over the outbound limit, `nx_net_send` returns 0. Inbound excess is dropped, and a peer that stays over the inbound limit for 3 s (gaps of at most 1 s) is kicked with `flood`. More than 100 bad packets or bad messages in 10 s kicks with `bad_packets`. The aggregate bucket stops several mods together from filling one peer's link.

The session counts a packet as bad only for a known peer with a valid tag. It counts a wrong session ID, malformed payload, reliable sequence outside the window or invalid message schema. It drops replays and epochs older than the previous one without counting them. Otherwise duplicates or an on-path replay could get a player kicked.

Manual, flood and bad-packet kicks record a verified SteamID64 or an IPv4 address in `mods/bans.txt`. A known Nextural account gets a second record. The menu groups the pair and removes both together. Steam and account bans last until removal or eviction. IPv4 matches expire after 24 hours. The host also remembers the IP of a Steam kick for that interval during the session.

Atomic replacements preserve comments, blank lines and malformed input. An oversized file or detected external edit disables disk writes for the hosting session. The native `host_log` callback receives kick and file diagnostics. It defaults to stderr.

Set `nx_net_config.bans_path` before creating the context. It copies the path. NULL selects `NX_NET_BANS_PATH`. An empty path keeps bans in memory.

During hosting, `nx_net_bans` fills the supplied capacity with names, kinds, Unix timestamps and removal indices. Pass a current index to `nx_net_remove_ban` and refresh the list.

Like `nx_net_peers`, the list prefixes account names with four hexadecimal account digits if they look alike in the game font (`nx_net_alike`) or already resemble a numbered name. These calls expose no other account digits or addresses in lists, packets or Luau.

Kicks and leaves that happen inside a callback are deferred to the end of the current poll, so callbacks may call `nx_net_kick`, `nx_net_leave` or `nx_net_send` safely.

## Messages that wait for a script

If `cb.ready(user, mod)` returns 0 before a message, RPC or variable, the session keeps that record and the rest of the packet in the peer's `rest`. System records other than `NXN_SYS_MAP` wait for every mod to be ready. At the start of each poll `resume` retries pending records before new ones. It rotates the starting peer for fairness.

The reader leaves new datagrams in that peer's 64-place box until delivery resumes. Overflow drops datagrams. Senders retry reliable packets. Waiting records count as activity so a slow host cannot cause a peer timeout. `test_script_backlog` checks delivery order, loss and progress for other peers.

## Reliable channel

- The transport allows up to 64 reliable packets in flight per peer. At that limit a direct reliable `nx_net_send` returns 0. A broadcast fails for capacity only when there are recipients and none has room (`nxn_queue_all`).
- The 256-slot `out` ring buffers up to 192 additional reliable packets for a slow peer. `flush_peer` sends them as the window moves. A full ring triggers a `timeout` kick. Previously a joiner who never acknowledged packets blocked all broadcasts for the full ten-second timeout (`test_mute_peer`).
- The sender retries after max(100 ms, 1.5 × smoothed RTT). The session drops a peer with `timeout` after 20 seconds of silence or 20 seconds without an acknowledgement for a sent reliable packet.
- The receiver holds up to 64 out-of-order reliable packets and delivers them in order. It drops unreliable packets older than the newest seen from that peer.

## Limits

`nx_net_members` returns a mask with bit 1 for the host and bits 2 to 25 for guests. `nx_net_ping` returns the same round trip in milliseconds as `nx_net_peers`, or zero without a direct link. Movement and lifts use these calls to avoid copying the roster. The session checks which names need numbers when the roster or account proofs change.

The transport allows up to 1,024 entities per session. A mod can add one only while it owns fewer than the number free. This leaves half for others if one mod goes first.

The transport allows up to 64 variables per mod, 25 pending joins, 1,024 bans, a 128 KiB ban file and 256 HELLO rate slots. It trims peer names to 24 printable ASCII bytes. It uses `player` if the result is empty. Map names must pass `nxn_map_ok`. Clients need a map membership callback for admission and later changes. Each reliable map change advances the epoch by one.

## Build and tests

From the repository root:

- `make test-net` builds and runs `build/net/net_test` and `build/net/net_fuzz` under ASan and UBSan. Set the fuzzer's size with `make test-net NET_FUZZ_ITERS=1000000 NET_FUZZ_SEED=7`.
- `make test-net NET_TEST_ARGS=--in-memory` runs the harness and fuzzer where UDP is unavailable. The default also runs the real loopback and forked-client tests. `make test-net-decoders` runs the socket-free decoder cases. Rust decoder cases and seeded mutation tests run with `make test-rust`.
- `make build/win32/net/libnxnet.a` builds the Windows library (also part of `make win32`). It archives the remaining C objects with the i686 Rust static library. The loader links it with `$(WIN32_OBJS_COMMON)` (SHA-256) and `$(NET_WIN32_LDLIBS)` (including the Rust platform libraries).

`net_test` checks framing round trips, replay windows, buckets, UTF-8 and name rules, join codes, registry and schema hashes and hostile input to every decoder.

- In memory, `net_test` checks every handshake rejection and what it carries, how often refusals are told, two load orders in one session, lost handshake packets, wrong keys, altered tags, replays, flood and bad-packet kicks, outbound and reliable limits and timeouts. It checks ordering under 30% loss with reordering and duplication. It covers variables, entities, late joins, snapshots, map changes and reentrant callbacks.
- The socket tests bind only to 127.0.0.1. They run a host and client in one process, then a host with two forked clients. The matching client joins and exchanges messages. The other gets `mods` for a different mod set.

- `net_lines`, part of `make test-net`, plays with four and more games on all three ways with a pretended Steam and a pretended relay in memory: unknown SteamIDs, wrong tags, slots and channels used again, old Steam sessions, bans, a flood beside other players, and direct packets that nobody may read.
- `make test-steam` checks the pretended Steam of `tests/steam`. It ends with an error if a game sends anything before direct connections are off.
- `make test-steam-wine` loads the pretended `steam_api.dll` under Wine and checks our structures against Valve's numbers, the calling convention, each failed step, a late and an absent Steam, and two processes that talk with loss.
- `make steam-duo` and `tests/steam/duo.sh NAME SECONDS LOSS DELAY` play `e1m1` with two real games in Wine through the pretended Steam, in a network without a way out. `CUT` and `HEAL` break the line at that second.

`net_fuzz [iterations] [seed]` records a scripted session (all nine packet types), then feeds the receive path with mutated corpus packets (most retagged with the right key so they reach the decoders), structured random DATA payloads, raw replays with fresh tags and pure random bytes. Each input also goes through every decoder directly, with decode-encode round-trip checks for messages and vars, and the join-code parser is fuzzed alongside. Seeds are deterministic.

## Status

The transport implements rate limits, sync helpers, join codes and the C side of the script API.

- Before the Rust port, 615 native checks passed under ASan and UBSan in under 1 s. The fuzzer ran 200,000 iterations each for seeds 1–5 and 1,000,000 for seed 42 without a sanitiser report.
- Windows build with i686-w64-mingw32, warnings as errors.
- The Rust port enforces the 1,024-byte message limit even for direct decoder calls, rejects invalid schema counts and NULL arguments safely, and only publishes decoded outputs on success. The in-memory tests and fuzzer can run under ASan and UBSan in a sandbox that blocks UDP. Real socket tests require loopback UDP.

The Luau binding handles script errors and forwards `request_host` if a callback exists. The loader owns the menu and host address display. Its `map_change` callback gets the name, epoch and seed and calls the game. Use `make test-net-wine` for the Windows link test.

Open questions:

- A client that leaves because of bad packets shows on the host as `left`. For a forbidden map the host gets `map`, and the other guests get `left`.
- Clients see a ping of 0 for peers other than the host, because only the host measures round trips.
- Inbound flood paths are covered by the unit tests, not by the fuzzer (its traffic stays under the inbound limits).
- Above 13,000 to 21,000 datagrams a second under Proton the system's receive buffer overflows and every player loses datagrams. See [Reading the socket](../../docs/spec/limits.md#reading-the-socket).
