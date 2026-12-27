# Net: UDP transport, sessions and the `net` message layer

This module implements [docs/spec/net.md](../../docs/spec/net.md): the UDP transport, the keyed packet tag, the handshake, sessions, peers, kicks, timeouts, the rate limits, the message layer behind the Luau `net` table and the `zt/sync` helpers. Transport and session state are C99, and receive decoding is Rust, with no Luau headers; the Luau lane binds the C API in `nx_net.h`.

Everything except reading the socket runs on the caller's thread. While a session is open, a reader thread (`reader.c`) empties the socket into one fixed box per joined player and one for strangers. Once per frame, `nx_net_poll(n, now)` pumps Steam callbacks, completes pending joins, handles the waiting datagrams for at most 4 ms, resends, pings and checks timeouts. `nx_net_flush(n)` sends queued records early. Hosting loads the ban file synchronously. Adding or removing a ban also performs synchronous file I/O.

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
| `reader.c` | The reader thread's loop, the address filter, the boxes and taking datagrams from them in turn |
| `steam.c`, `steam.h` | Optional SteamUser flat API and the function table used by the native test fake |
| `bans.c`, `rust/src/bans/` | Host ban matching, file I/O and menu access in C, bounded line parsing in Rust |
| `sync.c` | `zt/sync` vars and entities: snapshots, deltas, keyframes, late-joiner snapshot |
| `sock_posix.c` | UDP socket, clock, random bytes, and the reader's thread and lock for Linux (native tests) |
| `sock_win32.c` | The same for Windows: Winsock 2, `GetTickCount64`, `BCryptGenRandom`, `CreateThread`, slim locks, `WSAEventSelect` |

## Reader thread

- `nx_net_host` and `nx_net_join` start the thread after they open the socket. The session stops it and waits for its end before it closes the socket, on the caller's thread.
- One lock covers the boxes, the table of player addresses and the drop counters. The thread holds it only to file one datagram, never during a socket call.
- `peer_link` puts a player's address into the table before WELCOME is sent, and `peer_reset` takes it out and empties the box. A kicked player is a stranger from that moment.
- A session that `nxn_set_tap` cuts off from the network has no socket and no thread. Tests feed it through `nxn_receive`.
- `test_fair_reader` in `tests/net/test_net.c` checks the shares, the order and the time limit over real loopback sockets.

## A socket from before the session

Online play has to know the public address of the socket before there is a session. `nx_net_prepare` opens the socket and starts the reader, and `nx_net_host` or `nx_net_join` take over the socket, the key and the nonce. From then on the reader files two more things, STUN answers from the asked address and OPEN packets of exactly 45 bytes, into a box of their own, from which only the thread of `src/online/online.c` reads. `nx_net_send_small` lets that thread send up to 64 bytes. Everything else in this folder is as it was for a session with a forwarded port.

## Port boundary for `nxparse`

All decoding of received bytes is implemented in `rust/src/net/`, behind the C interface in `net_decode.h`. Each decoder is a pure function over a pointer and a length (plus, for DATA records, the read-only message table from the registry). None touches a socket, the clock, a peer or session state. The session code calls them in this order:

1. `nxn_parse(key, buf, len, &h)`: size, header, exact length, then the tag. Returns 1 size, 2 header, 3 length, 4 tag, 0 ok.
2. By type: `nxn_dec_hello`, `nxn_dec_challenge`, `nxn_dec_join`, `nxn_dec_welcome`, `nxn_dec_reject`, `nxn_dec_ctl` (ACK, PING, BYE) or `nxn_dec_data`.
3. Per DATA record: `nxn_decode_msg` (mod messages and rpcs, schema-checked), `nxn_dec_var`, `nxn_dec_snap`, `nxn_dec_delta`, `nxn_dec_sys`.

Source, session id, epoch and replay checks, the reliable window and the buckets stay in `session.c`, because they need peer state. The Rust implementation exports the same symbols and C layouts. It borrows input bytes for returned packet and string pointers, uses bounded stack storage, and calls `rust/src/crypto` for HMAC and constant-time comparison. Outputs are only valid on successful decoding; the reader cursor and sticky error flag are updated on failed reads as before.

## Wire choices

