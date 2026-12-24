# Loader and feature modules

This module is the part of Nextural that the game loads. It builds `wsteam.dll`, a proxy for the game's Steam wrapper, and holds the start-up sequence from [overview.md](../../docs/spec/overview.md), the build check, the x86-32 detour engine and the module interface that every feature plugs into. The achievement rules come from [achievements.md](../../docs/spec/achievements.md).

The loader builds for i686-w64-mingw32 with C99 and an x86 call thunk. The DLL statically links the feature lanes, nxparse and Luau. Its five exports use the original wrapper ABI.

## Files

| File | Contents |
|-|-|
| `nx_modules.h` | Public module interface, included by the feature modules |
| `nx_addr.h` | Address table types, the build check and the core-hook rule |
| `nx_loader.h` | Internal API: decisions, proxy rules, detours, thunks |
| `decide.c` | Portable logic: mode decisions, `-nomods` parsing, taint rules, name sanitising, bind and call checks, game string layout |
| `addr.c` | Table lookup by executable hash, check-hash verification, core and menu rules |
| `detour.c` | Detour engine, executable code pool, notify, no-op and custom-convention thunks, memory hashing |
| `call32.S` | `nx_call_raw`: one call thunk for cdecl, stdcall, thiscall and fastcall; `nx_call_str28_raw` for the game-string convention |
| `startup.c` | Start-up steps, `mods/loader.log`, `mods/startup.lock`, frame dispatch, the state lock, `nx_game_call`, game buffers and game strings |
| `proxy.c` | The five `wsteam.dll` exports and the load of `wsteam_orig.dll` |
| `wsteam.def` | Export list, undecorated cdecl names |
| `mod_mods.c`, `mod_vfs.c`, `mod_filter.c` | Mod discovery, ordered file lookup and content validation |
| `mod_textures.c` | Replaces textures the game loaded before the loader started |
| `mod_campaign.c`, `mod_files.c`, `mod_saves.c` | Episode registration, save redirection, metadata and store snapshots |
| `mod_gamedata.c` | Verified schema, conflict reporting and per-map overrides |
| `mod_menu.c`, `menu_model.c` | Game menu drawing, persistent selections and restart state |
| `mod_luau.c`, `game_api.c` | Script lifecycle, engine event sink, game calls and images |
| `mod_net.c`, `mod_replica.c` | Host and join sessions, schema registration, messages and entity replication |
| `mod_coop.c` | Co-op layer: other players, shared monsters, switches, keys, lifts and level ends (docs/spec/net.md) |
| `mod_testrun.c` | Plays the map named in `mods/test_run.txt`, saves screenshots and closes the game (layout-and-load-order.md "Test runs") |
| `mod_steps.c` | Moves the player through the steps in `mods/test_steps.txt` and writes what came of each. Keeps the real mouse, keyboard and gamepads out of a test run |

`decide.c` and `addr.c` also build natively and are unit tested there. The generated tables come from `tools/tbl2c.c`.

## Proxy

The game loads `wsteam.dll` from its own folder. Nextural's `wsteam.dll` loads the real one, renamed `wsteam_orig.dll`, with `LoadLibraryExW` and a full path built from its own module path (`GetModuleFileNameW` on its own handle), so the search order is never used. The load is lazy and logged once. If `wsteam_orig.dll` is missing, every export returns 0 and the game runs without Steam.

| Export | Behaviour |
|-|-|
| `steamStart` | Runs the start-up sequence, then forwards |
| `steamStop` | Calls every module's shutdown in reverse order, then forwards |
| `steamAch`, `steamDelAch` | Forwarded when the session is not tainted. When tainted, returns 0 and logs `blocked <export> <name>` |
| `steamResetAll` | Same as above, without a name |

Taint is set during `steamStart` before the original is forwarded, and only when the mode becomes modded. The logged name is sanitised: at most 64 bytes, printable ASCII only, everything else replaced by `?`, and a NULL pointer logs `(null)`. A hostile pointer is not followed beyond those 64 bytes.

## Address tables

