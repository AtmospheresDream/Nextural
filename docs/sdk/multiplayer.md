# Write a multiplayer mod

Set `net = host_authority` in `mod.txt`. Without it, calls to `net` and `zt/sync` raise “net not declared”. Each peer runs a local map. The host chooses the map, the difficulty and the seed. A client can follow only a base map or a map in the shared mod set.

## What the loader already shares

Every session is a co-op game without any script. The loader draws the other players, shares the host's monsters and passes on switches, keys, lifts and level ends. Your mod only shares what it adds itself.

| Thing | What each player sees |
| --- | --- |
| Other players | A body with a weapon that stands, runs, aims and falls, a name above it, a direction and distance when it is out of sight, and a line at the right edge with health, `down`, `paused`, `loading`, `at the exit`, `in the menu` or `no answer`. The body is the game's own hero. Crouching, falling, the muzzle flash, the stroke of the wrench and the sound of the weapon are seen and heard as well |
| Shots of other players | Bullets, beams, flames, grenades and fire on the floor are shown in every game. They are a picture only there and hurt nobody: the damage to monsters is counted once, in the game of the player who fired |
| Monsters | The host runs them. The others see them in the same places with the same health. Shots from every player count. A monster that a host script spawns appears for everybody |
| Switches, use-doors, trigger boxes | Used in one game, used in all. The others see the player reach for it and keep their own view and weapon. When two press at the same moment it counts once |
| Red, blue and green key | Found by one player, given to all |
| Key doors and use-doors | Follow the game of the player at the door |
| Lifts (`vator`) | Follow the host's game. They start for every player who steps on, wait at the top while anybody is on them, and stop above a player who stands below. He reads that he has to step aside |
| Force field that shuts behind a player (an `energydoor` that is off until a `trig` box or a pickup switches it on) | It shuts only in the game of the player who walked into the box or took the thing. For everybody else it stays open, so the friend behind can still come in, and so can somebody who died inside and starts again next to the host. This also holds when a `timed_trig` in between switches it on |
| Other pickups | Each player takes his own copy. What the thing `sends` goes off in every game as soon as the first player has it, and only once: a gate that opens for a gun opens for all, and the gun still lies there for the others |
| Level end | The first player at the exit does not end the level at once. All read who is there and how long he waits, and the level ends when everybody who is alive has come or the time is over. The host sets the time with **Exit waits** on the Multiplayer page: at once, 10, 20, 30 or 60 seconds, or for all. It is 10 seconds until he changes it. An `exitmap` that a boss or a script sets off ends the level for all at once |
| Next map | Starts when all have pressed fire on the end screen, or 10 seconds after the first one did. All games load it at the same time, and everybody keeps his weapons |
| End of a campaign | All see the end screen, with a line that says that Escape leads to the main menu. The others stay in the session, and when the host starts another map they come along with a fresh start |
| Death | A client restarts alone, next to the host, and finds the switches used and the keys taken. When the host dies and restarts, the map starts again for all, and everybody is told so |
| Pause | Only the player who opens the menu stops. The others see `paused`, and while the host is paused the monsters stand still for all |

For a script, another player is an entity like this player: its `kind` is `player`, `world.find("player")` returns it while it is alive, and `hp` is that player's health. A script cannot change that health.

A `timed_trig` with `"set": {"wname": "own"}` hears a switch or box only when the player of this game used it himself, not when a partner did. Take one for a way that only counts what one player did. In the two-button gate of [Outposts](../../examples/outposts/plans/silo.json) such a timer stands between each button and the counter, so two late presses of two players do not open the gate, and a player alone still opens it by pressing one after the other. The switch must send the tag of the timer itself, with no other timer between them.

These are not shared: breakable objects and glass, switches and doors that react to shots, and trains and lifts that run on their own. The shield of the pistol and a trip mine on a wall are seen only by the player who uses them.

Other players and, on a client, the monsters are shown about a tenth of a second in the past, plus the time that a packet needs. That keeps them smooth when packets come late or get lost. What a player hits on his own screen counts, even when the host sees the monster somewhere else by then. The host subtracts the damage, and a monster that has died there is dead for everybody. For a script this means: `pos`, `ori` and `hp` of a monster on a client are what that player sees, a little behind the host.

