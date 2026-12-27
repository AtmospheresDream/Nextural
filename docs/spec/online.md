# Online play without a forwarded port

Host and Join use nextural.dev to exchange addresses. The games then talk directly over [UDP](net.md). A forwarded port still works without the service. See `nextural.dev/docs/ONLINE.md` for the service, wire sizes and rationale.

## Parts

| File | Job | Owner |
|-|-|-|
| `src/online/nx_online_keys.h` | Address, STUN server, public keys. An empty `NX_ONLINE_HOST` shows only the old way | planner, then the release |
| `src/online/nx_way.h` | Join codes, offers, address checks and the connection state machine. No sockets, clocks or threads | way |
| `src/online/nx_online.h`, `online.c` | Host, join and leave operations, status and worker thread | way |
| `src/online/play.inc` | Host and Join pages | way |
| `src/online/nx_call.h` | Calls to the service. `NX_CALLS` is the one table of paths and sizes for WinHTTP and for Foehn's helper | account and menu |
| `src/online/nx_proof.h` | Statements, the linked game, records | account and menu |
| `src/online/nx_signin.h`, `signin.c` | Sign in through the browser: start, look, stop | account and menu |
| `src/online/nx_callback.h` | The one listener on 127.0.0.1, for the loader and for Foehn's helper | account and menu |
| `src/loader/mod_online.c` | Player history and record events | account and menu |

A test build gets `-DNX_ONLINE_TEST='"file"'` with the same names as `nx_online_keys.h`. `npm start` of the website writes that file as `nx_online_test.h` beside `nx_get_test.h`. It is marked `NX_ONLINE_TEST_BUILD`, and `tools/release_scan` refuses the mark. Only a test build accepts loopback addresses.

## Threads

Host or Join starts the online worker. It runs until the guest joins or the host ends the session. It derives secrets, calls the service, queries STUN and sends the packets from `nx_way_next`. It polls every 20 ms during the 12 s busy window, refreshed by OPEN packets. Otherwise it polls every 100 ms. The reader queues up to 32 STUN replies and OPEN packets.

Keep the inner and outer SHA-256 states across the 100,000 rounds. An earlier local timing put the cost at 0.9 s with fresh HMAC setup each round and about half that with reuse.

The main thread calls `nx_online_poll` once per frame. The worker keeps running through map loads and while the window is in the background. Frames never wait for the network.

| Function in `src/loader/mod_net.c` | Job |
|-|-|
| `nx_session_open` | Open the host session and socket. |
| `nx_session_reached` | Set the host's advertised public IP. |
| `nx_session_enter` | Start the guest handshake. |
| `nx_session_net` | Return the session the worker sends through. |

## Steps

| Step | Line on the page and in `mods/loader.log` |
|-|-|
| `ADDRESS` | "Finding your public address..." |
| `SERVICE` | "Telling nextural.dev about your game..." |
| `WAITING` | "Your game waits for players." The page also lists current and incoming players. |
| `KNOCKING` | "Looking for the game..." |
| `OPENING` | "Opening the way to the host...", or "Waiting for the host's game..." when the service has not heard from the host's game for a few seconds |
| `JOINING` | "Joining..." |
| `JOINED` | Session status |
| `LOST` | "Connection lost. Your game tries again..." |
| `FAILED` | Failure reason |

The host keeps its step on service errors, records the reason in `why` and retries. A guest normally gets `FAILED`.

- After `JOINED`, a timeout on a short-code connection gives `LOST`. Retry the same code after 1, 3, 8, 15 and 30 s. Give up after five retries and show the reason. A connection lasting at least 60 s resets the retry count on timeout.
- Never retry a direct connection, a host shutdown, a kick, a ban or a goodbye because the account joined elsewhere.
- On Cancel, the page and pause menu say "You left the session. To join again, open MODS, Multiplayer."

Leave cancels the call and closes the socket. The host allows 2 s to close the room at the service. Otherwise it expires. Game shutdown waits at most 1.5 s. Starting a local map stops a guest's search. Leaving the page keeps it running. Returning shows the current state.

## The machine `nx_way`

