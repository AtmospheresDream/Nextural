# Online play without a forwarded port

What the loader does. The service, all sizes on the wire and the reasons are in `docs/ONLINE.md` of the website's repository. The transport is [net.md](net.md), which stays valid with the changes below. The old way with a forwarded port works without the internet service and is never removed.

## Parts

| File | Job | Owner |
|-|-|-|
| `src/online/nx_online_keys.h` | Address, STUN server, public keys. An empty `NX_ONLINE_HOST` shows only the old way | planner, then the release |
| `src/online/nx_way.h` | Code, offers, address rules, and the opening of the way as a machine without sockets, clocks or threads | way |
| `src/online/nx_online.h`, `online.c` | The whole thing for the menu: host, join, leave, what is going on, and the thread that does it | way |
| `src/online/play.inc` | The pages from Host and Join to playing | way |
| `src/online/nx_call.h` | Calls to the service. `NX_CALLS` is the one table of paths and sizes for WinHTTP and for Foehn's helper | account and menu |
| `src/online/nx_proof.h` | Statements, the linked game, records | account and menu |
| `src/online/nx_signin.h`, `signin.c` | Sign in through the browser: start, look, stop | account and menu |
| `src/online/nx_callback.h` | The one listener on 127.0.0.1, for the loader and for Foehn's helper | account and menu |
| `src/loader/mod_online.c` | Pages | account and menu |

A test build gets `-DNX_ONLINE_TEST='"file"'` with the same names as `nx_online_keys.h`. `npm start` of the website writes that file as `nx_online_test.h` beside `nx_get_test.h`. It is marked `NX_ONLINE_TEST_BUILD`, and `tools/release_scan` refuses the mark. Only a test build accepts loopback addresses.

## Threads

One thread, "online", runs from Host or Join until the way is open (guest) or the session ends (host). It derives the secrets, starts calls, asks STUN and sends what `nx_way_next` gives out, every 20 ms while something is opening and every 100 ms otherwise. The reader thread puts STUN answers and OPEN packets into a box of 32 for it. The 100,000 rounds take 0.9 s here when every HMAC starts from the key again, and half of that when the two inner states of SHA-256 are kept, which the code must do. The game's main thread calls `nx_online_poll` once per frame, which does what the thread has asked for: open the session with its socket (`nx_session_open`), add a player who has proved that he is reachable (`nx_session_reached`), and start the handshake (`nx_session_enter`). These functions are in `mod_net.c`; `nx_session_net` gives the thread the session it sends through. No frame waits for the network, and a load or a window behind others stops nothing here.

## Steps

| Step | Line on the page and in `mods/loader.log` |
|-|-|
| `ADDRESS` | "Finding your public address..." |
| `SERVICE` | "Telling nextural.dev about your game..." |
| `WAITING` | "Your game waits for players." On the page also who is coming and who is there |
| `KNOCKING` | "Looking for the game..." |
| `OPENING` | "Opening the way to the host...", or "Waiting for the host's game..." when the service has not heard from the host's game for a few seconds |
| `JOINING` | "Joining..." |
| `JOINED` | the sentences of the session |
| `LOST` | "Connection lost. Your game tries again..." |
| `FAILED` | the sentence of the reason |

A host keeps his step when something goes wrong and tries again, with the reason in `why`. A guest gets `FAILED`, except after `JOINED`: a connection that ends by itself is `LOST`, and the game tries again with the same code after 1, 3, 8, 15 and 30 s. It gives up after the fifth try. A session that the host ended, a kick, a ban and a goodbye because the same account joined from another game are never followed by a try. When the player presses Cancel meanwhile, the page and the pause menu say "You left the session. To join again, open MODS, Multiplayer.", and when the game gives up they give the reason.

Leave stops everything at once: the open call is dropped, the socket is closed, and the host's room is closed at the service within 2 s, or it ends there by itself. Closing the game does the same and waits 1.5 s at most. A guest who starts a map of his own while his game still looks for the host stops looking. Leaving the page stops nothing; the page shows the state when the player comes back.

## The machine `nx_way`