To look into a report, ask for `mods/loader.log` of both players. After a new start it is the newest `mods/loader-<date>-<time>Z.log` (UTC). Its `screen:` lines name the graphics card and say whether names and texts were missing in some pictures, which a player sees as flickering. At the end of every map each game writes how long it lasted, the round trip, how many updates were lost, how many monsters it knew, how many deaths it saw and how many did not agree. No name, address or join code stands in these lines. The [loader's README](https://github.com/AtmospheresDream/Nextural/blob/main/src/loader/README.md#monsters-in-co-op) explains them.

## Send a message

Define schemas in the main chunk on every peer. The [horde example](../../examples/horde_coop/scripts/main.luau) defines a reliable `wave_started` message with one `u32` field. The host calls `world.spawn` and increments the counter on success. It sends the count to clients, who check that the sender is the host before updating their HUD.

```luau
net.define("wave_started", { wave = "u32" }, { reliable = true })
net.on("wave_started", function(from, data)
    if from == 1 and not net.is_host() then
        log.info("Wave", data.wave)
    end
end)
```

Message names match `[a-z][a-z0-9_]{0,31}`. A mod gets 16 names including RPCs. A message has at most 32 fields and 1,024 encoded bytes. Supported field types are `bool`, `u8`, `u16`, `u32`, `i32`, `f32`, `str` and `vec3`. Floats and vector components must be finite. Strings are UTF-8 without NUL, up to 128 bytes. A message that does not fit its definition is dropped as a whole.

Clients send only to `"host"`. The host sends to a peer ID or `"all"`. Use `net.send(to, name, data)` and look at what it returns. It returns false when there is no session, when the name is unknown, when the fields do not fit or when you send too much. With `"all"` it returns false only when it could send to nobody. Without `reliable = true` a message can get lost, and one that arrives after a newer one is dropped. With it, messages arrive, and in the order you sent them. Up to 64 reliable packets can be on their way to one player at a time. Message handlers run between ticks and have 2 ms of their own per mod and frame. When it is used up, the mod's next messages wait for a later frame.

Use `net.state()` for `none`, `hosting`, `joining` or `joined`. `net.is_host()` selects host work. `net.self()` gives a peer ID or nil. `net.peers()` lists IDs, names and ping. The host is peer 1. Clients get IDs 2–8. Names fit 24 printable ASCII characters. Only host scripts can spawn or damage during a session. `player.give` works on every peer, because it only reaches the player at that computer. Treat client messages as requests. Decide on the host whether the action is allowed.

## Share state with zt/sync

Load it with `local sync = require("zt/sync")`. It is the shorter way to share a value: the host sets it, and everyone else reads it.

| Call | Use |
| --- | --- |
| `sync.var(name, value)` | Host sets a reliable boolean, number or string. Clients pass nil to read. Up to 64 variables per mod. |
| `sync.on_var(name, handler)` | Receive a changed value. Joiners receive an initial snapshot, then updates. |
| `sync.entity(ent, opts?)` | Host registers a replica and receives a network ID or nil. `fields` is a comma list of `pos,ori,hp` (default all). `rate` is 1–30 updates/s, default 15. IDs reset on map change. A second call for the same entity returns the same ID. All mods share 1,024 IDs, and one mod gets no more once it has as many as are still free. |
| `sync.rpc(name, schema, handler)`, `sync.call(name, data)` | Declare a client-to-host request. A client calls it and checks success. The host's handler receives the sender and data. |

`sync.entity` returns nil for every kind of thing in the current game build, so send positions as messages. Monsters need neither. Spawn them on the host and the loader shares them. The horde example does that with its brutes.

## Host and join

Choose **MODS → Multiplayer → Host → Host online**, then **Copy code**. The other player copies the code and chooses **Join → Paste → Join session**. No port has to be forwarded for that. **Host with a forwarded port** is the way without the service of nextural.dev, with a longer code. A Nextural that was built without the address of the service has only that way. The [README](../../README.md#play-with-a-friend) has the steps for players. Each player can enter a name on the Multiplayer page. It is kept in `mods/player.txt`, and without one the names are `Host` and `Player`. Joiners are taken to the map the host is playing, and follow each map change. A joiner who starts or loads another map is taken back to the host's, and one who chooses **End Game** leaves the session. The default is UDP port 27960. A session holds eight players including the host. With **Host with a forwarded port** across a router, forward the chosen UDP port yourself. `net.request_host()` opens a player confirmation. Joining always starts in the menu.

Show either code only to the people who should join. Whoever has it can try to. The short one has twelve letters and digits and counts while the game is open. The long one looks like `ZT-<ipv4>:<port>-<key>` and has at most 64 characters. The key is made anew for each session: 128 random bits, written as 26 letters and digits. Instead of the long code a player can enter the address, the port and the key one by one. The address has to be an IPv4 address, not a name. Nobody can change the packets on the way without being noticed, but they are not encrypted. Scripts see no addresses, tickets or Steam IDs.

All players need the same version of the game and of Nextural and the same mods in the same versions. One changed file in a mod is enough to keep somebody out. When the mods differ, the joiner reads which ones: missing, not switched on, too many, in another version, or with another file, each with title and version, what to do and whether he or the host has to do it.

The load order may differ. It matters only if two of the mods change the same thing: the same gameplay value so that the result depends on the order, the same file other than a picture or a sound, or both handle `pickup` or both `damage`. Two campaign mods that handle the same event do not count, because only one campaign runs at a time. Then the joiner reads which two mods it is, and the button **Use the host's order** takes over the order and starts the game again. His own order is kept, and **My order back** on the same page brings it back. If you make two mods that belong together, name one in the other's `load_after`, and the order is the same for everybody.

The game compares when the player joins. Call `on('pickup', ...)` and `on('damage', ...)` when your script starts, not in `map_start` or later. A handler added later is not seen, and players with different orders then get in although their games may do different things.

The host reads on the Multiplayer page and in `mods/loader.log` who could not join and why. Whoever does not answer for 20 seconds is out of the session. The same goes for a reliable packet that is not confirmed for so long.

## Kicks and bans

The host kicks a player with **Kick** on the Multiplayer page, and a host script with `net.kick(peer)`. Whoever is kicked is also banned, and `mods/bans.txt` keeps the ban for later sessions. Leaving, losing the connection or the end of the session bans nobody.

When a player joins, the host's game asks Steam whether the account is really his. If Steam says yes, or if he is signed in with a nextural.dev account, a ban is for the account, from any address, until the host removes it under **Banned players**. If Steam says no or nothing for 5 seconds, and he is not signed in, he can join all the same, but a ban is then for his IPv4 address and ends after 24 hours. The address of a banned account is closed for the same 24 hours to players without a confirmed account.

A mod can send 60 messages and 8 KiB a second to each player. From each player the game takes 256 messages and 32 KiB a second. What is over that is dropped, and one second's worth may come at once. A player who sends more than the game takes for 3 seconds in a row is kicked and banned. So is a player who sends more than 100 broken packets or messages in 10 seconds. `mods/loader.log` of the host says why, with the number of the player in the session. His name, account and address stand in `mods/bans.txt` alone, because players show their logs to others. Scripts cannot read the bans. All numbers are in the [limits table](../spec/limits.md).
