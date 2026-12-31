# Write a multiplayer mod

Set `net = host_authority` in `mod.txt`. Without it, calls to `net` and `zt/sync` raise “net not declared”. Each peer runs a local map. The host chooses the map, the difficulty and the seed. A client can follow only a base map or a map in the shared mod set.

## What the loader already shares

Co-op needs no script. Leave one of the 256 mod slots free for it. The loader draws the other players, shares the host's monsters and passes on switches, keys, lifts and level ends. Your script only needs to handle what the mod adds.

| Thing | What each player sees |
| --- | --- |
| Text chat | **T** opens the last ten messages and a line to type in. **Enter** sends to everyone and **Esc** cancels. You can still be hurt while you type. **MODS → Multiplayer → Text chat** turns it off for you |
| Other players | A body with a weapon that stands, runs, aims and falls, a name above it, a direction and distance when it is out of sight, and a line at the right edge with health, `down`, `paused`, `loading`, `at the exit`, `in the menu` or `no answer`. With over six players the list shows six at a time and the screen shows up to three names and three arrows. A guest marked `waiting` is looking for space to start and has no body in the other games yet. The body is the game's own hero. Crouching, falling, the muzzle flash, the stroke of the wrench and the sound of the weapon are seen and heard as well |
| Shots of other players | Bullets, beams, flames, grenades and fire on the floor are shown in every game. They are a picture only there and hurt nobody: the damage to monsters is counted once, in the game of the player who fired |
| Monsters | The host runs them. The others see them in the same places with the same health. Shots from every player count. Above four players, the host divides player damage to monsters by the square root of the number playing divided by four. At 16 players that halves the damage. A monster that a host script spawns appears for everybody |
| Switches, use-doors, trigger boxes | Used in one game, used in all. The others see the player reach for it and keep their own view and weapon. When two press at the same moment it counts once |
| Glass, crates and other breakable scenery | You see and hear the break at once. The host passes it on. Two players can finish off the same pane. If a crate drops an item, each player gets a copy of the same kind |
| Explosive barrels and crates | The blast can hurt you in your own game. Only the game that set it off reports damage to monsters |
| Generators and movers that react to shots | A broken `wgen` or `xgen` opens the way for everyone. You can use `shootswitch`, `shootswitchonce` and `shootdoor` in your map. Two shots at the same turn of a switch count once |
| Gates, fields, counters, timers and locked exits that wait for a number | The host's game decides. If the host hears the number, the thing happens for everybody, once |
| Red, blue and green key | Found by one player, given to all |
| Key doors and use-doors | Follow the game of the player at the door |
| Doors that open by themselves (`closedoor`, `fastdoor`, `keepdoor`) | Open in every game when any player walks up to them |
| Lifts (`vator`) | Follow the host's game. Anyone can start a lift by stepping on it. It waits at the top until everyone steps off. If you're underneath, it stops above you and asks you to step aside |
| Force field that shuts behind a player (an `energydoor` that is off until a `trig` box or a pickup switches it on) | It shuts only for the player who entered the box or took the pickup. Players behind can still get through, even after a restart. This also holds when a `timed_trig` in between switches it on |
| A number that a script sends with `world.trigger` | Fields, timers and counters with that number, and what hangs on them, then belong to that game alone until the map loads again. So a script can shut a way for one player only. Gates that the host's script opens are open for everybody. For a field that everybody should see change, call `world.trigger` in every game, as [Two on a lever](recipes.md#two-on-a-lever) does with `sync.var` |
| Other pickups | Everyone gets a copy. The first player to take the item triggers its `sends` once across all games. If the gun opens a gate, the gate opens for everyone and the gun stays there for the others |
| Level end | Unless the host chose **Exit ends at once**, everyone sees who reached the exit and how much time is left. The level ends when all survivors arrive or time runs out. Under **Exit waits** on the Multiplayer page, the host can end it immediately, wait 10, 20, 30 or 60 seconds, or wait for everyone. The default is 10 seconds. With five or more players, waiting for everyone ends after 60 seconds at the latest. An `exitmap` triggered by a boss or script ends the level immediately for everyone |
| Next map | Starts when all have pressed fire on the end screen, or 10 seconds after the first one did. With **Exit ends at once** the first press is enough. The host tells everyone which map to load. Everyone keeps their weapons |
| Host in the main menu | The session stays open. Other players stay on the map and see a message that the host is in the menu. They join the next map the host starts |
| End of a campaign | Everyone sees the end screen with a reminder to press Escape for the main menu. Guests stay connected and start fresh when the host starts another map |
| Death | A guest restarts alone and gets the keys and switch changes back. If the start is far from the host or right on top of them, the game looks for a free spot nearby. It waits for the host to stand on solid ground. If there is no room, the guest stays at the start. When the host dies and restarts, the map starts again for all, and everybody is told so |
| Pause | Only the player who opens the menu stops. The others see `paused`, and while the host is paused the monsters stand still for all |