| State | Leaves it when |
|-|-|
| `ASKING` | an answer from the asked STUN address with the right number names an address: `READY`. After 5 s: `NO_STUN` |
| `READY` | guest: `nx_way_meet` gives it the host's offer: `OPENING`. A host stays here, and `nx_way_meet` adds a guest each time |
| `OPENING` | a valid OPEN with `heard` = 1 arrives: `OPEN`, and `where` is its sender. With `heard` = 2, "no place now": `FULL`. After 8 s: `CLOSED` |

- STUN question: type 0x0001, length 0, cookie 0x2112A442, 96 random bits; sent at 0, 0.5, 1.5 and 3.5 s, then every 20 s for a host and for a guest who still waits for his host. Answer: type 0x0101, XOR-MAPPED-ADDRESS (0x0020), family 1. Everything else is dropped. `changes` counts up when two answers in a row name another address, and when the same address answers again after three questions without an answer, because the open call to the service has then lost its connection too.
- An OPEN counts only if length, header, tag and nonce are right and its IP is in the offer that belongs to the nonce.
- On a host `nx_way_meet` opens for every new nonce, at most `NX_WAY_GUESTS` = 80 in 60 s. The service lets 60 knocks a minute through to a room and hands over at most 16 that waited, so the host is never the narrower door, and whoever knocks without end is stopped at the service, where his real address is known. The host does not count by the address in an offer, because whoever has the code can write any address there. The place of a guest is free again after 60 s, longer than the 53 s in which his OPENs are answered. A nonce that was met before returns 0 and sends nothing; the last 880 are kept, which is ten minutes at full speed. Beyond the 80 there are eight places for guests who hear "no place now" through four OPEN with `heard` = 2 in a second, and everybody after them gets nothing. So a host sends at most 832 OPEN per place and minute, whatever the service hands him. `nx_way_met` marks a guest who is in, was refused or has left; the main thread knows it from `nx_net_met`. `nx_way_list` counts as coming only guests from whom an OPEN arrived. It also says whether somebody tried in the last minute and never got in, which the host's page shows as "A player could not reach you." It takes the public place only if `nx_place_public` allows it, and the home places only if both public IPs are equal and `nx_place_home` allows them.
- While a guest is `OPEN` but not yet welcomed, it sends OPEN with `heard` = 1 to that place every 2 s, and the host's machine answers.

The socket of a host is UDP port 27960 as today, or any free port if that is taken; a guest takes any. So the old code of an online session works at once where the port is forwarded. Tests always name another port.

## Changes in `src/net`

- `nx_net_prepare(n, bind_ip, port, key, nonce, now)` opens the socket and starts the reader before the address of the host is known. `nx_net_host` and `nx_net_join` then use this socket, this key and this nonce. Without it both work as before.
- The reader lets two more things through once `nx_net_prepare` ran: type 10 with exactly 45 bytes, and packets from the asked STUN address with the cookie. They go into their own box and never to the session, and strangers have the limit per IP that HELLO has.
- `nx_net_send_small(n, ip, port, data, len)` sends at most 64 bytes on the socket, from any thread.
- Since handshake version 5 `NXN_TICKET_MAX` is 730. CHALLENGE and JOIN carry a public key made for this session, and JOIN ends with u8 `has` and, if it is 1, a statement of 110 bytes and a signature of 64. [net.md](net.md) says what they are made of. A Steam ticket that is longer than 730 is left out, as one above 937 was in 1.0.1. A 1.0.1 player gets the reject code `version`, which 1.0.1 already explains. In the other direction the new game adds its own version to the sentence.
- An online guest waits 45 s for CHALLENGE as long as OPENs keep coming, and 10 s without them.
- Reject code 8, `signed`: the host wants signed-in players only and the statement is missing or wrong. It is sent after the check of the cookie, before Steam is asked.
- System record 3, `PROOF`: peer u8, nonce 16, public key 32, cookie 16, statement 110, signature 64, reliable, from the host. After WELCOME a guest gets one for the host (peer 1, all zeros but key and statement) and one for every signed-in guest; the others get one for the newcomer. Each game checks it itself: the host's key must be the one of CHALLENGE, a guest's signature must cover the host's key, and `nx_proof_check` ties the statement to the public key and to the session key. A wrong one leaves the player as not signed in and closes nothing. A name that was checked cannot be changed by a later `JOIN` record.
- A valid statement with the player number of somebody who is still in the session replaces that player. Only his own game can make the signature for it. The game that was replaced gets the goodbye reason 7, `elsewhere`. It ends the session for good and says "Your account joined this game from another computer." Otherwise two games with one account would throw each other out in turn. The host, the other players and scripts hear `timeout`, because most of the time it is one player whose connection broke.
- A game that ends a session or kicks somebody sends BYE again after 100, 200, 400, 800 and 1,600 ms, as long as the socket is open, and three at once when it closes. With one BYE a kicked guest whose datagram got lost waited 20 s.
- `bans.txt` gets `account <32 hex> <time> <name>`. 1.0.1 keeps lines it does not know.

