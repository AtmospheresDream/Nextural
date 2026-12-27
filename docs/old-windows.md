# Windows Vista and 7

Many players have an old computer. Everything that Nextural and Quarry have for Windows is therefore a 32-bit program for Windows Vista with Service Pack 2 and every Windows after it, 32-bit or 64-bit. This page says how that is done and what to do when a new function of Windows is needed.

## Graphics

Quarry needs OpenGL 2.1 with GLSL 1.20. It tries OpenGL 3.3 first. If the driver says it has 3.3 but draws the window badly, run `quarry.exe --gl21`. If Quarry reports OpenGL 1.1, try the driver from the maker of the graphics card.

When a texture or light map is too large for the card, Quarry draws a smaller copy. If the driver rejects a size such as 257 by 131, Quarry tries 256 by 128. The map you build stays the same.

## What stands in for newer functions

A program does not start when Windows lacks a single function from its import table. The standard library of Rust 1.98 is compiled for Windows 10, so its table names functions that Vista and 7 do not have. `rust/src/vista.rs` defines these functions itself, under the names the linker looks for, so they never get into the table. Each looks for the real function when the program runs. If Windows has it, it is used, and nothing changes on a new Windows. If not, something older does the work:

| Function | Came with | Without it |
| --- | --- | --- |
| `WaitOnAddress`, `WakeByAddressSingle`, `WakeByAddressAll` | Windows 8 | 64 pairs of a lock and a condition variable. All mutexes and channels of Rust wait there |
| `GetSystemTimePreciseAsFileTime` | Windows 8 | `GetSystemTimeAsFileTime` |
| `ProcessPrng` | Windows 8 | `BCryptGenRandom` with the generator of the system, on every Windows, and `RtlGenRandom` if that refuses. It is looked up when it is needed |
| `NtCreateNamedPipeFile`, `NtOpenFile` | older, but whether Vista makes a pipe without a name is not written anywhere | on Vista the pipes to a child program get a name nobody can guess, as in `CreatePipe`, and are opened by it. The same happens when a newer Windows refuses one without a name |
| `FindFirstFileExW` | older, but the short answer (`FindExInfoBasic`) came with Windows 7 | asks again for the long answer. Without this no program finds a file in a folder on Vista |
| `GetConsoleOutputCP` | older | says 0 instead of UTF-8 before Windows 8, because there `WriteFile` counts characters instead of bytes on such a console |
| `GetHostNameW` | Windows 8 | an error. No program of ours asks for the name of the computer |

Rust 1.98 makes the pipes to a child program without a name. Older versions of Rust gave them a unique name, and Microsoft says the same of its own `CreatePipe`, so that way should work on every Windows. Quarry needs such pipes for F9, and `nextural-mcp` for each map.

The file belongs to `nxparse`, which is in the loader and in every program. It needs nothing else: the usual Rust from `rust-toolchain.toml`, no source of the standard library, no longer build.

Rust also has a target for old systems, `i686-win7-windows-gnu`. It is not used here. There is no finished standard library for it, so every build would compile one, with the source of Rust and a switch that stable Rust does not have. And it is for Windows 7: its lock and its way to read a folder are missing in Vista.

SDL 3 looks for every newer function when it runs and has something older for each, so it is built as it is.

## The check

`tools/windows/check PROGRAM...` reads the import table of finished programs and stops at

- a function that `tools/windows/imports.txt` does not name, or names with a Windows after Vista,
- a function that is asked for by number,
- a header that does not say version 6.0, which is Vista,
- an `.exe` whose manifest does not name Vista,
- a `quarry.exe` that may not use more than 2 GB of memory.

`make test` runs it on the loader, the starter and the programs, the build of `quarry.exe` on the editor, and `tools/package` and `tools/pack-quarry` on what they pack.

`imports.txt` has one line for each function: DLL, name, the first Windows that has it, and where that is written.

