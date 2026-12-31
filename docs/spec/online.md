# Online play without a forwarded port

Host and Join use nextural.dev to find each other. The games then connect through Steam or a Cloudflare relay. A direct connection requires both players' consent. See [ways.md](ways.md) for route selection, formats, the relay and the Worker. This page covers the online thread, menu pages, messages and tests. A forwarded port still works without the service. The service is part of the website, whose source is private.

## Parts

| File | Job | Owner |
|-|-|-|
| `src/online/nx_online_keys.h` | Address, STUN server, public keys. An empty `NX_ONLINE_HOST` shows only the old way | planner, then the release |
| `src/online/nx_way.h` | Join codes, offers, address checks and the connection state machine. No sockets, clocks or threads | way |
| `src/online/nx_turn.h`, `turn.c` | The client of the relay. No sockets, clocks or threads either | relay |
| `src/online/nx_online.h`, `online.c` | Host, join and leave operations, the choice of the way, status and worker thread | way |
| `src/online/play.inc` | Host and Join pages | way |
| `src/online/nx_call.h` | Calls to the service. `NX_CALLS` is the one table of paths and sizes for WinHTTP and for Foehn's helper | account and menu |
| `src/online/nx_proof.h` | Statements, the linked game, records | account and menu |
| `src/online/nx_signin.h`, `signin.c` | Sign in through the browser: start, look, stop | account and menu |
| `src/online/nx_callback.h` | The one listener on 127.0.0.1, for the loader and for Foehn's helper | account and menu |
| `src/loader/mod_online.c` | Player history and record events | account and menu |

A test build gets `-DNX_ONLINE_TEST='"file"'` with the same names as `nx_online_keys.h`. `npm start` of the website writes that file as `nx_online_test.h` beside `nx_get_test.h`. It is marked `NX_ONLINE_TEST_BUILD`, and `tools/release_scan` refuses the mark. Only a test build accepts loopback addresses.

## Threads

Host or Join starts the online worker. It runs until the guest joins or the host ends the session. On the relay it runs until the guest leaves, because the relay wants an answer every few seconds. It derives secrets, calls the service and sends the packets from `nx_way_next` and `nx_turn_next`. It queries STUN only if direct connections are allowed. It polls every 20 ms during the 12 s busy window, refreshed by OPEN packets. Otherwise it polls every 100 ms. The reader queues up to 32 STUN replies and OPEN packets.

Keep the inner and outer SHA-256 states across the 100,000 rounds. An earlier local timing put the cost at 0.9 s with fresh HMAC setup each round and about half that with reuse.

The main thread calls `nx_online_poll` once per frame. From the first look at the Multiplayer page on it also calls `nx_steam_tick`, asks `look` of the Steam table every 250 ms and leaves the answer for the worker, which never calls `look` itself. The worker keeps running through map loads and while the window is in the background. Frames never wait for the network.

| Function in `src/loader/mod_net.c` | Job |
|-|-|
| `nx_session_open` | Open the host session and socket. |
| `nx_session_mark` | Give the mark of the host, from `online/mark` or a new one. |
| `nx_session_reached` | Set the host's advertised public IP. |
| `nx_session_enter` | Start the guest handshake. |
| `nx_session_net` | Return the session the worker sends through. |

## Steps

| Step | Line on the page and in `mods/loader.log` |
|-|-|
| `STARTING` | "Getting ready..." The host waits for Steam or for the relay. No code is shown yet. |
| `ADDRESS` | "Finding your public address...", only if the host allows direct connections |
| `SERVICE` | "Telling nextural.dev about your game..." |
| `WAITING` | "Your game waits for players." The page also lists current and incoming players. |
| `KNOCKING` | "Looking for the game..." |
| `OPENING` | "Connecting through Steam...", "Connecting through the relay...", "Opening the way to the host..." for a direct connection, or "Waiting for the host's game..." when the service has not heard from the host's game for a few seconds |
| `JOINING` | "Joining..." |
| `JOINED` | Session status |
| `LOST` | "Connection lost. Your game tries again..." |
| `FAILED` | Failure reason |

The host keeps its step on service errors, records the reason in `why` and retries. A guest normally gets `FAILED`.

- After `JOINED`, a timeout on a short-code connection gives `LOST`. Retry the same code after 1, 3, 8, 15 and 30 s, on the way that worked before and then on the others. Give up after five retries and show the reason. A connection lasting at least 60 s resets the retry count on timeout.
- Never retry a connection with a long code, a host shutdown, a kick, a ban or a goodbye because the account joined elsewhere.
- On Cancel, the page and pause menu say "You left the session. To join again, open MODS, Multiplayer."