## Files

They are in `online/` in the game folder, beside `mods/`. No path of a mod or of the VFS leads there, and the game's own opens of `online/` count as a missing file; tests prove it. `token` holds 78 bytes: the token (32), the last answer to `who` (42), so the name is there before the first call, and the last four letters of the link code, which the Account page and the site both show, so the player finds this game in the list there. `nx_file_private` writes it through `token.new` in one step, readable by the player alone: mode 600 under Wine and in Foehn, an access list with one entry on Windows. `players.txt` holds the last 30 people, one line each: time, player number in 32 hex digits or `-`, name. When it is full, the oldest line without a player number goes first, because a host can show any number of made-up players without an account; one with a number goes only if all have one. The page shows the days in the time zone of the computer. `told` exists once the player has confirmed the sentence about IP addresses.

A token never stands in a log, a command line, an environment or an error. Foehn's helper gets it in the body through the socket and gives it to `curl` through standard input.

## Web client

`nx_call_start` takes one of the calls of the table with exactly its size, one call per lane at a time. `NX_LANE_WAIT` is for `WAIT` only, `NX_LANE_ACCOUNT` for `LINK`, `WHO`, `RECORD` and `END`, so that a slow answer about an account never holds up a game that is opening. `Get mods` keeps its own way. `nx_call_look` gives the HTTP status, 0 while running, or a negative reason; a longer answer than the table allows is `NX_CALL_BAD`. No redirect, no cookie, HTTPS only. `NX_CALL_STUN_NAME` returns up to four IPv4 addresses, on Windows from `getaddrinfo` on a worker, in Foehn from the helper.

A host whose `open` or `wait` fails tries again after 2, 4, 8, 16 and then every 30 s, and after 12 s if the service said 429. Two waits begin at least 2 s apart, so several knocks in a row end one wait instead of one each; the first of them still reaches the host at once. 404 on `wait` leads to `open` with the same code and token at once. 409 on `open` means that somebody else holds the room. Before the code was shown the game takes another one, at most twice, and then treats 409 like no answer. A host who was away long enough to lose a room that he had already shown keeps playing with the guests he has, reads "This code no longer works.", and gets a new code as soon as nobody is with him, with "The old code stopped working. Use this one." When the public address changes, comes back after three lost questions, or the clock jumps by more than 10 s because the computer slept, the game drops the held `wait` and opens the room again at once, since the old connection may be dead without a sign.

A linked host fetches a new statement 12 hours after the last one, and at once when the computer slept, because a statement is good for a day and the game allows one day more. If that fails, he tries again every minute and shows the old one meanwhile. A guest's statement is not renewed: to those who join more than two days after him he is not signed in.

A guest repeats a `knock` once after 2 s when the service does not answer, answers 409 or 503 or knows no such room, since a host whose room was lost needs a moment to open it again. After 429 he repeats a `knock` or a `sign` once too, after 12 s, and reads "The service takes no more requests now." meanwhile. If the way does not open within 8 s he knocks again with a new nonce. If that fails too he knocks a third time, but opens only if the host's public place is another one than in the second knock: a host needs up to 23 s to notice a new address, and until then the service hands out the old one. When the room is there and its host is not (200 with an empty offer), he sees "Waiting for the host's game..." and knocks again every 12 s, for a minute.

