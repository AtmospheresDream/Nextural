# Luau sandbox

## Build

- Luau is vendored as source at a pinned release and built into the loader. Its licence goes into `THIRD_PARTY_LICENSES.md`. Updating the pin is a reviewed change.
- The loader reads `.luau` source through the VFS, compiles it with `luau_compile`, and loads only its own compiler output. Any input that starts with a bytecode version byte, or any file with the `.luauc` extension, is rejected. There is no path from mod bytes to `luau_load` that skips the compiler.
- Compile options: optimisation level 1, debug level 1 (line numbers for tracebacks).
- After the built-ins are registered, the loader calls `luaL_sandbox` on the state (globals and built-in tables become read-only) and runs each script's chunk in a thread prepared with `luaL_sandboxthread` (its own writable globals that read through to the sandboxed ones).

If Luau will not build with the toolchain, Lua 5.4 is the fallback. The fallback needs its own review of this whole file before use, because Lua 5.4 lacks Luau's read-only tables and bytecode-free design.

## Environment

Kept: `string`, `table`, `math`, `utf8`, `bit32`, `vector`, `buffer`, `coroutine`, `assert`, `error`, `ipairs`, `pairs`, `next`, `select`, `type`, `typeof`, `tonumber`, `rawequal`, `rawget`, `rawset`, `rawlen`, `setmetatable`, `getmetatable`, `pcall`, `xpcall`, `unpack`.

Removed or never added: `os`, `io`, `debug`, `load`, `loadstring`, `dofile`, `loadfile`, `string.dump`, `getfenv`, `setfenv`, `newproxy`, `gcinfo`, `collectgarbage` (except `collectgarbage("count")`), any FFI, and the standard `require`.

Replaced:

- `require`: the loader's version (luau-api.md "Loading").
- `print`: writes to the mod log.
- `tostring`: as standard, except tables, functions, threads, buffers and userdata print their type name only, never an address.
- `math.random`, `math.randomseed`: a per-mod generator (below). `math.randomseed` is a no-op.
- `string.find`, `string.match`, `string.gmatch`, `string.gsub`: raise an error if the subject string is over 4 KiB or the pattern is over 256 bytes, because the pattern matcher does not check the interrupt and can take polynomial time.
- `string.rep`: raises an error if the result would be over 1 MiB.
- `string.split`: raises an error if the separator is over 256 bytes.
- `tonumber`, and arithmetic on strings: a string of 1,024 bytes or more is not a number.

Metatables: built-in tables and the string metatable are read-only after `luaL_sandbox`. Entity handles are userdata with a locked metatable (`__metatable` set), so `getmetatable` and `setmetatable` cannot reach them.

## Random numbers

Each mod gets a generator (xoshiro128** or similar, in loader code) seeded from SHA-256 of the mod id and a session seed. The session seed is random in single-player; in multiplayer the host sends it with each map epoch, so every peer's generators match (net.md).

## Order of keys

The hash of strings, numbers and vectors is keyed with a random number that the loader draws at each start and never shows to a script. Nobody can therefore prepare keys in advance that all share one hash and make every table access or join of strings slow. While the game runs a script can still find such keys by watching the order of `next`, so the steps of every search in a table are counted, see CPU. The order in which `pairs` and `next` visit keys outside a list follows from that hash: it differs between starts and between players.

## Memory

- One `lua_State` per mod, each with its own allocator.
- Cap per mod: the manifest's `memory_mb` (default 32 MiB, at most 64 MiB). Cap across all mods: 128 MiB of live bytes. Caps are limits and not reservations, so the sum of the caps does not matter.
- When all mods together reach their cap, the script that holds the most is stopped and its memory is freed at once. That is not always the one that asked for more. Its log says how much it held.
- A source file is at most 256 KiB, and one mod can load at most 2 MiB of source in a session. The compiler works outside the cap of the mod and needs up to about 170 times the size of the file for a moment, so this limit is what bounds it.
- The allocator counts live bytes. An allocation that would cross the cap returns `NULL`, and the mod is marked for disable at that moment. From then on, the interrupt aborts every call into that mod (below), so catching the memory error with `pcall` does not help.
- Size arithmetic in the allocator is done in 64 bits.

## CPU

The loader installs a Luau interrupt callback. Every entry into a mod (main chunk, event handler, net handler, `require`) gets a budget of the script's own running time:

| Entry | Budget |
|-|-|
| Main chunk at load (including its `require`s) | 200 ms |
| All handler calls for one mod in one event or frame outside the game tick, such as `ui_draw` | 20 ms together |
| All handler calls for one mod in one game tick | 2 ms |
| All calls for one mod caused by network messages in one frame | 2 ms, then its messages wait |

The interrupt runs at every loop turn and function call, normally less than a microsecond apart. Library functions and long rows of statements do not reach it, so the loader checks there itself: before every function that a library or a metatable calls, every 4,096 steps of searching in tables, a comparison of long strings every 64 KiB, a text that is read as a number for every 1,000 digits, and every allocation of 4 KiB or more. Functions that go through a whole table or string announce the amount of work first. `table.sort` without a function of its own, `table.move` and `string.split` do not start if the work cannot fit the budget.

