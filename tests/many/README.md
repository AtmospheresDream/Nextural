# A crowd in a real game

Build from the repository root. Set `Z` to the local smoke harness. The private test game, original wrapper, Intel display helper and memory limiter live there. The Linux runner needs user and network namespaces with loopback. It makes a new output directory for each run. Choose an existing parent on a disk with over 100 GB free.

```sh
"$Z/tools/smoke/turn" make -j3 -f tests/many/Makefile many
for n in 2 4 8 16 25
do
    tests/many/run "$n" 31 "$OUT/hall$n" &&
    tests/many/check "$OUT/hall$n" "$n" &&
    tests/many/report "$OUT/hall$n" "$n" || break
done
```

The first game hosts. The second joins as a player. Set `REAL=1` for just the host or `REAL=3` for two real guests. The runner also understands `REAL=4` on machines that allow four games. Reserve the displays starting at 181 and the game slots first. Each game gets a private copy, screen and silent audio. Ports 38410 to 38434 live in the isolated network. Keep the build and scripts unchanged while a run is open.

Other guests use real sessions and the current co-op codecs. Each sends movement roughly 30 times a second, fires about six single shots a second and chats every twelve seconds. They use the layout recorded by the host for the same fixture and acknowledge decoded monster updates. Their positions form a moving group in front of the start. They stay there unless `FOLLOW=1` moves the group with the host. They do not test local spawn selection, collisions, hit detection, monster simulation or drawing. Only the games do that.

## Other runs

```sh
COOP_LINE_BPS=96000 tests/many/run 25 40 "$OUT/narrow"
ROLL_CALL=1 CHURN=12 tests/many/run 25 32 "$OUT/return"
SHARED=1 GAP=0 DELAY=120 LOSS=3 tests/many/run 25 65 "$OUT/shared"
PART=keys HOST_PLAN="$(cat tests/many/keys-host)" JOIN_PLAN="$(cat tests/many/keys-guest)" \
    DELAY=120 LOSS=3 tests/many/run 25 36 "$OUT/keys"
tests/many/check "$OUT/keys" 25 keys
PART=way COOP_MOD="$OUT/outposts" COOP_MAP=outposts__warehouse \
    HOST_PLAN="$(cat tests/many/warehouse-host)" JOIN_PLAN="$(cat tests/many/warehouse-guest)" \
    SIZE=1024x768 tests/many/run 25 51 "$OUT/warehouse"
tests/many/check "$OUT/warehouse" 25 way
PART=stock tests/many/run 25 31 "$OUT/first"
PART=waves tests/many/run 25 45 "$OUT/waves"
```

The default hall is `tests/coop/mods/coop_horde`. The stock game uses the first level with Roll Call. Waves uses the Horde mod on that level. The warehouse needs the built Outposts mod. Both route files use the [co-op robot](../coop/README.md) to place players at waypoints. On Dead Stock the host walks through the first door, uses the office switch, walks through the shutter and presses the exit. The robot clears the surviving monsters just before the exit so incoming fire cannot push it past the button. The guest leaves the countdown to the host. `DRIVE` can name an executable for extra actions after launch. It receives the temporary game directory and the output directory.

`GAP` is the time between simulated joins in ms, normally 150. `SHARED` gives all relays one source address. `DELAY` adds milliseconds each way and `LOSS` drops a percentage in each direction. `BREAKS=10:800` cuts the last link for 800 ms after ten seconds. `CHURN` makes the last simulated guest leave after that many seconds and rejoin 3.5 seconds later. Roll Call checks a reliable reply and the shared variable for every simulated guest, including after rejoining.

## Read the evidence

Run checks only after the runner exits. A nonzero runner status, missing capture or failed check needs investigation. The body count is the number of distinct engine actors in each recording. It includes actors outside the camera view. The checker reports time from the join command to the first full frame on each game, how many subsequent frames were full and the rate of distinct recorded steps. A level end removes the local actor. In the key hall both real games must get the three keys, cycle all three doors and reach the end. Network guests must receive the exit notices. Their counts cannot prove the same door positions.

`report DIR PLAYERS [SKIP [SECONDS]]` takes whole seconds starting at the next second boundary after the join command plus SKIP. Defaults are 6 and 20. Choose a later window for slow joins. It counts datagrams before loss, including IPv4 and UDP headers. Peak is the largest aligned second. Guest peaks are the maximum of all links. A silent direction fails the sample.

Only the test DLL times loader module callbacks. It sums menu and in-map calls between simulation ticks, including the robot and any scheduling delays. Net includes poll, flush and the co-op pass. Other hooks, drawing and the reader thread are outside this measure. The timing log groups up to thirty ticks, dated by the last one. Use the mean, tail and worst frame together. Check `guests.log`, the numbered game logs and the recordings before comparing runs. The same average can hide dropped updates.

For a slow link, `COOP_LINE_BPS` limits each relay from host to guest from second 8 to second 24. Each has 350 ms of queue space. At 96,000 bits/s per guest this models 24 equal shares of 2.304 Mbit/s. Compare `report` with windows `4 3`, `16 6` and `31 6`. A per-link queue cannot reproduce every home router. Each relay log lists the time, direction and type of handshake packets and whether they were dropped. No payloads are logged.

For keyboard and mouse checks set `LIVE=1` with `act = 0 keys live` in the plan. A run can then use the pause page and scroll the player list.