Leave cancels the call and closes the socket. The host allows 2 s to close the room at the service. Otherwise it expires. Game shutdown waits at most 1.5 s. Starting a local map stops a guest's search. Leaving the page keeps it running. Returning shows the current state.

## The machine `nx_way`

| State | Leaves it when |
|-|-|
| `ASKING` | A matching STUN reply from the queried address gives `READY`. After 5 s without one, enter `NO_STUN`. A later reply can still give `READY`. |
| `READY` | On a guest, `nx_way_meet` takes the host's offer and enters `OPENING`. A host stays here and adds guests. |
| `OPENING` | A valid OPEN with `heard = 1` gives `OPEN` and sets `where` to the sender. `heard = 2` gives `FULL` (no place now). After 8 s without either, enter `CLOSED`. |

**Without STUN**

On Steam and on the relay there is no address to ask for. `nx_way_start` with no STUN server is `READY` from the start. Its places are the pretended addresses of the lines. A guest gets 12 s on Steam and 8 s on the other ways.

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

A host who allows direct connections tries UDP port 27960, then any free port. With 27960 forwarded, the old join code works immediately. All others and test builds take a free port, and the page shows no old join code.

## Changes in `src/net`

- `nx_net_prepare(n, bind_ip, port, key, nonce, now)` opens the socket and starts the reader before the address of the host is known. `nx_net_host` and `nx_net_join` then use this socket, this key and this nonce. Without it both work as before.
- After `nx_net_prepare`, the reader queues type 10 OPEN packets of exactly 45 bytes and STUN replies of 20 to 128 bytes from a queried address with the right type and cookie. These bypass the session queue. OPEN has its own limit of 16 attempts per IP bucket per second, separate from HELLO.
- `nx_net_send_small(n, ip, port, data, len)` sends at most 64 bytes on the socket, from any thread.
- `NXN_HANDSHAKE_VERSION` is 10. Since version 5, CHALLENGE and JOIN each carry a session public key. JOIN ends with a one-byte `has` flag. If set to 1, append a 110-byte statement and a 64-byte signature. See [packet layouts](net.md).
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
| `players.txt` | Last 30 players. Each line holds the time, a 32-digit hexadecimal player number, the SteamID of a player without an account on the Steam way or `-`, and a name. Dates use local time. |
| `mark` | 16 random bytes that go out with each `wait`. The service makes the number of a household from them, so a ban of one day holds over several sessions. A new one is made at each session unless such a ban still runs. |

`told` of older versions counts for nothing.

`nx_file_private` replaces `token` atomically through `token.new`. Only the player can read it (mode 0600 under Wine and Foehn, a single access list entry on Windows).

Record a player after three consecutive one-second checks. When full, evict the oldest entry without a number first. A host can invent unlimited unsigned names. Evict a numbered entry only when all entries have numbers.

Keep tokens out of logs, command lines, environment variables and errors. Foehn's helper gets it in the body through the socket and gives it to `curl` through standard input.

## Web client

Each `nx_call_start` request must match its size in `NX_CALLS`. Each lane runs one request at a time.

| Lane | Requests |
|-|-|
| `NX_LANE_WAIT` | `WAIT` |
| `NX_LANE_ACCOUNT` | `LINK`, `WHO`, `RECORD`, `END` |
| `NX_LANE_SHORT` | `OPEN`, `CLOSE`, `KNOCK`, `RELAY`, `SIGN`, `NX_CALL_STUN_NAME`, `NX_CALL_TURN_NAME` |

A slow account request cannot delay game setup. **Get mods** uses its own client. `nx_call_look` returns 0 while running, then the HTTP status or a negative reason. Oversized replies give `NX_CALL_BAD`. Release builds use HTTPS without redirects or cookies. `NX_CALL_STUN_NAME` and `NX_CALL_TURN_NAME` return up to four IPv4 addresses via `getaddrinfo` on a Windows worker or via Foehn's helper.

**Host retries**

| Result | Action |
|-|-|
| `open` or `wait` fails | Retry after 2, 4, 8, 16, then every 30 s. Use 12 s for HTTP 429. |
| `wait` returns 404 | Reopen immediately with the same code and token. |
| `open` returns 409 before showing the code | Another host has the room. Try two replacement codes, then treat 409 as no reply. |
| `open` returns 409 after showing the code | Keep existing guests and show "This code no longer works." When alone, get a new code and show "The old code stopped working. Use this one." |
| `relay` returns 402 or 503 | Say in the next `open` that there is no relay. Ask again after 5 minutes at the earliest, or after 1 minute for other errors if the host has no way at all. |
| Steam comes, Steam is gone for 15 s, or the relay gives another address | `open` again with the same code. If the old relay address is gone, start `wait` anew too. The host may have a new address himself, and then the old call hangs until it times out. |
| Public address changes, returns after three missed queries, or wall clock advances over 10 s during sleep | Drop the held `wait` and reopen immediately. The connection may have died silently. |

