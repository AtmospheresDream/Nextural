# Starter

`starter.c` becomes the `wsteam.dll` in the game's folder. The game loads it by that name and calls its five functions. At the first call it reads `nextural/current.txt`, picks a version of the loader, checks its SHA-256, loads it and hands every call to it. If no version can be used, it hands the calls to the game's own `wsteam_orig.dll`, and the game runs without Nextural. The rules and the files are in [update.md](../../docs/spec/update.md), section 2.

An update never touches this file, so it has to stay small and right. It calls nothing but `kernel32.dll` and `msvcrt.dll`, and only functions that Foehn has too. It does its work at the first call and not in `DllMain`, because a DLL must not load another one there.

Two things are in it only for the installers of 1.0.0 to 1.0.2, which may be run over a newer Nextural. `known_by` makes it larger than 1,000,000 bytes, because `install.cmd` takes a smaller `wsteam.dll` for the one of the game and would save it over the real one. The text `nextural start-up` at its start is what `nx-install` looks for.

## Tests

- `make test-starter` checks the size, the text and the imports.
- `make test-starter-wine` starts small stand-ins for the loader in Wine: a good version, a damaged, missing and crashing one, wrong lines, and `tries.txt` that cannot be written.
- `tests/starter/cut.sh` stops the exchange of a version before every change on the disk and in the middle of every file (`cut.c` does the exchange with the code of the loader), and starts the real game after each stop. It needs the game and a test harness that is not part of this repository.
