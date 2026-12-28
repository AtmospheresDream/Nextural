# Luau sandbox

Each scripted mod runs on the game’s main thread in its own Luau state. The loader controls which code enters the VM and how much time and memory it can use.

## Build

- Luau is vendored as source at a pinned release and built into the loader. Its licence goes into `THIRD_PARTY_LICENSES.md`. Updating the pin is a reviewed change.
- The VFS supplies `.luau` source. Reject `.luauc`, embedded zero bytes and initial bytes below 0x20 except tab, LF and CR. Even if the first byte resembles a bytecode version, only output from `luau_compile` reaches `luau_load`.
- Compile options: optimisation level 1, debug level 1 (line numbers for tracebacks).
- After registering built-ins, call `luaL_sandbox` to make globals and built-in tables read-only. Run the chunk on a thread prepared by `luaL_sandboxthread`. Its writable globals read through to the sandboxed ones.

If Luau fails to build, Lua 5.4 is a proposed fallback. It lacks Luau's read-only tables and accepts bytecode by default. Review every rule here before adopting it.

## Environment

Kept: `string`, `table`, `math`, `utf8`, `bit32`, `vector`, `buffer`, `coroutine`, `assert`, `error`, `ipairs`, `pairs`, `next`, `select`, `type`, `typeof`, `tonumber`, `rawequal`, `rawget`, `rawset`, `rawlen`, `setmetatable`, `getmetatable`, `pcall`, `xpcall`, `unpack`.

Removed or never added: `os`, `io`, `debug`, `load`, `loadstring`, `dofile`, `loadfile`, `string.dump`, `getfenv`, `setfenv`, `newproxy`, `gcinfo`, `collectgarbage` (except `collectgarbage("count")`), any FFI, and the standard `require`.

Replaced:

- `require`: the loader's version (see [Loading](luau-api.md#loading)).
- `print`: writes to the mod log.
- `tostring` honours `__tostring`. Otherwise tables, functions, threads, buffers and userdata show only their type, never an address.
- `math.random`, `math.randomseed`: a per-mod generator (below). `math.randomseed` is a no-op.
- `string.find`, `string.match`, `string.gmatch`, `string.gsub`: raise an error if the subject string is over 4 KiB or the pattern is over 256 bytes, because the pattern matcher does not check the interrupt and can take polynomial time.
- `string.rep`: raises an error if the result would be over 1 MiB.
- `string.split`: raises an error if the separator is over 256 bytes.
- `tonumber`, and arithmetic on strings: a string of 1,024 bytes or more is not a number.

Metatables: built-in tables and the string metatable are read-only after `luaL_sandbox`. Entity handles are userdata with a locked metatable (`__metatable` set), so `getmetatable` and `setmetatable` cannot reach them.

## Random numbers

Each mod uses `xoshiro128**`. Hash the mod ID, a zero byte and the eight-byte little-endian session seed with SHA-256. Use the first four little-endian words. If all are zero, set the first to 1.

Single-player starts with `nx_luau_clock_us()`. In [multiplayer](net.md), the host sends a seed for each map epoch so peers start with matching generators.

## Order of keys

String, number and vector hashes use a process key hidden from scripts. The loader requests random bytes at start-up and falls back to the clock. The key makes collisions harder to prepare in advance. Collisions slow table access and string joins. Scripts can still infer collisions from `next`, so the loader counts search steps. Outside lists, `pairs` and `next` order can differ between launches and peers.

## Memory

- One `lua_State` per mod, each with its own allocator.
- The manifest's `memory_mb` defaults to 32 MiB and allows up to 64 MiB. All mods share 128 MiB of live allocations. Caps reserve nothing, so their sum can exceed 128 MiB.
- If growth would exceed the shared cap, compare the requester's proposed total with every other mod's live bytes. If another mod holds more, log its usage, stop it and free its state immediately. Otherwise fail the request.
- A source file is at most 256 KiB, and one mod can load at most 2 MiB of source in a session. The compiler works outside the cap of the mod and needs up to about 170 times the size of the file for a moment, so this limit is what bounds it.
- The allocator counts live bytes. An allocation that would cross the cap returns `NULL`, and the mod is marked for disable at that moment. From then on, the interrupt aborts every call into that mod (below), so catching the memory error with `pcall` does not help.
- Size arithmetic in the allocator is done in 64 bits.

## CPU

The Luau interrupt charges running time per mod. A `require` uses its caller's budget.

| Entry | Budget |
|-|-|
| Main chunk at load (including its `require`s) | 200 ms |
| Outside a tick | 20 ms per mod. Map start and end, save, load, session start and end, and `ui_draw` each reset the budget. Repeated events share it. |
| All handler calls for one mod in one game tick | 2 ms |
| All calls for one mod caused by network messages in one frame | 2 ms, then its messages wait |

**Checks**

The interrupt runs at loop turns and function calls, normally less than a microsecond apart. Library work and long stretches of straight-line code can delay it. The loader also checks at these points.

- Before library or metatable callbacks.
- Every 512 handles when filling the result of `world.find`.
- Every 4,096 table search steps and every 64 KiB of long string comparisons.
- Roughly every 1,000 digits of numeric conversion and on allocations of at least 4 KiB.