| State | Leaves it when |
|-|-|
| `ASKING` | A matching STUN reply from the queried address gives `READY`. After 5 s without one, enter `NO_STUN`. A later reply can still give `READY`. |
| `READY` | On a guest, `nx_way_meet` takes the host's offer and enters `OPENING`. A host stays here and adds guests. |
| `OPENING` | A valid OPEN with `heard = 1` gives `OPEN` and sets `where` to the sender. `heard = 2` gives `FULL` (no place now). After 8 s without either, enter `CLOSED`. |

**STUN**

- Send type 0x0001, length 0, cookie 0x2112A442 and 96 random bits at 0, 0.5, 1.5 and 3.5 s. Accept only matching type 0x0101 replies with IPv4 XOR-MAPPED-ADDRESS (0x0020, family 1).
- After success, hosts and guests still waiting for the host query every 20 s. Retry at 5 s intervals for the first three misses. Check a changed address again after 1 s.
- Increment `changes` when two consecutive replies agree on a new address or the old address returns after three unanswered queries. The held service connection may have died too.

**OPEN**

Check length, header, tag and nonce. The sender's IP must belong to the offer for that nonce. Accept the public address only through `nx_place_public`. Use home addresses only when both public IPs match and `nx_place_home` accepts them.

- A host admits up to 80 new nonces (`NX_WAY_GUESTS`) per 60 s. The service allows 60 knocks per room per minute plus up to 16 queued knocks. It can limit the actual sender. Anyone with the code can supply an arbitrary address in an offer, so the host cannot count guests by that address.
- Reuse a slot after 60 s. Answer OPENs for at most 53 s. Keep the last 880 nonces (ten minutes at full capacity). A repeated nonce makes `nx_way_meet` return 0 without sending.
- Eight extra slots each send four rounds of `heard = 2` within a second. Ignore further offers. The scheduled probes total at most 832 per offered address per minute (80 × 10 + 8 × 4). Replies have a separate limit of 20 per admitted nonce.
- Until WELCOME, a guest in `OPEN` sends `heard = 1` to the chosen address every 2 s. The host replies.
- The main thread uses `nx_net_met` to tell `nx_way_met` which guests joined, left or were refused. `nx_way_list` counts a guest as incoming only after an OPEN arrives. For a missed attempt the page shows "A player could not reach you." for up to a minute. A later active or completed attempt from the same public IP suppresses the warning.

Hosts try UDP port 27960, then any free port. Guests and test builds request a free port. With 27960 forwarded, the host's old join code works immediately.

## Changes in `src/net`

- `nx_net_prepare(n, bind_ip, port, key, nonce, now)` opens the socket and starts the reader before the address of the host is known. `nx_net_host` and `nx_net_join` then use this socket, this key and this nonce. Without it both work as before.
- After `nx_net_prepare`, the reader queues type 10 OPEN packets of exactly 45 bytes and STUN replies of 20 to 128 bytes from a queried address with the right type and cookie. These bypass the session queue. OPEN has its own limit of 16 attempts per IP bucket per second, separate from HELLO.
- `nx_net_send_small(n, ip, port, data, len)` sends at most 64 bytes on the socket, from any thread.
- `NXN_HANDSHAKE_VERSION` is 8. Since version 5, CHALLENGE and JOIN each carry a session public key. JOIN ends with a one-byte `has` flag. If set to 1, append a 110-byte statement and a 64-byte signature. See [packet layouts](net.md).
- Omit Steam tickets over `NXN_TICKET_MAX` (730 bytes, previously 937 in 1.0.1). A 1.0.1 guest understands rejection code `version`. A newer guest also displays its own version.
- An online guest waits 45 s for CHALLENGE as long as OPENs keep coming, and 10 s without them.
- Reject code 8, `signed`: the host wants signed-in players only and the statement is missing or wrong. It is sent after the check of the cookie, before Steam is asked.
- Reliable system record 3 (`PROOF`) comes from the host. Field sizes in bytes are peer ID 1 (u8), nonce 16, public key 32, cookie 16, statement 110 and signature 64. After WELCOME the newcomer gets proofs for signed-in peers. For the host (peer 1), zero the nonce, cookie and signature. Existing guests get the newcomer's proof if signed in.
- Each game checks the host key against CHALLENGE. Guest signatures must cover that key. `nx_proof_check` binds the statement to the public and session keys. An invalid proof leaves the player unsigned and the connection open. A later `JOIN` record cannot change a verified name.
- A valid statement and signature for an existing player number replace that guest. Only the account holder's game can sign. The old game receives goodbye 7 (`elsewhere`) and displays "Your account joined this game from another computer." It stops retrying so the games cannot evict each other repeatedly. The host, peers and scripts see `timeout`, since this usually follows a broken connection.
- After dropping a peer, the host repeats BYE at 100, 200, 400, 800 and 1,600 ms while the socket stays open. On session shutdown the game sends three copies at once. Losing a single BYE used to leave a kicked guest waiting 20 s.
- `bans.txt` gets `account <32 hex> <time> <name>`. 1.0.1 keeps lines it does not know.