`tools/tbl2c` compiles `addr/*.tbl` into C at build time; there is no table parser in the DLL. The release DLL gets every `.tbl` except `test.tbl`, checked against `addr/PROVENANCE.md`; the test DLL gets the four synthetic tables in `tests/loader/`, checked against `tests/loader/test-provenance.md`. `tbl2c` fails the build on any syntax error, unknown key, duplicate id, duplicate executable hash, or an entry with no provenance row.

File rules: ASCII only, at most 4 MiB, lines at most 1024 bytes, at most 4096 entries, `#` starts a comment line, a UTF-8 BOM and CRLF line ends are accepted. `format = 1`, `build = <n>` and `exe_sha256 = <64 hex>` must each appear once. Ids are `[a-z][a-z0-9_.]*`, contain a dot and are at most 63 bytes.

```
hook  = <id> detour|call <addr> <conv> <arg bytes> <steal> <check len> <sha256>
field = <id> <offset> <type>
data  = <id> <addr> <type> r|rw <check addr> <check len> <sha256>
gd    = <id> <addr> <type> <min> <max> <check addr> <check len> <sha256>
```

Choices made where the spec left room:

- `conv` is `cdecl`, `stdcall`, `thiscall`, `fastcall` or `custom:<text>` (1 to 64 bytes of letters, digits and `_.,=+:-`).
- `arg bytes` is the total size of the parameters including those passed in registers (the MSVC `@N` meaning), at most 256. So a thiscall with one stack argument has 8, a fastcall with two register arguments and one stack argument has 12.
- `steal` is 5 to 32 for a detour and must be covered by the checked bytes (`check addr` is the hook address for hooks). For a call entry it is `-` or `0`.
- `check len` is 1 to 4096. The check hash is the SHA-256 of that many bytes at the check address, read from the running process.
- `data` and `gd` entries carry their own check address, because the bytes at a data address change at run time. The check address normally points at code that reads the variable.
- `field` entries are struct offsets up to `0xfffff` with no check; they are always marked verified.
- Types: `i32`, `u32`, `f32`, `f64`, `ptr`, `vec3f`, `cstr<N>` and `gstr<N>` with N from 1 to 4096. `gstr<N>` is the game's own string object; the loader reads it only through `nx_gstr_read` (see "Game strings").

## Build check

At start-up the loader hashes the running executable (the file named by `GetModuleFileNameW(NULL)`) and picks the table with that exact hash. No match means an unknown build and vanilla mode. With a match, every entry is verified: the check range must lie in committed readable memory (`VirtualQuery`, 64-bit bounds arithmetic) and its hash must match. Each entry keeps its own verified or missing state, logged as `entry <id> verified` or `entry <id> MISSING (check failed)`. A module that binds a missing entry logs `hook <id> missing, not installed` and carries on without it.

Modded mode needs verified and installed file, save and map hooks plus both game allocator calls. Build 17658549 uses `fs.open_read`. Menu support requires `menu.frame`, `menu.button`, `menu.open` and `menu.page`. Missing menu support selects vanilla. Missing core support selects menu-only and sets the unsupported-build notice.

## Modes and the start-up sequence

| Mode | When | Detours |
|-|-|-|
| vanilla | `-nomods`, unknown build, menu support missing, or a loader error | none |
| menu-only | safe mode, core entries missing, no enabled mods, or the lock could not be written | `menu.*` only |
| modded | everything else | all |

### Startup and data flow

