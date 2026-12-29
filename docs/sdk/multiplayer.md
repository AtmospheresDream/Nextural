# Write a multiplayer mod

Set `net = host_authority` in `mod.txt`. Without it, calls to `net` and `zt/sync` raise “net not declared”. Each peer runs a local map. The host chooses the map, the difficulty and the seed. A client can follow only a base map or a map in the shared mod set.

## What the loader already shares

Co-op needs no script. Leave one of the 256 mod slots free for it. The loader draws the other players, shares the host's monsters and passes on switches, keys, lifts and level ends. Your mod only shares what it adds itself.

| Thing | What each player sees |
| --- | --- |
| Other players | A body with a weapon that stands, runs, aims and falls, a name above it, a direction and distance when it is out of sight, and a line at the right edge with health, `down`, `paused`, `loading`, `at the exit`, `in the menu` or `no answer`. The body is the game's own hero. Crouching, falling, the muzzle flash, the stroke of the wrench and the sound of the weapon are seen and heard as well |
| Shots of other players | Bullets, beams, flames, grenades and fire on the floor are shown in every game. They are a picture only there and hurt nobody: the damage to monsters is counted once, in the game of the player who fired |
| Monsters | The host runs them. The others see them in the same places with the same health. Shots from every player count. A monster that a host script spawns appears for everybody |
| Switches, use-doors, trigger boxes | Used in one game, used in all. The others see the player reach for it and keep their own view and weapon. When two press at the same moment it counts once |
| Glass, crates and other breakable scenery | You see and hear the break at once. The host passes it on. Two players can finish off the same pane. If a crate drops an item, each player gets a copy of the same kind |
| Explosive barrels and crates | The blast can hurt you in your own game. Only the game that set it off reports damage to monsters |
| Generators and movers that react to shots | A broken `wgen` or `xgen` opens the way for everyone. You can use `shootswitch`, `shootswitchonce` and `shootdoor` in your map. Two shots at the same turn of a switch count once |
| Gates, fields, counters, timers and locked exits that wait for a number | The host's game decides. If the host hears the number, the thing happens for everybody, once |
| Red, blue and green key | Found by one player, given to all |
| Key doors and use-doors | Follow the game of the player at the door |
| Doors that open by themselves (`closedoor`, `fastdoor`, `keepdoor`) | Open in every game when any player walks up to them |
| Lifts (`vator`) | Follow the host's game. They start for every player who steps on, wait at the top while anybody is on them, and stop above a player who stands below. He reads that he has to step aside |
| Force field that shuts behind a player (an `energydoor` that is off until a `trig` box or a pickup switches it on) | It shuts only in the game of the player who walked into the box or took the thing. For everybody else it stays open, so players behind can still come in, even after a restart. This also holds when a `timed_trig` in between switches it on |
| A number that a script sends with `world.trigger` | Fields, timers and counters with that number, and what hangs on them, then belong to that game alone until the map loads again. So a script can shut a way for one player only. Gates that the host's script opens are open for everybody. For a field that everybody should see change, call `world.trigger` in every game, as [Two on a lever](recipes.md#two-on-a-lever) does with `sync.var` |
| Other pickups | Each player takes his own copy. What the thing `sends` goes off in every game as soon as the first player has it, and only once: a gate that opens for a gun opens for all, and the gun still lies there for the others |
| Level end | Unless the host chose **Exit ends at once**, all read who reached the exit and how long he waits, and the level ends when everybody still on their feet has come or the time is over. The host sets the time with **Exit waits** on the Multiplayer page: at once, 10, 20, 30 or 60 seconds, or for all. It is 10 seconds until he changes it. An `exitmap` that a boss or a script sets off ends the level for all at once |
| Next map | Starts when all have pressed fire on the end screen, or 10 seconds after the first one did. With **Exit ends at once** the first press is enough. The host tells everyone which map to load. Everyone keeps their weapons |
| Host in the main menu | The session goes on. The others stay in the map and read that the host is in the menu. The next map that the host starts is theirs too |
| End of a campaign | All see the end screen, with a line that says that Escape leads to the main menu. The others stay in the session, and when the host starts another map they come along with a fresh start |
| Death | A guest restarts alone and gets the keys and switch changes back. If the start is far from the host or right on top of them, the game looks for a free spot nearby. It waits for the host to stand on solid ground. If there is no room, the guest stays at the start. When the host dies and restarts, the map starts again for all, and everybody is told so |
| Pause | Only the player who opens the menu stops. The others see `paused`, and while the host is paused the monsters stand still for all |