## Files

The loader keeps these files in `online/` beside `mods/`. Mods and the VFS cannot reach them. Tests check that the game's own opens report missing files.

| File | Contents |
|-|-|
| `token` | 78 bytes. The token (32), the last `who` reply (42) for the name before the first request, and the last four link code characters. Account and the site show those characters to identify this game. |
| `players.txt` | Last 30 players. Each line holds the time, a 32-digit hexadecimal player number or `-`, and a name. Dates use local time. |
| `told` | Present once the player accepts the IP address notice. |

`nx_file_private` replaces `token` atomically through `token.new`. Only the player can read it (mode 0600 under Wine and Foehn, a single access list entry on Windows).

Record a player after three consecutive one-second checks. When full, evict the oldest entry without a number first. A host can invent unlimited unsigned names. Evict a numbered entry only when all entries have numbers.

Keep tokens out of logs, command lines, environment variables and errors. Foehn's helper gets it in the body through the socket and gives it to `curl` through standard input.

## Web client

Each `nx_call_start` request must match its size in `NX_CALLS`. Each lane runs one request at a time.

| Lane | Requests |
|-|-|
| `NX_LANE_WAIT` | `WAIT` |
| `NX_LANE_ACCOUNT` | `LINK`, `WHO`, `RECORD`, `END` |
| `NX_LANE_SHORT` | `OPEN`, `CLOSE`, `KNOCK`, `SIGN`, `NX_CALL_STUN_NAME` |

A slow account request cannot delay game setup. **Get mods** uses its own client. `nx_call_look` returns 0 while running, then the HTTP status or a negative reason. Oversized replies give `NX_CALL_BAD`. Release builds use HTTPS without redirects or cookies. `NX_CALL_STUN_NAME` returns up to four IPv4 addresses via `getaddrinfo` on a Windows worker or via Foehn's helper.

**Host retries**

| Result | Action |
|-|-|
| `open` or `wait` fails | Retry after 2, 4, 8, 16, then every 30 s. Use 12 s for HTTP 429. |
| `wait` returns 404 | Reopen immediately with the same code and token. |
| `open` returns 409 before showing the code | Another host has the room. Try two replacement codes, then treat 409 as no reply. |
| `open` returns 409 after showing the code | Keep existing guests and show "This code no longer works." When alone, get a new code and show "The old code stopped working. Use this one." |
| Public address changes, returns after three missed queries, or wall clock advances over 10 s during sleep | Drop the held `wait` and reopen immediately. The connection may have died silently. |

Start waits at least 2 s apart. The first knock reaches the host immediately and later knocks can share a reply.

A linked host renews its statement after 12 hours or immediately after sleep. On failure, keep the old statement and retry every minute. Statements last one day with a further day's grace. Guests never renew. To players joining more than two days later, those guests appear unsigned.

**Guest retries**

- Retry `knock` once after 2 s on no reply, 404, 409 or 503. A host may need time to reopen a lost room.
- On 429, retry `knock` or `sign` once after 12 s. Show "The service takes no more requests now."
- After 8 s without a connection, knock with a fresh nonce. If the second attempt fails, knock a third time. Only try opening again if the public address or port changed since the second knock. A host can take 23 s to notice an address change. Until then the service gives the old address.
- For a room without a host (200 with an empty offer), show "Waiting for the host's game..." and knock every 12 s for one minute.

**Account and request timing**

