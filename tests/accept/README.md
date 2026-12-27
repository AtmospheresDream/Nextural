# Acceptance checks in the game

These checks need a test harness that is not part of this repository. It starts a copy of the game on a private display and takes the screenshots. `Z` names its folder. Run them from the checkout that contains these files.

```bash
tools/accept
tools/accept -k 2 3 gamedata
cat build/accept/summary.txt
```

The selectors are `1` through `10` and `gamedata`. The default runs all 36 assertions in eleven single launches, four two-game launches and one run of the Steam export caller. Both modes continue after a failed case. A naked deploy exit 3 retries every 30 seconds for up to 30 minutes. The smoke harness gives Wine three seconds to start the game, which a busy machine can miss. A launch that never reached the loader is repeated twice. The stock runner also returns 3 for a completed bad frame or timeout. A matching result.json with a failure ends that attempt immediately and preserves the diagnostic. The one exception is a launch refused for low memory, which is tried again like a naked exit 3. Exit 5 means that somebody plays a game on this computer. The runner asks again three times, 20 seconds apart, because the detector also matches short commands that name a Steam folder. If the answer stays the same, all further deployments stop. A blocked assertion also makes the final exit status nonzero.

The driver builds this checkout’s release DLL, and the helper programs for the selected criteria, with two niced make jobs. It passes the absolute DLL path to nx-deploy. The host needs the normal Nextural cross-build prerequisites, Linux cc, Bash, jq, ImageMagick and the configured smoke test copy. CC_HOST selects another native C compiler. All game launches use nx-deploy.

## Evidence

Each summary row links a run-specific directory under build/accept. Its evidence-paths.txt identifies the smoke shots directory for each attempt. Check result.json and harness.txt for the first failed visual or isolation check. A successful run must also record suite completion and the expected final loader mode. Smoke stdout/stderr, prepared mod inputs, per-mod logs, schema, conflicts and case-specific measurements remain available after the next deployment. The pristine game copy and deployed mods are temporary. A build-only preparation attempt has a transcript and no shots.

The driver takes map geometry and the packed PNG name inventory from an nx-deploy-created run/nxgame. Selecting a fixture-dependent case first adds one build-only deployment without launching a game. The driver never reads the Steam installation. All cases use the default empty game argument list except the explicit -nomods case.

## Cases

