# Ways between two games

These rules cover online connections. Unless a rule here says otherwise, [online.md](online.md) and [net.md](net.md) still apply.

Three ways exist.

| Way | Name in the code | Who sees an IP address |
|-|-|-|
| Steam, through Valve's relays | `NX_NET_STEAM` 1 | Valve |
| Relay, through Cloudflare TURN on both sides | `NX_NET_RELAY` 2 | Cloudflare |
| Direct, or a forwarded port | `NX_NET_DIRECT` 0 | the other player |

Steam and relay are the hidden ways. Steam comes first, the relay second. Direct never follows by itself: it needs the yes of both players (section 6).

## 1. Decisions

**Steam interface: ISteamNetworkingMessages 002, not Sockets 012.**

- It addresses a player by SteamID and carries datagrams of our size. That is what the session layer has today with address and port. No handles, no listen socket, no connection table.
- It needs six functions, Sockets needs more than twenty. The Linux helper has no flat functions and must know the position of each function it calls, so few functions matter.
- No callback of its own is needed. A message to a SteamID accepts a waiting session of that SteamID. The host sends only to SteamIDs that came in a valid sealed offer. So everybody else who knows the host's SteamID gets nothing, not even an answer.
- What it lacks: options for one connection. The switch for direct connections is therefore set for the whole process, which is what we want.
- `GetISteamNetworkingUtils` 004 gives the switch, the state of the relay network and its start.

**ICE off, checked before the first use.** In this order, before any other call to Messages:

1. `GetConfigValueInfo(104)` must return a name that contains `ICE_Enable`.
2. `SetConfigValue(104, global, Int32, 0)`. 0 means: no ICE work and no address given to the other side. The default is -1, the player's Steam setting, so it must be set.
3. `GetConfigValue(104, global)` must give Int32 and 0.

Then, as good as they go and without a check: 47 (receive buffer) 262,144, 48 (messages) 256, 49 (longest message) 1,300. The first two count for connections. Messages hands everything over to its own boxes at once, so there they probably bound nothing, and section 4 does not rely on them.

If one of the three steps fails, there is no Steam way in this process and the log says "Steam does not let us hide addresses, so it is not used." After the connection stands, `GetSessionConnectionInfo` must show an empty `m_addrRemote`. If an address stands there, the line is dropped and the way counts as failed. Our own 0 is enough to hide us, also against a changed program at the other end.

**Relay on both sides.** Host and guest each hold an allocation. Each binds a channel to the relay address of the other. Cloudflare counts a datagram once, when it leaves towards the player who receives it.

**Pretended addresses.** The session layer keeps its pair of address and port for each peer. A peer on a hidden way gets a pretended pair from 240.0.0.0/4, which no real datagram uses. Section 3.

**No relay on Windows Vista.** Vista has no TLS 1.2, so it reaches neither `meet` nor a credential, today and after this change. Vista keeps the forwarded port. Windows 7 has the relay.

## 2. Transport table

`src/net/nx_steam.h`. One table, three implementations: the flat functions of `steam_api.dll` (Windows), the helper of Foehn, a pretended one in the native tests. The direct socket stays `nxn_sock_*`. The relay has no table: it is the same socket with four bytes in front.

```c
enum { NX_STEAM_OFF, NX_STEAM_WARMING, NX_STEAM_READY };
enum { NX_STEAM_NOBODY, NX_STEAM_CONNECTING, NX_STEAM_HIDDEN, NX_STEAM_SEEN };
enum { NX_STEAM_PLAY, NX_STEAM_OPEN, NX_STEAM_BOXES };

typedef struct nx_steam {
    int (*look)(uint64_t *self);
    int (*send)(uint64_t to, int box, const void *data, size_t len);
    long (*take)(int box, uint64_t *from, void *data, size_t room);
    void (*drop)(uint64_t who);
    int (*about)(uint64_t who, int *ping);
} nx_steam;

const nx_steam *nx_steam_get(void);
void nx_steam_tick(void);
const char *nx_steam_why(void);
int nx_steam_news(char *out, size_t room);
void nx_net_steam(nx_net *n, const nx_steam *steam);
```