Only 410 means that the site has ended the link; the game then deletes `token`. 403 counts like no answer, because Cloudflare's own front sends it too, for example to an address with a bad reputation or during an attack, and that must not cost a player his link.

Each call has its own time for the answer, and `nx_http_begin` gives it to WinHTTP twice, as the time between two packets and as the time until the answer begins. Without the second one Wine ends a held `wait` after 21 s. `who` is asked when the Account page opens, and 15 s after a `sign` if the last answer is more than ten minutes old: a full home of friends who join at once would otherwise reach the limit in front of the site (20 requests of one address in 10 s). Nothing is called before the player presses Host, Join or a button on the Account page, with two exceptions, both only for a linked game: opening the Account page asks `who`, and a record is sent when there is one and the player has records switched on. A guest who joins with an old code asks for a statement only if his game is linked, for at most 3 s.

## Sign in through the browser

**Sign in** gives the game a link code without typing. Nothing at the service knows the difference: the code goes into the same call `LINK`, with the token that never leaves the game, and typed codes go on working.

1. The game takes a state of 16 random bytes, written as 32 lower case hexadecimal digits, and opens a TCP listener on 127.0.0.1. The system chooses the port.
2. It opens the browser with `https://nextural.dev/account/link?port=PORT&state=STATE`. The player signs in with Steam there, which also makes the account the first time, and presses **Link my game**.
3. The site makes a code and sends the browser to `http://127.0.0.1:PORT/link?code=CODE&state=STATE`. It shows the code too, for the case that this does not arrive.
4. The listener answers with a 303 to `https://nextural.dev/account/link/done`, closes, and the game sends `LINK`.

`nx_callback.h` holds steps 1, 3 and 4 as functions that never wait. The first line of a request must be `GET /link?code=` with eight letters and digits, `&state=` with the 32 digits, and HTTP/1.0 or 1.1, letter by letter. There must be one `Host` line, exactly `127.0.0.1:PORT`, so a page on another site cannot reach the listener under a name of its own. The state is compared in constant time. A request has 2 KB and 2 s, and one connection is served after the other. Everything wrong gets a 404, and the listener goes on. It ends with the first right request, after ten minutes, with Cancel, when the player types a code instead, and with the game.

The state proves that the answer belongs to this start: without it any page could link the game to an account of somebody else. The browser gets the address on its command line, which other programs of the same user can read while it starts. They could use it only to give the game another code within these ten minutes, and the page Account shows the name that came of it.

On Windows and under Wine `signin.c` does all this in the process of the game, on a thread of its own, and opens the browser with `ShellExecuteW`. In Foehn the game can neither listen nor start a program, so a helper does it (`foehn/src/signin.cpp`); the loader finds it through `FoehnSignStart`, `FoehnSignLook` and `FoehnSignStop`. `nx_sign_look` gives `WAITING` with the address for Copy address, `CODE` with the code, `FAILED` or `LATE`.

| What happened | Sentence |
|-|-|
| `LATE` | "Ten minutes are over. Choose Sign in again." |
| `FAILED` | "Sign in does not work now. Type a code." |

When no mod is on, only the menu runs, and the first page of MODS asks for the answer itself. The field for the code takes letters there too, because `input.text` is hooked in that mode.

When the browser cannot reach the listener, it shows its own error in the place of the code after a second. So the page Account says "Does the browser not find the game? Go back" / "there and choose Type a code instead."

## Pages

Lines have at most 45 characters. Under Multiplayer:

