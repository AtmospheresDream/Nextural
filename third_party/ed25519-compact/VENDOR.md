# Vendored ed25519-compact

| Field | Value |
|-|-|
| Upstream | https://github.com/jedisct1/rust-ed25519-compact |
| Version | `2.6.0` from crates.io |
| Commit | `c0acfdb30b0a5586232b9ed9555498a3b115d48c` |
| SHA-256 of the package | `1454db4f2edb7f0e8fe0c5b375b0c978fc63244cc9f010d160e417eb10139aa8` |
| Files | `src`, `LICENSE` |
| Licence | MIT, see `THIRD_PARTY_LICENSES.md` at the repository root |
| Patches | None in the sources |

`src` and `LICENSE` are copied unchanged from the package. `Cargo.toml` is written for Nextural: it leaves out the optional crates and switches every feature off. **Get mods** only checks signatures with it. Online play also makes a key pair for each session, from 32 bytes that the system's random numbers fill (`nx_net_random`), signs with it, and works out a shared secret with the feature `x25519`, which `rust/Cargo.toml` switches on. So nothing here needs random numbers of its own. `src/pem.rs` is not compiled. The private keys in it are the test data of upstream.

## Updating

1. Take the new package from crates.io and compare its SHA-256 with the one crates.io names.
2. Replace `src` and `LICENSE`, and compare the features in `Cargo.toml` with upstream's.
3. Update the table above and the entry in `THIRD_PARTY_LICENSES.md`.
4. Write `SHA256SUMS` again: `sha256sum Cargo.toml LICENSE src/*.rs > SHA256SUMS` in this folder.
5. Run `make test` and `make win32`.