Chat works without a script. Scripts cannot read or send chat messages. See [the keys and settings](../../README.md#talk-to-the-other-players) and [the message format](../spec/net.md#text-chat).

For a script, another player is an entity like this player: its `kind` is `player`, `world.find("player")` returns it while it is alive and up, and `hp` is that player's health. A script cannot use `set_hp` or `set_pos` on another player. A guest cannot use `set_hp` at all.

`ent.peer` gives the player's number in `net.peers()`. The local player has `net.self()`. For other entities, stale handles or a game without a session it is nil. On the host, use `info.source and info.source.peer` in `damage` to see who landed a hit and `killer and killer.peer` in `death` to count kills.

[Weapon events](runs.md) report only the local player. A guest can count a shot even when it misses. The host gets no shot event for it, even if it hits. No ghost runs in a session.

The host decides what happens to monsters. The host's `damage` handlers also run for hits by guests and hits on their bodies, and can change or cancel them. A guest's hit has kind `other`, with the guest's body as `info.source`. Several pellets can arrive as one amount.

A guest's `damage` handlers see only hits by or on the local player. Their replies count for hits on the local player and have no effect on anything else. A guest gets `death` for their own player and for monsters whose deaths the host reports. For a monster the guest sees a killer only for their own kills. On a bad line even that one can be missing. A few animals, such as fish, just vanish on a guest. Nobody gets `death` for another player: check `alive` in `tick`. Shots between players do nothing and give no `damage`. The body of a player who joins gives no `spawn`.

A `timed_trig` with `"set": {"wname": "own"}` only responds when the local player uses the switch or enters the box. Use it when one player has to do all the work. At the two-button gate in [Outposts](https://github.com/AtmospheresDream/Nextural/blob/main/examples/outposts/plans/silo.json), each button has one of these timers between it and the counter. Two players pressing late can't open the gate. One player pressing both buttons in turn can. Each switch must send its timer's tag directly, with no other timer in between.

The host keeps the first break and where the item fell, even if two players shot the same crate. A guest waits for the host's choice before picking it up. This also works if only the guest moved the crate, up to 1,024 units from its position on the host. If the host refuses the break, the crate stays gone on that guest. The pickup appears when the host accepts a break.

Someone who joins later, starts again after a death or loads a save finds the map as the host has it: pressed switches, open gates and doors, fields, what is left on counters and timers, dead monsters, fallen rocks, broken scenery with its pickups, and dynamite that still lies there. Old explosions do no damage. When the host loads a save, everybody gets the state of that save. When the host starts the map again the glass is whole again.

If a guest's own save is further than the host's game, for instance with a counter that is used up, the guest rejoins the map.

The host settles each shot switch in turn. It can lock an exit again and correct a linked `trigcounter` without sending another tag. If the guest has already used up a counter the host still needs, the guest rejoins the map. The same happens if the host refuses a break on tagged glass or a generator.

If the games disagree about which objects the map placed, each player keeps local breaks and drops. This can happen when the host loads a save.

Use one map placement per object. The loader matches the row that made it in each game. It leaves unmatched objects alone, including objects made later by a script or read back from a save without a known row. Jumping barrels and cracked walls still run separately. Trains and lifts that run on their own do too. Only the player using a pistol shield or a wall mine sees it.

You see other players about a tenth of a second behind, plus the packet's travel time. On a client the same goes for monsters. This smooths out movement when packets arrive late or go missing.

A hit on your screen counts even if the monster has already moved on the host's screen. The host applies the damage. Once a monster dies there, it's dead for everyone. On a client, a monster's `pos`, `ori` and `hp` match what that player sees, slightly behind the host.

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

A broadcast to 24 guests costs the host 24 copies. Send changes in batches and keep the latest shared values in `sync.var` for late arrivals. Send a private reply to the player who needs it.

Clients send only to `"host"`. The host sends to a peer ID or `"all"`. Use `net.send(to, name, data)` and look at what it returns. It returns false when there is no session, when the name is unknown, when the fields do not fit or when you send too much. With `"all"` it returns false only when it could send to nobody. Without `reliable = true` a message can get lost, and one that arrives after a newer one is dropped. With it, messages arrive, and in the order you sent them. Up to 64 reliable packets can be on their way to one player at a time. Message handlers run between ticks and have 2 ms of their own per mod and frame. When it is used up, the mod's next messages wait for a later frame.

Use `net.state()` for `none`, `hosting`, `joining` or `joined`. `net.is_host()` selects host work. `net.self()` gives a peer ID or nil. `net.peers()` lists IDs, names and ping. The host is peer 1. Clients get IDs 2–25. IDs can have gaps and can be used again after a player leaves. Iterate over `net.peers()` and clear per-player state on leave. Names fit 24 printable ASCII characters. Only the host can use `world.spawn`, `ent:hurt` and `ent:kill` during a session. A guest can use `ent:push` only on their own player. Neither side can use `ent:kill` or `ent:push` on another player. `player.give` works on every peer, because it only reaches the player at that computer. Treat client messages as requests. Decide on the host whether the action is allowed.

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

Choose **MODS → Multiplayer → Host → Host online**, then **Copy code**. Each guest copies the code and chooses **Join → Paste → Join session**. No port has to be forwarded for that. The games then play through Steam, or through a relay for a player without Steam, and your scripts work the same on every way. **Host with a forwarded port** is the way without the service of nextural.dev, with a longer code. A Nextural that was built without the address of the service has only that way. The [README](../../README.md#play-with-a-friend) has the steps for players. Each player can enter a name on the Multiplayer page. It is kept in `mods/player.txt`, and without one the names are `Host` and `Player`. Joiners are taken to the map the host is playing, and follow each map change. A joiner who starts or loads another map is taken back to the host's, and one who chooses **End Game** leaves the session. The default is UDP port 27960. A session holds 25 players including the host. Set `players = 4` in `mod.txt`, for example, if your mod needs a smaller group. The lowest limit among enabled mods and the host's **Player limit** wins. With **Host with a forwarded port** across a router, forward the chosen UDP port yourself. `net.request_host()` opens a player confirmation. Joining always starts in the menu.

Show either code only to the people who should join. Whoever has it can try to. The short one has twelve letters and digits and counts while the game is open. The long one looks like `ZT-<ipv4>:<port>-<key>` and has at most 64 characters. The key is made anew for each session: 128 random bits, written as 26 letters and digits. Instead of the long code a player can enter the address, the port and the key one by one. The address has to be an IPv4 address, not a name. Nobody can change the packets on the way without being noticed, but they are not encrypted. Scripts see no addresses, tickets or Steam IDs, and not which way a player is connected.

Use matching versions of Zortch and Nextural. A guest can choose **Join with these mods** to use the host's set for one session. The guest sees the makers, versions and total download first. Publish every required mod on a signed list, including dependencies. A changed file can make your version unavailable. For a private build, give players the same ZIP separately. The host cannot send files during the join.

The game loads the temporary copies in the host's order, without copying the guest's saves or persistent mod data. Keep game state on the host. Older versions and sets above 13 mods use the original comparison page.

When both games support temporary sets, the host's order applies even if a different order would work. Older games compare the effect of the order when two mods change the same thing. The comparison covers the same global gameplay value so that the result depends on the order, the same file other than a picture or a sound, or both handle `pickup` or both `damage`. Two campaign mods that handle the same event do not count, because only one campaign runs at a time. Older games offer **Use the host's order** when the order keeps a player out. **My order back** restores the previous order. If you make two mods that belong together, name one in the other's `load_after`, and the order is the same for everybody.

The game compares when the player joins. Call `on('pickup', ...)` and `on('damage', ...)` when your script starts, not in `map_start` or later. A handler added later is not seen, and players with different orders then get in although their games may do different things.

The host reads on the Multiplayer page and in `mods/loader.log` who could not join and why. Whoever does not answer for 20 seconds is out of the session. The same goes for a reliable packet that is not confirmed for so long.

## Kicks and bans

As host, pause the game and choose **Players**, or open **Players** on the Multiplayer page. Choose a name. **Mute** stops their chat reaching anyone until they leave or you choose **Unmute**. **Kick** removes them and lets them come back. **Ban** removes them and records the ban in `mods/bans.txt`. A host script's `net.kick(peer)` still bans. Leaving, losing the connection or ending the session bans nobody.

If a player came through Steam, or is signed in with a nextural.dev account, a ban goes by that account and stays until the host removes it under **Banned players**. If he came with a short code, he is also kept out for 24 hours when he tries it without Steam or his account. Others in the same home who have one still get in. Somebody there without Steam and without an account stays out for these 24 hours too, and his game tells him to start Steam or to sign in. A player whose account the game never saw is kept out for 24 hours. If he starts Steam or signs in, he can come once more, and the next ban then goes by that account. His game shows no address on the relay, so that ban goes by a number that nextural.dev makes from his network for this host. In the same session, changing the kind of connection does not let him back in, unless he has changed his game and you allow direct connections.

With a forwarded port the host's game still asks Steam whether the account is really the player's. If Steam says yes, the ban goes by the account. If Steam says no or nothing for 5 seconds, and he is not signed in, he can join all the same, but a ban is then for his IPv4 address and ends after 24 hours. The address of a banned account is closed for the same 24 hours to players without a confirmed account.

A mod can send 60 messages and 8 KiB a second to each player. All mods together can send 160 messages and 24 KiB a second per peer. The host takes 256 messages and 32 KiB a second from each guest. Guests also allow for the host’s co-op messages. What is over that is dropped, and one second's worth may come at once. A player who sends more than the game takes for 3 seconds in a row is kicked and banned. So is a player who sends more than 100 broken packets or messages in 10 seconds. `mods/loader.log` of the host says why, with the number of the player in the session. His name, account and address stand in `mods/bans.txt` alone, because players show their logs to others. Scripts cannot read the bans. All numbers are in the [limits table](../spec/limits.md).