| Selector and case | Fixture and suite | Required evidence |
| --- | --- | --- |
| 1 baseline | Empty directory, stock baseline | Stock menu, playable HUD, movement and later changed frame. Final mode menu-only with zero enabled mods. |
| 2 campaign | ember_station, accept_ember | Click MODS, Campaigns, first campaign, New. Screenshots show the list and detail. The sole campaign reports A, A on Continue, B, boss in exactly this order. NEXTMAP invokes the game’s next-level choice. The harness never selects B or boss by name. |
| 2 slots | Same launch | SAVE slot0, leave the map, return through the campaign’s Continue button. Require save and load callbacks and nonempty slot0.sav, .mod, .mst and .gdb under modsaves/ember_station/ember. Inventory every file under vanilla and mod save trees. Compare hashes of vanilla slots, temporary save, demos and global progress before and after. |
| 2 ending | Same launch | Require the boss exit callback, continued process life and the loader’s map.choose_next lines: B and boss with state -3, then the literal ending with state -25. A choice of none fails. The ending screenshot remains available. |
| 3 title | title_art, accept_art | Repaint the logo rectangle of the menu sprite sheet with seven vertical colour bands and put the sheet in assets/data. The bands must appear on at least eight screenshot rows in the top 1024 × 300 pixels at (0,0) of the 1024 × 768 client. Require the matching conflict with _game. The sheet must have no loose base copy. See asset-paths.txt, marker-rows.txt, title-region.png and the original screenshot. |
| 4 parent, absolute, stream | Four requested manifests, accept_play | Each has a single invalid script path at line 5. The path contains a parent component, a drive-qualified absolute path or file::$DATA (as a leaf and as an intermediate component before a valid .luau suffix). Require the exact file/line/field rejection for each. |
| 4 link, size | Two requested asset mods in the same launch | Stage a real relative symlink to the neighbouring probe’s ordinary manifest and a sparse 128 MiB + 1 byte file. Each must report its own filename and reason and disable its own mod. A valid global probe remains enabled. All five hostile cases share a successful trip from title to map 1. |
| 5 cpu, memory, pattern | Three separate 4 MiB Luau states, accept_play | Exercise the existing main-chunk budget regression inputs from tests/luau/test_luau.c. Each chunk must log entry and be disabled under its own ID for the expected reason. The 1 GiB value is an allocation request against the mod allocator. The pattern is within the subject and pattern length limits. The suite subsequently enters and plays map 1. |
| 6 sandbox | sandbox_probe, same accept_play launch when 5 is selected | Check the types of os, io, debug, load and loadstring. Run pcall(require, "binary") against an indexed .luau file starting with the 0x06 bytecode version byte. Check the false result and the specific source-gate diagnostic. Also require rejection of a valid compiled return-42 module with its path-specific embedded-NUL content diagnostic. |
| 7 host | net_probe, accept_host | Set both bind and advertised IPv4 to 127.0.0.1, start on the rig’s UDP port, require a host session event and hosting state. |
| 7 matched-join, same-map, movement, leave, killed | duo_probe in two games, duo_play | One game hosts and the other joins with the copied key. The host starts map 1 and the joiner must load it too. They walk in turn, and each must receive more than 64 units of movement from the other. The host ends the map, the joiner presses fire first and must wait for the host, at most 10 seconds, and then both load map 2. The joiner may not start it as a new game, which would take his weapons. The joiner starts map 3 on his own and must be taken back to map 2. The joiner leaves through the menu, joins again while the map runs, leaves with End Game, joins a third time, and is then killed. The host must report `left` twice, then `timeout`, and still have a working HUD. Both sides are photographed on the map and when they see the other player move. |
| 7 mismatch | duo_probe, with accept_probe added to the joiner, duo_mods | The joiner must end with reason `mods` and never appear to the host. Its refused screenshot shows the message. |
| 7 kick, ban | duo_probe in two games, duo_ban | The host jumps, which makes the probe kick everyone. The joiner tries again and is refused. The host leaves, hosts again with a new key, and the joiner is refused again. bans.txt must hold one 127.0.0.1 record. |
| 8 packets | Same loopback host, native udpfuzz sender | Send eight fixed length/header mutations around the wire header, tag and HELLO boundaries. Require eight successful sends during the confirmed session, then leave and play map 1. This covers strangers only. |
| 8 rate | flood_probe, accept_flood, native flood client | The game hosts on loopback and plays map 1 while joined peers abuse it. See “Flood client” below. |
| 8 fair | flood_probe in two games, duo_flood | A second full game plays along while strangers, joined players and kicked players flood the host. See “Flood during a two-player game” below. |
| 9 all-exports | exports.exe beside the built wsteam.dll, no game | Call steamStart, steamAch, steamDelAch, steamResetAll and steamStop through the loader three times. With the stub as wsteam_orig.dll, stub.log must hold exactly the five calls and arguments. With fake_orig.dll, which returns a different number from each export, all five numbers must come back. With no original DLL every call must return 0 and loader.log must say why. The executable is unknown to the loader, so the mode is vanilla. Achievement blocking while mods are active is covered by 9 tainted and by `make test-loader-wine`. |
| 9 stub-control | Empty mods, accept_ach | Capture the real stub at startup and immediately before and after two RESETSTEAM commands. Both commands must append the same distinct record. Save the observed records in stub-records.json. |
| 9 tainted | Enabled accept_probe, same accept_ach suite | Require the probe’s startup log. Require the unmodded control to have recorded both resets. Compare live startup, pre-reset and both post-reset traces to the measured startup record. The final trace also allows a matching lifecycle stop observed at unmodded teardown. |
| 10 nomods, startup-lock | Enabled accept_probe, accept_play | Run once with -a -nomods and once with nx-deploy -l. Check each exact final mode, that the requested probe produced no log or schema, and that map 1 is playable. The planted lock must disappear in safe mode. |
| gamedata jump | Ember A | Set jump_speed to 6. Tap space at rest. During that input window the mod measures the player’s first upward Y displacement after at least ten stable ticks. Require 5.3–6.1 units, allowing the ordinary 0.6 gravity step. Stock jump impulse is 13.5. See jump-window.txt. This measures movement in the real game. |
| gamedata placements | Ember A and B | Use the same map placement and geometry with beast_undead in A and beast_unclimb in B. Both resolve to xUndead. Read live HP at map_start and require 431 and 719 respectively. |
| gamedata boss | Ember boss map | On skill 1, set bossHealthRatio to 1.25 and beast_frogboss.health *= 2. Require xFrogBoss HP 8250, calculated from 3300 × 1.25 × 2. |
| gamedata brute-damage | Ember B | Keep the example’s brute health multiplier and set damage to 43. Place an ordinary brute at a second beast placement when available, with a script spawn fallback. Require live HP 255 and a successful slot 1 save. Capture the temporary XML before the game unlinks it. Require every identified ordinary brute’s serialized dmg to equal 43. The ordinary ranged attack copies that field to its projectile. |
| gamedata reload | Ember A and slot 0 | Set a uniquely identified fresh actor to 217 HP. After saving, read 217, change it to 101, then read 217 from a rebuilt xUndead within one world unit of the saved position on the slot-load callback. A fresh-map reinitialization to 431 fails. |