Bulk table and string operations declare their work first. Reject `table.sort` without a Luau comparator, `table.move` and `string.split` if the estimate exceeds the remaining budget.

**Time between checks**

- Charge up to 250 microseconds per interval plus declared work. Longer gaps can mean another program had the CPU. For gaps of at least 20 ms outside game calls, charge measured thread time in full if higher.
- Charge up to 1 microsecond for the game's response to an API call. A separate count limits calls. This reduces the effect of a busy machine.
- Stop a call after 2 seconds of accumulated time. Count at most 100 ms per gap unless the thread actually ran longer. This catches loops of undercharged work without penalising a single machine freeze.

**Network messages**

Players control how many messages arrive outside a tick. Each mod gets a separate 2 ms allowance per frame. Defer further messages and variable updates until the debt clears. A 10 ms handler costs five frames. Waiting loses no messages and earns no strike. Keep subsequent messages from the same player in order. Other players can continue.

The loader tracks time inside scripts minus time outside, bounded between 0 and 5 s. At 2.5 s, all mods share a 2 ms message allowance per frame. Earlier work outside that period does not carry over. Also defer messages when charged network time exceeds other time by 50 ms. This prevents several mods stalling a frame together. Script load alone must never block delivery indefinitely. A player silent for 20 s loses the session.

**Wall-clock limits**

Three counters cover all scripts so mods cannot take turns exceeding the shared limits. Main chunks do not count. At 5 s, stop the largest contributor and subtract its share. Repeat until at most half the limit remains.

| Counter | What counts |
|-|-|
| Script work | Add time inside scripts and subtract time outside. Work caused by remote players counts as outside so an honest script can survive heavy traffic. |
| Remote work | Count messages, joins, departures and remote world events. Local work counts as outside. Messages can wait. World events cannot. Under shared load, skip remote handlers after 40 ms across mods. |
| Stalls | Count stalls of 100 ms or longer, even across several calls. Recover 1 s per 20 s outside scripts. |

Allow up to 2 ms of externally triggered work without charging the receiving script's share. Charge the triggering mod when applicable. For remote players, leave that share uncharged and defer messages as needed.

**Strikes**

Exhausting a budget aborts the call and normally earns one **strike**. The interrupt raises an error at every later check until control returns to the loader. `pcall` cannot bypass it.

Other players can trigger `spawn`, `damage`, `death`, `pickup`, `pickup_taken`, `zone_enter` and `secret_found`. During a session and for 10 s after the last such event observed in it, abort these handlers at the tick or frame budget. Ordinary errors do not count. A budget overrun earns a strike only if that call itself took 20 ms or hit the hard stop. Apply the same rule when another mod triggers the event offline. Otherwise one mod could stop another.

Three strikes within 10 seconds stop the script for the session. A main chunk overrun stops it immediately. So does a single interval with half a second of actual thread time. The player already saw a freeze and the next one might fall outside the 10-second window.

## Per-tick call limits

| Limit | Scope |
|-|-|
| 2,000 API calls | Per mod per tick. `ui_draw` resets this count too. |
| 16 placement attempts | Per mod per tick, shared by `world.spawn` and `player.give`. |
| 256 live placements | Per mod, with 512 across all mods. A pickup counts until collected. |

- at most 2,000 API calls
- at most 16 calls of `world.spawn` and `player.give` together
- at most 64 calls of `ent:hurt`, `ent:kill` and `ent:push` together
- at most 64 calls of `world.raycast`, each at most 32,768 units long and at most 262,144 units in total
- at most 256 entities from `world.spawn` and `player.give` still in the map, including corpses, and at most 512 from all mods together. A pickup counts until a player has taken it.

`ent:hurt` takes an amount above 0 and at most 1,000,000. One hit can cause another through a `damage` handler. After three such steps in a row, the next handler cannot give orders, even in another tick or mod.

Over a limit, calls fail (`nil`, `false` or no result for void calls). Warn once per limit per tick. The API warning also resets at `ui_draw`.

## Stopping a script

Stopped scripts receive no events, network messages or calls. Their spawned entities behave normally. The last store writes persist and the process stays tainted.

Only the script stops. The mod's campaigns, assets and gameplay data stay in use, and its saves still load, because the mod-set hash does not change. A multiplayer session ends, and the game joins or hosts only with players whose copy has stopped the same scripts.

A mod with `script_required = 1` (see [manifest](manifest.md)) is disabled as a whole instead. Its campaigns leave the menu until the game is restarted.

Report the CPU budget, memory cap (per mod or shared), error rate, damaged file, start-up error or reason the script could not start.

- Show the stop during play. At each map start, report stopped scripts in scope. For one, show "<mod title>: script stopped (<reason>)". For several, show "<count> scripts are stopped, see MODS".
- Show the warning in the main menu, campaign page and mod details.
- Write "<mod id>: script <path> stopped: <reason>" to `mods/loader.log`.

The `lua_State` is closed at the next safe point (outside any Luau call).

## Files

Scripts read only through `require` and `assets.read_text`, which follow the VFS rules and are limited to the mod's own folder. Scripts write only through `store` and `log`.

## Threads

All Luau states run on the game's main thread. No Luau code ever runs on another thread.
