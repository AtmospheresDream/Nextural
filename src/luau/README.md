# Luau host: mod scripts in a sandbox

This module runs mod scripts. It implements [docs/spec/sandbox.md](../../docs/spec/sandbox.md) and [docs/spec/luau-api.md](../../docs/spec/luau-api.md), and the shape of the `net` table from [docs/spec/net.md](../../docs/spec/net.md). It owns one Luau state per mod, the sandboxed environment, the CPU and memory limits, event dispatch, `require`, `store`, `log` and entity handles.

It never touches the game directly. Every game operation goes through the function table in `nx_game_api.h`, which the hook-binding lane fills in. The network transport is another lane too: this module only builds the `net` table on top of the function table in `nx_luau_net.h`.

## Files

| File | Contents |
|-|-|
| `nx_luau.h` | Public C interface and the limits from limits.md |
| `nx_game_api.h` | Function table the game side provides |
| `nx_luau_net.h` | Function table the net transport provides, the message schema types, and the calls the transport makes into this module |
| `luau_int.h` | Internal types shared by the files below |
| `host.c` | States, allocator, interrupt, budgets, strikes, disabling, event dispatch and queue, logging, script loading |
| `env.c` | Global allowlist, replaced functions (`tostring`, `print`, `collectgarbage`, `math.random`, the pattern and `string.rep` guards, `string.format`) and the per-mod RNG |
| `api.c` | `world`, `player`, `game`, `ui`, `assets`, `log`, `on`, `require` and entity handles |
| `store.c` | `store` and the snapshot format used for saves |
| `net.c` | The `net` table, schema checks, delivery of incoming messages, and the `zt/sync` binding |

The vendored Luau source is in `third_party/luau/` (see its `VENDOR.md`).

## Building and linking

The build rules are in `mk/luau.mk`.

- `make test-luau` builds Luau and this module with ASan and UBSan and runs `tests/luau/test_luau.c`.
- `make build/win32/luau/luau_test.exe` builds the Windows libraries and test program. `make test-wine-luau` runs it under Wine in a throwaway prefix under `build/luau/`.
- Windows outputs: `build/win32/luau/libnxluau.a` (this module) and `build/win32/luau/libluau.a` (Luau). `mk/luau.mk` exports both as `LUAU_WIN32_LIBS`.

To link the loader DLL, put `$(LUAU_WIN32_LIBS)` before `$(RUST_WIN32_LDLIBS)` (this module calls `nx_vfs_path_normalize` and `nx_vfs_valid_mod_id`, which live in `nxparse`), add `src/common/sha256.c`, and link with `i686-w64-mingw32-g++` and `$(LUAU_WIN32_LDFLAGS)` (`-static-libgcc -static-libstdc++`). The Luau part then needs no runtime DLL. The test program's link checks that no `libstdc++`, `libgcc` or `libwinpthread` DLL is imported.

Luau is built with `LUA_USE_LONGJMP=1` and C linkage for its API, so this module is plain C99 and no C++ exception ever crosses into the game. A Luau error outside a protected call would abort the process, so every entry into a state goes through `lua_cpcall` or `lua_pcall`.

## Use from the loader

```c
nx_luau *h = nx_luau_create(&cfg, mods, nmods);
nx_luau_run_main(h);
nx_luau_tick_begin(h, dt);
nx_luau_dispatch(h, &ev, &amount);
nx_luau_tick_end(h);
nx_luau_destroy(h);
```

1. `nx_luau_create` takes the game table, the optional net table, the session seed and one `nx_luau_mod_config` per mod with a script, in load order. Mods with a bad id or a script path that is not `scripts/...luau` get status `NX_LUAU_NOT_STARTED` and a reason. The tables are copied, so they need not outlive the call.
2. `nx_luau_run_main` runs every main chunk once, after the hooks are installed.
3. Each game tick: `nx_luau_tick_begin(h, dt)` delivers `tick`. The loader then reports changes to the bound controls, delivers pending deaths and carries out accepted orders. Flush pending deaths before `map_end` too. Events that happen during the tick go through `nx_luau_dispatch`. `nx_luau_tick_end` closes the tick window.
4. Each rendered frame, after the game's HUD, dispatch `NX_EV_UI_DRAW`.
5. `nx_luau_dispatch` returns 1 when a `damage` or `pickup` handler cancelled. For `damage`, pass the raw amount in `*amount`. A handler can cancel or return a replacement, clamped to 0 through 1,000,000. If the pointer is null, the host reads `ev.num` and can still return a cancellation. Guests can change or cancel hits on their own player. They can only observe hits they deal to monsters.
6. `nx_luau_spawned` lists what a mod's scripts spawned and what is still alive, so that the loader can take it away before it destroys the host.
7. `nx_luau_set_active` turns a mod's event delivery on or off (campaign-scope mods outside their campaign).
8. Saves: `nx_luau_store_export` and `nx_luau_store_import` move one mod's store as a byte string. The store survives a disabled mod.
9. Menu: `nx_luau_mod_status`, `nx_luau_mod_reason` and `nx_luau_mod_message` give the state and the "<title>: script stopped (<reason>)." text.