1. `steamStart` opens the loader log, checks `-nomods`, and selects and verifies the executable's address table. An unknown executable runs vanilla.
2. Discovery reads manifests, `active.txt` and `loadorder.txt`. A previous startup lock selects safe mode. Safe mode presents the mod list and keeps vanilla saves and achievements. An empty mod directory leaves the game menu untouched.
3. With enabled mods, startup creates the crash lock and installs the required file, map and save hooks. An installation failure restores earlier patches and falls back to menu-only. Successful activation sets process-lifetime taint before forwarding any Steam calls.
4. VFS indexes files in load order and hashes the effective set. The filter checks indexed assets. Campaign registration prepares the generated episode script. The save layer pins directories while redirecting opens under the game directory. Gameplay data captures verified defaults and publishes `schema.txt`.
5. Startup installs the frame, menu, engine, campaign and achievement detours before running mod code. Luau gets one slot per enabled mod and runs each main chunk with its own budget. The host records failures against the individual mod. A stopped script leaves its mod enabled unless the manifest says `script_required = 1`. When a whole mod fails, the registry regenerates `nxep.script` from the surviving mods. The post-call episode hook passes this virtual filename to the game. Conflict reporting uses the original existence probe once the game has loaded its archives.
6. The network adapter registers surviving mods and their schemas in load order. Only a player action starts a session. The host screen accepts a local bind address and a separate address to advertise. Join accepts a code or its three components. The transport owns Steam authentication, bans, UDP and packet validation.
7. Each map load resets engine handles, selects the campaign and save context, activates scoped scripts, and restores and applies gameplay values before entities spawn. Map completion delivers `map_start`. When the map comes from a slot, the script stores are restored right before that, and `load` follows once the game reports success. Save metadata and snapshots are published beside the redirected slot.
8. The first presented main menu releases the startup lock. If its hook is unavailable, startup falls back to the first simulation tick or to startup completion when neither callback is available. Shutdown closes the session, saves live stores, detaches the engine sink and tears down the modules in reverse order.

The game loads `wsteam.dll` only after it has read its sprite sheets, fonts, shared textures and most sounds, so the file hooks never see those reads. On the first menu frame `mod_textures.c` takes each mod PNG that shadows an archive file, uploads the archive's version through the game's own decoder, finds the loaded textures with the same size and pixel hash, and writes the mod's pixels into them. It handles at most 512 images of up to 8192 pixels a side. Two archive files with identical pixels cannot be told apart, so both change. `ui.texture_from_png` returns a GL texture name in build 17658549, not a slot for `ui.bind_texture`. The refresh binds GL names directly and then resets the game's bind cache by binding an out-of-range slot. `ui.image` draws the same way and deletes its textures at every map load.

`mod_early.c` then loads the other early files again. For a mod's WAV that shadows one in `data3/sound` or `data3/sound_glob`, it looks up the library slot, stops the sound sources once and calls the game's own WAV loader. For `outx`, `tfont` and `lcdfont` in `data/font`, it calls the game's font loader on the same tables. Both loaders read through `fs.open_read`, so they get the mod's checked bytes. The content check holds an `xfnt` file to the shape of the game's own fonts because the font table has 256 entries. Sprite sheets (`xms`) cannot be loaded again: every load adds records to a table of fixed size, and the call is not described well enough. `conflicts.log` names `_game` first for them and `loader.log` says so. The same happens to a sound or font whose second read fails: its index entry is marked `NX_FILE_UNUSED` and the conflict list is written again. A sound slot without an OpenAL buffer means that the game runs without a sound device.

The menu model writes requested changes to disk immediately. The running VFS, Lua states and transport slot numbering retain their startup order. A script that fails at run time is stopped on its own. The mod's assets, maps and gameplay data stay in use, the MODS page and `loader.log` name the script, and a session with the old set ends. Only a mod with `script_required = 1` is removed from later lookups and from the mod-set hash.

The log is capped at 1 MiB (then one `log full` line), each line at 1 KiB, and control bytes in logged text become `?`.

## Module interface

`nx_modules.h` declares one `nx_module` per feature: `nx_mod_mods`, `nx_mod_vfs`, `nx_mod_filter`, `nx_mod_campaign`, `nx_mod_gamedata`, `nx_mod_menu`, `nx_mod_luau`, `nx_mod_net`. The release links each descriptor from its module. The test proxy substitutes fixture descriptors for controlled startup failures.

