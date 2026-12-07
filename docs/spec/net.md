# Net API and multiplayer transport

The loader owns every socket. Scripts never see sockets, IP addresses, ports, DNS or HTTP. They exchange schema-checked messages with peers in a session the player chose.

v1 model: **host-authoritative message passing.** Each peer runs its own copy of the map. The loader keeps the map, the mod set and the random seeds in step, and carries mod messages. What else stays in sync is up to the mods, through messages and the `zt/sync` helpers. The loader does not replicate the base game's own simulation.

Only mods with `net = host_authority` in their manifest can use `net` and `zt/sync`. For other mods these modules exist but every call raises "net not declared".

## Sessions

- Sessions start only from the loader's menu. **Host** binds UDP on the chosen local interface and port (default 27960). **Join** takes a join code, or an address, port and session key entered separately.
- A script may call `net.request_host()`. That opens a confirmation dialog; the session starts only if the player accepts. Scripts can never start a join, and never supply an address.
- Join code: `ZT-<ipv4>:<port>-<key>`, where `<key>` is the 128-bit session key in Crockford base32 (26 characters). At most 64 characters in total. v1 accepts IPv4 literals only; there is no name resolution.
- The host creates a fresh random session key for every session. Anyone with the key can join, so the menu shows it hidden until the player chooses to reveal or copy it.
- The menu shows a port-forward note for hosts. The loader never uses UPnP or any other router automation.
- Default 4 peers including the host, at most 8.

## Script API

```lua
export type PeerId = number
export type PeerInfo = { id: PeerId, name: string, ping: number }
export type FieldType = "bool" | "u8" | "u16" | "u32" | "i32" | "f32" | "str" | "vec3"

declare net: {
  state: () -> ("none" | "hosting" | "joining" | "joined"),
  is_host: () -> boolean,
  self: () -> PeerId?,
  peers: () -> { PeerInfo },
  request_host: () -> (),
  define: (name: string, schema: { [string]: FieldType }, opts: { reliable: boolean? }?) -> (),
  send: (to: PeerId | "all" | "host", name: string, data: { [string]: any }) -> boolean,
  on: (name: string, handler: (from: PeerId, data: { [string]: any }) -> ()) -> (),
  kick: (peer: PeerId) -> boolean,
}
```

- `net.define` works only in the main chunk. Message names match `[a-z][a-z0-9_]{0,31}`. At most 16 names per mod, at most 32 fields per message, at most 1,024 bytes per encoded message. `reliable` picks the reliable-ordered channel; the default is unreliable-sequenced.
- Field order on the wire is the field names sorted by byte order, so it never depends on table iteration order.
- `net.send` returns `false` without sending when there is no session, the name is unknown, the data does not fit the schema, or a rate limit is hit. Clients can send only to `"host"`. The host can send to one peer or `"all"`.
- `net.on` handlers run on the main thread during the game tick, in the receiving mod's CPU budget. `from` is the sender's peer id.
- `net.kick` works on the host only.
- Peer ids are small integers: the host is 1, joiners get 2-8. Names are sanitised: printable ASCII, at most 24 characters.

Events (luau-api.md):

| Event | Arguments |
|-|-|
| `net_session_start` | `is_host: boolean` |
| `net_session_end` | `reason: string` |
| `net_join` | `peer: PeerId, name: string` |
| `net_leave` | `peer: PeerId, reason: string` |

## Field encoding

| Type | Wire form | Check on receive |
|-|-|-|
| `bool` | u8 | 0 or 1 |
| `u8`, `u16`, `u32` | unsigned LE | none |
| `i32` | signed LE | none |
| `f32` | IEEE 754 LE | finite |
| `str` | u8 length, bytes | length ≤ 128, valid UTF-8, no NUL |
| `vec3` | 3 × f32 | each finite |

A message that fails any check is dropped whole, before any handler runs, and counts against the sender as a bad message.

## Sync helpers (`zt/sync`)

```lua
declare sync: {
  entity: (ent: Entity, opts: { fields: string?, rate: number? }?) -> number?,
  var: (name: string, value: (boolean | number | string)?) -> (boolean | number | string)?,
  on_var: (name: string, handler: (value: boolean | number | string) -> ()) -> (),
  rpc: (name: string, schema: { [string]: FieldType }, handler: (from: PeerId, data: { [string]: any }) -> ()) -> (),
  call: (name: string, data: { [string]: any }) -> boolean,
}
```

- `sync.entity(ent, opts)` (host only) registers an entity for replication and returns its network id. `fields` is a comma list from `pos`, `ori`, `hp` (default all three). `rate` is updates per second, 1-30, default 15. On clients the loader creates a replica of the same kind and drives it from the updates. **(confirm)** a way to stop a replica's own behaviour (AI, damage); until it exists, replicas are limited to kinds that have no behaviour of their own.
- Network ids are u16 values assigned by the host and reset at every map change.
- Joiners receive a full snapshot of every registered entity and variable, then deltas. Positions are sent as three i32 in 1/16 game units; angles as u16 fractions of 360 degrees; health as f32.
- `sync.var(name, value)`: on the host, sets a replicated variable (reliable channel) and returns it. On a client, `value` must be `nil`; it returns the current value. `sync.on_var` runs when a variable changes. At most 64 variables per mod.
- `sync.rpc` defines a client-to-host request (counts as a message name). `sync.call` sends it from a client. The host's handler decides whether to act. Clients cannot spawn, damage or give items through the loader; only the host's scripts can.

## Transport

