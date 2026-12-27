# Build Nextural from source

Players do not need this. The [releases page](https://github.com/AtmospheresDream/Nextural/releases) has finished downloads.

Everything is built on Linux, also the files for Windows. You need `git`, `make`, gcc and g++, the 32-bit MinGW compilers and [rustup](https://rustup.rs), which fetches the right Rust version by itself. Foehn also needs 32-bit support in gcc and the headers of SDL 2 and OpenGL. On Debian, Ubuntu and their relatives:

```bash
sudo apt install git make gcc g++ gcc-mingw-w64-i686 g++-mingw-w64-i686
sudo apt install gcc-multilib g++-multilib libsdl2-dev libgl-dev zip
```

The Rust parts are built offline, so fetch their few crates once:

```bash
for part in rust/nxmap rust/nextural-mcp; do (cd $part && cargo fetch --locked --config net.offline=false); done
```

## Only the loader

```bash
make -j4 build/win32/loader/wsteam.dll
tools/nx-install install "/path/to/Zortch"
```

The first line also builds the starter, `build/win32/starter/wsteam.dll`. The installer puts both into the game, the loader you built as `nextural/source/nextural.dll`. A loader from source does not update itself. `--dll <path>` names another loader. It refuses a version of the game that the loader does not know. `--force` installs it anyway, and the game then runs without mods. `tools/nx-install status "/path/to/Zortch"` says what is installed.

## The programs for authors and Foehn

```bash
make tools nxmap
make -C foehn
```

`nextural-mcp`, `nextural-check` and `nxmap` are then in `build/tools`, and the installer copies the first two and Foehn into `~/.local/share/nextural`. `foehn/tools/play "/path/to/Zortch"` starts the game in Foehn and builds it first if needed.

## The release archives

```bash
tools/package
```

This builds everything and writes the archives for Windows and Linux and `SHA256SUMS` to `build/release`. The loader and Foehn also go to `build/update`, for the tool that publishes an update. It takes a few minutes the first time. The version number stands in the file `VERSION`. If the campaign archives `build/nextural-1.1.0-beta.4-outposts.zip` and `build/nextural-1.1.0-beta.4-ember.zip` are there, they are added. `tools/pack-outposts` and `tools/pack-ember` make them. `tools/pack-bottomless` makes the archive of Bottomless for its page on nextural.dev, `build/nextural-1.1.0-beta.4-bottomless.zip`. The release archives hold the same folder in `examples/bottomless`, so it is not added to them.

`tools/release_scan` checks the source tree and `tools/release_scan -a build/release` the archives: no files of the game, no paths of your computer, no file that does not belong there. It needs the game, and a folder with the names and file hashes of the game in `NX_LISTS`, which is not part of this repository. Without it the scan fails. No file may have the name of a file of the game. Only the six pictures of a sky below `examples/<mod>/sky/` may, because the game looks for them under these names. Their content is compared all the same.

## Tests

```bash
make -j4 test
make test-loader-wine test-starter-wine test-install-wine
```

The first line needs no Wine and no game. The second runs the Windows tests of the loader and the starter and `install.cmd` in Wine, in a prefix of its own. `foehn/README.md` lists the checks of Foehn. `tools/accept` runs the loader in the real game. It needs a test harness that is not part of this repository.