### Flood client

`flood.c` links the loader’s own protocol, mod-set hash, socket code and list of co-op messages (`mod_coop_wire.c`), so its peers pass the real handshake. The join code comes from **Copy join code** and the display’s clipboard. It is passed to the client and not written to any file.

The flood_probe mod counts what the host accepts and answers each message of the honest peer with the counts and the map’s tick number. The game runs one tick per rendered frame, so the tick rate seen by the honest peer is the frame rate. Every peer uses its own loopback address, because a kick bans the address.

1. An honest peer joins from 127.0.0.2, sends one numbered reliable message every 100 ms until the end, and measures the frame rate for 4 s.
2. A peer sends about 2000 valid 37-byte messages a second. The host may accept at most 256 a second plus a burst of 256 (with 5 percent of a second allowed for frame timing), must drop the peer with `flood` after 3 to 5 s, must accept nothing from the same endpoint afterwards, and must answer a rejoin with `banned`.
3. A second peer does the same with 936-byte messages against the 32 KiB/s limit.
4. A third peer sends 300 tagged datagrams of 1129 to 65507 bytes, 320 reliable messages in shuffled blocks with every datagram sent at least four times, 20 swapped pairs, and 4000 replays. It must stay joined, and each message must arrive exactly once and in order. It then sends ten kinds of correctly tagged malformed datagrams and must be dropped with `bad_packets` and banned.
5. A stranger that knows the key sends HELLO for 2 s. The host may answer at most 20.
6. The honest peer must still be joined with every message delivered in order.

The frame rate of a phase is its best full second, so a short stall caused by other work on the machine does not count. It must stay within 10 percent of the lower of the quiet windows before and after the phase, and the last quiet window must be within 10 percent of the first. Other work on the machine can still lower the frame rate of a single phase. If the game’s main thread spent at least 10 percent of the phase waiting for a free CPU, the phase also passes when that thread used at most 10 percent of a CPU more than in the quiet windows. flood.txt shows both numbers. The suite samples the game’s resident plus swapped memory every 2 s. It must not grow by more than 32 MiB. See flood.txt and rss.txt in the smoke shots directory. `make test-flood` runs the same sequence against a host inside the client process, without a game.

### Crowd

`crowd.c` uses the same parts as the flood client, but it is polite: `crowd JOIN-CODE EXE-SHA256 MODS-FOLDER NAME` lets seven players without a game join a host and stand around him, one in every state that the list at the right edge can show, two of them out of sight. It prints how many are in, and why one is not: a host with room for four refuses the last four. `foehn/tools/edges` uses it together with the mod `text_probe` to take pictures of every text at several screen sizes. It sends the message `people` of `mod_coop_wire.c`, so a change there needs a change here.

### Flood during a two-player game

The flood client has a second mode for criterion 8 fair. The host and the second player are both full games on map 1. Every five frames the second player's flood_probe sends a numbered reliable message, and the host answers. The probe counts how many frames each answer took. The client turns frames into milliseconds with the second game's own frame rate, reads the host's frame rate from the host's log, and reads processor time, memory and the receive queue from the system.

1. A quiet window of 8 s gives the usual delay.
2. Each sender floods for 4 s at 2,000 and at 8,000 datagrams a second and as fast as the machine can send: a stranger with junk, a stranger with HELLO, a joined player who repeats old datagrams, a joined player who sends fresh messages until the host drops it with `flood`, and the same player after the kick.
3. A new player joins during a flood at 8,000 a second and at full speed.
4. The second player leaves, joins again and plays the map during a flood at 8,000 a second. The flood goes on until its HUD is back.

At 2,000 and 8,000 a second the median delay may be at most 100 ms above the usual median, and the worst at most 2 s above the usual worst. A new player must get in. At every rate the second player must stay connected and the host may not grow by more than 32 MiB. There is no limit on the delay at full speed, because there the system drops datagrams before the loader sees them. flood.txt has all numbers.

A machine without a free processor can make this case fail, because the answers then come late for another reason. flood.txt shows how long the host's threads waited for a processor. The suite pins the threads of both games inside SMOKE_CPUS again after the session starts, because the game pins itself to processors 0 and 1 and its new threads inherit that.