The budget is the sum of the times between two checks, and one interval counts for at most 250 microseconds plus the time that the announced work may take. A longer interval normally means that the script was not running: another program had the processor. For an interval of 20 ms or more the loader does not guess. It asks the system how long this thread really ran, and that time counts in full. The time the game takes to answer an API call counts for at most 1 microsecond per call, and the number of calls has its own limit. A busy or slow machine therefore does not use up a script's budget.

Network messages arrive outside the game tick, and how many arrive is up to the other player. They therefore have an account of their own. When a mod has used its 2 ms, its further messages and variables stay in the network layer until a later frame. While all scripts and messages together take more than half of the time, the messages of all mods share one such account of 2 ms a frame. What was used before that time does not count in it. In any case they wait once all of them together have taken 50 ms more than everything else since, so that messages to several mods at once do not make the picture stand still. They never wait for the scripts alone, because players whose messages are not heard for 20 seconds lose the session. Nothing is lost and no strike counts, because the script did nothing wrong. A handler that took 10 ms is paid off over five frames. The player whose message waits also waits with everything he sent after it, in order; the other players' messages go on.

A call that lasts 2 seconds is stopped in any case. One interval counts for at most 100 ms of that unless the thread really ran, so a machine that freezes once does not stop a script. This hard stop ends loops made of slow work that the first rule charges too little.

Three more guards compare the scripts with the clock on the wall, whatever the reason for a delay was. Each is one account for all scripts, because several scripts can otherwise take turns, each within its own limit. None of them counts main chunks. When an account is full, the script with the largest share of it is stopped at once, and its share goes with it. If the others still hold more than half, the next one follows.

- The time spent inside any script counts up and the time spent outside all of them counts down. The account is full at 5 seconds: the scripts have then taken more than half of the player's time together.
- The time that other players cause, by messages, by joining and leaving or by what they do in the world, does not count in that account. There it is time outside the scripts, because a busy but honest script would otherwise be stopped for what somebody else sends. It has an account of its own with the same limit, and in that one the scripts' own work is time outside. Messages wait long before it is full. Events of the shared world cannot wait. While all scripts and messages together take more than half of the time, their handlers are not called once 40 ms are used up for all mods together.
- Time in which the picture stands still because of scripts, 100 milliseconds or longer, counts in the third account. It does not matter whether one call lasted that long or many calls shortly after one another. The account is full at 5 seconds and gets back one second for every 20 seconds outside the scripts.

What a script does because of somebody else is not all its own doing. Up to 2 ms of a handler for a message, for an event of the session or for an event that another script set off do not count for the script that handles it. If another script set off the event, they count for that one. If another player did, they count for nobody, and messages wait instead, as described above.

When a budget is used up, the interrupt raises an error. It then raises again at every later check until control returns to the loader, so a script cannot `pcall` its way past the budget. The call is aborted and counts as one **strike**.

While a session with other players runs, and for 10 seconds after it, the number of `spawn`, `damage`, `death`, `pickup`, `zone_enter` and `secret_found` events is up to other players too. A handler of these is still cut when the budget of the tick or the frame is used up, but it earns a strike only if that one call ran for 20 ms itself. Its errors do not count either. The same holds without a session when another script set off the event, for example by spawning or damaging something. Otherwise one mod could get another one stopped.

Three strikes within 10 seconds stop the script for the session. An overrun of the main chunk stops it at once, and so does a single interval in which the thread really ran for half a second: the player saw the game freeze, and the next freeze would come later than the 10 seconds.

## Per-tick call limits

Per mod, per game tick:

- at most 2,000 API calls;
- at most 16 calls of `world.spawn` and `player.give` together;
- at most 256 live entities from these calls at any time, and at most 512 from all mods together. A pickup counts until a player has taken it.

Over a limit, the API call returns its failure value (`nil` or `false`) and logs one warning per tick.

## Stopping a script

A stopped script:

- receives no more events, net messages or calls;
- keeps its spawned entities (they behave as normal game entities);
- keeps its store as last written;
- does not untaint the process.

Only the script stops. The mod's campaigns, assets and gameplay data stay in use, and its saves still load, because the mod-set hash does not change. A multiplayer session ends, and the game joins or hosts only with players whose copy has stopped the same scripts.

A mod with `script_required = 1` (manifest.md) is disabled as a whole instead. Its campaigns leave the menu until the game is restarted.

The reason is one of CPU budget, memory cap (which says whether it was the cap of this mod or of all mods), error rate, damaged file and error at start, or why the script was not started. It is shown in these places:

- on screen during play, when it happens and at every later map start: "<mod title>: script stopped (<reason>)";
- on the main menu, on the campaign's page and in the mod's detail page;
- in `mods/loader.log`: "<mod id>: script <path> stopped: <reason>".

The `lua_State` is closed at the next safe point (outside any Luau call).

## Files

Scripts read only through `require` and `assets.read_text`, which follow the VFS rules and are limited to the mod's own folder. Scripts write only through `store` and `log`.

## Threads

All Luau states run on the game's main thread. No Luau code ever runs on another thread.
