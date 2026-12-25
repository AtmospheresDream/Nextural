# Third-party licences

Nextural ships the following third-party code. Each entry names the folder it lives in, the upstream version and the licence text that applies.

## Luau

- Folder: `third_party/luau/` (Common, Ast, Bytecode, Compiler and VM)
- Upstream: https://github.com/luau-lang/luau, tag `0.749`, commit `5d0e79e61d11ac01888802afabf2476d4e18a0f4`
- Used by: `src/luau/` (the mod script host), linked statically into the loader DLL
- Licence: MIT. Luau is derived from Lua 5.1, so both copyright lines apply. The upstream files are `third_party/luau/LICENSE.txt` and `third_party/luau/lua_LICENSE.txt`.

```
MIT License

Copyright (c) 2019-2026 Roblox Corporation
Copyright (c) 1994–2019 Lua.org, PUC-Rio.

Permission is hereby granted, free of charge, to any person obtaining a copy of
this software and associated documentation files (the "Software"), to deal in
the Software without restriction, including without limitation the rights to
use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies
of the Software, and to permit persons to whom the Software is furnished to do
so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## ed25519-compact

- Folder: `third_party/ed25519-compact/` (the sources are unchanged; `Cargo.toml` leaves out the optional crates that Nextural does not use)
- Upstream: https://github.com/jedisct1/rust-ed25519-compact, version `2.6.0` from crates.io, commit `c0acfdb30b0a5586232b9ed9555498a3b115d48c`, SHA-256 of the package `1454db4f2edb7f0e8fe0c5b375b0c978fc63244cc9f010d160e417eb10139aa8`
- Used by: `rust/src/get/`, which checks the signature of the mod list, linked statically into the loader DLL
- Licence: MIT. The upstream file is `third_party/ed25519-compact/LICENSE`.

```
MIT License

Copyright (c) 2020-2026 Frank Denis

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Rust crates in the modding tools

`nextural-mcp` and `nxmap` link these crates statically. They are fetched by Cargo, not kept in this repository, and no part of the loader uses them. Each is used under the MIT licence, whose permission text is the one quoted above for Luau.

| Crate | Version | Upstream | Copyright line |
|-|-|-|-|
| serde_json | 1.0.157 | https://github.com/serde-rs/json | none given |
| serde_core | 1.0.230 | https://github.com/serde-rs/serde | none given |
| itoa | 1.0.19 | https://github.com/dtolnay/itoa | none given |
| zmij | 1.0.23 | https://github.com/dtolnay/zmij | none given |
| memchr | 2.8.4 | https://github.com/BurntSushi/memchr | Copyright (c) 2015 Andrew Gallant |

`nextural-check` links Luau, so the Luau entry applies to it as well.

## Runtime libraries

- **GCC runtime.** The Windows programs, `nextural-check` and Foehn link parts of libstdc++ and libgcc statically. Both are covered by the GCC Runtime Library Exception, which allows this without changing the licence of Nextural.
- **MinGW-w64.** The Windows programs link its start-up code and import libraries. They are in the public domain or under permissive licences: https://github.com/mingw-w64/mingw-w64/blob/master/COPYING.MinGW-w64-runtime/COPYING.MinGW-w64-runtime.txt
- **Rust standard library 1.98.0.** The loader, `nextural-check`, `nxmap` and `nextural-mcp` link it statically. It is used under the MIT licence, whose permission text is the one quoted above for Luau. Copyright (c) The Rust Project Contributors. https://github.com/rust-lang/rust
- **GNU C Library 2.39.** The Linux programs `nxmap`, `nextural-mcp` and `nextural-check` link it statically, so that they start on any distribution. It is under the GNU Lesser General Public License 2.1 or later: https://www.gnu.org/licenses/old-licenses/lgpl-2.1.html. Its source is at https://ftp.gnu.org/gnu/glibc/ and in the source package `glibc` of Ubuntu 24.04. To use another version of it, build the programs again from the source of this release as [building from source](https://github.com/AtmospheresDream/Nextural/blob/main/docs/building.md) says. Foehn uses the C library of your system.