UDP, one socket per session, bound to the interface the player chose (default: all IPv4 interfaces when hosting, an ephemeral port when joining). Non-blocking, polled once per game frame on the main thread. At most 64 datagrams are read per frame; the rest wait.

### Packet layout

```
offset size field
0      u16  magic 0x545A ("ZT")
2      u8   protocol version (1)
3      u8   type: 1 HELLO, 2 CHALLENGE, 3 JOIN, 4 WELCOME, 5 REJECT, 6 DATA, 7 ACK, 8 PING, 9 BYE
4      u32  session id
8      u16  seq
10     u16  ack
12     u32  ack bits
16     u8   flags: bit 0 reliable channel; other bits must be 0
17     u8   map epoch
18     u16  payload length, at most 1,100
20     ...  payload
20+len u64  tag: SipHash-2-4 over bytes 0 .. 20+len-1, keyed by the session key
```

- A datagram is at most 1,200 bytes. There is no fragmentation.
- Every packet, including HELLO, carries the tag. Peers without the session key cannot produce a valid packet, and the host never answers a packet with a bad tag.

### Receive path

In this order, with no allocation before step 4:

1. Datagram length is at least 28 and at most 1,200.
2. Magic and version match. Type is 1-9. Reserved flag bits are 0.
3. `20 + payload length + 8` equals the datagram length exactly.
4. The tag verifies (constant-time compare). Else drop silently.
5. The source address and port match the peer's (after join). Else drop.
6. The session id matches. The map epoch is current or the previous one.
7. `seq` is newer than the replay window's lowest value and not already seen (a 32-entry window per peer). Else drop.
8. Decode the payload for the type, checking every length against the bytes left.

A malformed packet is dropped. Each drop after step 4 counts against the peer as a bad packet.

### Handshake

1. **HELLO** (client to host), session id 0. Payload: protocol version, a 16-byte client nonce, padding so the whole datagram is at least 512 bytes.
2. **CHALLENGE** (host to client). Payload: the host's session id and a 16-byte cookie, `HMAC-SHA256(cookie key, client address, client port, time slot)` cut to 16 bytes. The cookie key is random per session; a time slot is 10 seconds and the current and previous slot are accepted. The host keeps no state for HELLO, and CHALLENGE is always smaller than HELLO.
3. **JOIN** (client to host). Payload: the cookie, the client nonce, the player name, the game build, the mod-set hash, and the net-schema hash (SHA-256 over every enabled mod's message and rpc definitions, in load order).
4. **WELCOME** (host to client): the peer id, the peer list, the current map name, the map epoch, the session seed, then a snapshot. Or **REJECT** with a reason: `full`, `build`, `mods`, `schema`, `version`, `banned`, `busy`.

Limits on the host: at most 5 HELLO per second per source address, and at most 16 joins pending at once. Join requires an exact match of game build, mod-set hash and net-schema hash.

### Channels

- **Unreliable-sequenced:** a packet older than the newest one seen from that peer is dropped.
- **Reliable-ordered:** the payload starts with a u16 reliable sequence. The sender resends until the packet is acknowledged through `ack` and `ack bits`, after max(100 ms, 1.5 × round-trip time). At most 64 reliable packets in flight per peer; over that, `net.send` returns `false`. A packet unacknowledged for 10 seconds drops the peer. The receiver delivers reliable packets in order and holds at most 64 out-of-order packets.

### DATA payload

A sequence of records:

```
u8  record kind: 0 mod message, 1 sync snapshot, 2 sync delta, 3 sync var, 4 rpc, 5 system
u8  mod slot (index in load order)
u8  message slot (index in that mod's definitions)
u16 record length
... record body
```

System records (kind 5) carry map changes, seeds and peer list updates, and come only from the host. A record whose kind, slot or length does not check out drops the whole packet.

### Map changes

The host's map decides everyone's map. When the host loads a map, it increments the map epoch, sends the map name and new seed in a reliable system record, and clients load that map through the game's map-load call (hook-points.md `map.load_named`). The name must be a base map or a map of the shared mod set; anything else ends the session on the client.

### Timeouts

PING every second; a peer silent for 10 seconds is dropped. BYE ends a session at once.

## Rate limits

Token buckets, refilled continuously:

| Bucket | Rate | Burst |
|-|-|-|
| Outbound per mod per peer | 60 messages/s, 8 KiB/s | 1 s worth |
| Inbound per peer | 256 messages/s, 32 KiB/s | 1 s worth |
| HELLO per source address (host) | 5/s | 5 |

Excess traffic is dropped. A peer over its inbound limit for 3 seconds in a row, or with more than 100 bad packets or bad messages in 10 seconds, is kicked. All receive buffers are allocated when the session starts.

## Threat notes

- **Spoofing and injection:** blocked by the keyed tag, except by peers who hold the key.
- **Reflection and amplification:** packets without the key get no answer; CHALLENGE is smaller than HELLO; HELLO is rate-limited per source.
- **Floods:** rate limits, a fixed read count per frame, and buffers allocated up front.
- **Replay:** sequence window per peer; session id and map epoch checks.
- **A malicious joined peer:** can send only schema-checked messages. The host's scripts decide game state. Clients cannot spawn, damage or give through the loader.
- **A malicious host:** can choose the map, but only from the shared mod set or the base game; can send only schema-checked messages and well-formed system records.
- **IP leak:** scripts never see addresses. The menu shows the host's address only to the player.
- **Secrecy:** v1 has no encryption. The tag gives integrity, not secrecy.

Fuzz targets: the receive path, each payload decoder, the schema decoder, and the join-code parser.