| Page | Holds |
|-|-|
| first use, once | "The other players will see your IP address," / "and you will see theirs. While Steam runs," / "host and guests see each other's SteamID too." with Continue and Back |
| Host | Host online; Only signed-in players: on/off; Host with a forwarded port (the page of 1.0.1) |
| opening a game | the step, Cancel; when something fails the sentence, the old way and Host with a forwarded port |
| Hosting | the step, the last news, the code in large letters, Copy code, Copy link, Copy old join code, Banned players, players with Kick, Leave session |
| Join | one field that takes the new code, the link and the old code; Join session, Paste, Clear; Enter address and key |
| joining | the step, the code, Cancel; after a failure the sentence, Try again and Enter another code |
| MODS | the first page of all, also when no mod is on: **Sign in**, which starts at once and shows the page Account. When the game is linked, the name stands there and leads to the same page |
| Account | not linked: Sign in, below it "Or open nextural.dev/account/link yourself" / "and type the code from there." with a field, and what is sent; while the browser is open Copy address and Cancel, below the place of Sign in, so that a double click presses neither; linked: the name with the last four letters of the link code, the four digits for namesakes or, if the name begins with such digits itself, that others always see them, whether records are on, and End the link with a question |
| Played with | the last 30 names, the four digits if two look the same or a name begins with such digits itself, who of them was not signed in, the date, Clear list |

Join the last session again is on the first Multiplayer page, except after the host has ended the session, because his next one has a new code. Return in the field of a code does what Join session or Link does. A sentence about a wrong entry goes away when the text in the field changes. `src/online/pages.inc` holds Account and Played with; their buttons have the numbers 70 to 78 and 86 to 88, and Sign in on the first page has 89. `src/online/play.inc` holds the rest with the numbers 79 to 85.

Without an address in `nx_online_keys.h` the pages are those of 1.0.1, with the forwarded port only.

## Names and records

`nx_name_of(peer, &signed_in)` in `mod_online.h` is the one place that nametags and lists take a name from. It gives at most 24 letters of ASCII, which the font of the game has, and says whether the name comes from a statement that was checked. The menu and the messages write "(not signed in)" behind a name without one. In a map, where there is no room for that, a name that was checked has a small white tick in front, above the head, in the list and at the edge of the picture; a name without a tick can be anybody's. A player without an account who takes a name that somebody in the session has already gets a number from the host, as in "Kim (2)", also beside a checked name. A checked name is never changed that way. A linked game hosts and joins under the name of its account, not under the one in `mods/player.txt`, so the name does not change when the statement arrives.

A tick means that the name comes from Steam, where names can be the same. When the names of two checked players of a session look the same, `nx_net_peers` puts the first four hexadecimal digits of the player number in front of each, as in "5E18 Olive The Dog"; in front, because narrow lists cut a name at its end. A checked name that itself begins with such a number, like "0202 Kim", always gets its own number in front, "0404 0202 Kim", so nobody can pretend to be the numbered Kim. Names look the same when they differ only in 0 and O or in 1, I and l, because the font of the game shows these letters almost alike: "OIive The Dog" with a capital I is one name with "Olive The Dog" here, in the list of the last 30, on Banned players and for the numbers in front. `nx_net_alike` in `nx_net.h` is the one place for that. A player sees no number at his own name; the Account page tells him which one the others see, and when they see it. If they always see it, the Multiplayer page shows it in front of his name too. When a checked player has a name that looks like one from the last 30 but another number, and that number is not in the list under this name, the game says once "This is not the Olive The Dog you met before.", or "5E18 Olive The Dog is not the Olive The Dog you met before." if both are there. The page Banned players puts the digits in front in the same way when the names of two rows look the same, and the message that somebody left or was kicked uses the name that the list showed last.

`mod_online.c` puts records into a queue of eight and never waits for them. A record that does not arrive because the service is away is lost, and so is the queue when the game closes. Only the deepest floor goes out again, together with the next new floor.

| Record | When |
|-|-|
| floor | a new floor of `bottomless` was entered that is deeper than the best one sent |
| campaign | the campaign of a mod reached its end; only in the game of the host, since guests do not reach that state |
| together | five minutes in a map while somebody else was in the session, once per session |