| Function | Rule |
|-|-|
| `look` | The first call must come from the main thread, because the first use of an interface builds something inside `steam_api.dll` without a lock. It resolves everything, checks ICE and calls `InitRelayNetworkAccess` and `InitAuthentication` once (or starts Foehn's helper). Never waits. The state is the worse one of `GetRelayNetworkStatus(NULL)` of Utils and `GetAuthenticationStatus(NULL)` of Sockets 012: the first only says that the relays answer, the second that Steam has given us the certificate without which no session begins. 100 for both is `READY`, with the own SteamID from `GetIdentity`. 0, 1, 2, 3, -10 and -100 are `WARMING`. -101 and -102 are `WARMING` for 5 s (`NX_STEAM_FAILS_MS`) and `OFF` if they stay, because a Steam that has just started or a network that is just coming back says them too. No Steam and a failed check of ICE are `OFF` at once. If Steam ends while the game runs, that is `OFF` too: Foehn sees it by `steam.pid`, on Windows `SteamAPI_IsSteamRunning` says so. On Windows it then stays `OFF` until the game starts again, because the game connects to Steam only once. May go back from `READY` to `OFF` |
| `send` | One unreliable datagram of 1 to 1,202 bytes, flags 37 (unreliable, no delay, no Nagle, restart a broken session). While the session is not connected, Steam either drops such a datagram, as the description of the flag "no delay" says, or keeps it and sends it later. We have not seen which. So in that state at most one datagram a second goes out and the rest is dropped here, and nothing we send before the session stands may be needed later. The tests run both |
| `take` | The next datagram of that box, its length, or -1. Longer than `room`: dropped, next one |
| `drop` | `CloseSessionWithUser` |
| `about` | `SEEN` means that an address stands in `m_addrRemote`. The caller drops the line, and `look` says `OFF` from then on until the game starts again, so the next try goes over the relay |

Box 0 `PLAY` holds the session's datagrams, box 1 `OPEN` the OPEN packets. The main thread takes from 0, the online worker from 1, so neither takes the other's mail. The box is the channel number of Messages.

`void nx_steam_tick(void)` stands beside the table. The loader (`mod_net.c`, so pages) calls it on the main thread once per frame, from the first `look` to the end of the game, also without a session. On Windows it calls `SteamAPI_RunCallbacks`, because Zortch never does and Steam may need it for its own signals. A session with tickets goes on calling it for itself, because it can exist without the Steam way. Both run on the main thread, and the second call in a frame finds nothing to do. In Foehn the tick does nothing: the helper pumps for itself.

`nx_steam_why` is one sentence for the log and the pages, never NULL: "Steam is ready." or what is missing. Any thread may ask.

`nx_steam_get` returns NULL if there is no Steam to ask. It looks first for `FoehnSteamLook` in `kernel32.dll`, then for `steam_api.dll` with `GetModuleHandleA`. It never loads a library. Each function name that is missing gives NULL.

**Longest packet.** The session's datagram stays at most 1,200 bytes (`NX_NET_DGRAM_MAX`). Steam adds our 2 and its own 5, and splits only above its limit, which works too. TURN adds 4, so at most 1,204 bytes of UDP payload and 1,232 of IP leave the computer.

### Lines

A line is one attempt of one other player on one hidden way. `nx_net` holds 128 (`NX_NET_LINES`), guarded by `n->lock`.

```c
typedef struct nx_net_line {
    int way;
    uint32_t number, before;
    uint8_t nonce[16];
    uint64_t steam;
    uint16_t channel;
    uint32_t server_ip;
    uint16_t server_port;
} nx_net_line;

int nx_net_line_add(nx_net *n, const nx_net_line *line, uint64_t now, uint32_t *ip, uint16_t *port);
void nx_net_household(nx_net *n, const uint8_t nonce[16], uint32_t number, uint32_t before);
void nx_net_relay(nx_net *n, uint32_t ip, uint16_t port);
void nx_net_direct(nx_net *n, int on);
int nx_net_way(const nx_net *n, int peer);
uint32_t nx_net_stray(nx_net *n);
int nx_net_marked(nx_net *n);
uint64_t nx_net_quiet(nx_net *n);
int nx_net_channels(nx_net *n, uint16_t *out, int room);
void nx_net_last(nx_net *n, uint32_t ip, uint16_t port, const void *data, size_t len);
```

| Function | Job | Thread |
|-|-|-|
| `nx_net_line_add` | Takes a slot and gives its pretended pair. `steam` counts on the Steam way, `channel` from `nx_turn_bind` on the relay. 0 if all are taken, if this SteamID on the Steam way or this number on the relay was kicked for a flood in this session, or if the channel belongs to a line that is still talking | worker |
| `nx_net_household` | Keeps both numbers of a guest whose offer names the direct way, for bans (section 7) | worker |
| `nx_net_relay` | Adds an address of a TURN server that may send us data, four at most. 0 takes all away | worker |
| `nx_net_direct` | Must stand before `nx_net_prepare`, and stays until the next call. 0, the default: the socket takes nothing but the relay's packets and answers to our STUN questions, sends to nobody else, and `nx_net_join` to a real address gives `NX_NET_E_ARG` | main |
| `nx_net_way` | Way of a peer, for the pages, or -1. A guest knows only his own to the host | main |
| `nx_net_stray` | Bytes from the relay server since the last call that belong to no line, or to a line without a peer above 64 KB | worker |
| `nx_net_marked` | 1 if `bans.txt` holds a one day ban of a pretended address, section 7 | main |
| `nx_net_quiet` | How many ms ago the last datagram came on the Steam line that is in use, 0 without one. A guest asks for it | worker |
| `nx_net_channels` | The channels that still have a player or were heard in the last 60 s, so that `nx_turn` keeps their permissions alive | worker |
| `nx_net_last` | Keeps up to four datagrams that go out when the socket closes: the end of the relay addresses. No data takes them back | worker |

## 3. How a peer is named

`ip = 0xF0000000 | number`, `port = 1 + slot + 128 * turn`, `turn` counts the uses of the slot from 0 to 255. `slot = (port - 1) & 127`.

- `number` has 28 bits. On the host it comes from `meet` with each knock and stands for the household (section 7). `before` is the number of the same household two days earlier and counts only for bans. On a guest the host is number 1.
- So everything that goes by address today stays as it is: the buckets for HELLO and JOIN, `replace_silent`, the notes about refused players, the bans.
- `nxn_hidden(ip)` in `net_int.h` is the only test for it. A real datagram with such a source is dropped by the reader. `nx_place_public` refuses it already, `nx_net_join_code_parse` gets the same rule.
- A slot is free for a new line if no peer has it and 60 s have passed. The oldest goes first.
- A channel belongs to a relay address, not to a line: TURN allows one channel for one address and does not let it move for ten minutes. A guest who knocks again from the same allocation has the same channel. His new line takes it over if the old line has no peer or was silent for 3 s.
- The SteamID of a line is proven by Steam, because `take` gives the SteamID that Steam checked. The line takes only datagrams of its own SteamID.

**The two bytes in front on Steam.** One player has one SteamID but can come back several times. So each datagram on Steam starts with a u16 `tag`: the first two bytes of the guest's nonce, or 1 if they are 0. Both sides know it from the guest's offer. A datagram whose SteamID and tag match no line is dropped. On the relay the channel says which line it is.

**An old Steam session.** Steam refuses a new session of a player whose old one still stands. The host's game notes the time of the last datagram of each line. If a new line names a SteamID that has another line, and nothing came from that SteamID for 3 s (`NXN_GONE_MS`), the host calls `drop` first. If something came, nothing is dropped, so nobody can throw a player out by writing his SteamID into an offer. `drop` is also called when the last line of a SteamID gives up its slot, so nobody keeps a session by sending on.

## 4. Threads

| Thread | Direct | Steam | Relay |
|-|-|-|-|
| reader, waits on the socket | as today | nothing | ChannelData to the box of its peer or, for OPEN, to the small box. STUN answers up to 512 bytes to the small box |
| main, once per frame | as today | calls `nx_steam_tick`. Takes box 0 until it is empty into the same boxes of the reader, so its limits for each peer and frame stay in one place and a flood of one guest keeps nobody else waiting | as today, `raw_send` puts the four bytes in front |
| online worker, every 20 or 100 ms | STUN and OPEN | takes box 1, sends OPEN | drives `nx_turn`, sends OPEN |
| Steam's own | | sends and receives in its library or in Foehn's helper | |

- Every use of the lines and of the Steam table happens under `n->lock`. The functions of Messages and Utils lock for themselves, so the worker may call them.
- While the main thread loads a map, nobody would empty box 0, and Steam would keep all of it. So when the main thread has not polled for 1 s, the worker takes box 0 too and puts it into the boxes of the reader, which hold 64 datagrams of each player and drop the rest, as on the direct way. The worker goes on answering OPEN, so a guest keeps waiting as today. Once a second it also sends an empty datagram on each line that has a player: the two bytes of the tag on Steam, a ChannelData of length 0 on the relay. It tells the other side that this computer is still there.
- A guest who comes back takes the place of his old seat (`replace_silent`): at once if the line has the same SteamID, else if a seat of the same household and name has not been heard on its line for 3 s. A player who loads a map is heard, so nobody takes his seat. Two people in one home may both be called "Player", so a seat with a number behind the name is taken only while somebody has the plain name, never one whose SteamID differs, and of several the one that has been silent longest.
- `raw_send` and `nx_net_send_small` look at `nxn_hidden(ip)`: box 0 or 1 of the line, or the socket. No other place in the session layer knows about ways, except `on_hello`, `on_join` and `admit` (section 7).
- `nx_net_take_small` returns first what the reader has, then box 1. A valid OPEN from box 1 counts in `opens` like one from the reader.
- We register no Steam callback for this.
- At the end of a session the three BYE go out. 100 ms later, because Steam sends from its own thread, `drop` is called for every SteamID that had a line. The session layer keeps those SteamIDs for the 100 ms, `shutdown` of the loader waits for them. After a kick `drop` comes when the repeats of the BYE are over.

## 5. Offers

The code, the three secrets and the sealing stay. New is version 2 with 64 bytes. Numbers are little-endian, IPv4 addresses four bytes in reading order.

| At | Size | |
|-|-|-|
| 0 | 1 | version 2 |
| 1 | 1 | 1 host, 2 guest |
| 2 | 16 | nonce, new for every offer |
| 18 | 1 | `ways`. Host: 1 Steam, 2 relay, 4 direct allowed, 8 this host gets no relay. Guest: exactly one of 1, 2 and 4, the way of this knock |
| 19 | 1 | 0 |
| 20 | 8 | SteamID64 with bit 1, else 0 |
| 28 | 6 | relay address and port with bit 2, else 0 |
| 34 | 6 | public address and port with bit 4, else 0 |
| 40 | 6 | home address and port with bit 4, else 0 |
| 46 | 2 | 0 |
| 48 | 16 | first 16 bytes of HMAC(seal, "nextural seal 2\n" + bytes 0 to 47) |

Bytes 18 to 47 are XORed with the first 30 bytes of HMAC(seal, "nextural hide 2\n" + bytes 0 to 17).

The reader refuses an offer in which a field stands without its bit or a bit without its field, a SteamID that is not one of a single person (`0x01100001` in the upper 32 bits), a relay or public address that `nx_place_public` refuses, and unknown bits. So an address without a yes is not only not sent, it is not accepted either.

```c
enum { NX_WAYS_STEAM = 1, NX_WAYS_RELAY = 2, NX_WAYS_DIRECT = 4, NX_WAYS_NO_RELAY = 8 };

typedef struct nx_ways {
    uint8_t nonce[16];
    uint8_t ways;
    uint64_t steam;
    nx_place relay, open, home;
} nx_ways;

void nx_ways_seal(const nx_secrets *s, int role, const nx_ways *ways, uint8_t out[NX_WAYS_LEN]);
int nx_ways_open(const nx_secrets *s, int role, const uint8_t in[NX_WAYS_LEN], nx_ways *out);
```

**What does not leave a game on the hidden ways.** In a session without direct connections the game never learns its own public address: no STUN question, no `nx_net_own_ip`, no `nx_session_reached`, port 0 instead of 27960, no Copy old join code. The TURN server names the public address in its answer to Allocate; the decoder skips that field. No address, relay address, SteamID, user name of a credential or pretended pair goes into a page, a log line, a script value, `mods/bans.txt` as a readable address, or an error. Exception: `bans.txt` holds pretended addresses and SteamIDs, as it holds SteamIDs today.

What remains visible: host and guest see each other's SteamID on the Steam way, as today while Steam runs. A relay address belongs to Cloudflare and can tell in which region the other player is. Cloudflare can read the datagrams of the relay, because they are signed and not encrypted. Steam encrypts them.

## 6. Which way, in which order

`nx_steam` is asked for the first time when the player opens the Multiplayer page, so the relay network of Steam is mostly ready when he presses a button.

### Host

| Step | What | Limit | Line |
|-|-|-|-|
| 1 | Secrets from the code. Wait while Steam is `WARMING` | 12 s | "Steam is getting ready..." |
| 2 | With direct allowed: STUN as today | 5 s | "Finding your public address..." |
| 3 | `open` with what is there so far | 10 s | "Telling nextural.dev about your game..." |
| 4 | The code appears, `wait` runs | | "Your game waits for players." |
| 5 | Only at the first need: `relay` for a credential, then Allocate | 10 s and 4 s | nothing, the page goes on |
| 6 | `open` again, now with the relay address | 10 s | nothing |

The need for step 5 is a row of `wait` with the way relay, a row of an old guest, or a host without Steam. Such a host sends `open` with no way first, because the service gives a credential only for a room that is open, then takes the relay and sends `open` again before the code appears. So a game among players with Steam costs no credential and has no relay address that somebody could flood.

If neither Steam nor relay nor direct is there, no code appears and the page says why (table below). If the relay fails and there is another way, the host sends `open` with bit 8, goes on without it and asks again at the next need, 5 minutes later at the earliest. After a relay that worked the pause is only 10 s, so that guests on the relay come back soon when it breaks. When Steam comes or goes, or the relay address changes, the host sends `open` again.

A guest's offer names one way. The host adds a line (Steam, relay) or goes to the addresses (direct), and gives its place to `nx_way_meet` as today. The machine `nx_way` runs over lines without a change of its packets: OPEN with `heard`, its limits, the list of coming and missed players, the patience while a map loads. It gets a switch for sessions without STUN, in which it is `READY` from the start. A direct offer is taken only if this host has said yes.

### Guest

| Step | What | Limit | Line |
|-|-|-|-|
| 1 | Secrets. Wait while Steam is `WARMING` | 12 s | "Steam is getting ready..." |
| 2 | Steam `READY`: `knock` with the way Steam | 10 s | |
| 3 | The host has Steam too, and another SteamID: line, OPEN | 12 s | "Connecting through Steam..." |
| 4 | Otherwise, or after step 3 failed: `relay`, Allocate, `knock` with the way relay | 10, 4 and 10 s | "Connecting through the relay..." |
| 5 | Line, OPEN. Retry once after 8 s without OPEN. Each change of host relay address allows another attempt, up to four in all | 8 s per attempt | |
| 6 | OPEN came: HELLO as today | 10 to 45 s | "Joining..." |

- Without Steam the guest starts at step 4. If the offer in step 2 says that the host has no Steam, step 3 is left out. So without Steam on one side nobody waits for it.
- If the host's offer has no relay yet and no bit 8, the guest knocks again with the same offer after 2, 4 and 8 s. The first knock is what makes the host get one. The service merges identical offers until the host acknowledges them. The host keeps up to 24 early offers for 30 s and processes them as soon as the relay is ready.
- If neither Steam nor the relay is there for the guest, he knocks once with an offer without any way, which the host passes over. The answer tells him whether the room exists and whether the host allows direct connections.
- If the connection drops, the guest first tries the route that worked last time. Retries follow after 1, 3, 8, 15 and 30 s. During retries, the level shows "Connection lost. Reconnecting automatically..." If the relay quota runs out, retries stop immediately and a message explains why.
- If the guest's own Steam ends while he plays through it (`OFF` for 2 s and nothing heard for 2 s), the game counts the connection as lost right away and does not wait for the 20 s of silence. The host cannot see that, so for him the guest is silent until he comes back.
- If the host's Steam ends, he reads "Steam does not run any more. Players who came through Steam come back through the relay." After 1 s of `OFF` he takes a relay address and sends `open` without the way Steam. A guest cannot see that Steam is missing on the other side, only that nothing comes any more. So when his Steam line has been silent for 3 s, he asks the service with one `knock` that names no way, and again after 5 s and 9 s of silence. Each guest adds 200 ms for each seat before his, so they do not all ask at once. Only if the host's offer names no Steam does the guest give up the line and come back, over the relay and without the pause of 1 s. In all other cases he stays and waits for the 20 s as before: a host who loads a map still sends his two bytes (section 4), and one whose internet is away for some seconds still has the offer with Steam. In a game that goes well nobody asks. A guest is back about 6 s after Steam ended, and it was 24 to 30 s before.
- A guest who comes back finds his old seat by his address and his name, also if the host had put a number behind the name ("Player (2)"). If his number has changed since, because his household changed, the game can still be full with his own old seat. While he tries to come back, "full" is no end but one more try.
- The credential is used again as long as it is valid, so a return costs no call for a new one.
- Everybody who has once connected can see the way: "Through Steam. No player sees your IP address.", "Through the relay. No player sees your IP address." or "Direct. The host sees your IP address." The host's list shows it for each player. The pages say "no player" and not "nobody", because Valve or Cloudflare do see the address.

### Direct, with both yes

The switch **Direct connections** stands on the Host page and on the Join page. It is off at every start of the game and is not saved. Turning it on asks first.

| Who | Question | Buttons |
|-|-|-|
| host | "Everybody who has the code can then see your\nIP address, and you see the address of each\nplayer who joins directly. Allow it?" | Yes, No |
| guest | "The host then sees your IP address, and you\nsee the address of the host. Connect directly\nif the host allows it too?" | Yes, No |
| guest, after the hidden ways failed | "The host allows a direct connection. The host\nthen sees your IP address, and you see the\naddress of the host. Connect directly?" | Yes, No |

- The yes of the host is bit 4 with his address in his offer. The yes of the guest is a `knock` with the way direct and his address. If one of the two is missing, no address of that side exists in any packet, and the socket of that side drops direct packets.
- A guest with the switch on first knocks with an offer without any way. The answer says whether the host allows direct. Only then does his game ask STUN for its own address and name it in a second knock. So a host without the switch never gets the address, not even inside a sealed offer.
- If both have the switch on, direct is tried first. If the host has it off, the guest hears "The host allows no direct connection. Your game goes through Steam or the relay." and goes on with step 1.
- If the hidden ways failed and the host allows direct, the guest's page asks the last question of the table. That yes counts for this one join. Without a press nothing happens.
- **Host with a forwarded port** and the page with address and key stay. Before the port opens the host reads "The join code contains your IP address, and\nyou see the address of each player who joins.\nContinue?". A player who enters an old join code reads "This code leads directly to the host. The\nhost sees your IP address, and you see the\naddress of the host. Continue?". Only then the first packet goes out. The host is asked when he opens that page, and the page shows his own address only after the yes, for people who show their screen.
- This question stands in the one function in `mod_menu.c` that every join with an old code goes through, with the online part and without it, not at the text field. An old code also comes from `mods/join.txt` after "Start & join", from "Join the last session again" and from the clipboard, and beta.6 may have left one there just before the update. A yes counts for the tries of this one join. After a restart the game asks again.
- There is no notice any more that everybody has to click away. The Host page and the Join page say in two lines what the others see: no IP address, and the SteamID while Steam runs, or the address when direct connections are on. The old file `online/told` counts for nothing.

### What the player reads when it fails

| Why | Sentence | What to do |
|-|-|-|
| `NO_WAY`, own Steam is not running | "Steam is not running, and the relay does not answer." | "Start Steam, then start the game again." On Windows the game starts Steam's part only once, so a Steam that comes later is not enough. A host reads "Your game keeps trying the relay. Or start Steam, then start the game again." |
| `NO_WAY`, own Steam runs and fails | "Steam does not work now, and the relay does not answer." | The sentence of `nx_steam_why`, then "Try again in a moment.", or "Go online in Steam and try again." if nobody is signed in |
| `NO_WAY`, own Steam was not ready within 12 s | "Steam is not ready yet, and the relay does not answer." | "Try again in a moment. If that does not help, go online in Steam." A host reads only the second half, because his game tries again by itself |
| `NO_WAY`, the host has no Steam | "The host has no Steam, and the relay does not answer." | "Ask the host to start Steam, then the game again. The host then has a new code." |
| `NO_WAY`, both use one Steam account | "You and the host use the same Steam account, and the relay does not answer." | nothing |
| `USED_UP` | "The relay is used up for now." | "It still works if both of you have Steam running." If his own Steam is not running: "Start Steam, then start the game again." |
| `NOT_THROUGH` | "The two games did not reach each other." | "Try again. If it stays like this, both of you can allow direct connections." |
| `OLD_HOST` | "The host has an older Nextural." | "Ask the host to update it." |
| `ASK_DIRECT` | "Neither Steam nor the relay led to the host." | the last question of the table |

The texts of today for the service, a wrong code, a full game and a silent host stay. `ROUTERS` is left for direct connections.

## 7. Bans, kicks and tickets

**The number of a household.** `meet` sees the address of everybody who knocks. It gives the host two numbers with each knock, the one of now and the one of the period before: number(p) = the first 28 bits of HMAC(h, "nextural mark 3\n" + p as u32 + mark of the host 16), h = HMAC(`MARK_SALT`, "nextural mark 1\n" + household), household = the IPv4 address or the /64 of IPv6, as the limits count it today, p = Unix time / 172,800, so a period has two days. The Worker computes h and gives only h to the Room, so the object never sees an address. The game cannot compute an address from the number, because the salt never leaves the Worker. h stays only as long as the knock, one minute.

**Why two numbers.** A ban records the current number. A ban lasts 24 hours and a period 48, so the number of a banned household is always the one of now or the one before, and the ban does not break when the period ends. After that the same household has two other numbers. So a host can recognise a household for two to four days after its last visit and never longer, whatever his game does with its mark. The one exception: a guest who had been in the game for more than 24 hours before the kick can be back some hours early.

**The mark of the host** is 16 random bytes that go out with each `wait`. The game keeps them in `online/mark`. When a session starts and `bans.txt` holds no living one day ban of a pretended address (`nx_net_marked` is 0), a new mark is made. So a host who bans nobody is not recognised from one session to the next, and one who bans keeps his ban for its 24 hours over several sessions.

- A kick writes what it writes today. For a player on a hidden way the `ip` line holds his pretended address (`ip 243.18.7.99 ...`). Reader, writer, limits and the page work with it as they are. Older versions keep the line and it matches nobody.
- On the Steam way the SteamID is proven, so the kick writes the `steam` line, also without a ticket, and beside it the `ip` line of his household, so that the mark stays for the 24 hours. The page shows both as one entry and takes both away. `admit` and `nxn_ban_peer` take the SteamID of the line. The same SteamID that comes again takes the place of his old seat at once. The pages get it as `nx_net_peer.person`, so "Played with" knows a player without an account again when he changes his name. `peer.steam_id` stays 0 there, because that field means a ticket that must be given back.
- A player who is signed in gets the `account` line as today.
- A guest who came through Steam, lost it and took back his seat over the relay (section 4) is banned by the SteamID that Steam had proven for the old seat.
- Two people of one household who are both kicked have an `ip` line each, told apart by the name. Forgiving one does not forgive the other. If neither showed an account, both stay out until the last line is gone, because the number is the same.
- A banned Steam player who comes back over the relay without Steam and without an account is refused for 24 hours, also in the host's next session, because the numbers of his household come with every knock. The rule of today counts: the `ip` line refuses only players without a proven identity, so that a kick does not hit everybody behind one address. So a second Steam account or a second Nextural account gets in, as today. The host kicks again.
- A guest who came directly is known by his real address and by the number of his household, which came with his knock. The session layer keeps the number beside the nonce of the knock (`nx_net_household`), and the nonce of HELLO and JOIN is the same, so nobody can put his number on another player. A kick writes both, the page shows them as one, and an entry of either kind counts on the way back in. So a kicked guest does not get in again by changing between direct and relay. A changed game can name another nonce in HELLO than in its knock, and then the host has only the real address, which no ban on the relay holds. That works only while the host allows direct connections. Refusing every nonce that was not in a knock would shut out all who come with the long code.
- The page calls a pretended address "one day" instead of "IPv4".

**Tickets.** On hidden ways the host writes 0 as his SteamID into CHALLENGE, and the guest never asks Steam for a ticket there, whatever CHALLENGE says. A ticket holds the public address of the player it was made for, so a changed host who names a SteamID could read it. The Steam way does not need a ticket, and on the relay the guest has no Steam or could not use it. JOIN goes out with SteamID 0 and a ticket of 0 bytes. Tickets stay on the direct way as they are.

**HELLO buckets** go by `ip`, so by household. Everything else about strangers stays. HELLO and JOIN from the direct socket are read only if direct is allowed.

## 8. TURN client

`src/online/nx_turn.h` and `turn.c`: a machine without sockets, clocks and threads, like `nx_way`. `rust/src/net/turn.rs` reads what comes in. MD5, SHA-1 and HMAC-SHA1 are in `rust/src/crypto/old.rs`, only for this protocol, which allows nothing else.

```c
typedef enum nx_turn_state { NX_TURN_ASKING, NX_TURN_READY, NX_TURN_SILENT, NX_TURN_REFUSED, NX_TURN_LOST } nx_turn_state;

nx_turn *nx_turn_start(const nx_place *servers, size_t count, const nx_credential *who, uint64_t now);
void nx_turn_stop(nx_turn *t);
uint16_t nx_turn_bind(nx_turn *t, nx_place other, uint64_t now, nx_place *server);
void nx_turn_keep(nx_turn *t, uint16_t channel, uint64_t now);
int nx_turn_bound(const nx_turn *t, uint16_t channel);
void nx_turn_feed(nx_turn *t, nx_place from, const uint8_t *data, size_t len, uint64_t now);
int nx_turn_next(nx_turn *t, uint64_t now, nx_turn_out *out);
int nx_turn_end(const nx_turn *t, nx_turn_out *out, int room);
int nx_turn_servers(const nx_turn *t, nx_place *out, int room);
nx_turn_state nx_turn_look(const nx_turn *t, nx_place *relayed);
```

**Plan for ten distinct guest addresses per allocation.** A user of Cloudflare measured in October 2026 that one allocation exchanges data with at most 10 addresses (IP and port) in its whole life, that silent ones do not give their place back, and that the 11th ChannelBind gets 400 ([report](https://github.com/cloudflare/cloudflare-docs/issues/33972), without an answer from Cloudflare). Cloudflare's pages do not name this limit. A host whose guests come back a few times would reach it in an evening. A host can hold up to eight allocations. A full room can need 24 addresses to check the mods and another 24 when the guests return. An allocation belongs to a local socket and the server's address and port. The host first tries up to two IPv4 addresses of `turn.cloudflare.com` on ports 3478 and 443 from the game's usual socket.

- At eight addresses the host waits three seconds for the guests who have just read its offer, then asks for another allocation. A 400 on a busy allocation starts the search straight away. The host never asks for an eleventh address on one allocation. Guests who missed their turn knock again and get the new offer. Existing guests stay on their own channels.
- If the search has no allocation in progress after 1.8 s, the host can open another local UDP socket to the working server. This also works with one DNS answer and one reachable port. There are at most seven extra sockets, each with its own reader and a 256 KiB receive buffer request. The host closes them when it drops the relay or ends the session.
- Inside the host, address zero and a slot number from 1 to 7 identify an extra socket. That pair never goes on the wire. Each extra reader accepts only its assigned server IP and port, even if direct play is on. It uses the main reader's lock, channel checks, sender limits and queues. The main socket drops packets from address zero.
- An older allocation on which nobody lives any more is ended, and its place can be used again.
- Channel numbers are unique over all allocations of a machine. Each line knows its server (`server_ip`, `server_port`).
- With heavy turnover all eight allocations can still have active guests when the newest runs out of places. New guests may have to wait for an older allocation to empty. A network that blocks UDP entirely cannot use this route.

**What the caller does**

- `nx_turn_start` gets all places, the addresses with port 3478 first, then with 443. Those with the port of the first go out at once, the others after 1 s.
- `READY` with another `relayed` than before: a host sends `open` again, a guest treats it as a lost connection. `ASKING` after `READY`: the machine looks for a new relay address by itself. `SILENT`, `REFUSED` and `LOST` are final: `nx_turn_end`, `nx_turn_stop`, then a new start, with the same credential after `SILENT`, with a new one after the others.
- `nx_turn_keep` about every 10 s for each channel that is in use. The machine cannot see ChannelData, because the reader takes it. A channel that was not kept for 90 s is not bound again and runs out.
- `nx_turn_end` changes nothing in the machine. It gives the packets that would end its allocations now, so that the session layer can send them after its last BYE. An allocation then ends with the game and does not cost for ten more minutes.

**Which parts of RFC 8656 and 8489**

| Part | How |
|-|-|
| Allocate (0x0003) | First without a name. The first server that answers 401 with realm and nonce wins and gets the same question with name and signature. `REQUESTED-TRANSPORT` 17. Success gives `XOR-RELAYED-ADDRESS` |
| Refresh (0x0004) | Every 25 s with `LIFETIME` 600. This also keeps the router's hole open and shows that the allocation lives. Without an answer again every 2 s, and after 20 s the allocation counts as lost. 0 at the end |
| ChannelBind (0x0009) | `nx_turn_bind` gives the channel of an address, the same one if it has one on the newest allocation. Numbers go round from 0x4000 to 0x4FFF, which takes 51 minutes at the 80 guests a minute that `nx_way` allows. It makes the permission too, so CreatePermission, Send and Data are not needed. Again every 4 minutes for channels in use |
| ChannelData | Channel, length, datagram, no padding over UDP |
| Signature | `MESSAGE-INTEGRITY`: HMAC-SHA1 with MD5(name ":" realm ":" password). An answer with a wrong signature is dropped, except 401 and 438. An answer without any signature counts, if it comes from the right server with the right number of 96 random bits. The RFC wants it dropped, but nothing says whether Cloudflare signs every answer, and somebody who can see that number sits on the way anyway. The datagrams of the game have their own tag. Unknown attributes are skipped, `FINGERPRINT` is neither sent nor asked for |
| 401, 438 | New nonce, again. 401 twice in a row means that the credential is not good any more |
| 437 at Allocate | An older allocation still sits on this place. It is ended with Refresh 0 under the present name, which works after a return with the same credential. If it had another name (441), the next server is tried and this one is left alone for ten minutes |
| Others at Allocate | The next server. If none is left: `REFUSED` |
| At Refresh | Every error means that this allocation is lost. The machine takes another one with the same credential |
| At ChannelBind | Every error ends only this address: `nx_turn_bound` gives -1, 0 while it is asked, 1 when it stands. So nobody can end the host's allocation with an address that Cloudflare refuses |

- Servers: the addresses of `turn.cloudflare.com` (the name is fixed in `nx_online_keys.h`, never taken from the Worker). A question goes again after 0.25, 0.5, 1 and 2 s. After 5 s without any answer `SILENT`, after 12 s at the latest a final state.
- The name is at most 255 bytes, the password 251, realm 128, nonce 256.
- TURN over TCP and TLS is not built. A network that blocks UDP has the Steam way, which has the same limit, or none.
- A credential lives 12 hours and is not renewed. When it ends or is revoked, the machine says `LOST`, the host gets a new one, sends `open` with the new relay address, and the guests on the relay come back through the retries of today. A guest does the same.
- The peers of an allocation share the relay's addresses with strangers, and a permission counts for an address, not a port. Bytes without a line, and those of lines that never became a player, are counted by `nx_net_stray`. The host looks every 10 s.
- A household whose lines have sent more than 4 MB without becoming a player gets no line any more in this session, and its line goes. The host then stops renewing the channel, and after 5 minutes at the latest the server lets nothing through. The 4 MB are counted over all lines of the household that were heard in the last minute, so a new knock does not begin at 0. A player whose connection breaks can send about 600 KB before he notices, and what a line sent before it had a player is forgotten when it gets one.
- More than 10 MB in 10 s: the host ends the machine and starts a new one with the same credential. The guests on the relay come back through the retries. This happens at most once in 10 minutes, because players and flooder can have the same relay server, and then the flood finds the new address too. What is left is limited by the 6 GB of a household (section 9).
- The game never goes without the relay because of a flood.

## 9. The Worker

`workers/meet` keeps `/api/meet/v1/` byte for byte for 1.0.2 and beta.6. The new game uses `/api/meet/v2/`. Both take only `POST` with `Content-Type: application/octet-stream` (else 415) and bodies of exactly the size below (else 400). 429 means too many calls, 503 that the service is out of order. The rooms of both live in the same object, and it remembers which version opened it.

| `/api/meet/v2/` | Body | Answer |
|-|-|-|
| `open` | room 16, host token 32, offer 64, old offer 52 = 164 | 204; 409 |
| `wait` | room 16, host token 32, after u32, mark 16 = 68 | 200 with 1 to 16 rows of 76: number u32, household u32, household before u32, offer 64; 204; 404 |
| `knock` | room 16, offer 64 = 80 | 200 with waiting u8 and host offer 64 = 65, or 65 zeros; 404; 409; **426 the room is one of version 1** |
| `relay` | room 16, host token 32, zeros from a guest = 48 | 200 with 512 bytes: seconds u32, length u8, name 255, length u8, password 251; 404 no such room; 426 the room is one of version 1; **402 used up**; 429; 503 |
| `close` | room 16, host token 32 = 48 | 204 |

**An old guest** (`knock` of version 1 at a room of version 2). The host's `open` includes a second offer in the old format, using the host's relay address as the public address. The old guest receives that offer. The guest's reply reaches the host in a row with bit 31 set in the household field. The offer field contains the 52 bytes followed by 12 zeros. The host opens it, binds a channel to the public address in it, adds the line, and everything goes on as for a guest until his HELLO of version 9 gets REJECT `version`. So he reads "Refused: the host has Nextural 1.1.0-beta.7 and you have 1.1.0-beta.6. ..." and the host reads that somebody has to update. The host's address stays hidden. As long as the host has no relay, his old offer is 52 zeros. Beta.6 and 1.0.2 cannot open it, say that the host's game does not answer and knock again for 60 s. The first such row makes the host get a relay, so the next knock gets the real one. When a row of an old guest arrives, the host reads "A player with an older Nextural tried to join. Ask them to update."

**A new guest at an old room** gets 426 and reads `OLD_HOST`.

**Calls.** A v2 room holds 48 unacknowledged knocks for a minute. It returns at most 16 per wait, still 1,216 bytes. A room takes 80 knocks a minute. The sender limits still apply, including 20 knocks and 10 credentials per IPv4 address or IPv6 /64 per minute. The tests use separate households. Each relay player asks for one credential. The host publishes a fresh offer for each new allocation. Steam alone needs no credential.

### The credential

The Worker asks `rtc.live.cloudflare.com/v1/turn/keys/ID/credentials/generate-ice-servers` with `ttl` 43200 and a random `customIdentifier`, and takes only name and password from the answer. Secrets: `TURN_KEY_ID`, `TURN_KEY_TOKEN`, `USAGE_TOKEN` (reads Account Analytics, nothing else), `MARK_SALT` (64 hexadecimal digits). `ACCOUNT_ID` is in the configuration, because the analytics want to know the account, and it is no secret. Without the first three secrets `relay` gives 503 and everything else works. Without `MARK_SALT` every call of version 2 gives 503.

A host without Steam opens his room with an offer that names no way, asks `relay`, allocates, opens again with the relay address, and only then shows the code. After 402 and 503 a game asks again after 5 minutes at the earliest.

A credential is not bound to our game. Whoever has one can send anything through Cloudflare on our bill, and everybody can get one with a small script. So neither the room nor the 12 hours protect the owner, only the count of what was really sent does.

### The stop

One object of the new class `Meter`, one for the whole service. Configuration in `workers/meet/wrangler.jsonc`:

```jsonc
"vars": { "RELAY_GB": 1000, "ACCOUNT_ID": "..." }
```

That is the limit for any 31 days in a row, in GB of 1,000,000,000 bytes. 1000 is what Cloudflare gives free in a month. 1600 is 30 dollars: (1600 - 1000) x 0.05. 0 switches the relay off and takes back what is out. Any 31 days, because the month of the bill need not begin on the 1st. A tenth of it is the limit for one day (UTC), so one bad day costs a day and not the month.

- The Meter keeps for each living credential: its `customIdentifier`, name, end, how much it has moved, and the household and the room as HMACs with `MARK_SALT`. All of it is deleted when the credential ends. The row is written before Cloudflare is asked, so many calls at once cannot pass a limit together.
- While a credential lives, an alarm runs every 2 minutes. It asks the analytics for the `egressBytes` of the whole account today and yesterday, because the free 1,000 GB belong to the account and are shared with Cloudflare's SFU, and for `egressBytes` and `ingressBytes` of each credential of our key, by `customIdentifier`. An account that the token cannot see gives an empty list and counts as no answer, not as 0 bytes. The sums of the 31 days lie in the object. The numbers of the analytics are about 30 s behind.
- **Stop:** if the 31 days or the day, plus 3 times what the last interval used, reach 90 % of their limit, the Meter gives no more credentials until both are below it again. `relay` answers 402, and who plays already plays on. At 95 % it also revokes all that live. Games on the relay then lose their connection within a short time and say `USED_UP`. One alarm revokes 45 names, because an invocation on the free plan may make 50 requests, and the next alarm follows at once until none is left.
- **One household** gets at most 40 credentials in 12 hours, revoked ones included. One household gets at most 16 of them for one room, and all guests of a room together 120. The host shows his token, and for him neither the 120 nor the 16 count, so nobody can use up his credential, short of 40 from his own network. At most 4,000 live at the same time in all, so that a stop needs at most 89 alarms. When 2,000 live, a household gets no fifth one, so it takes 550 networks and not 25 to use them up. A restart of the game forgets its credential, and a mobile network can be one household, so fewer would hit honest players. The money is held by the count, not by this. IPv6 counts by /48 here.
- **What a household moves:** when its credentials have moved more than 6 GB together, which is at most 30 cents, all of them are revoked and it gets no new one until the first is 12 hours old. At 4 Mbit/s from the host and 0.2 Mbit/s from each of 24 guests, relay egress totals about 3.96 GB per hour before extra framing. The host's busier direction alone moves 2.16 GB per hour, enough to reach the household stop in about 2 hours 47 minutes. The website's `docs/ONLINE.md` gives the hourly costs.
- **The end of a game:** `close` with the right token marks all credentials of the room, and the next alarm revokes them. So a game keeps a credential only for the room it was made for, and asks for another one in the next session. A game that vanishes without `close` leaves its credentials until they end, because the service cannot tell a crashed host from one whose line is broken for ten minutes while his guests play on.
- **First after a pause:** the alarm sleeps while no credential lives. If the numbers are older than 3 minutes when somebody asks for a credential, the Meter asks the analytics first and then decides.
- **Blind:** without an answer of the analytics for 6 minutes, no new credentials. After 30 minutes all are revoked.
- What is left: what passes between two looks, about 2.5 minutes. One script at 100 Mbit/s gets 2 GB through in that time, 10 cents. A big attack from many households could pass the limit by more before the stop, so 5 % are held back and the owner sets a billing alert at Cloudflare as a second line. It is not a guarantee to the cent, and `docs/DEPLOY.md` says so.

The TURN key is never deleted by a program: Cloudflare says that this does not cut off at once either, and it would need an administrator's token in the Worker.

## 10. Foehn's helper

`steam_api.dll` stays refused. A new process `foehn-steam` starts in `main` beside the other helpers, before the fence of the game goes up, and settles like them (`settle_helper`).

**Two processes.** The outer one never loads anything of Steam. At START it starts an inner one, which loads `steamclient.so`, and waits for its end. If the inner one ends or crashes, the outer one says `OFF` and starts a new one at the next START, 10 s after the last at the earliest. So a crash inside Valve's library never touches the game, and a restarted Steam is found again. A hang counts as a crash: the outer one waits 10 s for the first STATE and later at most 5 s for any sign of life (the inner one repeats STATE every second), then it kills the inner one and says `OFF`. If nothing came from the game for 60 s (no `look`, `send`, `take` or `drop`), the inner one takes its leave from Steam and ends, and the next `look` starts a new one. So `look` is also the sign that Steam is still wanted: the loader calls it only while the online pages are open or a hidden session is opened, joined or played. The inner one dies with the outer one (`PR_SET_PDEATHSIG`) and leaves when the line ends, so nobody stays "in Zortch" after the game is closed.

**Finding Steam.** HOME from the environment. First `~/.steam/steam.pid`: the number in it must be a living process (its folder in `/proc` exists; no signal is sent, not even 0), otherwise Steam does not run and nothing is loaded. Then the first of these that is a 32-bit ELF file for x86: `~/.steam/sdk32/steamclient.so`, `~/.steam/steam/linux32/steamclient.so`, `~/.local/share/Steam/linux32/steamclient.so`. Steam inside Flatpak or Snap keeps its connections to itself; there it stays `OFF` and the relay takes over.

**Inside the inner process**

1. `SteamAppId` and `SteamGameId` are set to 2443360, here and nowhere else. Steam then shows the player in Zortch, as on Windows. This starts when he opens Multiplayer, not with the game.
2. `dlopen`, `CreateInterface("SteamClient020")`. Of this interface we call by position: 0 `CreateSteamPipe`, 1 `BReleaseSteamPipe`, 2 `ConnectToGlobalUser`, 4 `ReleaseUser`, 12 `GetISteamGenericInterface`.
3. `SteamNetworkingUtils004` with user 0: 1 `GetRelayNetworkStatus`, 7 `CheckPingDataUpToDate` with 1e10, which is what `InitRelayNetworkAccess` does, 16 `SetConfigValue`, 17 `GetConfigValue`, 18 `GetConfigValueInfo`. `SteamUtils010` with user 0, if it is there: 14 `RunFrame`, before each round of callbacks. Valve documents nowhere what it does; by its name it is the regular work that `SteamAPI_RunCallbacks` takes off a game. `SteamNetworkingMessages002`: 0 to 5. `SteamNetworkingSockets012`: 21 `GetIdentity`, which gives the own SteamID through a pointer and so avoids a structure as return value, 22 `InitAuthentication`, 23 `GetAuthenticationStatus`.
4. The declarations are small C++ classes of our own with empty places for what is not used. Order for Messages, Utils and Sockets: the BSD-3 headers of GameNetworkingSockets. The five positions of ISteamClient and the one of ISteamUtils are not on Valve's partner page. They can be read in Valve's public Proton repository. We copy no text from there, only these six numbers.
5. Loop: `poll` on the line with 2 ms while a session lives and 50 ms otherwise, so what the game sends waits for nothing. Orders from the game, callbacks of the pipe (`Steam_BGetCallback` and `Steam_FreeLastCallback` if the library has them) read and thrown away every 20 ms, box 0 and 1. Of each SteamID at most 64 datagrams wait for the game (`NXN_SHARE`), the rest of his is dropped here. When half of the line is full, only players with less than 8 waiting datagrams still get on it. Without that, three loud players with the longest packets filled the line, and a quiet player lost three of four packets. Once a second it checks `steam.pid`. If Steam is gone, it ends.

**Fence of the inner process.** The rules of the helper `foehn-call` for system files. Beside that the Steam folder without `config`, `userdata` and `steamapps` (read), the files right in `~/.steam` (read; write only `steam.pipe`, because a client that can change the links there could lead Steam's next start elsewhere), `/proc` (read), `/tmp` and `/dev/shm` (read, write), the network without limits, since Valve's relays have changing addresses. The rest of the home folder is closed. No program can be started, no process split off, no other process signalled except with signal 0, which only asks whether it lives. Shared memory calls stay allowed, because Steam uses them. The Landlock scopes for sockets and signals stay off and the process stays readable for the same user (`PR_SET_DUMPABLE`), because Steam and its library talk to each other that way.

**Packets** over a SEQPACKET pair, both ends the same program, 24 bytes of head and up to 1,202 of data:

```c
struct SteamMail {
	uint32_t kind, box;
	uint64_t who;
	uint32_t size, zero;
	uint8_t data[1202];
};
```

| To the helper | |
|-|-|
| 1 START | everything else 0 |
| 2 SEND | `box`, `who`, `size`, data |
| 3 DROP | `who` |

| To the game | |
|-|-|
| 1 STATE | `box` = `NX_STEAM_*`, `who` = own SteamID with `READY`, `size` = number of the step that failed with `OFF`, else 0. After START, at each change and once a second |
| 2 DATA | `box`, `who`, `size`, data |
| 3 ABOUT | `box` = `NX_STEAM_NOBODY` to `SEEN`, `who`, `size` = ping in ms. At each change and every 2 s for each player with a session |
| 4 NEWS | `box` = `NX_STEAM_RELAYS` to `SENT`, `who` = 0, `size` = 12, three i32. At each change |

A packet with another size, an unknown kind or a rest that is not 0 ends the line, at both ends. The game never waits for the helper: a full line drops the datagram.

**What the loader finds** in `kernel32.dll`, all stdcall, only DLLs see them:

```c
int FoehnSteamLook(uint64_t *self);
int FoehnSteamSend(const uint64_t *to, uint32_t box, const void *data, uint32_t size);
int FoehnSteamTake(uint32_t box, uint64_t *from, void *data, uint32_t room);
void FoehnSteamDrop(const uint64_t *who);
int FoehnSteamAbout(const uint64_t *who, uint32_t *ping);
const char *FoehnSteamWhy(void);
int FoehnSteamNews(int32_t out[4]);
```

`FoehnSteamTake` empties the line into two rings of 512 datagrams, so a loading main thread does not block the box of the worker. In each ring one SteamID gets at most 64 places, so seven loud players leave each other room. The ICE check runs in the inner process. A failed one gives `OFF`. `FoehnSteamWhy` gives a short sentence about the step that failed, or an empty text. `FoehnSteamNews` gives the next numbers for the log (below) and 0 when there are none. If a session shows an address (`SEEN`), the inner process ends all of them at once, and `OFF` stays until the game is started again.

**For the owner's try.** `foehn/tools/steam-check` (or `foehn --steam-check`) does the steps above without the game and prints one line for each with yes or NO, no SteamID and no address. If one fails, it tries again without the fence, so that we learn whether the fence is to blame. On Windows and in Foehn the log gets: "Steam is ready." or the step that failed, and for each player who joins "Player 2 joined through Steam". The list of players on the host's page shows the ping.

**Numbers for the log.** When something in Steam changes, `loader.log` gets one of these lines, at most 200 in one run of the game. They hold numbers only. The texts that Steam puts beside them (`m_szEndDebug`, `m_szConnectionDescription`, `m_debugMsg`) can hold a SteamID or an address, so they are never read.

| Line | Numbers |
|-|-|
| `Steam: relays A, settings B, any relay C` | `ESteamNetworkingAvailability` of the relay network, its list of relays, and whether at least one relay answers. 100 good, 1 never tried, 2 waits, 3 tries, -10 tries again, -100 worked before, -101 failed, -102 cannot try |
| `Steam: certificate A` | The same for the certificate |
| `Steam: session A, end B, flags C` | State of the session with one player: 1 connecting, 2 finding a route, 3 connected, 4 closed by the other side, 5 problem here, 0 none. `end` is Steam's reason (3xxx this side, 4xxx the other side, 5003 no answer, 5008 no way found). 16 in the flags means that it goes through a relay |
| `Steam: a message was not sent, A` | The first `EResult` that is not 1, and each time it changes. 41 is normal while a session is being set up |

## 11. Pretended Steam, pretended relay, tests

Nothing here can reach the real Steam, because nothing here loads a library of Valve: the tests bring their own `steam_api.dll` and `steamclient.so`. A HOME of its own is not enough for that. Steam's 64-bit client also listens on 127.0.0.1:57343, and a real `steamclient.so` in another HOME can find it there ([steam-for-linux 13914](https://github.com/ValveSoftware/steam-for-linux/issues/13914)). So a test that could ever load a real library has to run without a network (`unshare -n`). The tests here also have a HOME with only what they made and no `SteamPath`, and no packet leaves 127.0.0.1.

**Pretended Steam.** `tests/steam/`

| File | |
|-|-|
| `wire.h` | The UDP packet between a library and the router |
| `router.c` | `router PORT [LOSS%] [DELAY ms] [JITTER ms]`. Passes packets on by SteamID, those of one pair in their order. Commands on standard input: `loss`, `delay`, `cut ID`, `heal ID`, `stop` |
| `pretend.h`, `steam.c` | The behaviour, once for both: a session needs a send from both sides, a stranger's message waits and is thrown away after 10 s, what is sent with "no delay" before the session stands is lost (41), a session takes 120 ms, received messages pile up without a limit, a second session while the old one stands is refused, `SEEN` on wish, ICE of -1 at start. If something is sent before ICE is 0, the router prints `ICE OPEN` and ends with an error |
| `steam_api.c`, `.def` | `steam_api.dll` for the Windows build under Wine: the exports we use and those that the game itself imports |
| `orig.c` | A `wsteam_orig.dll` that starts the pretended Steam like the game's own wrapper starts the real one |
| `test_way.c`, `.sh` | Our structures against Valve's numbers, each failure of the Windows part, and two processes under Wine that talk with loss: `make test-steam-wine` |
| `duo.c`, `duo.sh` | Two real games on `e1m1` through the pretended Steam, with loss, delay and breaks: `make steam-duo` |
| `steamclient.cpp` | `steamclient.so`, 32 bit, for Foehn, with the interfaces at the same positions |

`PRETEND_STEAM=PORT:STEAMID` in the environment tells a library who it is. Without it Steam does not run there. `PRETEND_FAULT` takes wishes with commas between them, among them `late=MS` (relays and certificate ready later), `fails=MS` (-101 for so long), `noname=MS` (no SteamID for so long), `slow=MS` (a session takes so long), `keeps` (what is sent too early arrives later), `cannot`, `offline`, `away`, `seen` and `bent` (wrong sizes, boxes, names, states and pings, at random). `PRETEND_COUNT=ADDRESS` lets the library count in the memory of the test what it has handed over of box 0, by the last byte of the SteamID. The flood test needs that: on a busy computer the UDP sockets of the pretended network overflow, and only what reached the helper can be asked of the helper. `PRETEND_PID=FILE` lets Steam end on Windows as soon as the file is gone, and then nothing goes in or out any more. Whether the connections of the real Steam also end with the client we do not know. If they do not, the guest plays on, because the game counts the connection as lost only when nothing was heard for 2 s.

**Pretended relay.** `tests/online/relay.inc` is the server without sockets, for `test_turn` with its simulated clock. `tests/online/turnd.c` puts it on real ones: `turnd PORT [LOSS%] [DELAY ms] [JITTER ms]`, on 127.0.0.1 and 127.0.0.3 with PORT and PORT + 1, relay addresses on 127.0.0.2. It checks realm, nonce, signature, permissions and ends, and it refuses what Cloudflare refuses, also the 11th address of an allocation. A packet that holds the sender's own address ends it with an error. Names are `END.ID` with the Unix time of the end, the password is the first 32 hexadecimal digits of HMAC-SHA256("pretend", name). Commands: `loss`, `delay`, `shut 1` (the first port is silent), `shut 2` (all), `revoke NAME`, `revoke all`, `forget` (loses all allocations), `count`. The search for the sender's address wants the port beside it when the sender is on 127.x, because 7f 00 and 00 01 often stand side by side in a packet by chance. `workers/meet/test/cloudflare.mjs` pretends the calls for credentials, for revoking and for the numbers, with the same rule for passwords. `npm start` starts it, so a whole game can be tried without Cloudflare.

**Whole games.** `tests/online/relay-play NAME PLAYERS SECONDS [LOSS% DELAY JITTER]` starts two to eight games, on the relay and with `THROUGH` also on the pretended Steam, in Foehn or under Wine, with the local Worker, the pretended Cloudflare and `turnd`, all in networks of their own without a way out. A test robot hosts, passes the short code on and plays. The script counts what the relay sends to the players and says how much that is in an hour. The README beside it has all wishes, among them `ACTS`, a list of things that happen on the way. Measured on 28 December 2026, in MB an hour from the relay to all players together, with the 4 bytes of the relay and, in brackets, with 28 more for IP and UDP:

| | e1m1 | a hall with 60 monsters |
|-|-|-|
| 2 players | 54 (65) | 96 (107) |
| 4 players | 175 (208) | 214 (247) |

**Tests that must exist**

| Who | What |
|-|-|
| steam | Lines: unknown SteamID, wrong tag, slot used again, more than 128. Limits for each peer the same as on the direct way. Old session dropped only after 3 s of silence. Direct packets unread in a hidden session. Bans over two sessions with the same mark, and none with another. A player kicked on Steam who comes to the next session without it. A ban while the number of the household changes. The host's Steam ends with one, two and seven guests. A flood in one line while seven others play. The same channel for a new line. No Steam session left after the end. ICE check: each of the three steps wrong. Loader under Wine with the pretended DLL: two games play |
| foehn | Helper: no Steam, wrong file, crash and hang inside the library, the game killed (nothing stays behind), a flood of one SteamID, Steam ends and comes back, bad packets from both ends, files of the home folder closed. Two games in Foehn, and one in Foehn with one under Wine |
| relay | `test_turn`: each error of section 8, a refused address beside seven good ones, the same address twice, the end of a credential, loss and delay, 24 hours of simulated clock. Decoder with bent packets. Worker: each row of section 9, old and new rooms crossed, stop for the day and for the 31 days, 6 GB, 40 for a household, the first credential after a quiet day gives 200, analytics that do not answer, more than 45 to revoke, names that are 126 long, no address in the object |
| pages | `test_online`: eight players on all three ways at once, each step of section 6 failing, coming back, no step without its yes. An old code in `mods/join.txt`: start, and no packet before the press. Vectors for offers. All packets, pages and log lines of a hidden session searched for the players' addresses, as bytes and as text |
| all | Real games: `foehn/tools/online GAME SITE ways`. A real 1.1.0-beta.6 as guest of a new host and the other way round |

## 12. Versions

`NXN_HANDSHAKE_VERSION` is 10. The packets keep their form. The number goes up so that old and new refuse each other with today's sentences, also over a forwarded port, instead of half working together. 1.0.2 and beta.6 among themselves go on with `/v1/`.

**Order of the release:** first the Workers, then the game. The Workers work without the secrets for TURN: only `relay` gives 503 then, and everybody with Steam plays. If a new game meets a site without `/v2/`, `open` gives 404. That reads as "nextural.dev does not answer." and never as "no open game has this code".

## 13. Files and owners

One owner for each file. Somebody else asks in the room first.

| Owner | Loader repository | Website repository |
|-|-|-|
| **steam** | `src/net/*` (new: `nx_steam.h`, `steam_types.h`, `steam_way.c`, `lines.c`), `rust/src/net/mod.rs`, `mk/net.mk`, `mk/steam.mk`, `tests/net/*`, `tests/steam/*` without `steamclient.cpp`, `docs/spec/net.md` | |
| **foehn** | `foehn/*` (new: `src/steam.cpp`, `tools/steam-check`, `tests/steam.cpp`), `tests/steam/steamclient.cpp` | |
| **relay** | `src/online/turn.c`, `nx_turn.h`, `rust/src/net/turn.rs`, `rust/src/crypto/*`, `rust/src/net/ffi.rs`, `tests/online/test_turn.c`, `turnd.c`, `relay.inc`, `relay_play.c`, `relay-play`, `mk/turn.mk` | `workers/meet/*`, `tools/*`, `docs/DEPLOY.md` |
| **pages** | the rest of `src/online/*`, `rust/src/net/way.rs`, `src/loader/mod_net.c`, `mod_menu.c`, `nx_state.h`, `mk/online.mk`, the rest of `tests/online/*`, `tests/loader/*`, `docs/spec/online.md`, this file | `site/*`, `content/*` |

`ffi.rs` gets the line for `nxn_dec_ways` from pages and the lines for TURN from relay.

**In the branch from the start:** the headers `nx_steam.h`, `steam_types.h` (Valve's structures in our own words, with checks of their sizes, for the Windows part and for Foehn's helper), `nx_turn.h`, `tests/steam/wire.h` and `pretend.h`, the new parts of `nx_net.h`, `nx_way.h` and `nx_online_keys.h`, and every function that another owner calls with an empty body. An empty function says "not there": `nx_steam_get` gives NULL, `nx_turn_look` `REFUSED`, `nx_net_line_add` 0. So the game goes on playing as before until the parts come. The lookup of `turn.cloudflare.com` works already in `call.c` and in Foehn's `fetch.cpp`. `nx_call.h` has the new rows `OPEN2`, `WAIT2`, `KNOCK2`, `RELAY`, `CLOSE2` and `NX_CALL_TURN_NAME` beside the old ones. When `online.c` uses them, pages removes the old rows and the 2.

**Who needs what from whom**

| Needs | From | Until then |
|-|-|-|
| `nx_steam_get`, lines | steam | pages works with a table of its own in `test_online` |
| `FoehnSteam*` | foehn | steam tests with the DLL under Wine |
| `router.c`, `steam.c` | steam, before anything else | foehn begins with the helper's outer process and writes `steamclient.cpp` against `pretend.h` |
| `nx_turn` | relay | pages starts with Steam and direct |
| Worker v2 | relay | pages uses the formats of `tests/online/vectors.h` |

## 14. Open

- **Real Steam is untried.** The real library, the state 100 of the relay network, the ICE check and the helper's fence show themselves only in the owner's try with a friend. Two games with one SteamID cannot meet through Steam, so the try needs two accounts.
- What the network part of `steamclient.so` needs from its caller beside the callbacks is not documented. If the state stays `WARMING` in Foehn, this is the first place to look.
- Real Cloudflare is untried: ChannelBind in full, the delay after revoking, how late and how exact the analytics are, whether the 28 bytes of IP and UDP count, and whether an allocation really takes only 10 peers.
- A guest with beta.6 or 1.0.2 gets the sentence about the version only over the host's relay. If the host gets none, or if the guest's router uses a new port for each address, he reads after a minute that the host's game does not answer or that the routers do not let them through. The host always reads that an older game tried.
- Vista has only the forwarded port.
- Networks without UDP have no way. TURN over TLS would be the next step.
- The controller makes the TURN key, the token for the analytics and the billing alert.