Every call must come from the game's main thread.

Event fields per kind (`nx_luau_event`):

| Event | Fields used |
|-|-|
| `map_start`, `net_session_end` | `str` |
| `map_end` | `str` (map), `str2` (reason) |
| `tick`, `secret_found`, `save`, `load` | `num` |
| `spawn` | `ent` |
| `damage` | `ent`, `ent2` (source, may be `{0, 0}`), `str` (kind), and `*amount` |
| `death` | `ent`, `ent2` (killer or `{0, 0}`). Keep the dead entity readable until dispatch returns. |
| `pickup`, `zone_enter` | `ent`, `ent2` |
| `input` | `str` (action), `flag` (down) |
| `net_session_start` | `flag` |
| `net_join`, `net_leave` | `num` (peer id), `str` (name for a join, reason for a departure) |

Event strings are cut at 255 bytes. A null damage kind gives `other`. Other null strings give an empty string.

Set `by` to the index of the mod that caused the event plus one, or 0 for none. A queued event without a cause uses the current mod. The first 2 ms of work that another mod's handler does on a shared world event count against the causing mod's share of time spent in scripts.

## The game function table

Every operation may be `NULL`; the matching script call then returns its failure value. `ctx` is passed back unchanged. Entities are `{index, gen}` pairs: a handle is live while `ent_gen(index)` equals its `gen`, and a generation of 0 means no entity. `read_file` reads only inside the given mod's folder and must refuse files over `max`; the host frees the buffer with `free`. `log_write` appends one finished line to that mod's log file. `script_error` gets the whole text of every error, also of a main script that cannot be read or compiled: the message, then the trace, one line for each step.

The host calls `want(ctx, event)` once when the first handler for that event is registered. Rays need no registration. `raycast` gets the original endpoints and the ID to ignore, or 0 for none. The host limits each mod to 64 rays and 262,144 units per tick, at most 32,768 units per ray. `player_view` returns the previous step's eye and unit direction. `ui_project` uses the same screen units as `ui_text`.

`ent_order` returns whether the game accepted an order. The game checks that the target is alive and has health for a hit or kill. Copy the order before returning. `value[0]` holds the hit amount for `NX_GAME_HURT`. For `NX_GAME_PUSH`, `value` holds the speed in units per second, as in `ent_vel`. `ent_awake` returns success only for monsters and writes the awake flag separately.

Carry the order's `by` and `depth` into the resulting hit. Orders start at depth 0. Inside a damage handler they take the hit's depth plus one. The host refuses orders past depth 3 or over 64 per mod per tick. Guests can only push their own player.

## Design notes

