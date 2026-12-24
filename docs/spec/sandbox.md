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

The hash of strings, numbers and vectors is keyed with a random number that the loader draws at each start and never shows to a script. Nobody can therefore prepare keys that all share one hash and make every table access or join of strings slow. The order in which `pairs` and `next` visit keys outside a list follows from that hash: it differs between starts and between players.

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

The interrupt runs at every loop turn and function call, normally less than a microsecond apart. Library functions do not reach it, so the loader checks there itself: a comparison of long strings every 64 KiB, and every allocation of 4 KiB or more. Functions that go through a whole table or string announce the amount of work first. `table.sort` without a function of its own, `table.move` and `string.split` do not start if the work cannot fit the budget.

The budget is the sum of the times between two checks, and one interval counts for at most 250 microseconds plus the time that the announced work may take. A longer interval means that the script was not running: another program had the processor. The time the game takes to answer an API call counts for at most 1 microsecond per interval, and the number of calls has its own limit. A busy or slow machine therefore does not use up a script's budget.

Network messages arrive outside the game tick, and how many arrive is up to the other player. They therefore have an account of their own. When a mod has used its 2 ms, its further messages and variables stay in the network layer until a later frame. Nothing is lost and no strike counts, because the script did nothing wrong. A handler that took 10 ms is paid off over five frames. The player whose message waits also waits with everything he sent after it, in order; the other players' messages go on.

A call that lasts 2 seconds is stopped in any case. One interval counts for at most 100 ms of that, so a machine that freezes once does not stop a script. This hard stop ends loops made of slow work that the first rule charges too little.

The last guard compares a script with the clock on the wall. Once the main chunk is through, the time spent inside a script counts up and the time spent outside counts down. A script that is 5 seconds ahead has taken more than half of the player's time, and it is stopped at once, whatever the reason was.

When a budget is used up, the interrupt raises an error. It then raises again at every later check until control returns to the loader, so a script cannot `pcall` its way past the budget. The call is aborted and counts as one **strike**.

Three strikes within 10 seconds stop the script for the session. An overrun of the main chunk stops it at once.

## Per-tick call limits

Per mod, per game tick:

- at most 2,000 API calls;
- at most 16 `world.spawn` calls;
- at most 256 live entities spawned by the mod at any time.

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