Only 410 signals that the site ended the link. Delete `token` then. Treat 403 as no reply. Cloudflare can send it during an attack or for an IP with a bad reputation. Neither should unlink a player.

For each call, `nx_http_begin` sets the WinHTTP timeout both between packets and before the first reply. Without the second timeout Wine ends a held `wait` after 21 s.

Requests start when the player chooses Host, Join or an Account action. Linked games have two exceptions.

- Opening Account requests `who`. When signing with no known reply or one at least ten minutes old, schedule `who` 15 s later. This avoids the site's limit of 20 requests per IP in 10 s when friends join together from one house.
- With records on, the game sends new records automatically.

Only linked guests request a statement when using an old join code. Each signing attempt allows 3 s.

## Sign in through the browser

**Sign in** obtains a code through the browser. Typed codes still work. Both routes send `LINK` with the code and a SHA-256 hash of the locally generated token. Later authenticated calls send the token itself.

1. The game takes a state of 16 random bytes, written as 32 lower case hexadecimal digits, and opens a TCP listener on 127.0.0.1. The system chooses the port.
2. It opens the browser with `https://nextural.dev/account/link?port=PORT&state=STATE`. The player signs in with Steam there, which also makes the account the first time, and presses **Link my game**.
3. The site makes a code and sends the browser to `http://127.0.0.1:PORT/link?code=CODE&state=STATE`. It also displays the code in case the redirect fails.
4. The listener answers with a 303 to `https://nextural.dev/account/link/done`, closes, and the game sends `LINK`.

`nx_callback.h` handles the non-blocking listener for steps 1, 3 and 4. It serves one connection at a time.

- Match `GET /link?code=CODE&state=STATE HTTP/1.1` exactly. HTTP/1.0 also works. CODE has eight characters from `0123456789ABCDEFGHJKMNPQRSTVWXYZ`. Compare all 32 state digits in constant time.
- Require exactly one `Host: 127.0.0.1:PORT` line. This prevents another site reaching the listener under its own name.
- Allow 2,048 bytes and 2 s per request. Reply 404 to invalid requests and keep listening.
- Stop on the first valid request, after ten minutes, on Cancel, on manual code entry or at game exit.

The state ties the callback to this sign-in. Without it a web page could link someone else's account. Other programs running as the same user can read the browser command line at launch. They could submit a different code during those ten minutes. Account shows the resulting name.

On Windows and Wine, `signin.c` runs a worker in the game process and opens the browser with `ShellExecuteW`. In Foehn the game can neither listen nor start a program, so a helper does it (`foehn/src/signin.cpp`). The loader finds it through `FoehnSignStart`, `FoehnSignLook` and `FoehnSignStop`. `nx_sign_look` gives `WAITING` with the address for Copy address, `CODE` with the code, `FAILED` or `LATE`.

| What happened | Sentence |
|-|-|
| `LATE` | "Ten minutes are over. Choose Sign in again." |
| `FAILED` | "Sign in does not work now. Type a code." |

In menu-only mode the first MODS page polls for the answer. The code field accepts letters because `input.text` runs in this mode too.

If the listener is unreachable, the browser replaces the code with an error after a second. Account says "Does the browser not find the game? Go back" / "there and choose Type a code instead."

## Pages

Keep menu lines to 45 characters.

| Page | Holds |
|-|-|
| first use, once | "The other players will see your IP address," / "and you will see theirs. While Steam runs," / "host and guests see each other's SteamID too." with Continue and Back |
| Host | Host online, Only signed-in players (on/off), Host with a forwarded port (the 1.0.1 page) |
| opening a game | Current step and Cancel. On failure, show the reason, forwarding instructions and Host with a forwarded port. |
| Hosting | the step, the last news, the code in large letters, Copy code, Copy link, Copy old join code, Banned players, players with Kick, Leave session |
| Join | One field for a short code, link or old code. Join session, Paste, Clear and Enter address and key. |
| joining | Step, code and Cancel. On failure, show the reason, Try again and Enter another code. |
| MODS | **Sign in** starts immediately and opens Account, even without mods. Once linked, the account name opens the same page. |
| Account, unlinked | Sign in, "Or open nextural.dev/account/link yourself" / "and type the code from there.", code field and details of what the game sends. |
| Account, waiting | Copy address and Cancel appear below the former Sign in button so a double click hits neither. |
| Account, linked | Name, last four link code characters, four digits for namesakes and when others see them, record setting and End the link with confirmation. |
| Played with | Last 30 names, four digits for lookalikes or names starting with such digits, sign-in status, date and Clear list. |