| Entry point | Called |
|-|-|
| `int init(nx_ctx *ctx)` | Once at start-up, in the order of the steps above; non-zero turns the feature off |
| `void frame(nx_ctx *ctx, int in_map)` | Every menu frame (`in_map` 0) and map frame (`in_map` 1), while the feature is on |
| `void shutdown(nx_ctx *ctx)` | From `steamStop`, in reverse order, for features still on |
| `binds[]` | Detours the module wants: `{id, conv, custom, handler, &orig}` |

The helpers synchronize access to loader state. Calls into the game also require the target routine’s documented thread.

| Helper | Does |
|-|-|
| `nx_log(fmt, ...)` | Writes one line to `mods/loader.log` |
| `nx_hook_ok(id)` | Whether an entry verified |
| `nx_addr_of(id)` | The entry's address, or 0 when missing |
| `nx_game_call(id, args, n, &ret)` | Calls a `call` entry; refused in vanilla mode, for unverified entries, custom conventions and a wrong argument count |
| `nx_game_buffer(data, len)` | A copy of `data` in a `crt.malloc` buffer of `len + 1` bytes with a 0 at `[len]`, for buffers the game will free (`fs.open_read`) |
| `nx_main_thread()` | 1 on the thread that called `steamStart` |
| `nx_read_lock()`, `nx_read_unlock()` | The loader's state lock, shared and re-entrant |
| `nx_gstr_read`, `nx_gstr_make`, `nx_gstr_free` | Game strings, below |
| `nx_str28_call(orig, size_out, str)` | Calls the original of a game-string detour |

`nx_ctx` carries the mode, taint, safe-mode and unsupported flags, the notice text, the enabled-mod count, the build number, and the game and mods folders (wide strings ending in a backslash).

A bind's `conv` must match the table, so a handler written for the wrong convention is refused rather than corrupting the stack. The bind's `orig` pointer is set to the trampoline before the jump is written, so a handler that runs at once on another thread never sees it empty. Two extra conventions work for any entry:

- `NX_CONV_NOTIFY`: the handler is `void handler(nx_regs *r)`, called before the original runs with every register saved and restored. `nx_stack(r)` points at the return address, so `nx_stack(r)[1]` is the first stack argument. The original always runs.
- `NX_CONV_NOOP`: the function returns 0 without running, popping the right number of bytes for its convention. The loader uses it for `ach.unlock` and `ach.reset_all`.

A `custom:` entry is bound only when the bind names the identical custom string and the loader has a hand-written thunk for it; anything else is refused. The one thunk so far is `NX_CUSTOM_STR28` (`ecx=size_out,stack=str28,pop=28`, used by `fs.open_read` in build 17658549): the size out-pointer in `ECX`, one 28-byte game string by value on the stack, the callee pops 28 bytes and destroys the string. The handler is plain C, `uint32_t handler(uint32_t *size_out, void *str)`, where `str` points at the string in the caller's argument area. It must do exactly one of:

- forward: `return nx_str28_call(orig, size_out, str);` the original destroys the string, so the handler must not touch it afterwards;
- serve: `nx_gstr_free(str)`, then return a buffer from `nx_game_buffer` and store its length (without the trailing 0) through `size_out`. Returning 0 makes the game fall back to the loose file.

In menu-only mode only `menu.*` binds are installed.

### Threads

The thread that calls `steamStart` owns the registry, Lua states, engine callbacks, rendering and network session. Build 17658549 calls `frame.menu_tick` once per rendered frame in menus and during play. `frame.tick` marks a 1/60-second simulation step. Network I/O polls from the rendered frame with a simulation-tick fallback. Host entity sampling and client replica writes take place on simulation ticks.

Screenshot workers also call `save.path`. The talk-script worker calls `fs.exists`, `fs.open_read` and the game's `ui.message`. File handlers use the shared state lock around lookups. Map transitions publish the save context and active layer under the write lock. Workers never enter Luau. The engine adapter owns the messaging call and queues worker requests for the main thread. Logging has a separate lock.

`fs.exists` takes one 28-byte game string by value. The C wrapper returns an unsigned byte in AL and the caller removes the argument. A positive mod hit destroys the string once. Forwarding transfers that responsibility to the trampoline. `fs.open_read` uses the distinct callee-pop thunk and copies each served buffer into game-owned memory with a trailing zero.