| Beginning of the source | Where |
| --- | --- |
| `api/` | `https://learn.microsoft.com/windows/win32/api/`, the line "Minimum supported client" |
| `console/` | `https://learn.microsoft.com/windows/console/`, the same line |
| `win32/` | `https://learn.microsoft.com/windows/win32/`, the same line |
| `ddi/` | `https://learn.microsoft.com/windows-hardware/drivers/ddi/`, the same line |
| `mingw-w64/msvcrt.def.in` | `mingw-w64-crt/lib-common/msvcrt.def.in` of [MinGW-w64](https://github.com/mingw-w64/mingw-w64). It says which functions `msvcrt.dll` got after Vista, and these are not among them |
| `reactos/` | the file of that name in [ReactOS](https://github.com/reactos/reactos), for a function that Microsoft does not describe |

Microsoft gives no older version than Windows 2000, and Vista for all of Winsock, so a function can be older than its line says.

`tools/windows/lookups.txt` names the newer functions that a program only looks up when it runs, who does that and what happens without them. The check refuses them in an import table.

## Using a function of Windows

1. Open its page at Microsoft and look at "Minimum supported client". Read the values and flags you pass as well, because many are newer than the function.
2. Vista or older: call it and add its line to `imports.txt`.
3. Newer: look it up with `GetProcAddress`, do something else when it is missing, and add its line to `lookups.txt`.

`LoadLibraryExW` with `LOAD_LIBRARY_SEARCH_SYSTEM32` is one of the traps. On Vista and 7 it needs the update KB2533623. A full path into the system folder works everywhere.

The loader also runs in Foehn, on Linux. Foehn refuses a DLL whose import table names another DLL that it does not have, and then the game starts without mods. `make test-loader-foehn` compares the names.

In Rust, declare functions of `kernel32` and `ntdll` without `#[link(name = "...")]`. The standard library links both anyway. A line of its own puts them in front of `rust/src/vista.rs`, and then the linker takes the newer functions from Windows again, or stops because it has two of each.

## A new version of Rust or SDL

The check finds new imports. It does not find new values, so look at these before you raise the version of Rust: `grep -rn win7 library/std/src` in the source of Rust shows each place where its authors treat old systems in another way. For SDL look for `SDL_LoadFunction` and `GetProcAddress` in the folders named `windows`, and see that each result is compared with `NULL`.

## Header, manifest, version, icon

`LDFLAGS_WIN32` in the `Makefile` writes version 6.0 into the header. `tools/windows/about` makes the rest, one small object for each program: version, description, the icon of Quarry and `tools/windows/about.manifest`. The manifest names Vista, 7, 8, 8.1 and 10, which stands for 11 too. It asks for no administrator. It also turns off a habit of Windows with old programs: without it a file for `Program Files` that may not be written there lands silently in a hidden folder. It says that Quarry draws sharply on screens with a high resolution, and it allows long paths where Windows can do them. `tools/windows/quarry.ico` is the picture `quarry` from `editor/src/paint/icons.txt` in six sizes.

The documents in the downloads for Windows get the line ends of Windows, because Notepad before Windows 10 shows other files as one long line. The files below `examples` and `sdk` stay as they are, so that their sums are the same on every system.

## Tests

```bash
make test-windows
make test-windows-wine
```

The first runs the check and tries it on programs that it has to refuse. The second starts the programs in a Wine that says it is Vista. `tests/oldwin/as_vista.sh` makes copies of them that ask a `kernel32`, `ntdll`, `winhttp` and `ws2_32` of our own (`tests/oldwin/vista.c`). These know no function of `lookups.txt` and refuse the newer values as Vista does, a pipe without a name and a second job for one process among them. Any program can be tried like that:

```bash
tests/oldwin/as_vista.sh FOLDER quarry.exe nextural-check.exe
```

`tests/oldwin/test.sh` does the same for files and for joining by code. It needs `make build/vfs_test build/win32/vfs_test.exe build/online/test_call.exe` first.

The other Wine tests can run with copies in which only the names of `lookups.txt` are changed. `OLD_WINDOWS=win7` in front takes 7 instead of Vista:

```bash
make test-loader-wine WINE=$PWD/tests/windows/old/wine
```

Wine is not Vista. It has the newer functions and accepts newer values, whatever version it names. Nothing here has run on a real Vista or 7 yet.