Start waits at least 2 s apart. The first knock reaches the host immediately and later knocks can share a reply.

A linked host renews its statement after 12 hours or immediately after sleep. On failure, keep the old statement and retry every minute. Statements last one day with a further day's grace. Guests never renew. To players joining more than two days later, those guests appear unsigned.

**Guest retries**

- Retry `knock` once after 2 s on no reply, 404, 409 or 503. A host may need time to reopen a lost room.
- On 429, retry `knock` or `sign` once after 12 s. A guest returning with session mods retries a full queue (409) after 2.5–4.6 s and a rate limit (429) after 12 s. After 65 s the ordinary retry rule applies. Show "The service takes no more requests now."
- After 8 s without a connection on the relay or directly, knock once more with a fresh nonce. On Steam there is one attempt of 12 s.
- Each way that fails leads to the next one. A direct connection is tried only if the guest has switched it on, and then first.
- A guest who has neither Steam nor the relay knocks once without any way, to hear whether the room exists and whether the host allows direct connections.
- If the host offers no relay yet, knock again with the same offer after 2, 4 and 8 s. The first knock is what makes the host get one. The service hands an identical offer to the host only once, so the host keeps up to 8 of them for 30 s and hears them again when his relay stands.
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
| question | Text with Yes and No, before the first packet of every connection that shows an address. See [below](#who-is-asked) |
| Host | Host online, what the others see of you, Direct connections (on/off), Only signed-in players (on/off), Host with a forwarded port (the 1.0.1 page) |
| opening a game | Current step and Cancel. On failure, show the reason, forwarding instructions and Host with a forwarded port. |
| Hosting | the step, the last news, the code in large letters, Copy code, Copy link, Copy old join code if direct connections are allowed, Banned players, Players with each connection and the Mute, Kick and Ban actions, Leave session |
| Join | One field for a short code, link or old code. Join session, Paste, Clear, Enter address and key, Direct connections (on/off). |
| joined | The way in one line: "Through Steam. No player sees your IP address.", "Through the relay. No player sees your IP address." or "Direct. The host sees your IP address." |
| joining | Step, code and Cancel. On failure, show the reason, Try again and Enter another code. |
| MODS | **Sign in** starts immediately and opens Account, even without mods. Once linked, the account name opens the same page. |
| Account, unlinked | Sign in, "Or open nextural.dev/account/link yourself" / "and type the code from there.", code field and details of what the game sends. |
| Account, waiting | Copy address and Cancel appear below the former Sign in button so a double click hits neither. |
| Account, linked | Name, last four link code characters, four digits for namesakes and when others see them, record setting and End the link with confirmation. |
| Played with | Last 30 names, four digits for lookalikes or names starting with such digits, sign-in status, date and Clear list. |

**Join the last session again** appears on the first Multiplayer page if a code or key remains, except after the host ends the session. A new session has a new code. Return in a code field activates Join session or Link. Editing clears the entry error.

Account and Played with use IDs 70 to 78 and 86 to 88 across `src/online/pages.inc` and `src/loader/mod_menu.c`. Sign in on the first page uses 89. `src/online/play.inc` uses 79 to 86, including 86 for leaving the wait screen, and 92 and 93 for Yes and No.

### Who is asked

Nothing is asked for Steam and the relay, because no player sees an address there. The page says "no player" and not "nobody", because Valve or Cloudflare do see it.

| When | Question |
|-|-|
| The host switches on **Direct connections** | "Everybody who has the code can then see your" / "IP address, and you see the address of each" / "player who joins directly. Allow it?" |
| The guest switches on **Direct connections** | "The host then sees your IP address, and you" / "see the address of the host. Connect directly" / "if the host allows it too?" |
| **Host with a forwarded port** | "The join code contains your IP address, and" / "you see the address of each player who joins." / "Continue?" |
| A long code, or address and key | "This code leads directly to the host. The" / "host sees your IP address, and you see the" / "address of the host. Continue?" |
| The hidden ways failed and the host allows direct connections | "Neither Steam nor the relay led to the host." / "The host allows a direct connection. The host" / "then sees your IP address, and you see the" / "address of the host. Connect directly?" |

- Both switches are off at each start of the game and are not saved. A yes to one of the last two questions counts for this one join.
- `join_now` in `mod_menu.c` asks for long codes, so the question also comes for a code from `mods/join.txt`, for **Join the last session again** and for the clipboard. No packet leaves before the press.
- If only the guest has the switch on, his page says "The host allows no direct connection. Your game goes through Steam or the relay."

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
| `NO_FIT` | "Nextural and Foehn do not fit together." (Foehn only, when it refuses a call because the two come from different versions) |
| `BUSY` | "The service takes no more requests now." |
| `NO_GAME` | "No open game has this code." |
| `GAME_FULL` | "Too many players are joining. Try again." |
| `HOST_AWAY` | "The host's game does not answer." |
| `ROUTERS` | "Your two routers do not let the games meet." Only if nothing but a direct connection could be tried |
| `NO_WAY` | "Steam is not running, and the relay does not answer.", "Steam is not ready yet, and the relay does not answer.", "Steam does not work now, and the relay does not answer.", "The host has no Steam, and the relay does not answer." |
| `USED_UP` | "The relay is used up for now." |
| `NOT_THROUGH` | "The two games did not reach each other." |
| `OLD_HOST` | "The host has an older Nextural." |
| `ASK_DIRECT` | "Neither Steam nor the relay led to the host.", with the question above |
| reject codes of the handshake | See [what the joiner reads](net.md#what-the-joiner-reads) and [what the host reads](net.md#what-the-host-reads). |
| `signed` | "The host lets in signed-in players only. Open Account on the Multiplayer page to sign in." |

- `BUSY` adds "If trying again does not help, it works" / "again at 11:00. Or the host forwards UDP" / "port 27960 and sends the old join code." The time is midnight UTC on the clock of the player, because Cloudflare counts the requests of a day until then.
- `NO_SERVICE`, `NO_TOOL`, `TOO_OLD` and `ROUTERS` add "The old way still works: the host forwards" / "UDP port 27960 and sends the old join code."
- `NO_FIT` adds "Start the game with tools/play. If that" / "does not help, load the Linux download" / "again."
- `NO_ADDRESS` needs different advice because forwarding also needs UDP. Show "Either this computer is offline, or the" / "network or a firewall blocks UDP. Another" / "network can help."
- `NO_GAME` adds "Each new game has a new code. Ask your" / "friend for it."
- `NO_WAY` adds "Start Steam, then start the game again.", "Try again in a moment. If that does not help," / "go online in Steam.", what `nx_steam_why` says and "Try again in a moment.", or "Ask the host to start Steam, then the game" / "again. The host then has a new code."
- `USED_UP` adds "It still works if both of you have Steam" / "running." A guest without Steam also reads "Start Steam, then start the game" / "again."
- `NOT_THROUGH` adds "Try again. If it stays like this, both of" / "you can allow direct connections."
- `OLD_HOST` adds "Ask the host to update it."
- When a player with an older version knocks, the host reads "A player with an older Nextural tried to join. Ask them to update."
- During host retries, add "Your game tries again by itself.", except for `TOO_OLD` and `NO_FIT`. A host without Steam whose relay fails reads "Your game keeps trying the relay. Or start" / "Steam, then start the game again." instead of both.

Signing in and linking say "This Windows is too old for a safe connection to nextural.dev, so the game cannot be linked with an account.", and no browser is opened.

## Which routers work

This table counts for direct connections only. Steam and the relay work behind every router that lets UDP out.

| Host \ guest | none | F | A | P | S |
|-|-|-|-|-|-|
| no router, public address | yes | yes | yes | yes | yes |
| F, full cone | yes | yes | yes | yes | yes |
| A, address restricted | yes | yes | yes | yes | yes |
| P, port restricted | yes | yes | yes | yes | **no** |
| S, symmetric | yes | yes | yes | **no** | **no** |

Two players behind one router meet through their home addresses. P is what most routers at home do. S is what many mobile networks, some providers with shared addresses and some offices do. A pair that cannot meet directly goes on to Steam or the relay after 16 to 18 s.

## Tests

`make test-online` runs six programs.

| Program | Checks |
|-|-|
| `test_formats` | Website vectors in `tests/online/vectors.h`. |
| `test_way` | STUN, router types, loss and delay in one process with a simulated clock. |
| `test_online` | Nine players in separate processes, simulated service, a pretended Steam in shared memory and `turnd` as the relay, ThreadSanitizer and UndefinedBehaviorSanitizer. Covers sessions on all three ways at once, each way failing, the change to the next one, coming back, a yes that is missing on one side, an older guest, taken or lost codes, one account on two computers, sleep, days of hosting and cancellation. In a session without direct connections every packet to Steam, to the relay and to the service is searched for the player's own address, and nothing may go anywhere else. |
| `test_link` | Linked game and account files. |
| `test_callback` | Valid, invalid, oversized and missing requests. |
| `test_met` | Player history and warnings for lookalike names. |

- `make test-online-wine` runs the web client in Wine against a server that misbehaves (`call.sh`), and `test_callback`. The same calls go through the helper in the tests of Foehn (`foehn/tests/fetch.cpp`).
- `make test-loader-features` checks menu pages and messages with a stand-in for `nx_online.h`.
- `make test-rust` and `make test-net` check the packet decoders and fuzz packet inputs.

The tests with real games also need the source of the website, which is not public. Its `npm start` runs the Workers, a pretended Steam sign-in, a pretended relay and pretended routers on this computer and writes the two headers for the test builds.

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
| `ways` | Four games, two of them with a pretended Steam. One guest comes through Steam, two through the relay, one of these with direct connections on while the host has them off. All play a map, the relay forgets everybody, and the guest comes back. No log holds an address. |
| `bans` | Four games on the hidden ways. A wrong letter in the code. The host kicks a guest on Steam and one on the relay. Both stay out, also without Steam and in the host's next session, until the host lets them in again. In the level first a guest and then the host ends Steam, and those who were on it come back over the relay. At last the host kicks the guest whose Steam had ended. He starts Steam again and still stays out. |
| `mixed` | One guest through Steam, one through the relay and one directly in one session. The host kicks the one who came directly. He stays out directly and over the relay until the host lets him in again. |
| `words` | Three games go through every sentence and every question about the ways, with pictures. It needs a site whose Meter has counted nothing yet that day. |
| `slow` | Three games with a pretended Steam that takes six seconds to get ready and five for a session. One gets ready with its window minimized. In the level first a guest and then the host ends Steam, and everybody comes back over the relay. At last the relay is used up, and the guest reads so. It takes about ten minutes. |
| `older` | Two games with an older version (`OLD=FOLDER`, a checkout with both test builds) and two with this one. Each host reads who has to update, each guest reads why it cannot join, and the two older games still play together. |
| `members` | Four games, three of them signed in through the browser, for **Only signed-in players**. The one without an account is refused on Steam and on the relay. The host kicks by account on both ways, and the account stays out also when it comes back the other way, until the host lets it in. Then everybody may join, and the names in the level and under Played with are looked at. Run it in `homes`. |
| `house` | Two games of an older version (`OLD=FOLDER`) and two of this one behind one address at the same time. Both pairs play for a minute, the Steam of the new guest ends, he comes back over the relay, and the old pair notices nothing. Run it in `homes`. |
| `sign_in` | With no mod, start Sign in on the first page. Check the browser address, simulated Steam login, return to the game, name on both pages and unlinking. Double-click Sign in and check the game still waits. Choose Type a code instead and enter the site's code. |

`ways`, `bans`, `mixed`, `words`, `slow`, `older`, `members` and `house` need that local site, started with `--stun WAY --turn WAY+80`, `WAY` in the environment, `make build/online/turnd` and `make -C foehn build/router build/steamclient.so`. `SCREEN=1920x1080` or `SCREEN=1024x768` makes the games fill screens of that size.

`tests/online/homes OUTPUT_FOLDER PLAYERS SITE_FOLDER COMMAND` runs one of these parts in a closed network. It takes the ports from the key that `build/get-test` was built with, starts the site itself and gives `URL` and `WAY` to the command. Player N then has a network of his own with the address 93.184.216.(11 + N), and all packets of each home are recorded. `ways`, `bans` and `mixed` then look for the addresses of the other players in the packets, in the memory of the game and its helpers, and in all files, as bytes and as text (`make build/online/seek`).

`whole`, `names` and `sign_in` also steer a Chrome of their own. All parts save pictures in the output folder. The `whole` mod omits scripts because a busy machine can exhaust the CPU budget and end the session.

A test build of Foehn never starts the player's browser. It starts `build/get-test/opener` instead of `xdg-open`, which writes the address into the file named by `OPENER_TOLD`.

A test build takes `NX_ROUTE=PORT,HOME-ADDRESS`, wraps every datagram with the 6 bytes of its other end and sends it to that port of 127.0.0.1, where the pretended router of that player listens. The code for it is compiled only with `NX_ONLINE_TEST`.

In Wine the games run without `ALSOFT_DRIVERS=null`: the silent driver of the OpenAL that comes with the game runs its mixer on a stack that is not aligned, and the game ends with a page fault after a few seconds of sound. Pipes and files that a test hands to a running game lie in the folder of the game, because the fence of Foehn closes everything else.