**Join the last session again** appears on the first Multiplayer page if a code or key remains, except after the host ends the session. A new session has a new code. Return in a code field activates Join session or Link. Editing clears the entry error.

Account and Played with use IDs 70 to 78 and 86 to 88 across `src/online/pages.inc` and `src/loader/mod_menu.c`. Sign in on the first page uses 89. `src/online/play.inc` uses 79 to 86, including 86 for leaving the wait screen.

Without an address in `nx_online_keys.h` the pages are those of 1.0.1, with the forwarded port only.

## Names and records

`nx_name_of(peer, &signed_in)` in `mod_online.h` supplies lists and nametags with up to 24 ASCII characters for the game font. It reports whether a verified statement supplied the name.

- Menus and messages append "(not signed in)" to unsigned names. In a map a white tick marks verified names above heads, in the list and at the screen edge. Anyone can use an unticked name.
- The host numbers duplicate unsigned names, e.g. "Kim (2)", even beside a verified Kim. Verified names never get this suffix.
- Linked games use the account name when hosting or joining, so it stays the same when the statement arrives. Unlinked games use `mods/player.txt`.

A tick confirms a Steam name. Steam allows duplicates. `nx_net_alike` in `nx_net.h` treats 0 and O alike, and 1, I and l alike, because they look similar in the game font. Thus "OIive The Dog" and "Olive The Dog" match in sessions, Played with and Banned players.

- For matching verified names, `nx_net_peers` prefixes the first four hexadecimal digits of each player number, e.g. "5E18 Olive The Dog". Narrow lists cut off the end.
- Names starting with such digits always get a prefix. "0202 Kim" becomes "0404 0202 Kim" to prevent impersonation.
- Players see their own name without the prefix in play. Account explains which digits others see and when. Multiplayer shows the prefix if it always applies.
- Banned players uses the same rule for matching rows. Leave and kick messages keep the last displayed name.
- In a sentence, a name containing `"` or ending a word with `.`, `!`, `?` or `:` goes in quotation marks. A `"` in the name becomes an apostrophe.

If a verified name matches one of the last 30 but its number is new for that name, warn once. Show "This is not the Olive The Dog you met before." or, if both are present, "5E18 Olive The Dog is not the Olive The Dog you met before."

`src/loader/mod_online.c` detects records. `src/online/link.c` queues up to eight without blocking. Unsent records disappear at exit. Failed sends are lost except that the next floor event can resend the deepest floor. A 409 on `RECORD` switches records off and clears the queue.

| Record | When |
|-|-|
| floor | Enter a `bottomless` floor up to 100,000 with a deepest floor above the last acknowledged one. |
| campaign | Finish a mod campaign. In multiplayer only the host reaches the end state. |
| together | Accumulate 300 one-second checks (five minutes) in maps with another player, once per session. |