### Game strings

`gstr<N>` entries and the string argument of `NX_CUSTOM_STR28` use the game's 28-byte string object: 16 bytes of inline text at +4 while the capacity at +24 is 15, otherwise a heap pointer at +4; the length at +20. `nx_gstr_view` in `decide.c` is the one parser of that layout: capacity at least 15, length at most capacity, a non-zero heap pointer whose `length + 1` bytes fit the address space. `nx_gstr_read(str, out, cap)` checks that the object and the heap text are readable memory, copies the text with a trailing 0, and returns the length or -1 (also when `out` is too small); embedded 0 bytes are kept, so use the returned length. `nx_gstr_make(str, s, len)` builds one: inline up to 15 bytes, otherwise a `crt.malloc` buffer of `len + 1` with capacity `len`, as the game's own code does. `nx_gstr_free(str)` frees a heap buffer with `crt.free` and leaves an empty inline string; a malformed object is left unfreed rather than passing a bad pointer to the game's heap.

Feature modules that write typed thiscall or fastcall handlers in C need `#pragma GCC diagnostic ignored "-Wattributes"`: under `-Wpedantic` GCC warns about `__thiscall` in C but still applies it.

## Detour engine

- The patch is `JMP rel32` followed by `INT3` filler up to the table's steal length. Instruction lengths are never decoded: the table author picks a steal length that ends on an instruction boundary, contains no relative branch, and is covered by the check hash.
- The trampoline copies the stolen bytes and jumps back to the address after them. It lives in a code pool of 64 KiB `VirtualAlloc` regions (at most 16) that stay `PAGE_EXECUTE_READ`; each write opens a temporary `PAGE_EXECUTE_READWRITE` window, restores the old protection and calls `FlushInstructionCache`.
- Patching the target writes the tail first and the first byte last, under the same protection window and flush.
- Install refuses a target that is not executable and a range that overlaps an installed detour.
- Remove restores the saved bytes only if the current bytes are still the patch; if something else changed them, removal is refused and logged. Trampolines are not freed, so a thread still inside one stays safe.
- Install and remove run only on the main thread during start-up, before the game starts its worker threads. A 5-byte patch is not written atomically, so patching while another thread runs the same bytes is not supported.

`nx_call_raw(fn, nreg, args, n)` pushes stack arguments right to left, loads `ecx` (thiscall, fastcall) and `edx` (fastcall) from the first slots, calls, restores `esp` from `ebp`, and returns `edx:eax`. Limits: 32-bit argument slots only, no floating-point return value, and `edx` is undefined for a 32-bit return.

`nx_call_str28_raw(fn, size_out, str)` copies the 28-byte string onto the stack, loads `ECX`, calls, and returns `edx:eax` where `edx` is the number of stack bytes the callee failed to pop (0 when the convention matched). `nx_str28_call` logs any non-zero value.

## Verification

- `make test-loader` checks native table verification and mode decisions, then runs the production module adapters against a temporary mod directory and a fake engine. Fixtures cover filtering, hostile inputs, episode generation, scope and save routing, metadata mismatch, store snapshots, gameplay overrides, the engine event sink, menu changes and restart persistence. The native host and join fixture exchanges real protocol messages over in-memory datagrams.
- `make test-loader-wine` runs the i686 proxy against synthetic victim functions and the original-wrapper recorder, followed by the feature fixture with the Win32 filesystem backend. It also exercises forwarded and served 28-byte string calls.
- `make win32` builds the release proxy, Wine fixtures and lane targets. `mk/loader.mk` consumes lane make variables and the Rust link flags. The engine lane's `nx_engine.h` is the boundary for installing binds, filling the game API and forwarding events.
- Gameplay overrides require a verified `gd` row in the compiled table. Build 17658549 has no damage/death detour or input-action hook. Script calls requiring a missing engine function use the Luau failure path. Menu positioning, episode start, HUD drawing, save/load and multiplayer replication still need a real-game check.