- **Tag:** HMAC-SHA256 over bytes 0 .. 20+len-1, keyed by the 16-byte session key for HELLO, CHALLENGE, JOIN and REJECT, by a key from the secret of the connection for WELCOME, and by the connection's own key for DATA, ACK, PING and BYE, cut to the first 8 bytes and compared in constant time. This matches the current spec; both send and receive use the Rust HMAC implementation through the existing tag symbol.
- **Nonce echo:** CHALLENGE, WELCOME and REJECT start with the client nonce, and the client ignores any of them when the nonce does not match. A REJECT after CHALLENGE must also carry the session id from the CHALLENGE.
- **Connection keys:** `link_key` in `session.c` derives them from the secret of the connection (`share`: the session key and the X25519 secret of the two key pairs), the direction, the turn of `seq`, the client nonce and the host salt. `peer_link` sets both keys of turn 0, `send_pkt` moves on to the next one when `seq` wraps, and `parse_linked` picks the turn of a received datagram, with one more try at the next turn after a gap of more than 32,768 datagrams. With the session key alone, a DATA datagram sent back to the host was accepted as the player's own and pushed his replay window ahead until he timed out, and repeated old ones got him banned. `test_connection_keys`, `test_sequence_turn` and `test_sequence_gap` repeat this.
- **WELCOME resend:** a JOIN from an admitted peer with the same nonce gets the WELCOME again, at most every 200 ms. A lost WELCOME then does not strand the client.
- **Schema hash:** the first 16 bytes of SHA-256 over a version line, then for each mod, sorted by id, its number, id and whether it uses net, then its definitions in slot order (kind, slot, name, reliable flag, then field names and types in wire order). Mods without definitions still count, so a mod list that shifts numbers changes the hash. The load order is not in it. `nx_net_order_set` gives the order and what it decides, and `on_join` compares both ([net.md](../../docs/spec/net.md), Load order).
- **Field order:** fields of a message are sorted by name, and that order is the wire order.
- **RPCs** always use the reliable channel.

Handshake version 2 adds the host's u64 SteamID64 to CHALLENGE and a claimed u64 SteamID64, u16 length and up to 937 ticket bytes to JOIN. Version 3 adds the client nonce to CHALLENGE and the host salt to WELCOME, and tags everything after the handshake with connection keys. Version 4 ends JOIN with an optional statement of 110 bytes about the player’s account, cuts the ticket to 826 bytes and adds the reject code `signed` and the system record `PROOF`. Version 5 puts a public key for the session into CHALLENGE and JOIN, a signature of 64 bytes behind the statement, cuts the ticket to 730 bytes, and takes the connection keys and the key of WELCOME from the two key pairs. Before that a statement was good for everybody who had it: a guest could show the host's statement to others as his own, and a host could pass a guest's statement on to another host. `test_stolen_statement` repeats both. Version 7 puts the version of Nextural and the player name into HELLO, cuts the schema hash in JOIN to 16 bytes, uses the 16 that are free for the order tag and the clash tag, numbers mods by id, adds the reject code `order`, and gives `mods`, `order` and `version` details in REJECT. All integers use little endian. The Rust decoder checks the complete length before returning a borrowed ticket. A well-framed oversized ticket produces an empty ticket for the session layer.