| Why | Sentence |
|-|-|
| `NO_ADDRESS` | "Your network gives no answer over UDP." |
| `NO_SERVICE` | "nextural.dev does not answer." |
| `NO_TOOL` | "Online play needs the program curl." (Foehn only) |
| `TOO_OLD` | "This Windows is too old for games with a code." (Windows Vista, which has no TLS 1.2) |
| `BUSY` | "The service takes no more requests now." |
| `NO_GAME` | "No open game has this code." |
| `GAME_FULL` | "Too many players are joining. Try again." |
| `HOST_AWAY` | "The host's game does not answer." |
| `ROUTERS` | "Your two routers do not let the games meet." |
| reject codes of the handshake | See [what the joiner reads](net.md#what-the-joiner-reads) and [what the host reads](net.md#what-the-host-reads). |
| `signed` | "The host lets in signed-in players only. Open Account on the Multiplayer page to sign in." |

- `NO_SERVICE`, `NO_TOOL`, `TOO_OLD`, `BUSY` and `ROUTERS` add "The old way still works: the host forwards" / "UDP port 27960 and sends the old join code."
- `NO_ADDRESS` needs different advice because forwarding also needs UDP. Show "Either this computer is offline, or the" / "network or a firewall blocks UDP. Another" / "network can help."
- `NO_GAME` adds "Each new game has a new code. Ask your" / "friend for it."
- During host retries, add "Your game tries again by itself.", except for `TOO_OLD`.

Signing in and linking say "This Windows is too old for a safe connection to nextural.dev, so the game cannot be linked with an account.", and no browser is opened.

## Which routers work

| Host \ guest | none | F | A | P | S |
|-|-|-|-|-|-|
| no router, public address | yes | yes | yes | yes | yes |
| F, full cone | yes | yes | yes | yes | yes |
| A, address restricted | yes | yes | yes | yes | yes |
| P, port restricted | yes | yes | yes | yes | **no** |
| S, symmetric | yes | yes | yes | **no** | **no** |

Two players behind one router meet through their home addresses. P is what most routers at home do. S is what many mobile networks, some providers with shared addresses and some offices do. A pair that cannot meet hears it after 16 to 18 s, together with the old way. There is no relay.

## Tests

`make test-online` runs six programs.

| Program | Checks |
|-|-|
| `test_formats` | Website vectors in `tests/online/vectors.h`. |
| `test_way` | STUN, router types, loss and delay in one process with a simulated clock. |
| `test_online` | Nine players in separate processes, simulated service and routers, ThreadSanitizer and UndefinedBehaviorSanitizer. Covers sessions, failures, taken or lost codes, one account on two computers, sleep, days of hosting and cancellation. |
| `test_link` | Linked game and account files. |
| `test_callback` | Valid, invalid, oversized and missing requests. |
| `test_met` | Player history and warnings for lookalike names. |

- `make test-online-wine` runs the web client in Wine against a server that misbehaves (`call.sh`), and `test_callback`. The same calls go through the helper in the tests of Foehn (`foehn/tests/fetch.cpp`).
- `make test-loader-features` checks menu pages and messages with a stand-in for `nx_online.h`.
- `make test-rust` and `make test-net` check the packet decoders and fuzz packet inputs.

For real games, run `npm start` in the website repository for the Workers and simulated routers. Use the generated headers for both builds.

```sh
make win32 GET_TEST=/absolute/path/nx_get_test.h
make -C foehn build/get-test/foehn-test GET_TEST=/absolute/path/nx_get_test.h
foehn/tools/online GAME_FOLDER SITE_FOLDER PART
```

Choose a PART for Foehn or Wine.

| PART | Expected result |
|-|-|
| `kinds` | All router pairs match the table above. |
| `open` | Pairs with one public computer connect. |
| `eight` | A full session survives a guest returning and a host address change. |
| `troubles` | Connection failures show the right reasons. |
| `whole` | Two players link accounts through Chrome and simulated Steam. The host's link gives the code typed into the other game. Both finish two maps. Between maps the profile shows five minutes together. End both links, play unsigned and check the explanation for incompatible routers. |
| `names` | Two accounts with the same Steam name meet and show distinct prefixes. |
| `sign_in` | With no mod, start Sign in on the first page. Check the browser address, simulated Steam login, return to the game, name on both pages and unlinking. Double-click Sign in and check the game still waits. Choose Type a code instead and enter the site's code. |

The browser tests use `nextural.dev/tests/visit.mjs` and save pictures in the output folder. The `whole` mod omits scripts because a busy machine can exhaust the CPU budget and end the session.

A test build of Foehn never starts the player's browser. It starts `build/get-test/opener` instead of `xdg-open`, which writes the address into the file named by `OPENER_TOLD`.

A test build takes `NX_ROUTE=PORT,HOME-ADDRESS`, wraps every datagram with the 6 bytes of its other end and sends it to that port of 127.0.0.1, where the pretended router of that player listens. The code for it is compiled only with `NX_ONLINE_TEST`.

In Wine the games run without `ALSOFT_DRIVERS=null`: the silent driver of the OpenAL that comes with the game runs its mixer on a stack that is not aligned, and the game ends with a page fault after a few seconds of sound. Pipes and files that a test hands to a running game lie in the folder of the game, because the fence of Foehn closes everything else.