### Two games at once

`tests/accept/pair.sh` starts two nx-deploy runs together, each with its own Wine prefix, game copy, lock folder and display. The suites in `duo.sh` wait for each other through files in the case's `signals` folder, and a failure on one side stops the other.

| Variable | Default | Use |
| --- | --- | --- |
| PFX2 | `$PFX` with 2 added | Second Wine prefix. The cases report BLOCKED without one. |
| NXG2 | `second/nxgame` beside `$NXG` | Second game copy. nx-deploy deletes and rebuilds it. |
| DISP2 | :94 | Second private display. |
| SMOKE_CPUS | none | A range of at least four CPUs, such as 16-19. |

The smoke tools must take their lock folder from `LOCKS`. If `tools/smoke/lib.sh` replaces it, one launch would wait for the other, so the cases report BLOCKED. On a loaded machine `tools/smoke/run` must also wait for the game process instead of sleeping three seconds, because two cold Wine starts often take longer.

The game pins itself to CPUs 0 and 1, whatever nx-deploy asked for. The suites move each game back into SMOKE_CPUS, with one CPU for each main thread and the rest for the other threads. Every case that hosts uses the UDP port `ACCEPT_PORT`. Without it, `foehn/tools/slot.sh` takes a free port and free displays, because all rigs share them. Clicks are held for 0.4 seconds, here and in the single host case, because a game on a busy machine draws few frames and misses a short one, and key repeat is off so that a late key release cannot type a character twice.

The host's key travels from **Copy join code** through the host display's clipboard, which `clip.c` reads, into the signals folder. It is not logged. With a text as argument, `clip.c` offers that text on the clipboard for a minute, which `foehn/tools/duo` uses to test **Paste**.

These cases need no Steam, so every ban they make is an IPv4 ban. SteamID bans are covered by `tests/net/test_net.c` with a fake Steam.

### Fixture assumptions for the first host run

The example holds plans and no built maps, only a note in each map folder. The driver generates three private variants from the first smoke-copy custom map with a recognised beast type in map.zone. It copies the map’s complete file set, replaces the first beast type, and records the source in map-source.txt. It preserves the example’s manifest, script, map configuration and existing gamedata, then appends the measurement handlers and overrides. A missing donor blocks the campaign cases. A donor whose first beast is filtered on Pushover will show a missing live HP observation. The controller can inspect the generated map.zone files alongside the captured HUDs. The transition suite uses the stock 1024 × 768 setup, the loader’s 640 × 480 button coordinates and the grave key for the game console.

For the title case the host finds the sheet by content: it reads the sprite descriptors in its isolated data.dat and takes the PNG beside the descriptor that lists the `gamelogo` sprite. The staged copy keeps the size and every other sprite of the original. It exists only in the ignored run directory.

Ember and art enable `trace_vfs`. Ember captures the loader records after New in `ember-entry.txt` and requires `map.load_end map=ember_station__ember_a` before evaluating the HUD. On build 17658549 the stock main menu draws the logo from this sheet. Replacing the standalone title and logo files changes nothing on screen.

The stock smoke inputs copy stub.log but do not contain the stub’s C implementation or a sample trace. The harness measures the actual stub records during the unmodded run. Raw *.stub snapshots keep their formatting. Calibration currently expects one nonempty startup line and one repeatable new line per reset, ignoring CRLF. If the host’s stub adds timestamps or headers, the control fails with the raw evidence. No assumed export-name substring can make the tainted test pass. The smoke process is terminated at teardown, so under Wine the trace has no stop line. In Foehn the game ends normally and the stub also records steamStop.

The brute watcher uses Linux inotify and a read-only descriptor on the temporary XML. It does not hold up the game’s save or delete. slot-capture.txt distinguishes a missing temporary file from a missing actor field. The XML matcher accepts dmg alongside an ordinary brute identity (act_type in this build) on a tag, or as a direct child of that actor. An unrecognised layout blocks the measurement and retains brute-slot.xml.

## Log assertion provenance at ecabd5c

Line numbers below identify message construction or emission. For per-mod logs, src/luau/api.c:685 passes the payload to src/luau/host.c:151, which prefixes `[%.2f] %s: `. src/loader/mod_luau.c:56 selects mods/<id>/log.txt and line 62 writes the bytes. Loader records use src/loader/startup.c:63–88. The checks compare complete mode lines, per-mod info payloads, paths and reasons. Two native diagnostics are calibrated from the running host.

