# Vendored Luau

| Field | Value |
|-|-|
| Upstream | https://github.com/luau-lang/luau |
| Tag | `0.749` |
| Commit | `5d0e79e61d11ac01888802afabf2476d4e18a0f4` |
| Folders | `Common`, `Ast`, `Bytecode`, `Compiler`, `VM`, `Config`, `Analysis` |
| Files | `LICENSE.txt`, `lua_LICENSE.txt` |
| Licence | MIT, see `THIRD_PARTY_LICENSES.md` at the repository root |
| Patches | None |

The folders are copied unchanged from the tag. Nothing else from the upstream tree is included: no CodeGen, Require, CLI, tests or build scripts. The mod host only needs to compile source text and run bytecode in the interpreter, so it takes the first five folders and no more.

`Config` and `Analysis` are for Quarry, the map editor. Its code window uses them to find mistakes and to complete names. They are in no part of the loader.

`Bytecode` is included as well. In this release the compiler uses `Luau.Bytecode` (the bytecode builder and its helpers), which upstream split out of `Compiler`. `Bytecode` depends only on `Common`.

## Build

`mk/luau.mk` builds every `src/*.cpp` file of the five folders, matching upstream `Sources.cmake` for the `Luau.Common`, `Luau.Ast`, `Luau.Bytecode`, `Luau.Compiler` and `Luau.VM` targets. `Config` and `Analysis` are not among them. It compiles as C++17 with these defines:

- `LUA_USE_LONGJMP=1`. Luau errors unwind with `longjmp` instead of C++ exceptions, so a C99 host can call the VM, and no C++ exception crosses into the game.
- `LUA_API=extern "C"` and `LUACODE_API=extern "C"`. The public VM and compiler functions get C linkage, so `src/luau/` stays C99.

Native objects use `g++` with ASan and UBSan for the tests. Windows objects use `i686-w64-mingw32-g++` (GCC 13, win32 threads) with `-O2 -msse2 -mfpmath=sse`, and programs link libstdc++ and libgcc statically. The mingw toolchain builds all five folders without changes, `TimeTrace.cpp` included.

`lvmutils.cpp`, `lobject.cpp` and `lstring.cpp` are compiled with `-include src/luau/nx_vm.h`, which sends their calls of `memcmp`, `memcpy` and `strtod` to checked functions of the host. The files of `Ast`, `Bytecode` and `Compiler` are compiled with `-include src/luau/nx_lookup.h`, which counts the comparisons in their hash tables. It relies on the one call of `eq(` in `DenseHash.h`, on `ParseError` and on `CompileError`. See `src/luau/README.md`.

Upstream warnings are silenced with `-w` for vendored files only. Fast flags (`FFlag`, `FInt`) stay at their upstream defaults. The host relies on the parser's default recursion limit of 1000, which the tests show fits a 1 MiB stack under Wine.

Quarry has a build of its own: `editor/luau.rs` compiles all seven folders and `editor/src/code/bridge.cpp` with `g++` or the mingw one, as C++17 with `-O2`. It sets none of the defines above and uses none of the checked functions, because the editor never runs a script. It only reads them.

## Updating

1. Check out the new tag upstream and note its commit.
2. Replace the seven folders and the two licence files.
3. Compare `Sources.cmake` for new source folders that these targets now need.
4. Update the table above and the version line in `THIRD_PARTY_LICENSES.md`.
5. Write `SHA256SUMS` again.
6. Run `make test-luau`, `make test-wine-luau` and `make test-editor`.

A change to a vendored file must not be made in place. If one is ever unavoidable, keep it as a separate `.patch` file in this folder, apply it from `mk/luau.mk`, and explain it here.