| Why | Sentence |
|-|-|
| `NO_ADDRESS` | "Your network gives no answer over UDP." |
| `NO_SERVICE` | "nextural.dev does not answer." |
| `NO_TOOL` | "Online play needs the program curl." (Foehn only) |
| `BUSY` | "The service takes no more requests now." |
| `NO_GAME` | "No open game has this code." |
| `GAME_FULL` | "Too many players are joining. Try again." |
| `HOST_AWAY` | "The host's game does not answer." |
| `ROUTERS` | "Your two routers do not let the games meet." |
| reject codes of the handshake | the sentences of 1.0.1, for `mods`, `order` and `version` those of [net.md](net.md) |
| `signed` | "The host lets in signed-in players only. Open Account on the Multiplayer page to sign in." |

`NO_SERVICE`, `NO_TOOL`, `BUSY` and `ROUTERS` are followed by "The old way still works: the host forwards" / "UDP port 27960 and sends the old join code." `NO_ADDRESS` is not, because the old way needs UDP too. It says "Either this computer is offline, or the" / "network or a firewall blocks UDP. Another" / "network can help." `NO_GAME` is followed by "Each new game has a new code. Ask your" / "friend for it." While a host tries again by himself, "Your game tries again by itself." stands below the sentence.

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

- `make test-online` runs five programs. `test_formats` checks the vectors of the website's repository (`tests/online/vectors.h`). `test_way` simulates STUN, routers of all kinds, loss and delay in one process with its own clock. `test_online` runs the thread of `online.c` with nine players in nine processes, a stand-in for the service and routers, under the thread sanitizer: sessions, troubles, codes that are taken or lost, two computers with one account, a computer that slept, a host who plays on for days, and cancelling at any moment. `test_link` is about the linked game and its files. `test_callback` sends the listener right and wrong requests, too long ones and none at all.
- `make test-online-wine` runs the web client in Wine against a server that misbehaves (`call.sh`), and `test_callback`. The same calls go through the helper in the tests of Foehn (`foehn/tests/fetch.cpp`).
- `make test-loader-features` goes through every page and every sentence with a stand-in for `nx_online.h`.
- `make test-rust` and `make test-net` hold the decoders and the fuzzing of the packets that are new here.
- `foehn/tools/online GAME_FOLDER SITE_FOLDER PART` plays with real games, in Foehn or in Wine, through the website's Workers (`npm start` there) and its pretended routers. `kinds` tries all pairs of routers, `open` those with a computer that has no router, `eight` a full session with a guest who comes back and a host whose address changes, `troubles` every failure. `whole` goes the way of two players from the first page to the last, once with accounts and once without: Chrome signs both in with the pretended Steam, both games are linked, the host's join link is opened and typed into the other game, two maps are played to their ends, between them the record of five minutes together appears on the profile, both links are ended, and at last a pair of routers that cannot meet reads why. Its mod has no script: on a busy computer a script can be stopped for its CPU budget, and that ends the session. `names` lets two accounts with the same Steam name meet. Both leave a picture of every step in the output folder and need `tests/visit.mjs` of the website's repository. Two builds are needed: `make win32 GET_TEST=/absolute/path/nx_get_test.h` here and in `foehn` `make build/get-test/foehn-test` with the same variable. `sign_in` goes the way of **Sign in** without a mod: the button on the first page, the address that the browser gets, Chrome with the pretended Steam, the way back to the game, the name on both pages, and the end of the link. Then a double click on Sign in must leave the game waiting, and the code that the site shows behind Type a code instead is typed into the game.

A test build of Foehn never starts the player's browser. It starts `build/get-test/opener` instead of `xdg-open`, which writes the address into the file named by `OPENER_TOLD`.

A test build takes `NX_ROUTE=PORT,HOME-ADDRESS`, wraps every datagram with the 6 bytes of its other end and sends it to that port of 127.0.0.1, where the pretended router of that player listens. The code for it is compiled only with `NX_ONLINE_TEST`.

In Wine the games run without `ALSOFT_DRIVERS=null`: the silent driver of the OpenAL that comes with the game runs its mixer on a stack that is not aligned, and the game ends with a page fault after a few seconds of sound. Pipes and files that a test hands to a running game lie in the folder of the game, because the fence of Foehn closes everything else.
