# Online play with real games

The programs here (`test_*.c`) run with `make test-online` and `make test-turn`, see [online.md](../../docs/spec/online.md) and [ways.md](../../docs/spec/ways.md). This page is about whole sessions of real games on this computer: short code, local website, pretended Steam and pretended relay. Nothing leaves the computer, and the real Steam is never touched.

## Robots play: relay-play

```sh
Z=/path/to/the/test/harness SITE=/path/to/nextural-site tests/online/relay-play NAME PLAYERS SECONDS
```

That one command builds what it needs, starts the website, the relay, the router of the pretended Steam and two to eight games, lets the robots of [tests/coop](../coop/README.md) host and join with the short code, and plays for up to 480 seconds. It needs the website repository with its `node_modules`. Everything lies in `run/rigs/relay-NAME` of the harness, the results in `out`. Take a new name each time, and a second copy of the website for a second session at the same time.

Each player has a closed network of his own with the address 93.184.216.(11 + N). Player 0 is the host.

Three more numbers describe the line between two players: percent lost, delay and jitter in milliseconds, for one direction. `relay-play NAME 4 60 3 60 15` is the line `60 15 3` of tests/coop. The relay gets half of it for each of its two legs.

| In the environment | |
|-|-|
| `THROUGH="0 1 2"` | these players have the pretended Steam, the others take the relay |
| `WITH="foehn wine foehn"` | what each player runs in. The last word counts for the rest |
| `MOD`, `MAP` | the folder of a mod and the first map. The default is the hall of `mods/coop_horde` with 60 monsters |
| `ACTS` | what happens during the session, one line each: second, who, what |
| `SIZE`, `TURN_MEMORY` | the windows (640x480), and the memory for all together. A game in Foehn takes about 260 MB, one in Wine about 550 |
| `GET_TEST`, `ONLINE_TEST` | keys of your own, with absolute paths. Without them the build takes `tests/get/keys.h` and `relay_keys.h`, which name the ports 8787, 28000 and 28080 |

```sh
ACTS=$'20 3 leave\n35 3 join\n50 0 kick 2\n60 0 start e1m1\n80 relay forget\n100 1 sleep 60' \
	THROUGH="0 1" tests/online/relay-play evening 4 200
```

| ACTS line | |
|-|-|
| `N join` | joins with the host's code, for the first time or again |
| `N leave`, `0 kick ID`, `0 start MAP`, and every other `act` of tests/coop | an order for the robot. The first guest has the ID 2 |
| `N steam off`, `N steam on` | this player's Steam ends, or starts again |
| `N sleep SECONDS` | the computer sleeps: its programs stand still and its line is down |
| `N address` | the home gets another address, as after the nightly reconnect of some providers |
| `N shot NAME` | a picture of the window |
| `relay forget`, `relay revoke all`, `relay loss 5`, ... | an order for `turnd` |
| `steam cut STEAMID`, `steam loss 5`, ... | an order for the router of the pretended Steam. Player N is 76561198000000001 + N |

At the end the script prints the memory and the traffic of each player, what the relay sent, the ping, and every line of the logs about joining and leaving. `compare.txt` compares each guest's screen with the truth and has the pictures a second.

## People click: foehn/tools/online

`foehn/tools/online` presses the buttons of the pages. The parts are listed in [online.md](../../docs/spec/online.md). With `homes` each player has a network of his own there too:

```sh
make win32 build/online/turnd build/online/seek build/win32/steam/wsteam_orig.dll GET_TEST=/path/nx_get_test.h
make -C foehn build/get-test/foehn-test GET_TEST=/path/nx_get_test.h
make -C foehn build/router build/steamclient.so
WRAPPER=/path/to/the/original/wsteam.dll tests/online/homes OUT 4 SITE foehn/tools/online GAME SITE bans OUT
```

`homes` starts the website itself and takes the ports from the key of the build. The key has to come from `npm start -- --stun N --turn N+80` in the website repository.
