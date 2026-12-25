# Write a multiplayer mod

Set `net = host_authority` in `mod.txt`. Without it, calls to `net` and `zt/sync` raise “net not declared”. Each peer runs a local map. The host chooses the map, the difficulty and the seed. A client can follow only a base map or a map in the shared mod set.

## What the loader already shares

Every session is a co-op game without any script. The loader draws the other players, keeps the monsters the same in all games and passes on switches, keys, lifts and level ends. Your mod only shares what it adds itself.

| Thing | What each player sees |
| --- | --- |
| Other players | A body with a weapon that stands, runs, aims and falls, a name above it, a direction and distance when it is out of sight, and a line at the right edge with health, `down`, `paused`, `loading`, `at the exit`, `in the menu` or `no answer`. The body is the game's own hero. Crouching, falling, the muzzle flash, the stroke of the wrench and the sound of the weapon are seen and heard as well |
| Shots of other players | Bullets, beams, flames, grenades and fire on the floor are shown in every game. They are a picture only there and hurt nobody: the damage to monsters is counted once, in the game of the player who fired |
| Monsters | The host runs them. The others see them in the same places with the same health. Shots from every player count. A monster that a host script spawns appears for everybody |
| Switches, use-doors, trigger boxes | Used in one game, used in all |
| Red, blue and green key | Found by one player, given to all |
| Key doors, use-doors and ridden lifts | Follow the game of the player at the door or on the lift |
| Other pickups | Each player takes his own copy |
| Level end | Any player who reaches it ends the level for all. The next map starts when the host presses fire, and the others read that they wait for him |
| Death | A client restarts alone, next to the host, and finds the switches used and the keys taken. When the host dies and restarts, the map starts again for all, and everybody is told so |
| Pause | Only the player who opens the menu stops. The others see `paused`, and while the host is paused the monsters stand still for all |

For a script, another player is an entity like this player: its `kind` is `player`, `world.find("player")` returns it while it is alive, and `hp` is that player's health. A script cannot change that health.

These are not shared: breakable objects and glass, switches and doors that react to shots, and trains and lifts that run on their own. The shield of the pistol and a trip mine on a wall are seen only by the player who uses them.

Other players and, on a client, the monsters are shown about a tenth of a second in the past, plus the time that a packet needs. That keeps them smooth when packets come late or get lost. What a player hits on his own screen counts, even when the host sees the monster somewhere else by then. The host subtracts the damage, and a monster that has died there is dead for everybody. For a script this means: `pos`, `ori` and `hp` of a monster on a client are what that player sees, a little behind the host.

To look into a report, ask for `mods/loader.log` of both players. At the end of every map each game writes how long it lasted, the round trip, how many updates were lost, how many monsters it knew, how many deaths it saw and how many did not agree. No name, address or join code stands in these lines. The [loader's README](https://github.com/AtmospheresDream/Nextural/blob/main/src/loader/README.md#monsters-in-co-op) explains them.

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

Message names match `[a-z][a-z0-9_]{0,31}`. A mod gets 16 names including RPCs. A message has at most 32 fields and 1,024 encoded bytes. Supported field types are `bool`, `u8`, `u16`, `u32`, `i32`, `f32`, `str` and `vec3`. Floats and vector components must be finite. Strings are UTF-8 without NUL, up to 128 bytes. The loader encodes fields in byte order of their names. A malformed message is dropped whole.

Clients send only to `"host"`. The host sends to a peer ID or `"all"`. Use `net.send(to, name, data)` and check its boolean result. An absent session, unknown name, schema mismatch or rate limit can return false. Reliable-ordered delivery is optional. The default is unreliable-sequenced. Reliable traffic allows 64 packets in flight per peer. A send to `"all"` returns false only when no peer can take it. Message handlers run between ticks and have 2 ms of their own per mod and frame. When it is used up, the mod's next messages wait for a later frame.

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

Choose **MODS → Multiplayer → Host → Start hosting**, then **Copy join code**. The other player copies the code and chooses **Join → Paste → Join session**. The [README](../../README.md#play-with-a-friend) has the steps for players. Each player can enter a name on the Multiplayer page. It is kept in `mods/player.txt`, and without one the names are `Host` and `Player`. Joiners are taken to the map the host is playing, and follow each map change. A joiner who starts or loads another map is taken back to the host's, and one who chooses **End Game** leaves the session. The default is UDP port 27960. A session holds four players including the host. If hosting across a router, forward the chosen UDP port yourself. `net.request_host()` opens a player confirmation. Joining always starts in the menu.

Reveal or copy the code privately. Its form is `ZT-<ipv4>:<port>-<key>`. The key is a fresh 128-bit session key encoded as 26 Crockford base32 characters. The entire code fits 64 characters. Join accepts IPv4 literals or separate address, port and key fields. Anyone with the key can attempt a join. Traffic is authenticated and readable on the network. Luau sees no addresses, tickets or Steam IDs.

Each peer needs the exact game build, mod-set hash and schema hash. Use the same mod versions, files, definitions and order. A change to a read file changes the mod-set hash. When the mods differ, the host sends the names and versions of his mods, and the joiner is shown which ones only one side has. When only the order differs, the joiner is told so. A silent peer or an unacknowledged reliable packet times out after 20 seconds.

## Kicks and bans

The host kicks a player with **Kick** on the Multiplayer page, and a host script with `net.kick(peer)`. An explicit kick, flood kick or bad-packet kick records a ban in `mods/bans.txt`. A leave, timeout or shutdown creates none. The ban also applies to later sessions: an account ban until the host removes it under **Banned players**, an IPv4 ban for 24 hours. At join, a verified peer matches its SteamID64 across addresses. An unverified peer matches any recorded source IPv4. This verification uses the synchronous Steam ticket result. Final asynchronous identity confirmation is outside v1.

Outbound limits per mod per peer are 60 messages/s and 8 KiB/s. Inbound limits per peer are 256 messages/s and 32 KiB/s. Each allows one second of burst. Excess is dropped. Three consecutive seconds of inbound excess cause a kick. The [limits table](../spec/limits.md) lists the bad-packet threshold as 100 in 10 seconds. [Transport prose](../spec/net.md#rate-limits) says more than 100 bad packets or messages. Avoid relying on the boundary. The host logs the reason, name, SteamID64 or `unverified`, and IPv4. Scripts cannot inspect ban records.