- **Loading.** Source passes `nx_luau_source_ok` first: at most 256 KiB, no NUL byte, and a first byte that is printable, a tab or a line break (every Luau bytecode version byte is below 0x20). A UTF-8 byte order mark is skipped. The source is then compiled with `luau_compile` (optimisation 1, debug 1), and only that output is passed to `luau_load`. Chunk names are `=` plus the mod-relative path, so tracebacks never show a local path.
- **Names with the same hash.** The compiler, its bytecode builder and the string table of the VM keep names and numbers in hash tables whose hash functions are public. A script with 30,000 names made to share one hash took many seconds to compile, and no budget runs at that time. `nx_lookup.h` is compiled into those parts of the compiler through `mk/luau.mk`. It counts every comparison in their tables and, after `NX_LUAU_LOOKUPS` of them, raises an error that the compiler reports like a syntax error. `load_code` applies the same limit while the bytecode is loaded. An ordinary script needs about 14 comparisons for each name it mentions, so a file of the largest size stays far below. `nextural-check` calls the same `nx_luau_compile`.
- **Keyed hash.** Luau's own hash functions for strings, numbers and vectors are public, and 100,000 strings with the same hash made each later join walk through all of them. No interrupt runs between joins in a straight line, and closing the state walks the same lists. `nx_hash` in `host.c` is HalfSipHash-1-3 with a key from `nx_luau_config.hash_key`. It replaces `luaS_hash` in `lstring.cpp` and the hash of number and vector keys in `ltable.cpp`, both through `nx_vm.h` and `mk/luau.mk`. The key is set by the first `nx_luau_create` of the process and never changes, because living states depend on it. The compiler still writes the plain hash into the bytecode as a hint for the table slot. The VM corrects a wrong hint at the first access.
- **Environment.** The base, coroutine, table, string, math, utf8, bit32, buffer and vector libraries are opened; os and debug are not. The globals table is then cut down to the allowlist, the replaced functions are installed, the API is registered, and `luaL_sandbox` makes everything read-only. Each mod runs on a thread prepared with `luaL_sandboxthread`. The compiler is told which built-ins are replaced, so it never inlines the originals.
- **tostring.** Tables, functions, threads, buffers and userdata print their type name. A `__tostring` metamethod still works. `string.format` converts its arguments the same way before formatting, and `print` and `log` use the same conversion.
- **Memory.** The allocator counts live bytes per mod and for all mods together in 64 bits. A refused allocation marks the mod, and from then on the interrupt aborts every call into it, so `pcall` cannot hide it. The state is closed at the next point where no Luau code is running, which brings its memory back to 0. If the cap of all mods is reached, `make_room` closes the mod with the most live bytes inside the allocator call of the one that asks. That is safe because only one mod runs at a time: events raised meanwhile wait in the queue.
- **CPU.** The interrupt reads a monotonic clock and `nx_meter` adds up the intervals between two readings, each counted for at most `NX_LUAU_SLICE_US`. That sum is the script's own running time without the time other programs took. The thread times of the system are not used: they move in steps of 10 to 16 ms, more than a whole tick budget, and Foehn does not offer them. `nx_luau_clock_us` starts with the system clock (`QueryPerformanceCounter` on Windows, `CLOCK_MONOTONIC` elsewhere). One reading of it takes 200 to 300 ns under Wine, more than most steps of a script, so 2,000 allowed calls could use up a tick on the clock alone. After 100 ms the function changes over to the processor's time stamp counter, scaled by the system clock, which takes about 20 ns. It does so only if the processor reports a counter of constant speed, and it scales only with two readings that no other program interrupted. A second sum with a much larger cap per interval is the hard stop. After an overrun the interrupt raises at every check until control returns to the host. Luau's pattern matcher also checks the interrupt, so a slow pattern is stopped by the budget as well as by the size guards.
- **Work inside library functions.** The interrupt runs at loop turns and calls of the script, never inside a function written in C. It does not run either between the built-ins that the compiler inlines, such as `string.sub`, or between two joins of strings, so a script can put thousands of those in a row. Four things cover that. `nx_vm.h` replaces `memcmp` in `lvmutils.cpp` and `strtod` in `lobject.cpp` through `mk/luau.mk`, without a change to the vendored files. `nx_compare` meters long comparisons and answers 0 once the budget is gone, which is harmless because the call is aborted at its next check. `nx_number` refuses strings of 1,024 bytes or more. In `lstring.cpp`, where every new string is hashed and looked up, it replaces `memcmp` and `memcpy` by `nx_same` and `nx_copy`, which meter by length and by number of strings. `nx_alloc` meters every block of 4 KiB or more. It refuses such a block to a script whose call is already being aborted, which ends a row of built-ins, and to one that is 100 ms over its budget. The wrappers in `env.c` call `nx_bulk` before functions that go through a whole table or string. They pass the least time the work can take, which stops hopeless calls before they start, and the most time that may be charged for it. A single call over a table or string of many megabytes can still run past its budget by some tens of milliseconds. It then counts as a strike.
- **Strikes and errors.** A budget overrun is one strike: 3 within 10 seconds disable the mod. Handler errors are logged with a traceback: 50 within 10 seconds disable the mod. Errors in handlers that another player sets off (`net.on`, `sync.on_var`, `net_join`, `net_leave` and whatever a message leads to) are not counted, because that player could end the game for everybody with 50 messages. After 50 of them within 10 seconds they are no longer logged. The same holds for `NX_SHARED_WORLD`, the events that other players can cause in any number (`spawn`, `damage`, `death`, `pickup`, `pickup_taken`, `zone_enter` and `secret_found`) and for `shot`, `reload`, `weapon_change` and `run_finish`, while a session runs and for 10 seconds after it. In that time a call of theirs is also no strike when it was cut because the mod's share of the frame or the tick was used up. It is one when that single call took 20 ms of its own, or 2 seconds of the clock. All other overruns count wherever they happen. Any failure of the main chunk, including a budget overrun or a refused allocation, disables the mod at once.
- **Dispatch.** Handlers run in mod order, then registration order. Events raised while a handler runs (by the game reacting to an API call) are queued, at most 256 per tick or frame, and delivered when the outer dispatch ends. A queued hit keeps the amount at dispatch. Replies cannot change or cancel it.
- **Entities.** A handle is userdata tagged with `{index, gen}` whose metatable is read-only and has `__metatable` set. On a stale handle `id` keeps its value, `alive` reads `false`, other fields read `nil`, methods return `false`, and `tostring` shows `Entity(stale#id)`. Two handles to the same entity compare equal.
- **require.** `zt/...` names return the built-in tables. Other names are normalised by the VFS path rules (with the `scripts/` prefix and `.luau` suffix added by the host), read through `read_file`, compiled and run once per state under the same budget as the caller. Cycles raise an error, and a module that fails is not cached.
- **RNG.** xoshiro128** seeded with SHA-256 of the mod id, a zero byte and the session seed (8 bytes, little-endian). `nx_luau_set_session_seed` reseeds every mod for a new map epoch.
- **store.** Values are nil, booleans, finite numbers, strings and flat tables of those. The snapshot format starts with `NXS1`, then a 32-bit entry count and sorted entries. Import checks the whole input, and on any error it returns 0 and leaves the store empty.
- **log.** Each line gets `[seconds] level: `. Control bytes become `?`, lines are cut at 1 KiB, and the file stops at 256 KiB with one final "log limit reached" line.