On Windows, `steam.c` looks up the already-loaded `steam_api.dll` with `GetModuleHandleA` and resolves the v023 SteamUser flat API with `GetProcAddress`. The game owns Steam initialisation. The net thread obtains the client ticket once, bound to the host's Steam networking identity. The identity has type 16, an 8-byte value and a 128-byte storage area. The client keeps the handle through retransmissions and cancels it on failure or disconnect. A missing export, null interface or logged-out user permits offline play. Native tests inject the same function table with separate host and client contexts. [Valve's identity layout](https://github.com/ValveSoftware/GameNetworkingSockets/blob/master/include/steam/steamnetworkingtypes.h)

Zortch itself never calls `SteamAPI_RunCallbacks`. The net layer adds the callback pump only for the lifetime of a session, leaving the game's Steam startup and other callback handling alone. It registers callback 143 with `SteamAPI_RegisterCallback` and unregisters the same object on teardown. The C object uses the i686 MSVC layout and GCC `thiscall`. MSVC places the call-result overload in vtable slot 0, the ordinary callback in slot 1 and the size getter in slot 2. Steam sets an 8-byte packing ceiling on Windows callbacks. Its byte-packed CSteamID members put the result at offset 8 and the owner at offset 12, giving callback 143 a size of 20 bytes. [Steamworks SDK declarations](https://github.com/ValveSoftware/Proton/tree/proton_9.0/lsteamclient/steamworks_sdk_158)

A synchronous OK starts a five-second wait. Only a successful callback for the pending account verifies it. A Family Sharing ticket verifies the borrower. Failure or timeout ends the auth session and admits or rejects using the source IPv4. Revocation also drops verification and checks the address again. A retry from the same endpoint and nonce shares the wait. A second endpoint claiming an account in use goes through unverified admission. Each successful begin has one matching `EndAuthSession`, including pending requests at shutdown. [Steamworks ticket validation](https://partner.steamgames.com/doc/api/ISteamUser#BeginAuthSession)

## Rate limits and kicks

| Bucket | Rate | Burst |
|-|-|-|
| Outbound per mod per peer | 60 messages/s, 8 KiB/s | 1 s |
| Outbound per peer, all mods together (added) | 160 messages/s, 24 KiB/s | 1 s |
| Inbound per peer | 256 messages/s, 32 KiB/s | 1 s |
| HELLO per source IP (host) | 5/s | 5 |
| JOIN per source IP (host) | 1 every 2.5 s | 8 |

`caller` finds the slot of an address for both limits; a slot whose joins are not yet paid off is not given to another address. `spent` keeps the nonces of the last 64 admitted players. Before, one address could join and leave 60 times a second: the honest player got 971 notices and timed out after nine seconds (`test_join_rate`).

Buckets refill continuously and never hold more than 1 s worth. Over the outbound limit, `nx_net_send` returns 0. Inbound excess is dropped, and a peer that stays over the inbound limit for 3 s (gaps of at most 1 s) is kicked with `flood`. More than 100 bad packets or bad messages in 10 s kicks with `bad_packets`. The added aggregate bucket stops several mods together from filling one peer's link; the spec has only the per-mod bucket.

A packet from a known peer counts as bad when it has a valid tag and fails a later check: wrong session id, a malformed payload, a reliable sequence outside the window, or a message that fails its schema. A packet from an unknown source has no peer to count against. Replays and packets with a map epoch older than the previous one are dropped without counting. Network duplicates and an on-path replayer would otherwise be able to get an honest peer kicked.

Manual, flood and bad-packet kicks save one record to `mods/bans.txt`. The host matches verified accounts by SteamID64 and unverified peers by IPv4. Steam records persist until removal or eviction. IPv4 matches expire after 24 hours. The host also remembers the address of a verified kick for that interval in the current session. The file retains comments, blank lines and malformed input on each atomic replacement. An oversized file or a detected external edit disables disk writes for the hosting session. The native `host_log` callback receives kick and file diagnostics, with stderr as its default sink.

The host menu can pass the ban filename in `nx_net_config.bans_path`. The net context copies it at creation. A null path selects `NX_NET_BANS_PATH` and an empty path selects session memory. During hosting, `nx_net_bans` copies up to the supplied capacity of name, kind, Unix timestamp and removal index. Two account bans with names that look the same in the font of the game (`nx_net_alike`) get the first four digits of the account number in front of it, as in `nx_net_peers`, and so does a name that begins with such a number itself. Pass the index from a current listing to `nx_net_remove_ban` and refresh the listing after a change. Apart from those digits these native calls keep account numbers and addresses out of peer lists, packets and Luau.

Kicks and leaves that happen inside a callback are deferred to the end of the current poll, so callbacks may call `nx_net_kick`, `nx_net_leave` or `nx_net_send` safely.

## Messages that wait for a script

`cb.ready(user, mod)` may answer 0 before a message, RPC or variable of that mod is delivered. The rest of that packet then stays in the peer's `rest`, starting with this record. `resume` tries it again at the start of each poll, before new mail, and begins with another peer each time so that nobody always comes last. While a peer has a rest, the reader leaves his datagrams in his box. The box holds 64; what does not fit is lost, and the reliable part is sent again. Waiting mail counts as a sign of life, so a peer is not dropped for the host's own slowness. `test_script_backlog` covers order, loss and the other peers.

## Reliable channel

At most 64 reliable packets in flight per peer. Over that, `nx_net_send` to this peer returns 0. A send to all returns 0 only when nobody has room (`nxn_queue_all`). The ring `out` has 256 places: a peer that is behind keeps up to 192 packets past his window, `flush_peer` sends them as the window moves, and a full ring kicks him with `timeout`. Before, one joiner without acknowledgements made every send to all fail for the ten seconds until his own timeout (`test_mute_peer`). Resend after max(100 ms, 1.5 × smoothed RTT). A packet unacknowledged for 10 s drops the peer with `timeout`. The receiver holds up to 64 out-of-order packets and delivers in order. Unreliable packets older than the newest seen from that peer are dropped.

## Limits

The transport supports 1,024 entities per session (a mod gets another one only while it has fewer than are free, so the first mod can take half and something is left for the others), 64 vars per mod, 16 pending joins, 1,024 bans, a 128 KiB ban file and 256 HELLO rate slots. Peer names keep up to 24 printable ASCII bytes after trimming. An empty result becomes `player`. Map names follow the rules in `nxn_map_ok`. On clients, map admission and later map changes require a map membership callback. A reliable map change advances the packet epoch by one.

## Build and tests

From the repository root:

- `make test-net` builds and runs `build/net/net_test` and `build/net/net_fuzz` under ASan and UBSan. Set the fuzzer's size with `make test-net NET_FUZZ_ITERS=1000000 NET_FUZZ_SEED=7`.
- `make test-net NET_TEST_ARGS=--in-memory` runs the harness and fuzzer where UDP is unavailable. The default also runs the real loopback and forked-client tests. `make test-net-decoders` runs the socket-free decoder cases. Rust decoder cases and seeded mutation tests run with `make test-rust`.
- `make build/win32/net/libnxnet.a` builds the Windows library (also part of `make win32`). It archives the remaining C objects with the i686 Rust static library. The loader links it with `$(WIN32_OBJS_COMMON)` (SHA-256) and `$(NET_WIN32_LDLIBS)` (including the Rust platform libraries).

`net_test` covers framing round trips, the replay window, buckets, UTF-8 and name rules, join codes, the registry and schema hash, hostile input to every decoder, and sessions over an in-memory harness: handshake, every reject reason and what it carries, how often refusals are told, two load orders in one session, lost handshake packets, wrong keys, tampered tags, replays, flood and bad-packet kicks, outbound limits, reliable limits and timeouts, ordering under 30% loss with reordering and duplication, vars, entities, late-joiner snapshots, map changes and reentrant callbacks. It also runs a host and client over real 127.0.0.1 sockets in one process, and a host with two forked client processes: one with the same mod set (joins and exchanges messages), one with another mod set (rejected with `mods`). Tests bind only to 127.0.0.1.

`net_fuzz [iterations] [seed]` records a scripted session (all nine packet types), then feeds the receive path with mutated corpus packets (most retagged with the right key so they reach the decoders), structured random DATA payloads, raw replays with fresh tags and pure random bytes. Each input also goes through every decoder directly, with decode-encode round-trip checks for messages and vars, and the join-code parser is fuzzed alongside. Seeds are deterministic.

## Status

Done:

- Everything in net.md's Transport, Rate limits and Sync helpers sections, the C side of the Script API, and the join code.
- Before the Rust port, native tests: 615 checks pass under ASan and UBSan in under 1 s. Fuzzer: 200,000 iterations for each of seeds 1-5 and 1,000,000 iterations with seed 42, no sanitizer report.
- Windows build with i686-w64-mingw32, warnings as errors.
- The Rust port enforces the 1,024-byte message limit even for direct decoder calls, rejects invalid schema counts and NULL arguments safely, and only publishes decoded outputs on success. The in-memory tests and fuzzer can run under ASan and UBSan in a sandbox that blocks UDP. Real socket tests require loopback UDP.

Stubbed or left to other lanes:

- Luau binding of `nx_net.h` (the `net` table, `zt/sync` module, errors as Luau errors), the menu, the host-address display and `request_host`.
- Loading a map on `map_change` (the callback gets the name, epoch and seed; the loader calls the game).
- The Windows build is compiled but not yet run under Wine.

Open questions:

- A client that leaves because the host sent a forbidden map or bad packets shows on the host as `left`; there is no reason code for it.
- Clients see a ping of 0 for peers other than the host, because only the host measures round trips.
- Inbound flood paths are covered by the unit tests, not by the fuzzer (its traffic stays under the inbound limits).
- Above 13,000 to 21,000 datagrams a second under Proton the system's receive buffer overflows and every player loses datagrams. See “Reading the socket” in docs/spec/limits.md.