| Matched text or record | Producer |
| --- | --- |
| mode menu-only: no enabled mod | src/loader/startup.c:237, src/loader/decide.c:56,68 |
| mode modded: mods active | src/loader/startup.c:237, src/loader/decide.c:58,69 |
| mode vanilla: -nomods on the command line | src/loader/startup.c:237, src/loader/decide.c:51,67 |
| mode menu-only: safe mode: previous start crashed while loading mods | src/loader/startup.c:237, src/loader/decide.c:54,68 |
| enabled mods: 0 | src/loader/startup.c:463 |
| asset, <decoded path>, title_art and _game, with a tab between two | src/mods/conflicts.c:10,22,24,25,30 |
| bad_parent/mod.txt:5: error: script: bad value, expected a file such as scripts/main.luau and corresponding bad_absolute, bad_stream and bad_stream_dir lines | rust/src/mods/manifest.rs:239,538,540, rust/src/mods/ffi.rs:83,92,302. src/loader/mod_mods.c:13 forwards discovery messages |
| bad_link/assets/data/out.txt: symlink or reparse point or path escapes the mod folder | src/loader/mod_vfs.c:9, rust/src/vfs/mod.rs:75,77 |
| bad_size/assets/data/large.txt: file too large | src/loader/mod_vfs.c:9, rust/src/vfs/mod.rs:67 |
| bad_link or bad_size disabled: unsafe or oversized file in mod directory | src/loader/mod_vfs.c:27, src/loader/mod_mods.c:41–42,19 |
| budget probe entered | First line of tests/accept/mods/budget_{cpu,memory,pattern}/scripts/main.luau |
| budget_cpu: script scripts/main.luau stopped: CPU budget, the same for budget_pattern, and "memory cap, see memory_mb in mod.txt" for budget_memory | nx_disable in src/luau/host.c, nx_scripts_status in src/loader/mod_luau.c |
| os=nil io=nil debug=nil load=nil loadstring=nil and bytecode accepted=false, compiled accepted=false | tests/accept/mods/sandbox_probe/scripts/main.luau:1,3,8. Environment selection is in src/luau/env.c:257–275 |
| sandbox_probe/scripts/compiled.luau: embedded NUL | src/loader/mod_filter.c:46, rust/src/content/ffi.rs:189. The binary fixture is the vendored compiler output for return 42 with default options and a trailing newline in the source |
| cannot load module 'scripts/binary.luau': not Luau source text (bytecode and binary data are rejected) | src/luau/host.c:300, src/luau/api.c:764, tests/accept/mods/sandbox_probe/scripts/main.luau:5 |
| accept started | tests/accept/mods/accept_probe/scripts/main.luau:1 |
| session true hosting, session false joined, session ended mods, session ended left | tests/accept/mods/net_probe/scripts/main.luau:2,8 and tests/accept/mods/duo_probe/scripts/main.luau. src/luau/net.c:105 supplies state names. src/net/session.c:8,735,1088 supplies the rejection and departure reasons. src/loader/mod_net.c:154,165 forwards events |
| left 3 flood, left 3 bad_packets | tests/accept/mods/flood_probe/scripts/main.luau. src/net/session.c supplies the reasons |
| wsteam_orig.dll not loaded (126); Steam exports return 0 | src/loader/startup.c |
| map ember_station__ember_{a,b,boss}, end ember_station__ember_boss exit | tests/accept/ember.luau:14,81. src/loader/mod_campaign.c:214,241,260 supplies the map_start and map_end events |
| skill 1, ember_a xUndead hp=431, ember_b xUndead hp=719, ember_boss xFrogBoss hp=8250, brute hp=255 | tests/accept/ember.luau:22,25,37 |
| before slot hp=217, saved 0, saved 1, saved hp=217, after slot hp=101, loaded 0, restored hp=217 | tests/accept/ember.luau:42,63,66,67,72,75. src/loader/mod_saves.c:113,143 dispatches after successful save/load processing |
| jump first dy=<number> | tests/accept/ember.luau:55 |
| B, boss and ending with their game states | src/loader/mod_campaign.c logs the name and state left by map.choose_next. |
| Stub startup and reset records | Measured from live stub output. No static stub spelling is grepped. The harness installs the recording wrapper and copies the final trace |
| ] suite <suite> complete | the suite runner of the harness. mods.after is a directory listing, and startup.lock is a filename |

For a host failure, the summary line, its evidence-paths.txt and the named measurement file identify the failing assertion. The sandbox verification used synthetic smoke evidence and a real local temporary-file capture.