Choices where the spec left room, all taken on the safer side:

- `_G` and `_VERSION` are not on the kept list, so they are removed.
- The 2 ms per-tick budget applies to calls between `nx_luau_tick_begin` and `nx_luau_tick_end`. Outside a tick all handlers of a mod share 20 ms. Events that the game sends once (`NX_OWN_BUDGET`: `ui_draw`, map, save and session events) start with a full budget. Events that can come in any number, such as `damage` and `input`, share one budget per frame.
- Network messages are delivered outside the tick. `nx_luau_net_deliver` and `nx_luau_var_changed` add their time to `net_used`, `nx_luau_net_frame` takes 2 ms off it once a frame, and while `nx_luau_net_ready` is 0 the net layer keeps the mod's messages (`script_ready` and `resume` in `src/net/session.c`). While `busy` says that scripts and messages take more than half of the time, `heard` does the same for the messages of all mods together. `nx_luau_net_frame` sets it back to 0 while there is time, so that messages which were no trouble do not make later ones wait for minutes. It must not be `busy` alone: a script of the host that takes just under half of the time then silences the joiners until they time out. The time of the messages is not charged to the scripts either: `nx_meter` puts it into `NX_HEARD` and takes it off `NX_HELD` as time outside the scripts, and the other way round. With one account for both, the messages for one mod filled it and `stop_worst` stopped another one that was only busy. `nx_luau_net_ready` is also 0 while `NX_HEARD` is over 50 ms, which keeps bursts for several mods out of `NX_FROZEN`. It falls with all time that is not spent on messages, so it never makes them wait for the scripts. Before all this, a joiner could make a costly but honest handler run 256 times a second and slow the host down to a few frames. A message can raise events for other mods, for example when its handler spawns something. Their time counts against their own 20 ms, never against the mod that got the message. Players who join and leave, and everything that the loader does in the world for another player (`nx_luau_net_remote`), go to the same `net_used`, so the time that a stranger can cause never earns a mod a strike. The loader switches it on for the co-op messages, for the co-op work of a tick and for the work it does while the window is not in front. What such a message sets off later, inside a tick of the game, cannot be told from the rest, and there the rule for `NX_SHARED_WORLD` helps. Joins and leaves wait for all mods, because each of them hears of them. Other events do not wait: once 40 ms are used up, their handlers are not called. For what the loader does in the world for another player, these are 40 ms of all mods together while `busy` is over half.
- The 2,000 API calls are counted per tick and also reset per `ui_draw` frame, so a paused game can still draw.
- `ui.message` is limited to 4 per second per mod, and `ui.text` to 256 bytes.
- `net` exists for every mod; every call on it raises "net not declared" unless the manifest declares net use. `net.define` works only in the main chunk.
- Every main-chunk failure disables the mod: with "damaged file" if the source cannot be read or compiled, otherwise with "error at start", not only overruns.

## Status

Done and tested natively under ASan and UBSan, and as a Windows program under Wine:

- vendored Luau 0.749, built natively and with mingw (static libstdc++ and libgcc);
- the environment, removed globals, read-only built-ins and the `tostring` rules;
- source-only loading with bytecode and `.luauc` rejection;
- memory caps per mod and for all mods, CPU budgets for the main chunk, handlers and ticks, strikes, the error limit and disabling;
- the pattern and `string.rep` guards, deep recursion and deep nesting in the parser;
- events, the queue and the `damage` and `pickup` chains, `require` with path tricks and cycles;
- `store` with a fuzzed import, `log` caps, entity handles with generations, per-tick limits;
- the `net` table and incoming delivery against a fake transport;
- `zt/sync` vars and `on_var` through the host's sync callbacks, which the loader wires to `src/net/sync.c`.

See the [editor types](../../sdk/nextural.d.luau) and the [engine adapter](../loader/README-engine.md) for the two sides of the API.