For a script, another player is an entity like this player: its `kind` is `player`, `world.find("player")` returns it while it is alive and up, and `hp` is that player's health. A script cannot use `set_hp` or `set_pos` on another player. A guest cannot use `set_hp` at all.

`ent.peer` gives the player's number in `net.peers()`. The local player has `net.self()`. For other entities, stale handles or a game without a session it is nil. On the host, use `info.source and info.source.peer` in `damage` to see who landed a hit and `killer and killer.peer` in `death` to count kills.

[Weapon events](runs.md) report only the local player. A guest can count a shot even when it misses. The host gets no shot event for it, even if it hits. No ghost runs in a session.

The host decides what happens to monsters. The host's `damage` handlers also run for hits by guests and hits on their bodies, and can change or cancel them. A guest's hit has kind `other`, with the guest's body as `info.source`. Several pellets can arrive as one amount.

A guest's `damage` handlers see only hits by or on the local player. Their replies count for hits on the local player and have no effect on anything else. A guest gets `death` for their own player and for monsters whose deaths the host reports. For a monster the guest sees a killer only for their own kills. On a bad line even that one can be missing. A few animals, such as fish, just vanish on a guest. Nobody gets `death` for another player: check `alive` in `tick`. Shots between players do nothing and give no `damage`. The body of a player who joins gives no `spawn`.

