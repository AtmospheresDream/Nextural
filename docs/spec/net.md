# Net API and multiplayer transport

The loader owns every socket. Scripts never see sockets, IP addresses, ports, DNS or HTTP. They exchange schema-checked messages with peers in a session the player chose.

v1 model: **host-authoritative message passing.** Each peer runs its own copy of the map. The loader keeps the map, the difficulty, the mod set and the random seeds in step, and carries mod messages. On top of the same messages it runs the [co-op layer](#co-op-layer), which shares players, monsters, switches, keys, lifts and level ends. What a mod adds itself is up to the mod, through messages and the `zt/sync` helpers.

Only mods with `net = host_authority` in their manifest can use `net` and `zt/sync`. For other mods these modules exist but every call raises "net not declared".

## Sessions

- Sessions start only from the loader's menu. **Host** binds UDP on the chosen local interface and port (default 27960). **Join** takes a join code, or an address, port and session key entered separately.
- A script may call `net.request_host()`. That opens a confirmation dialog; the session starts only if the player accepts. Scripts can never start a join, and never supply an address.
- Join code: `ZT-<ipv4>:<port>-<key>`, where `<key>` is the 128-bit session key in Crockford base32 (26 characters). At most 64 characters in total. v1 accepts IPv4 literals only; there is no name resolution.
- The host creates a fresh random session key for every session. Anyone with the key can try to join, so the menu shows it hidden until the player chooses to reveal or copy it.
- The menu shows a port-forward note for hosts. The loader never uses UPnP or any other router automation. It fills in the address of the network interface that leads to the internet, which it learns from the system's routing table without sending anything.
- **Join** can paste the code from the clipboard. The player's name is up to 24 printable ASCII characters, kept in `mods/player.txt`. If it looks like the name of somebody who is there already, the host included, the host adds a number: `Ann (2)`. Capitals, spaces and letters that look the same, such as l, I and 1, make no difference. Nothing else is compared, so `Tim.` gets no number beside `Tim`. A player without an account who comes back from the same address with the same name, while the host has heard nothing from his old game for three seconds, takes the old place and keeps his name. Matching verified names get a [prefix](online.md#names-and-records).
- While the game's window is not in front, the game runs no frames. The loader then serves an open session from the game's message loop, about 60 times a second, with the same step as in an open menu. The others see the player as `paused`. A joined player follows to another map when the window is in front again. From the first visit of the page **Multiplayer** on, the loader works the same way without a session, so that Steam gets ready while the player copies the code somewhere else.
- A connected player is told when the connection ends, why, and how to join again. The menu keeps the last code for that.
- Up to 25 players including the host. Hosts can choose a limit from 2 to 25. The choice is kept in `mods/players.txt`. Enabled mods can lower the limit with `players` in `mod.txt`.
- **Host online** and the short code find the other game through nextural.dev. The games then play through Steam, through a relay, or directly if both players have said yes. [ways.md](ways.md) and [online.md](online.md) describe that. The session on top of it is the one of this document.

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
- `net.on` handlers run on the main thread between ticks. Each mod has a separate 2 ms per frame for network messages. `from` is the sender's peer id.
- `net.kick` works on the host only. The peer is removed on the same frame, after the script returns, so writing the ban list does not use up the script's CPU budget.
- Peer ids are small integers: the host is 1, joiners get 2-25. Names are sanitised: printable ASCII, at most 24 characters.

Events (luau-api.md):

| Event | Arguments |
|-|-|
| `net_session_start` | `is_host: boolean` |
| `net_session_end` | `reason: string` |
| `net_join` | `peer: PeerId, name: string` |
| `net_leave` | `peer: PeerId, reason: string` |

A joiner's `net_session_end` gets `flood` or `bad_packets` when the host threw this player out, and `host_flood` or `host_bad_packets` when this player's own game hung up because the host broke the same limits. It gets `elsewhere` when the player's nextural.dev account joined the same session from another game.

## Field encoding

| Type | Wire form | Check on receive |
|-|-|-|
| `bool` | u8 | 0 or 1 |
| `u8`, `u16`, `u32` | unsigned LE | none |
| `i32` | signed LE | none |
| `f32` | IEEE 754 LE | finite |
| `str` | u8 length, bytes | length ≤ 128, valid UTF-8, no NUL |
| `vec3` | 3 × f32 | each finite |
| `blob` | u16 length + bytes | length at most 1,000. Only messages that the loader itself defines have this type; Luau does not offer it |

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

- `sync.entity(ent, opts)` (host only) registers an entity for replication and returns its network id. `fields` is a comma list from `pos`, `ori`, `hp` (default all three). `rate` is updates per second, 1-30, default 15. On clients the loader creates a replica of the same kind and drives it from the updates. It does so only for the ordinary monsters that co-op itself creates for a joiner (`nx_coop_ordinary`), one in a tick and at most 256 in a map. For every other kind `sync.entity` returns `nil`, and a joiner ignores such an entity. On build 17658549 no replica is ever created: the wire format accepts lowercase kind names only, the names of all ordinary monsters have capitals (`xBrute`), and so `sync.entity` always returns `nil`. The lowercase names that maps use for monsters (`beast_brute`) can be created too, but are not in the list, because the bosses have such names as well. Widening the format needs **(confirm)** a way to stop a replica's own behaviour (AI, damage).
- Network ids are u16 values assigned by the host and reset at every map change.
- Joiners receive a full snapshot of every registered entity and variable, then deltas. Positions are sent as three i32 in 1/16 game units; angles as u16 fractions of 360 degrees; health as f32.
- With more than four players the host skips updates that leave all the chosen fields unchanged on the wire. It still refreshes each entity once a second to repair lost updates.
- `sync.var(name, value)`: on the host, sets a replicated variable (reliable channel) and returns it. On a client, `value` must be `nil`; it returns the current value. `sync.on_var` runs when a variable changes. At most 64 variables per mod.
- `sync.rpc` defines a client-to-host request (counts as a message name). `sync.call` sends it from a client. The host's handler decides whether to act. A guest cannot use `world.spawn`, `ent:hurt` or `ent:kill`. A guest can change or cancel hits on their own player and push that player. `player.give` reaches only the local player and works on every peer.

## Transport

Players meet in one of three ways: through Steam's relays, through a relay of Cloudflare, or directly. [ways.md](ways.md) has the choice, the offers and the relays. Everything below is the same for all three, because a player on a hidden way has a pretended address from 240.0.0.0/4 that stands for him in each place where this page says address.

Direct and relayed datagrams are UDP, one socket per session, bound to the interface the player chose (default: all IPv4 interfaces when hosting, an ephemeral port when joining). Without the player's yes to direct connections the socket takes datagrams from the relay alone. On the Steam way the main thread takes the datagrams from Steam and puts them into the same boxes. Non-blocking. A thread that belongs to the session empties the socket into fixed boxes, one per joined player and one for all strangers. The main thread takes datagrams from the boxes once per game frame, one from each in turn, within a time limit. What does not fit into a box is thrown away. limits.md, “Reading the socket”, has the numbers and the reasons.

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
20+len u64  tag: HMAC-SHA256 over bytes 0 .. 20+len-1, truncated to its first 8 bytes and compared in constant time. The key is described under [Keys](#keys)
```

- A datagram is at most 1,200 bytes. There is no fragmentation.
- Every packet, including HELLO, carries the tag. Peers without the session key cannot produce a valid packet, and the host never answers a packet with a bad tag.

### Keys

HELLO, CHALLENGE, JOIN and REJECT are tagged with the session key. The type fixes their direction, and each answer repeats the client nonce it belongs to.

Every session makes a fresh Ed25519 key pair for each game and wipes it at the end. CHALLENGE and JOIN carry the two public keys. The secret of a connection is HMAC-SHA256, keyed by the session key, over `"nextural pair 1\n"`, the X25519 secret of the two pairs (32 bytes), the public key of the host and the one of the guest. A public key that gives an empty secret is refused. WELCOME is tagged with the first 16 bytes of HMAC-SHA256 of `"nextural welcome"`, keyed by that secret.

DATA, ACK, PING and BYE are tagged with a key that is good for one connection, one direction and one turn of the 16-bit `seq`: the first 16 bytes of HMAC-SHA256, keyed by the secret of the connection, over

```
u8   1 from the host, 0 from the client
u32  turn: how often seq has gone back to 0 in this direction
u8   client nonce[16], from JOIN
u8   host salt[16], random for each admission, from WELCOME
```

So a datagram that anybody saw on the way verifies nowhere else: not when it is sent back to its sender, not for another player, not after the player has left and joined again, and not when `seq` comes round to the same number. The receiver works out the turn from `seq` and its replay window. A newer number below the highest one seen belongs to the next turn, and an older number above it to the turn before. If the tag does not match, the receiver tries the turn after that one once. So a connection that lost more than half a turn goes on.

### Receive path

The reader thread looks only at the sender's address and port and at the type byte. A joined player's datagram goes on if that player's box has room. A datagram from any other address goes on only if its type is HELLO or JOIN, the address is within its share for the frame, and the box for strangers has room. Everything else from an unknown, kicked or banned address is dropped here, before the tag is computed. The thread decodes nothing and never calls scripts. A client drops everything that does not come from the host's address and port. These drops never count towards a kick, because the sender of an unchecked datagram may be forged.

The main thread then does the rest, in this order, with no allocation before step 5:

1. Datagram length is at least 28 and at most 1,200.
2. Magic and version match. Type is 1-9. Reserved flag bits are 0.
3. `20 + payload length + 8` equals the datagram length exactly.
4. For DATA, ACK, PING and BYE, the source address and port are those of a joined peer, whose key the next step needs. Else drop.
5. The tag verifies (constant-time compare). Else drop silently.
6. The session id matches. On the host the map epoch is not ahead of the current one. Unreliable data of any other than the current or the previous epoch is dropped, but its acknowledgements count. Reliable data keeps the epoch in which it was queued and is taken in order whatever that was: after several quick map changes the two sides can be more than one apart, and a packet that is dropped without an answer would end the session.
7. `seq` is newer than the replay window's lowest value and not already seen (a 32-entry window per peer). Else drop.
8. Decode the payload for the type, checking every length against the bytes left.

A malformed packet is dropped. Each drop after step 5 counts against the peer as a bad packet.

### Handshake

1.1.0-beta.5 uses handshake 8. 1.1.0-beta.6 uses handshake 9. Handshake 10 adds Steam and the relay. 1.1.0-beta.10 uses handshake 11 for [text chat](#text-chat). **1.1.0-beta.11 and 1.1.0-beta.12 use handshake 12** for 25 players and five-bit monster targets. A host refuses a guest with another number at HELLO, with reason `version`. If the two copies have the same version label, install the same build on both computers.

Handshake 10 has the packets of handshake 9. The number is new so that games with and without the hidden ways refuse each other with a sentence instead of half working together. Handshake 9 matches things by their row in the map file. It tells everybody what the host's gates, fields, counters and timers do, and hands the whole state to a player who comes later. Lifts still work as in beta.5.

1. **HELLO** (client to host), session id 0. Send the handshake version (u8, currently 12), a 16-byte client nonce, the version of Nextural (4 u16: major, minor, patch, beta, where beta 0 is a release), the player name (u8 length and up to 24 bytes) and padding to at least 512 bytes per datagram. The packet header version is 1. A host rejects another handshake version with `version`. Version and name are there since handshake 7, so that the host can say who has which version. They are read only from a HELLO with 7 or more.
2. **CHALLENGE** (host to client). Send the client nonce, the session id (u32 LE), a 16-byte cookie, the host's SteamID64 (u64 LE, zero when Steam is unavailable and on the hidden ways) and the public key of the host for this session (32 bytes). The host truncates `HMAC-SHA256(cookie key, client address, client port, time slot)` to 16 bytes. The cookie key is random per session. The host accepts the current and previous 10-second slots. A CHALLENGE is 104 bytes including header and tag. The client ignores one with another nonce. Only the HELLO rate limiter keeps per-source state before JOIN.
3. **JOIN** (client to host). Send the cookie, client nonce, the public key of the client for this session (32 bytes), player name (u8 length and up to 24 bytes), game build hash and mod-set hash (32 bytes each), net-schema hash (16 bytes), order tag and clash tag (8 bytes each, see below). Append the claimed SteamID64 (u64 LE), ticket length (u16 LE) and that many ticket bytes. A client with Steam requests a ticket bound to the SteamID64 in CHALLENGE and reuses it for retries. If either side lacks Steam or ticket acquisition fails, send zero for both identity and length. The ticket cap is **730 bytes**. Then u8 `has` and, if it is 1, a signed statement of 110 bytes about the player’s nextural.dev account ([online.md](online.md)) and a signature of 64 bytes, made with the client's key pair over `"nextural seat 1\n"`, the public key of the host, the client nonce and the cookie. The statement names the client's public key, so only the game that asked for it can sign, and what it signs is good for this host and this cookie alone. With the longest name, JOIN uses at most 1,100 payload bytes and 1,128 datagram bytes.
4. **WELCOME** (host to client): the client nonce, the 16-byte host salt, the peer id, the peer list, the current map name, the map epoch, the session seed, then a snapshot in separate records. The list starts with an unsigned byte count, then an ID and a name length in bytes per player, followed by the name. Even 25 names of 24 bytes and a map name of 96 bytes fit in a 790-byte WELCOME payload. Or **REJECT** with a reason: `full`, `build`, `mods`, `schema`, `version`, `banned`, `busy`, `signed`, `order`, `visit`. `signed` comes after the check of the cookie when the host lets in signed-in players only and the statement is missing or wrong. Five reasons carry more, at most 1,000 bytes, and any other length or an extra byte makes the packet malformed:
   - A `full` reply gives the host limit as one byte from 2 to 25. An empty detail means the limit is unknown.
   - `version`: the host's version, 4 u16. A HELLO below 7 gets a REJECT without it, because older games accept no more bytes there.
   - `mods`: u16 number of enabled mods, then one row per mod, sorted by id: id (u8 length, up to 32 bytes), version (3 u16), the first 4 bytes of the hash of its files, u8 1 if its script stopped, title (u8 length, up to 32 bytes). If the rows do not fit, all titles are left out. If that is not enough, the last rows are, and the joiner reads how many are missing.
     A client that can take the order here sets the JOIN header's `ack` to 1. A host that can fit all the rows and the order in 1,000 bytes sets the reply's `ack` to the number of mods and appends that many bytes as for `order`. It can drop titles to make room. With a nonzero `ack` the number must equal the total, every row must be present and the order must be a permutation. Older games use zero and send the rows alone.
   - `order`: the host's load order, one mod number per byte. It must hold each number once.

   - `visit` (10) carries a complete [session offer](#session-offers).

The host allows at most 5 HELLO per second per source address and at most 25 pending joins. For ordinary joins one address may join 8 times at once and after that once every 2.5 seconds. A JOIN over that gets no answer, and a later retry of the same client gets in. The host remembers the client nonces of the last 64 admitted players. A JOIN that repeats one of them is answered with `busy`, so a recorded JOIN cannot bring a player back who has left. Join requires an exact match of game build, mod-set hash and net-schema hash. For JOIN the loader flips one bit in the [mod-set hash](layout-and-load-order.md#mod-set-hash) for each stopped script, starting with the low bit of byte 0 for mod 0. Saves keep the original hash.

JOIN carries the first 16 bytes of the schema SHA-256. After the line `nextural-net-schema 2` and its newline, the hash covers each mod’s number, id and network setting, even for mods without messages. Within each mod it covers message and RPC definitions in slot order, including the reliable flag and the fields sorted by name. The co-op slot comes last when present.

#### Load order

Mods are numbered from 0 by id in byte order. A DATA record carries this number. Two players whose load orders differ therefore understand each other. The order tag covers the load order. The clash tag covers only what the load order decides between the mods that are on. A join is refused with `order` only if both tags differ. The clash tag is made of:

- for each file that two or more mods bring, whatever their scope: its path and the mod that wins outside a campaign. A campaign mod's files count whenever the mod is on, so the order decides in every map that is not its own. Pictures and sounds (`png`, `ogg`, `wav`) are left out, because each player sees and hears his own.
- if two or more mods with `scope = global` have gameplay values, for each value that one of them sets: what comes out when all changes run in this order, once from the game's own value and once from 100. `*= 2` and `*= 3` give the same in both orders, `= 5` and `*= 2` do not.
- for each two mods that both handle `pickup`, or both `damage`: which of them comes first. Two mods with `scope = campaign` are left out, because only one campaign runs at a time. These two events can be changed or stopped by a handler. Whether a handler really does so cannot be seen from outside, so handling the event is enough. Only handlers that are there when the player joins count. One that a script adds later, for example in `map_start`, is not seen.

The gameplay values of a campaign mod are left out, because they apply only in its own campaign, and there they come last.

On `order` the page names the two mods if it can identify them and offers **Use the host's order**. [layout-and-load-order.md](layout-and-load-order.md) says what it writes. Without the button nothing is written.

#### Session offers

Handshake 12 stays in use. A guest that supports temporary sets sends JOIN with `ack = 1` and `ack_bits = 0x4e585631`. An older host still sees the request for load order. A host with no complete offer, or a guest without the marker, uses the existing replies. A fresh guest can make this request from the menu without starting scripts or a playable session. With support on both sides, any different order gets an offer. Older pairs compare just the effects of the order as described below.

After the admission checks the host may answer a mod or order mismatch with REJECT 10. Its detail contains a nonzero place number (u64 LE, below 2^46), the host name (u8 length, 1–24 printable ASCII bytes) and a u8 count from 1 to 13. Each entry in load order gives the id (u8 length, 2–32 bytes), three u16 version numbers and the 32-byte Get mods tree hash. Reject duplicate ids, invalid names, partial lists and trailing bytes. The [temporary set](get-mods.md#joining-with-the-hosts-mods) must pass the usual checks on the next join.

Hold one place for up to ten minutes from the offer. Back and Escape immediately send three copies of a cancellation on the original route. This is a JOIN with both high bits in `ack` set, the rest zero and a 24-byte body containing the u64 place and the original 16-byte nonce. Check the session, sender, place and nonce. Retire the nonce so a delayed JOIN cannot restore the place. A crash or lost cancellation falls back to expiry. Keep it outside the player list and subtract it from free capacity. A full session replies before the guest can get a ZIP. The host can choose a player marked **getting mods** and press **Give place away**. The joining game sends the low 32 bits of the place in `ack_bits` and the upper 14 in `ack`, with bit 14 set for another attempt or bit 15 for the restart. A restart cannot receive another offer. Repeated requests with the same nonce and address, place, verified Steam identity or verified account use the same place. A place gives no exemption from identity, ban, build or mod checks.

Offers and returns with an unexpired place each have a separate allowance per address of 25 at once, then two per second. The HELLO limit stays in force. Return numbers are consumed on admission and cleared on a new host session. The guest keeps the last number, its time and a hash of the code in the private file `online/visit`. This lets a guest enter the same code after a crash without taking a second place. It cannot start a join. Discard it after admission or when it reaches ten minutes.

#### What the host reads

The host's page and `mods/loader.log` say who could not join and why, for every reason. The name is the one the other game sent, in quotation marks and with any quotation mark in it replaced. An address is never written. A game older than handshake 7 sends no name before the refusal, so it is called Somebody. The host tells no more than this, so that nobody who has the join code can fill the page or the log, or hide the others:

- the same name, address and reason once in 30 seconds, one address 4 times at once and then once a minute, and all together 4 at once and then one every 5 seconds.
- a banned address twice at once and then once in 10 minutes, whatever names it sends, and the same name in a row only once in that time. So the host also reads who else in that home cannot join. It is not told at all if its handshake version is another one.
- `version` has a count of its own, 4 at once and then one every 30 seconds, because it is answered before the address is proven and the name can be invented.

The log takes 50 of these lines per session, and another 50 for `version` and `banned` together, then one line that says that no more follow.

#### What the joiner reads

On `version`, the game shows both versions if it knows them and says which player needs to update. If the labels match, this build tells the guest that the network versions differ and asks both players to install the same build. On `schema`, it says “Refused: one of the mods started differently at the host. Both of you start the game again, then try once more.” On `signed`, it directs the guest to **Account**. On `banned`, a guest who came without Steam and without an account reads that the host has banned him or somebody else in his home, and that Steam or an account shows who he is (`nx_net_unproven`). Everybody else reads that the host has banned him.

The page lists missing mods and tells the player with an older version to update. **Back** keeps the list and **See why** opens it again. **Get mods** uses the signed list as usual. The host cannot supply a download or switch on a mod. Install and enable the mods you need, including their requirements. If your version is newer than the host's, ask the host to update.

The menu checks the folders for the next start separately from the running mods. When the host sent a complete order and it differs from the new load order, **Use the host's order** offers to take it before restarting. At this point scripts have yet to run, so the menu cannot tell whether a difference will matter. It keeps your own order as described in [Load order](layout-and-load-order.md#the-order-of-a-host). With an older host or a list too long to carry the order, a clash can still come to light only at the next join.

The menu resolves the proposed order before writing it. If a conflict would switch a different mod on, the player has to settle it first. When the host's list is incomplete, compare the remaining mods with your friend. You can try again once the known differences are settled. The game never guesses the missing order.

**Start & join** and **Use the host's order** save the code in `mods/join.txt`. The game starts again once. When it cannot restart itself, choose **Save code** or accept the order, then restart by hand. **No**, **Cancel join**, **My order back** and a new attempt clear the pending join. Mods you installed or enabled stay that way.

The game reads and removes the file before it tries the code. A short code goes on without a question. A long code contains an address, so the game asks first whether to connect directly, and **No** abandons the join. An older file containing just a code opens the Join page and waits for a click. The normal join checks still apply. If the session has gone, the page says so. A refusal never restarts the game by itself.

When taking a host's order the game records which file it wrote and keeps the previous order for this attempt. If the restart or join fails, the previous order applies on the next start unless you have edited the file. Your original `loadorder.mine.txt` survives a switch between hosts.

What the other side sent is shown only in fixed places inside the game's own sentences. A mod title from outside keeps letters, digits, single spaces and `'&+-` and is cut at 32 characters. An id is checked like a folder name.

After checking the cookie, the host passes a nonempty ticket and nonzero account claim to `BeginAuthSession`. A synchronous OK reserves one pending join for **5 seconds**. Retries from the same endpoint and nonce share that reservation and deadline. The host waits for Steam callback 143 (`ValidateAuthTicketResponse_t`) before checking bans or sending WELCOME or REJECT. A successful response for the claimed `m_SteamID` verifies that account. With Family Sharing, `m_OwnerSteamID` names the lender. The borrower’s `m_SteamID` remains the ban key. [Steamworks authentication and callback fields](https://partner.steamgames.com/doc/api/ISteamUser#ValidateAuthTicketResponse_t)

A missing, oversized or synchronously rejected ticket, a failed validation or an expired wait uses unverified IPv4 admission. A mismatched ticket length is malformed. Once a ticket has started validation, its account claim is reserved while that join is pending or connected. Another endpoint claiming it, or the host’s own ID, uses IPv4 admission. The 25 pending slots include admitted joiners awaiting their first authenticated transport packet. Further joins receive `busy` while these slots are full.

The client retries after 500 ms. After the first second each retry adds up to 255 ms from a changing byte of its nonce so guests sharing an address do not keep retrying together. It allows 10 seconds for CHALLENGE and a fresh 55 seconds for WELCOME or REJECT. After 8 seconds waiting for admission, it sends HELLO again to renew the cookie. Only the same session and host public key can renew it. This keeps the original deadline and ticket. The first eight guests behind one address can join together and the 24th can pass the same rate check after 40 seconds. With a prepared socket the first wait counts from `open_at` for up to 45 seconds after the join began. A pending client consumes no peer ID and appears in no peer list. The host calls `EndAuthSession` on failed validation, timeout, rejected admission, revocation, disconnect and shutdown, once per successful begin. A late failure for a verified peer immediately switches it to IPv4 matching and kicks it if its address is banned. This kick adds no ban. The client cancels its ticket on leave or failed join.

### Kicks and bans

The host can open **Players** directly from the pause menu. Keep all 24 names in fixed positions while other players leave. Bind each action to the same connection, even if another player takes the same slot and name. Mute suppresses chat before display and forwarding. It ends on departure. The menu's **Kick** allows a return. **Ban**, a script kick, a flood kick or a bad-packet kick creates a ban. A normal leave, transport timeout or shutdown creates none. The host loads `mods/bans.txt` at session start and replaces it atomically after each new ban or menu removal. Clients never open it. Each line holds one record, with an unsigned decimal Unix timestamp in seconds and the full sanitised player name (including internal spaces).

```text
steam <SteamID64> <unix time> <name>
ip <a.b.c.d> <unix time> <name>
account <32 hex digits> <unix time> <name>
```

A player whose statement was checked matches the bans by the number of his nextural.dev account, from any address. A ban records that line and, for 24 hours, his address, so that he cannot come back at once without his statement. The list of bans shows both as one, and removing it removes both. A signed-in player at the same address gets in.

On the Steam way Steam itself proves the SteamID64 of every datagram, so a player there is a verified peer without a ticket, and a ban writes the `steam` line. If he comes again with the same SteamID64, his old seat is freed at once. If his Steam ends and he takes back his old seat over the relay, the new seat remembers the SteamID64 of the old one, and a ban still writes the `steam` line. On a hidden way the `ip` line holds the pretended address (`ip 243.18.7.99`), which stands for his household for 24 hours and says nothing about his real one.

A verified peer matches its SteamID64 from any address. Steam bans last until removal or capacity eviction. Unverified peers match IPv4 bans for **86,400 seconds** from the recorded time (`NXN_IP_BAN_SECONDS`). A verified ban also remembers its source IPv4 for that interval within the hosting session. Only the account key is persisted for that ban. Verified housemates can join from the same address.

The host retains up to **1,024** bans. A new ban evicts the oldest IP ban first, then the oldest Steam ban if all remaining bans are account bans. When a session starts, expired IP records are left out and the file is written again without them, so an address is kept no longer than until the next session after its 24 hours. A file without expired records is not written at that moment. Blank lines, `#` comments and unknown or malformed lines retain their original bytes. The loader logs one diagnostic per load containing malformed lines and ignores those lines for matching.

The file limit is **128 KiB**. An oversized file stays untouched, the host logs the condition and uses session memory until the next host session. A failed write or a rewrite that cannot fit the preserved bytes leaves the previous file intact. Replacement uses a flushed temporary file in the same directory.

### Channels

- **Unreliable-sequenced:** a packet older than the newest one seen from that peer is dropped.
- **Reliable-ordered:** the payload starts with a u16 reliable sequence. The sender resends until the packet is acknowledged through `ack` and `ack bits`, after max(100 ms, 1.5 × round-trip time). At most 64 reliable packets are on the way to a peer; over that, `net.send` to this peer returns `false`. A send to `"all"` fails only when no peer has room. For a peer that is behind, up to 192 more packets wait at the sender, and beyond that he is dropped, so one joiner who answers nothing cannot stop the messages to the others. A packet unacknowledged for 20 seconds drops the peer. The receiver delivers reliable packets in order and holds at most 64 out-of-order packets.

### DATA payload

A sequence of records:

```
u8  record kind: 0 mod message, 1 sync snapshot, 2 sync delta, 3 sync var, 4 rpc, 5 system
u8  mod number (index of the enabled mods sorted by id, the co-op layer last)
u8  message slot (index in that mod's definitions)
u16 record length
... record body
```

System records (kind 5) carry map changes, seeds, peer list updates and the statements of signed-in players, and come only from the host. A record whose kind, slot or length does not check out drops the whole packet.

### Map changes

The host's map decides everyone's map. The host announces a map by a new map epoch and a reliable system record with the map name and the new seed. After the end of a level he announces the next map as soon as it is chosen, before his own game fades and loads, so all games load at the same time. In every other case, such as a new game, a loaded save or a restart, he announces the map when his game loads it. A map that was announced when it was chosen is not announced a second time.

A client whose level has ended goes on to the announced map through the game's own `map.choose_next`, as the host does, and keeps weapons and ammunition. After the last map of a campaign the announced name is `ending`. It is no map: the client shows the end screen and stays in the session until the host starts another map.

The name must be a base map or a map of the shared mod set. Anything else ends the session on the client. The client's BYE then carries the reason `map`. The host hands it to its own scripts and names the cause on screen, and tells the other players only that this one left.

A floor of an endless campaign is made by each player's own loader, and another version of Nextural may make another floor from the same seed and number. Its name therefore travels with a mark, `.` and the version of Nextural, for example `bottomless__89abcdef_12.1.0.1`. A client follows only if the mark is, byte for byte, that of its own version. It takes the mark off before it uses the name and never shows it. Version 1.0.0 sends no mark and does not know a name with one, so the session ends on whichever side is the client. The mark is not a hash of the floor, because the last digits of a texture position differ between the maths libraries of two systems. All other maps travel without a mark. The [handshake](#handshake) still has to match.

The low three bits of the map seed carry the host's difficulty, 0 to 5 or 7. The value 6 means unknown, and the joiner then keeps its own. A joiner on the title screen, or one whose running difficulty differs, enters the map through the game's own `episode.start` with that difficulty. That call ends the title demo, which would otherwise go on steering the player. Bit 3 of the seed says that the host began a new game. The joiner then enters the map through `episode.start` too, so nobody brings weapons from the game before. A joiner already in a map at the same difficulty gets the new map name and `game.state` -3, as in a normal level change.

The game's level lookup returns 0 both for a name it does not know and for the first level in its list. The loader therefore accepts the first level, `e1m1`, by exact name (`NX_FIRST_MAP`). Every other base map still needs a positive index.

### Co-op layer

`nx_coop_define` registers seventeen messages in the last slot, `_coop`. With 256 enabled mods there is no slot left for co-op. The messages pass the same schema checks as mod messages and have their own [rate limits](#rate-limits).

| Number | Message | From | Channel | Content |
|-|-|-|-|-|
| 0 | `people` | everyone, 30 times a second, 10 times while the game stands still | unreliable | One `blob`, see [below](#the-people-message). The host selects entries for each guest in larger games |
| 1 | `beasts` | host, at most one a step for each client | unreliable | One `blob`: what monsters do now |
| 2 | `meet` | host | reliable | One `blob`: the monsters of this map, see [below](#the-monster-messages) |
| 3 | `ready` | both | reliable | `u32` guest load, `u32` round, `u32` sequence. Zero means the host has sent the monsters and map pages. A guest asks the host to confirm its place with the position stamp plus two |
| 4 | `gone` | host | reliable | One `blob`: monsters that died or were removed, and how |
| 5 | `hit` | client | reliable | One `blob`: damage that the client did to monsters |
| 6 | `ended` | everyone | reliable | `u8` how, `u32` round, `u8` seconds, `u8` who. The end of a level and the way to the next map, see [below](#the-end-of-a-level) |
| 7 | `use` | everyone | reliable | Kind and start position of a switch, trigger box, key or other pickup that sends a tag, `u8` round, `u8` turn |
| 8 | `ride` | everyone | unreliable | `f32` path frame, `u8` round and `u8` state of a lift, or of a key door or use door beside the sender. State: 1 stands still, 2 up or open, 4 held by somebody below it |
| 9 | `acts` | host, when something happens | unreliable, shots sent three times, the rest twice. Above four players, shots twice and the rest once | One `blob`: shots, sounds and wounds of monsters |
| 10 | `touch` | host | reliable | One `blob`: damage and pushes that a monster in the host's game gave to the body of this client |
| 11 | `heard` | client, at most every second step | unreliable | Which `beasts` arrived: `u16` number of the newest one, `u32` with one bit for each of the 32 before it, `u8` round |
| 12 | `impact` | client | reliable | Break or shot operation in the client's game |
| 13 | `world` | host | reliable | Pages for a new player, accepted operations and corrections |
| 14 | `phase` | both ways | unreliable | Damage, health and repeated operations |
| 15 | `gear` | both ways | reliable | Dynamite, operation 10 |
| 16 | `chat` | guest to host, host to everyone | reliable | One `blob` per line |

#### Text chat

The record is a `u8` sender, a `u8` length and exactly that many bytes of text. No terminator. The sender, host and receiver accept 1 to 120 printable ASCII bytes (32 to 126), with at least one character other than a space. They discard a bad line in full.

A guest puts zero in the sender byte and sends only to the host. The host takes the player number from the connection and sends the numbered line to all ready guests, including the writer. For its own lines the host puts 1. A guest accepts chat only from the host. The name comes from the player list. A line from a player who has yet to be ready or has left is ignored.

The sender and the host each allow five lines per player in any ten seconds. Extra lines are dropped quietly. The usual [traffic limits](#rate-limits) still apply. Switching chat off hides it locally. A host who switches it off still passes messages between guests.

Chat stays in memory for the session. Keep the text out of logs, crash reports, recordings and script events. Only the setting and key go in `mods/chat.txt` (default `on T`).

#### The map messages

Handshake 9 keeps the twelve message numbers of beta.5 and adds four `blob` messages. The host is player 1. Guests are players 2 to 25. The host keeps a separate copy of the map changes and a page number for each guest while they join. If a guest leaves, the others keep their place. The host starts a new round with fresh objects when it reloads after dying.

Little endian, up to 1,000 bytes. Each blob starts with 21 bytes: `u8` operation, `u32` round, `u32` guest load, `u32` step, `u32` milliseconds on the sender's clock (16 bits are used up to operation 7), `u16` 0 and `u16` 1. Operations 12 to 19 are refused.

Before anything else both sides send operation 8, the number of rows and a SHA-256 of the placements. If the two differ, or one side has none, the guest keeps the map to himself: no page is used, and things are matched by kind and place as in beta.5.

Except for the bitmaps each entry starts with the zero-based `u16` row in `map.zone` (0 to 4094, counting skipped rows) and `u8` kind from `mod_coop_breakables.h`. One operation per blob, whole entries only. Sizes include the row and kind.

| Operation | Bytes | Remaining fields |
| --- | --- | --- |
| 1, `world` | 512 | One bit per removed or broken object without a drop, low bit first. The last bit must be clear |
| 2, `world` | 20 or 32 | Saved state. `u16` turn, `u8` flags, `u8` cooldown, `f32` health or path frame, `i32` steps, `i32` repeats, `u8` drop. A drop adds three `f32` coordinates |
| 3, `impact` or `world` | 9, 11 or 21 | `u16` new turn, `u8` player, `u8` drop, `u8` shot number, `u8` shot kind (13 if unknown). A shot switch or door adds a nonzero `u16` request number. A drop adds XYZ as in 2 |
| 4, `world` | 20 | State as in 2. A shot switch or door uses the repeat field for a refused request number, zero otherwise |
| 5, `phase` to host | 9 | `f32` damage so far from this player after armour, `u8` shot number and `u8` shot kind |
| 6, `phase` from host | 11 | `f32` remaining health and `f32` damage already counted for this player |
| 7, `phase` | As in 3 | A copy of 3. Guests can repeat breaks here. Only the host can repeat switches here |
| 8, `world` or `impact` | 34 | `u16` rows, 65,535 for none, and 32 bytes of SHA-256 |
| 9, `world` | 512 | One bit per row that is gone: monsters, tagged rocks (`xDeco` with more than 1,000 health) and one-time triggers for a sound, a quake, smoke, an explosion or a mark |
| 10 and 11 | 22 or 34 | Dynamite: planted, taken back, blown up, and what lies there when a player comes. Each player has 96 records and 32 live sticks of his own |

Flag 1 means open, off or unlocked, 2 stopped or asleep, 4 broken or gone. Cooldown is at most 15 steps. A drop is zero or an index from 1 to 15 in `drops` in `mod_coop_breakables.c`. No tag, class name or address comes from a guest. The host checks the sender, placement and generation. It checks nearby objects, recent shot directions, aim and nearby explosions. A player can still lie about aim. A guest has 96 records per second and up to 192 waiting while the host is paused. A repeat of a request that still waits takes no place of its own.

The shooter runs the action immediately. A final break has turn 1. The host allows 750 ms for a missing shot record. When a large generator goes down, all wall generators of the level break with it in each game. Once one is down at the host, he takes the break of any wall generator without a shot, since his own game may be paused or behind. A ray can hit anywhere on the pane's current box. For a crate with a drop, the host checks that the drop lies within 1,024 units of its crate and checks aim at the drop. Only the winning roll gives a pickup. Tagged panes, wall generators and large generators (kind 43, `xBigGen`) repeat their result every half second after the first two copies. If the host refuses one, the guest reloads the map to restore collision.

A shot switch or a door operated by a shot uses `impact` and `world`. The shot in `people` lets the host check the hit. Replaying it never turns the switch a second time. A hand switch or a correct keypad code uses `use`, even when it opens a gate for everybody. The map pages can restore the gate or exit lock without pressing the switch again. Lifts still use `ride` and only `ended` counts players at the exit.

The host decides each switch request once per player, placement and load. A later turn waits for a missing request and the switch's 15-step delay. The guest keeps up to eight turns per switch and retries the oldest unanswered request first. It waits out the delay before replaying each turn it has yet to send to the map. A correction restores the switch and its receivers silently, even if a receiver ignored the tag. The guest discounts elapsed steps from the delay and keeps any further progress in the same direction.

**The host is right.** Exit buttons, fields, timers and counters (kinds 12 to 14 and 39), gates that a number opens (40, `xPathDest`), decorations that a number takes away (41, `xHardDeco`) and trigger boxes that a number wakes (42, `xTrig`) do not listen to numbers sent in a guest's own game. The host tells them with operations 2 and 4, and the guest gives the thing the game's own message, so that it moves and sounds as usual. Every half second the guest compares, and puts right what has been different for one and a half seconds. Three things stay with the guest: a number that a script of his own game sends, a timer named `own` and what hangs on it, and a field that he shut behind himself, also through a timer. A field that the host shut behind himself is told as open.

When a script sends a number, its fields, timers and counters belong to each game alone from then on, together with every field, timer and counter that hangs on them. This lasts until the map loads again. If the script ran at the host, the host sends flag 7 with all other fields zero, and the guest's own numbers count again for that row. If it ran at the guest, he ignores what the host says about these rows. The Outposts level Two-Man Rule needs this: its script shuts one wing for each player. Gates, decorations and boxes always follow the host, so nobody stands before a gate that a script of the host opened.

A guest gets operation 9 on arrival and again whenever such a row goes at the host. On arrival the thing goes quietly, later with its usual effect. A counter or timer that had already gone off starts the movers, fires, turrets and music that hang on it.

Kinds 40 to 42 come only from the host, only in operations 2 and 4, with turn, cooldown, steps and repeats zero. The value is zero except for the path frame of a gate. The flag is 2 for a gate that waits, 4 for a decoration that is gone, 1 for a box that is awake, else zero.

Only the host sends a counter (kind 39), in operations 2 and 4. The steps field holds the remaining count, at most 1,000,000. A spent counter has flag 4 and count zero, one that belongs to each game has flag 7 and count zero. All other fields after kind are zero. A locked exit uses its original local tag. If the guest cannot restore the lock or a live counter safely it rejoins the map.

Guests retry outstanding requests after half a second with the same number. Repeats and damage leave 24 of the 96 records per second free for new actions. Damage travels at most four times a second per object. The host counts only the increase. A newer clock stamp wins for health, including across wrap.

After `meet` the host takes one copy for this guest. It sends the bitmap first, then up to 49 saved states or 30 drops per page. Five hundred plain breaks fit in one 521-byte blob. A full queue waits. The guest applies the pages together at the first step after the matching `ready`. Without a matching bitmap the guest keeps local drops and plays these objects locally. Changes since the copy follow it. A late join restores receivers without playing old blasts or sending the tags again. The high bit of a repeated `use` marks history, including triggers and pickups. A receiver covered by the pages ignores that delivery for up to 60 steps to allow for delayed switches.

For damage to monsters, ordinary `hit` has number zero. A guest that set off an explosion waits for the host to confirm who broke the object, then sends one `hit` with its row plus one as the number. Only that player can claim that blast, once. Replay still lets the local game decide damage to its own player.

#### The end of a level

`how` is the value of the game's `level.end`: 1 ends without a scene, 3 is the exit button with the fist and the glass, 5 the short fade of an exit zone. 0 stands for the way to the next map. Any other value is dropped, and so is an `ended` with another round or a `who` above 25.

Unless the host chose **Exit ends at once**, the first player to reach the exit waits for the others. The loader takes `level.end` back, the player goes on playing, and the others get the time that the host has set (**Exit waits** on the Multiplayer page: 0, 10, 20, 30 or 60 seconds, or without a limit). The host starts with 10 seconds. With more than four players an unlimited wait lasts at most 60 seconds. The setting is kept in `mods/exit_wait.txt`.

| Sent by | Message | Meaning |
|-|-|-|
| client | `how`, 0 s, `who` = himself | I am at the exit |
| client | `how`, 0 s, `who` = 0 | The world of my game ended the level, not a player |
| host | `how`, seconds, `who` | This player was the first at the exit. The level ends after these seconds, 255 means that there is no limit |
| host | `how`, 0 s, `who` | The level ends now. `who` was the first at the exit, 0 for an end by the world |
| client | 0, 0 s, `who` = himself | I have pressed fire on the end screen |
| host | 0, seconds left, `who` | This player has pressed fire on the end screen. Only the first press starts the clock |

- The host decides. The level ends when everyone still on their feet is at the exit or the time is over. The exit skips players who are dead, [down](../sdk/multiplayer.md#mark-a-player-down) or still loading. A player whose packets stay away counts as he was last heard, until the session gives him up, so a short gap in the line ends nothing. If the first one leaves the session, another one at the exit takes his place and the host says so. If there is none, the level goes on.
- An end by the world, such as an `exitmap` that a dying boss or a script sets off, ends the level for all at once. An exit that a player set off by hand or by walking into it counts as his: the loader looks at who used a switch or trigger box in the 3 steps before.
- Health that a player loses while he waits at the exit comes back in the next step. Only a blow that takes all of it at once still kills him.
- Only a player who used the exit button within the last second sees the fist and the glass. Everybody else gets the short fade. The game stands still behind an open menu, so the loader closes the menu when the level ends.
- On the end screen the next map starts when all have pressed fire, or 10 seconds after the first one did. With **Exit ends at once** it starts with the first one. The host's game then chooses the map. After the last map of a campaign the line on the screen says that the campaign ends, and in the game's own episodes, whose order the loader does not know, that it goes on. While the way to the next map is on, another press does nothing, so no level is skipped.
- When the session breaks off while a player waits at the exit, his level ends for him alone.
- A player who comes late gets the time left even while the host has the menu open. If a guest pressed the exit before learning the round, the guest repeats the request when `ready` confirms the round for this load.
- Guests wait for the host to end the map, even when their last list shows nobody left to wait for. The host counts a paused player who is alive.
- On the end screen the host counts everyone on the map, including dead players. It tells the guests about each press and repeats the list for a late arrival. A press that comes with the end of the level counts once the end screen opens. If the last ready player leaves, the clock stops until someone else presses fire.
- A vote can reach the host before the player's first position. Until the host confirms the vote, the guest can press fire again every half second. The host counts each player once.

#### The `people` message

Little endian. `u16` time of the sender in milliseconds, `u8` number of entries, then the entries. A client sends one entry, the host a selection of players for each guest above four, otherwise every player it knows. The id in the entry of a client is ignored: it is always the peer that sent it.

| Offset | Type | Meaning |
|-|-|-|
| 0 | u8 | peer id, 1 to 25 |
| 1 | u8 | age of this state at the time of the message, in steps of 4 ms. 0 for the own one |
| 2 | u16 | 1 in the map, 2 up, 4 paused, 8 at the exit, 16 crouched, 32 in the air, 64 aiming, 128 kicking, 256 in the menu, 512 no answer, 1,024 stands on something that moves, 2,048 is pressing something, 4,096 waiting for a clear start |
| 4 | u32 | map load counter |
| 8 | 3 × f32 | the feet, 128 units higher. Only with bit 1, as everything below. Finite and within 1,000,000, else the rest of the message is dropped |
| 20 | u16 | heading, 65,536 to the turn |
| 22 | i8 | up and down, in steps of 0.0125 |
| 23 | u8 | low half: number of the weapon in the hand. High half: counts the hits he took, so that a hit is seen even when a message is lost |
| 24 | u16 | health, at most 9,999 |
| 26 | u16 | only with bit 1,024: which lift or moving piece, 16 bits of a hash of its kind and start position |
| 28 | 3 × i16 | only with bit 1,024: his place seen from that piece, in steps of 1/8 unit |

Flag 2 means the player is up. A player who is down still has health, but flag 2 is clear.

An entry has 8 bytes without a map, 26 in it and 34 on something that moves. A full list of 25 riders takes 854 bytes including the header and an empty shot count.

With more than four players the host skips the recipient’s own pose. It fills the list with new arrivals, map loads, changes of state and entries due for a refresh first. Nearby players come next. Players beyond 2,400 units can wait 132 ms and those out of sight beyond 600 units can wait 300 ms. An unchanged pose needs only a refresh after 420 ms so that a lost update can heal. After a successful send the next list starts after the last player included, even while the host is loading. Before adding shots the host sets a soft limit of one eightieth of the guest’s per-second target in bytes, with at least 76 bytes. While the host loads, the minimum is 79 bytes so that two riders fit beside the host. Shots use the remaining space.

Only a guest can report a wait for a clear start. It sends bits 4,096 and 1 alone. The guest can receive map state while waiting. Other games draw no body for that guest and ignore shots from it.

Once the guest has a place, it asks for confirmation with `ready`. The host echoes the sequence only after seeing a position at least that recent without the waiting flag. The guest checks the load, round and sequence before sending hits, uses, charges, changes to objects or exits. Map proofs and chat can still go through. The host can hold up to 32 actions and 8,000 bytes per waiting guest for messages already on the way.

The guest keeps a count for each map row. In a large game it waits for the host to report the same use before sending a second press of that switch with the next turn number. It sends waiting requests in order, one every three steps, and tries again after at least 60 steps without a reply. The host checks the turn so a retry cannot press a switch twice. A new map or a departure clears the queue.

A player on a lift is drawn on the receiver's own copy of that lift, at the place the last two fields give. The copies in two games are never at the same height in the same moment, so a body at the height from offset 8 would sink into the platform or float above it. When he steps on or off, the body glides from one way of counting to the other within about ten steps.

Bit 2,048 is set for 400 ms after a player used a switch or a door. The others see him put the weapon away, step up to it and reach out. The scene of the exit button, the fist and the breaking glass, comes from the value 3 in `level.end` and is only for the player who pressed: the loader never writes 3 into another game.

Behind the players come the shots of their guns, a `u8` count followed by the entries. Each shot goes into two messages because a message can be lost. The host passes a client's shots on to the other guests. Each copy counts only when it fits in the 1,000 bytes and the sender queues the message for that player. Player shots expire at 600 ms. The host also counts copies of monster shots separately for each guest and drops any over 700 ms old.

| Offset | Type | Meaning |
|-|-|-|
| 0 | u8 | peer id |
| 1 | u8 | kind, in the order of `NX_SHOT_...` in `mod_coop_wire.h`. The last one says that a stick of dynamite blew up at this place |
| 2 | u8 | counts the shots of this player. A number that is not newer than the last one is dropped, unless 1.5 seconds have passed |
| 3 | u8 | age, as above |
| 4 | 3 × f32 | where it began |
| 16 | f32 | speed per step, above 0 and at most 1,000 |
| 20 | u8 | number of pellets, 1 to 26 |
| 21 | n × (u16, i16) | heading and tilt of each pellet, 65,536 to the turn |

#### The monster messages

Little endian. All six begin with the same five bytes: `u8` round, `u16` number of the message (counts `beasts` for one client, blast source in `hit`, 0 in the others), `u16` time of the host in milliseconds. Then come entries until the end of the message, at most 1,000 bytes. When one entry is wrong or something is left over, the whole message is dropped.

An entry begins with `u16`: 9 bits number of the monster, 1 bit that turns over when the host uses a number again, 6 bits for the message. A place is 3 × 24 bits in sixteenths of a unit, a heading 65,536 to the turn.

| Message | 6 bits | Then |
|-|-|-|
| `meet` | 0 alive, 1 its corpse lies there, 2 to 4 it is gone already | `u32` number of the object in the host's map, `u8` length and name of the kind, place at the start, place now, `u16` heading, `f32` full health, `f32` size, 3 × `u16` colour in 1/4,096 |
| `beasts` | which groups follow | place, `u16` heading of the body, `u16` picture of the move in 1/32, then the groups |
| ... 1 | | `i16` state, `u16` first and `u16` last picture of the move, `i16` pace, `u8` whether the move is at its end |
| ... 2 | | `i16` tilt |
| ... 4 | | 4 × `i16` rotation, for kinds that turn freely |
| ... 8 | | `i16` roll, `f32` pulse, 3 × `f32` parts that move by themselves, such as arms and turrets |
| ... 16 | | `f32` health, `i16` height above its place, `u8` flags (1 shown, 2 without its gun, 4 without its head, 8 looks at a place, 16 asleep), `u8` the player it is after in the low five bits and how it ended in the high three, `u8` rest of the flash of a shot, `u8` rest of the flash of a hit |
| ... 32 | | nothing. It moved at once, for example through a teleporter: do not glide |
| `gone` | 1 fell, 2 burst by its own way of dying, 3 blown apart by the hit, 4 removed without a death. Plus 32 when its number went off in the host's game: the guest then sends that number too, for things the map pages do not cover | `u8` player who did it, `u16` time |
| `hit` | 0 | `i16` part of the body, -1 to 1,000, `f32` damage above 0, at most 10,000 |
| `acts` | 0 or 4 shot, 1 sound, 2 wound | `u16` number of the act, `u16` time. A shot: name, `u8` low four bits of the target and four high bits for the pellet (add 16 to the target for act 4), place, 3 × `i16` speed, 4 × `i16` rotation, `f32` damage, life and one number that some shots need. A sound: name, `u8` loudness. A wound: `f32` damage |

`touch` has no bits: `u16` monster or 512, `f32` damage, 3 × `i16` push.

What the host sends of a monster:

- For each client the host remembers which groups of which monster he has confirmed with `heard`. A group that changed is in every message about this monster until a message that carried it is confirmed. So after a break in the line, however long, the first message that gets through brings everything that the client missed: deaths, moves and health. A client confirms a message only when it knows all monsters in it, so nothing is confirmed that it could not use because `meet` was still on its way.
- With up to four players a monster that moves is due after 28 ms within 1,200 units or when targeting the recipient, 45 ms within 2,600 units and 62 ms beyond. A resting monster gets a refresh every 1.5 seconds.
- Above four players the host leaves out unchanged monsters once their state is confirmed. It sets aside 38% of each guest’s co-op target for monster movement. The batch fits the upload credit left after earlier records, including shots. Nearby guests within 160 units of each other can share a sight check for up to four seconds. This affects only the timing of movement. Monsters targeting that guest keep priority. Other changes are due after 45 ms nearby, 95 ms in the middle distance, 250 ms far away or asleep and 650 ms behind cover. The host spreads the guests over alternate steps and resumes where a full packet stopped.
- The host sends deaths and hits before routine movement. If a guest has less than 55% of the co-op allowance left, the host skips that guest's movement update for this step. This leaves room for switches and keys. Other guests still get their updates.

Rules on receive:

- Every message except `people` carries the round number of the current map load. Another number is dropped. Between the host's new start of a map and the client's own load, the client drops everything except `people`.
- Every number of a monster message is checked while it is read, in `rust/src/coop/mod.rs`: finite, inside its range, names only from letters, digits and `_`, at most 32 long. The client makes a monster only when its name is on a fixed list of 74 monsters in `nx_engine_is_beast`, and it looks there before the game makes anything. Making an object to ask it what it is would be too late: some of the 400 classes of the game cannot live outside their own map, and one of them, `xConveyor`, ends the game as soon as it is made this way. A shot is made only when the name is a shot of the game.
- A `beasts` that came twice is dropped. One that was overtaken still counts for the monsters of which nothing newer is known. An act that was already done is not done again.
- Of all this a client can only send `hit` and `heard`. The host takes hits from everyone who is in its session and in this round, also from a player of whom it has heard nothing for some seconds, because `hit` is reliable and arrives after a break. It drops one when the number of the monster is not in use, was used again since, or the monster is dead, and the log counts these as refused. `heard` changes only what the sender himself is told. The damage then goes through the game's own routine, with the body of that client as the one who did it, so armour, weak spots, pain and death are decided by the host's game.
- Shots are only a picture, and a picture must not stop the game of another player. A shot below the minimum speed for its kind is dropped. When a mod slows shots of that kind, `slowest` in `mod_coop_shots.c` lowers the minimum by the largest proportional reduction. Each player has a budget for shots, all players together have one three times as large, and the monsters have one of their own. A shot above the budget is neither shown nor passed on by the host. When too many shots are alive, the oldest are removed. The numbers are in `src/loader/README.md`, including the limit of 60 pellets shown in one step. A volley that does not fit waits for a later step, up to 600 ms.
- A `use` must name a kind from a fixed list and match an object of the receiver's own map within 8 units of its start position. The host checks this before it passes the use on or remembers it, and uses the start position of its own object from then on. The host takes 24 per sender per second, and at most 24 of one sender wait at a time. A client takes up to 192 from its host, which has already limited them. One runs per step. `turn` counts how often this object was used before in this round, as the sender knows it, modulo 128. When the receiver has counted further already, two players pressed at the same moment: that is one press, it is not carried out again and not passed on, so a door does not open and close at once. The count of the receiver becomes that of the sender plus one. Trigger boxes and pickups have no count. When the host repeats a use for somebody who comes late, `turn` is his own count plus 128, and the use is always carried out. The sender may stand anywhere: he reports his own position, so a check of the distance would stop no cheater, but would drop the uses of a player whose last position was lost.
- What the host passes on for a joiner never takes the share of its own messages. It passes a `use` or `ride` on to a player only while at least half of that player's allowance (limits.md, "Outbound per mod per peer") is free, and one per cent more for each one that the same sender has had passed on in this second, up to 90 %. So the rest goes to the quieter senders first. A remembered `use` waits and is sent later; a repeating trigger box or a `ride` is left out.
- Waiting uses are carried out and passed on in turn, one of each sender, and the uses of one sender stay in their order. So a sender with many uses delays only his own. What happened before a player came is a turn of its own.
- `ended` is sent again in the next frame if there was no room for it. The host uses the sender of an `ended` as the player at the exit, whatever `who` says.
- The host remembers up to 1,024 uses of the round and which player has heard which, and repeats them to a player who joins late or restarts. Repeating trigger boxes are left out. It keeps at most 4 uses of one object, and at most 2 once the list is half full. When there is one more, two are dropped, and each player still hears an even or an odd number in all as before, so a switch with two positions ends up in the right one for everybody. Uses beyond 1,024 go only to the players who are there.
- The kinds for `use` are `xSwitch`, `xSwitchUse`, `xActivator`, `xNumPad`, `xLiftCall`, `xTargButton`, `xPathButton`, `xPathUse`, `xDoorUse`, `xDoorUseStay`, `xTrig` and `xTrigMulti`, and for keys and other pickups `xItem`, `xWalkItem`, `xFixedItem` and `xKeyCard`. These are the names the running game gives its objects. `world.find("*")` shows them to any script.
- While a game repeats the use of another player, an `xTimeTrig` whose `wname` is `own` and whose tag the used object sends does not hear it, for 60 steps or until the own player uses the same object.
- A key counts for everybody. The games of the other players take their copy for them as soon as they hear of it, wherever they and the key are, and try again four times a second while the game refuses it or the player is dead. Scripts get no `pickup` or `pickup_taken` for that. Any other pickup is a `use` only when it sends a tag and is gone after the touch, so somebody who touches it with full hands tells nobody. The receiver sends that tag, leaves the thing where it lies and takes the tag away from it, so it goes off once in each game and everybody can still take his own. A `use` for a pickup without a tag is dropped.
- A keypad (`xNumPad`) is a `use` once, when its code is right. Single digits stay in the game of the player who types. The game takes the bit 2,048 of `ent.flags` away from a keypad that has been solved, and the loader looks for that every eight steps. The receiver sends the tag of his own keypad and takes it away from it, so the gate opens once in each game, whoever types.
- Before a game repeats the `xTrig` or the pickup of another player, it looks for force fields (`xEnergyDoor`) that are off and would be switched on by it, directly or through up to seven `xTimeTrig`. They lose their tag in this game until the map starts again, so they stay off here. The field shuts only for the player who walked into the box or took the thing himself, and nobody is shut out of a fight. A field that is on keeps its tag and opens as usual.
- A lift (`xVator`) moves as the host's copy does. The host counts everybody who stands on it, the clients by bit 1,024 of `people`: it starts for a client as for the host himself, 12 steps after he stepped on it, and stays at the top while anybody is on it. While it is away from its place at the bottom, and one second longer, the host sends its `ride` ten times a second. The client's lift runs by itself and only leans towards the host's: up to 6 frames of difference stay, above that it runs at most a quarter faster or slower while its player stands on it, and three quarters otherwise. It is set to the place at once only when it is more than 30 frames off and nobody of this game is on or below it.
- When a lift comes down on a client, his own copy stops as in the single game. He sends `ride` with state 4, and the host remembers the height for that client. The lift stops at the highest player underneath it, including the host, up to the top of its travel. Each report expires separately after a third of a second or when the client leaves.
- A `ride` for a door moves only a key door or use door that exists at that place in the receiver's own map. The host passes on only such a `ride`, and at most 12 a second for each sender. He ignores a frame beyond the end of the door's own path. A door that is up to 24 frames off takes steps of 6 frames, so that it does not jump. For doors that open by themselves (`xDoorClose`, `xDoorFast`, `xDoorKeep`) only "open" is sent, by a player within 320 units, and each game shuts its own door when nobody is near. A door that follows another player's game is not reported back until it has closed, unless its own player opens it again. Otherwise two players beside one door would keep opening it for each other.

A client's game does not think for a monster. It holds each one still and shows what the host said, about 100 ms in the past, so that late and lost messages do not show. Nothing in the client's game can hurt, kill or wake it: his own hits go to the host, and he sees blood and pain at once. The shots of a monster start in every game at the same place in the same direction and hurt only the player of that game. What touches the body of a client in the host's game, a bite or an explosion, reaches him as `touch`. The body of another player takes the place of an `xFemBrute` kept asleep and moved every step. The host’s scripts can change or cancel hits on that body. The guest’s scripts can change or cancel the hit when it reaches their player. Shots between players do nothing.

A death is final. It is sent safely in `gone` and also stands in the flags of the monster in `beasts`, so it is seen at the right moment in the right way even when one of the two is late. Only a monster that rises in the host's game, such as an `xHollow`, rises for the client.

A client pairs each monster of the host with one of his own map: the same kind with the same object number when it starts within 96 units, else the nearest of the same kind within 96 units. What it still lacks it makes. After `ready`, monsters that only its own map has are removed. Pairing matters because a monster the client makes itself carries no tag: a `toastcounter` in that game no longer counts it, and what opens when all monsters are dead would open too early. For the same reason monsters that died before the client came are ended in his map in a way that lets the doors open that wait for them. Until the client knows the state of the host, its own monsters are not drawn.

A client who comes late, or whose map starts again, gets the present state in `meet`: living monsters where they are now, corpses where they lie, and which ones are gone.

Timed triggers run in each game by themselves. When a client restarts, the remembered uses are repeated at that moment, so a timer that one of them starts ends later in his game than in the others, by the time that has passed since the first use.

### Timeouts

PING every second; a peer silent for 20 seconds is dropped, which leaves a slow computer time to load a map. BYE ends a session at once.

## Rate limits

Above four players the host also budgets the whole upload. It allows 468,000 bytes/s for play and 12,000 for handshakes and goodbyes. A guest can send 19,500 bytes/s. These figures count the datagram, 28 bytes for IPv4 and UDP and four spare bytes for relay framing. Steam’s own overhead and the service used to find a game are outside this count.

The host divides the play allowance equally among connected guests. Each bucket holds a quarter of a second of credit with a minimum of 3,000 bytes. The separate reply bucket holds a second. The co-op layer aims for 360,000 payload bytes/s across the guests, or 15,000 each with 24 guests. The ordinary limits below still apply.

The transport packs several records into a packet. It charges an unreliable record as it goes in, leaving room for a reliable packet and acknowledgements. Reliable traffic waits for credit, including on retries. The host rotates which guest it serves first. A slow link can use only its own share.

Every two seconds the host checks the last ping replies. It accepts each outstanding ping once for up to ten seconds, even after sending another. A link counts as slow after two successive round trips more than 100 ms above its best, or 3.2 seconds without an echo. When more than half are slow the host cuts the rate by a fifth, down to a quarter of the original rate. The host also times acknowledgements already in game packets. If a majority each report four consecutive delays above the same threshold, less than 150 ms apart, it can cut the rate sooner. It checks this every quarter second and waits a second after a cut. With no congestion it recovers five percentage points every two seconds. The host can see when rates are down or traffic has hit the limit in the last three seconds.

Token buckets, refilled continuously:

| Bucket | Rate | Burst |
|-|-|-|
| Outbound per mod per peer | 60 messages/s, 8 KiB/s | 1 s worth |
| Outbound of the co-op slot, host to each client | 240 messages/s, 72 KiB/s | 1 s worth |
| Outbound of the co-op slot, client to host | 120 messages/s, 16 KiB/s | 1 s worth |
| Outbound per peer, all mods | 160 messages/s, 24 KiB/s, on the host the co-op share on top | 1 s worth |
| Inbound per peer at the host | 256 messages/s, 32 KiB/s | 1 s worth |
| Inbound at a client | 496 messages/s, 104 KiB/s | 1 s worth |
| HELLO per source address (host) | 5/s | 5 |
| JOIN per source address (host) | 1 every 2.5 s | 8 |

Excess traffic is dropped. A peer over its inbound limit for 3 seconds in a row, or with more than 100 bad packets or bad messages in 10 seconds, is kicked. All receive buffers are allocated when the session starts.

## Threat notes

- **Spoofing and injection:** blocked by the keyed tag, except by peers who hold the key.
- **Reflection and amplification:** packets without the key get no answer; CHALLENGE is smaller than HELLO; HELLO is rate-limited per source.
- **Costly messages:** a script's handlers for network messages share 2 ms per mod and frame. While scripts and messages take more than half of the time, the messages of all mods share these 2 ms. Delivery also stops when charged network time exceeds other time by 50 ms. Messages wait first in the sender's own box and then at the sender.
- **Floods:** rate limits, a time limit per frame, a fixed box per player and one for strangers, and buffers allocated up front. A sender that fills the system's receive queue faster than the host can empty it still causes loss for everybody, because the system drops datagrams without looking at the sender. Reliable messages then arrive through resends. A host cannot prevent that from inside the game.
- **Joining and leaving in a loop:** every join and leave is told to all players over the reliable channel. The limit per address keeps that far below what an honest player's window holds.
- **Banned addresses:** a ban by address does not block HELLO and JOIN from it, because a verified player may share that address. Such a sender gets no more than a stranger does.
- **Replay:** a key for each connection, direction and turn of `seq`, a sequence window per peer, and session id and map epoch checks. Somebody who only sees or repeats datagrams can neither speak for a player nor count bad packets against him.
- **A joined peer who also sees another player's datagrams** has the session key, but not the secret of the two key pairs, so he can read those datagrams and cannot make any. Somebody with the session key who can also hold back and change datagrams during the handshake can put his own keys in between. He then carries on two connections, and in both of them the other side is not signed in, because he cannot sign with the key that a statement names.
- **A malicious joined peer:** can send only schema-checked messages. The host's scripts decide game state. Through the co-op layer it can claim any position, kill monsters, press any switch and end the level, which is what a player can do anyway. It cannot name an object or map outside the fixed lists, and its only monster messages are `hit` and `heard`. Kick it.
- **A malicious host:** can choose the map, but only from the shared mod set or the base game; can send only schema-checked messages and well-formed system records. It can fill a client's map with up to 512 monsters of the kinds the game has, corpses included, and hurt him with them, which is its right as host. A number that it gives again takes the old monster or corpse away, and while 512 things that dead monsters threw lie in the map, the dead throw no more. What is there when the session ends stays until the client's map ends: he plays on alone with it.
- **Addresses.** On the hidden ways no player gets the IP address of another: not in an offer, not in a packet, not in the log. Valve or Cloudflare see it, as every server does. On the Steam way host and guest see each other's SteamID64. If Steam ever shows an address of the other side, the game stops using Steam until it starts again.
- **Privacy.** On the direct way CHALLENGE names the host's SteamID64 to everybody who holds the session key, before the host decides about him. In an online session that is everybody with the short code, also somebody who was kicked. The field stays because Steam binds a joiner's ticket to it and only a confirmed ticket makes a ban on a player without an account last. The game says so before the first use, and so do the README and the privacy page of the site. Only the host receives a joiner's account and ticket. The host logs each new ban with its kick reason and the session peer id. Name, account, SteamID64 and address stand in `mods/bans.txt` alone, because players show their logs to others. WELCOME and peer updates identify players by session peer id and name. Luau has no access to SteamIDs, tickets, addresses or ban records.
- **A malicious host and the joiner's Steam ticket:** a ticket is bound to the SteamID64 that CHALLENGE names, and the joiner cannot check that this account belongs to the host he talks to. A host who also holds the join code of another session can name that session's host, pass the ticket on and enter there under the joiner's Steam account, while the ticket is fresh. A ban he earns there then falls on the joiner. Steam accepts a ticket only for the host's account or address, so the session cannot be bound into it, and v1 does not prevent this. Join only hosts you trust.
- **Secrecy:** v1 has no encryption. The tag gives integrity, not secrecy.

Fuzz targets: the receive path, each payload decoder, the schema decoder, and the join-code parser.
