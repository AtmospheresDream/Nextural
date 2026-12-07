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

Metatables: built-in tables and the string metatable are read-only after `luaL_sandbox`. Entity handles are userdata with a locked metatable (`__metatable` set), so `getmetatable` and `setmetatable` cannot reach them.

## Random numbers

Each mod gets a generator (xoshiro128** or similar, in loader code) seeded from SHA-256 of the mod id and a session seed. The session seed is random in single-player; in multiplayer the host sends it with each map epoch, so every peer's generators match (net.md).

## Memory

- One `lua_State` per mod, each with its own allocator.
- Cap per mod: the manifest's `memory_mb` (default 32 MiB, at most 64 MiB). Cap across all mods: 128 MiB. A mod whose cap would push the total over 128 MiB is not started, and the menu says why.
- The allocator counts live bytes. An allocation that would cross the cap returns `NULL`, and the mod is marked for disable at that moment. From then on, the interrupt aborts every call into that mod (below), so catching the memory error with `pcall` does not help.
- Size arithmetic in the allocator is done in 64 bits.

## CPU

The loader installs a Luau interrupt callback. Every entry into a mod (main chunk, event handler, net handler, `require`) sets a deadline from a monotonic clock:

| Entry | Budget |
|-|-|
| Main chunk at load (including its `require`s) | 200 ms |
| One handler call | 20 ms |
| All handler calls for one mod in one game tick | 2 ms |

When a deadline passes, the interrupt raises an error. It then raises again at every later check until control returns to the loader, so a script cannot `pcall` its way past the budget. The call is aborted and counts as one **strike**.

Three strikes within 10 seconds disable the mod for the session. An overrun of the main chunk disables the mod at once.

## Per-tick call limits

Per mod, per game tick:

- at most 2,000 API calls;
- at most 16 `world.spawn` calls;
- at most 256 live entities spawned by the mod at any time.

Over a limit, the API call returns its failure value (`nil` or `false`) and logs one warning per tick.

## Disabling a mod

A disabled mod:

- receives no more events, net messages or calls;
- keeps its spawned entities (they behave as normal game entities);
- keeps its store as last written;
- stays listed in the menu with the reason;
- does not untaint the process.

The player sees one on-screen message: "<mod title> was stopped: <reason>." Reasons: CPU budget, memory cap, error rate, main chunk failed.

The `lua_State` is closed at the next safe point (outside any Luau call).

## Files

Scripts read only through `require` and `assets.read_text`, which follow the VFS rules and are limited to the mod's own folder. Scripts write only through `store` and `log`.

## Threads

All Luau states run on the game's main thread. No Luau code ever runs on another thread.