A `timed_trig` with `"set": {"wname": "own"}` hears a switch or box only when the player of this game used it himself, not when a partner did. Take one for a way that only counts what one player did. In the two-button gate of [Outposts](https://github.com/AtmospheresDream/Nextural/blob/main/examples/outposts/plans/silo.json) such a timer stands between each button and the counter, so two late presses of two players do not open the gate, and a player alone still opens it by pressing one after the other. The switch must send the tag of the timer itself, with no other timer between them.

The host keeps the first break and where the item fell, even if two players shot the same crate. A guest waits for the host's choice before picking it up. This also works if only the guest moved the crate, up to 1,024 units from its position on the host. If the host refuses the break, the crate stays gone on that guest. The pickup appears when the host accepts a break.

Someone who joins later, starts again after a death or loads a save finds the map as the host has it: pressed switches, open gates and doors, fields, what is left on counters and timers, dead monsters, fallen rocks, broken scenery with its pickups, and dynamite that still lies there. Old explosions do no damage. When the host loads a save, everybody gets the state of that save. When the host starts the map again the glass is whole again.

If a guest's own save is further than the host's game, for instance with a counter that is used up, the guest rejoins the map.

The host settles each shot switch in turn. It can lock an exit again and correct a linked `trigcounter` without sending another tag. If the guest has already used up a counter the host still needs, the guest rejoins the map. The same happens if the host refuses a break on tagged glass or a generator.

If the games disagree about which objects the map placed, each player keeps local breaks and drops. This can happen when the host loads a save.

Use one map placement per object. The loader matches the row that made it in each game. It leaves unmatched objects alone, including objects made later by a script or read back from a save without a known row. Jumping barrels and cracked walls still run separately. Trains and lifts that run on their own do too. Only the player using a pistol shield or a wall mine sees it.

Other players and, on a client, the monsters are shown about a tenth of a second in the past, plus the time that a packet needs. That keeps them smooth when packets come late or get lost. What a player hits on his own screen counts, even when the host sees the monster somewhere else by then. The host subtracts the damage, and a monster that has died there is dead for everybody. For a script this means: `pos`, `ori` and `hp` of a monster on a client are what that player sees, a little behind the host.

To look into a report, ask for `mods/loader.log` from the host and each guest. After a new start it is normally the newest `mods/loader-<date>-<time>Z.log` (UTC). Its `screen:` lines name the graphics card and say whether names and texts were missing in some pictures, which a player sees as flickering. At the end of every map each game writes how long it lasted, the round trip, how many updates were lost, how many monsters it knew, how many deaths it saw and how many did not agree. No name, address or join code stands in these lines. The [loader's README](https://github.com/AtmospheresDream/Nextural/blob/main/src/loader/README.md#monsters-in-co-op) explains them.

## Mark a player down

Call `player.set_down(true)` in the game of the player who fell. The others see the body lie down and the word `down` beside the name. Their `world.find("player")` leaves that player out. A handle they already have keeps its `peer`, but `alive` reads false and `hp` reads 0. Monsters turn to another player who is up, even if the host went down. If nobody is up they keep their target. The exit waits only for players who are up.

Locally, the player keeps the same health, view and controls. `player.get()`, `alive` and events work as before. Shots still hurt monsters. Getting up leaves the player where they are.

Call `player.set_down(false)` to clear your mod's mark. The player stays down while any mod still has a mark. Both calls return true for a living player in a map and false otherwise. A mark has no effect in solo play. It clears when the script stops, the player dies, a map starts or a session begins or ends.

Horde Co-op judges hits on the local player in that player's own game. It calls `player.set_down(true)` there and tells the host, who checks for a friend close enough to help. The fallen player's game clears the mark on rescue.

## Send a message

Define each message in the main chunk on every peer. In [Horde Co-op](../../examples/horde_coop/scripts/main.luau) a guest sends a reliable `choose` request during a break. The host takes the player ID from the sender. Here `run` is the rules module and `r` holds the current run.

```luau
net.define("choose", { run = "u32", wave = "u8", side = "u8" }, { reliable = true })
net.on("choose", function(from, data)
    if net.is_host() and from > 1 then
        run.choose(r, from, data.run, data.wave, data.side)
    end
end)
```

[run.choose](../../examples/horde_coop/scripts/run.luau) checks the run and wave numbers, the time in the break and whether the player still has that choice. The host shares the result with `sync.var` so a late joiner can read it too.

Message names match `[a-z][a-z0-9_]{0,31}`. A mod gets 16 names including RPCs. A message has at most 32 fields and 1,024 encoded bytes. Supported field types are `bool`, `u8`, `u16`, `u32`, `i32`, `f32`, `str` and `vec3`. Floats and vector components must be finite. Strings are UTF-8 without NUL, up to 128 bytes. A message that does not fit its definition is dropped as a whole.

Clients send only to `"host"`. The host sends to a peer ID or `"all"`. Use `net.send(to, name, data)` and look at what it returns. It returns false when there is no session, when the name is unknown, when the fields do not fit or when you send too much. With `"all"` it returns false only when it could send to nobody. Without `reliable = true` a message can get lost, and one that arrives after a newer one is dropped. With it, messages arrive, and in the order you sent them. Up to 64 reliable packets can be on their way to one player at a time. Message handlers run between ticks and have 2 ms of their own per mod and frame. When it is used up, the mod's next messages wait for a later frame.

Use `net.state()` for `none`, `hosting`, `joining` or `joined`. `net.is_host()` selects host work. `net.self()` gives a peer ID or nil. `net.peers()` lists IDs, names and ping. The host is peer 1. Clients get IDs 2–8. Names fit 24 printable ASCII characters. Only the host can use `world.spawn`, `ent:hurt` and `ent:kill` during a session. A guest can use `ent:push` only on their own player. Neither side can use `ent:kill` or `ent:push` on another player. `player.give` works on every peer, because it only reaches the player at that computer. Treat client messages as requests. Decide on the host whether the action is allowed.

## Share state with zt/sync

Load it with `local sync = require("zt/sync")`. It is the shorter way to share a value: the host sets it, and everyone else reads it.

| Call | Use |
| --- | --- |
| `sync.var(name, value)` | Host sets a reliable boolean, number or string. Clients pass nil to read. Up to 64 variables per mod. |
| `sync.on_var(name, handler)` | Receive a changed value. Joiners receive an initial snapshot, then updates. |
| `sync.entity(ent, opts?)` | Host registers a replica and receives a network ID or nil. `fields` is a comma list of `pos,ori,hp` (default all). `rate` is 1–30 updates/s, default 15. IDs reset on map change. A second call for the same entity returns the same ID. All mods share 1,024 IDs, and one mod gets no more once it has as many as are still free. |
| `sync.rpc(name, schema, handler)`, `sync.call(name, data)` | Declare a client-to-host request. A client calls it and checks success. The host's handler receives the sender and data. |

`sync.entity` returns nil for every kind of thing in the current game build, so send positions as messages. Monsters need neither. Spawn them on the host and the loader shares them. Horde Co-op wakes each new monster with `ent:hurt(0.1, player)`, where `player` is the handle of the player it should attack.

## Host and join

Choose **MODS → Multiplayer → Host → Host online**, then **Copy code**. Each guest copies the code and chooses **Join → Paste → Join session**. No port has to be forwarded for that. The games then play through Steam, or through a relay for a player without Steam, and your scripts work the same on every way. **Host with a forwarded port** is the way without the service of nextural.dev, with a longer code. A Nextural that was built without the address of the service has only that way. The [README](../../README.md#play-with-a-friend) has the steps for players. Each player can enter a name on the Multiplayer page. It is kept in `mods/player.txt`, and without one the names are `Host` and `Player`. Joiners are taken to the map the host is playing, and follow each map change. A joiner who starts or loads another map is taken back to the host's, and one who chooses **End Game** leaves the session. The default is UDP port 27960. A session holds eight players including the host. With **Host with a forwarded port** across a router, forward the chosen UDP port yourself. `net.request_host()` opens a player confirmation. Joining always starts in the menu.

Show either code only to the people who should join. Whoever has it can try to. The short one has twelve letters and digits and counts while the game is open. The long one looks like `ZT-<ipv4>:<port>-<key>` and has at most 64 characters. The key is made anew for each session: 128 random bits, written as 26 letters and digits. Instead of the long code a player can enter the address, the port and the key one by one. The address has to be an IPv4 address, not a name. Nobody can change the packets on the way without being noticed, but they are not encrypted. Scripts see no addresses, tickets or Steam IDs, and not which way a player is connected.

All players need the same version of the game and of Nextural and the same mods in the same versions. One changed file in a mod is enough to keep somebody out. When the mods differ, the joiner sees which ones are missing, switched off, extra, in another version or changed. The page says who needs to do what and how many mods did not fit in the reply.

The load order may differ. It matters only if two of the mods change the same thing: the same global gameplay value so that the result depends on the order, the same file other than a picture or a sound, or both handle `pickup` or both `damage`. Two campaign mods that handle the same event do not count, because only one campaign runs at a time. When the order keeps a player out, the game names the two mods if it can. **Use the host's order** takes over the order and starts the game again or asks the player to restart. His own order is kept, and **My order back** on the same page brings it back. If you make two mods that belong together, name one in the other's `load_after`, and the order is the same for everybody.

The game compares when the player joins. Call `on('pickup', ...)` and `on('damage', ...)` when your script starts, not in `map_start` or later. A handler added later is not seen, and players with different orders then get in although their games may do different things.

The host reads on the Multiplayer page and in `mods/loader.log` who could not join and why. Whoever does not answer for 20 seconds is out of the session. The same goes for a reliable packet that is not confirmed for so long.

## Kicks and bans

The host kicks a player with **Kick** on the Multiplayer page, and a host script with `net.kick(peer)`. Whoever is kicked is also banned, and `mods/bans.txt` keeps the ban for later sessions. Leaving, losing the connection or the end of the session bans nobody.

If a player came through Steam, or is signed in with a nextural.dev account, a ban goes by that account and stays until the host removes it under **Banned players**. If he came with a short code, he is also kept out for 24 hours when he tries it without Steam or his account. Others in the same home who have one still get in. Somebody there without Steam and without an account stays out for these 24 hours too, and his game tells him to start Steam or to sign in. A player whose account the game never saw is kept out for 24 hours. If he starts Steam or signs in, he can come once more, and the next kick then goes by that account. His game shows no address on the relay, so that ban goes by a number that nextural.dev makes from his network for this host. In the same session, changing the kind of connection does not let him back in, unless he has changed his game and you allow direct connections.

With a forwarded port the host's game still asks Steam whether the account is really the player's. If Steam says yes, the ban goes by the account. If Steam says no or nothing for 5 seconds, and he is not signed in, he can join all the same, but a ban is then for his IPv4 address and ends after 24 hours. The address of a banned account is closed for the same 24 hours to players without a confirmed account.

A mod can send 60 messages and 8 KiB a second to each player. All mods together can send 160 messages and 24 KiB a second per peer. The host takes 256 messages and 32 KiB a second from each guest. Guests also allow for the host’s co-op messages. What is over that is dropped, and one second's worth may come at once. A player who sends more than the game takes for 3 seconds in a row is kicked and banned. So is a player who sends more than 100 broken packets or messages in 10 seconds. `mods/loader.log` of the host says why, with the number of the player in the session. His name, account and address stand in `mods/bans.txt` alone, because players show their logs to others. Scripts cannot read the bans. All numbers are in the [limits table](../spec/limits.md).
