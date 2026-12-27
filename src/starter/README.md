# Starter

`starter.c` builds the game's `wsteam.dll`. The first call to any of its five exports selects the DLL that receives all calls. Keep loading out of `DllMain` because a DLL must never load another one there.

1. The starter reads up to two entries from `nextural/current.txt` in order. It checks each candidate's SHA-256 before loading it.
2. With a fallback available, it skips the first version after two starts without reaching the menu or if `nextural/tries.txt` cannot record the attempt.
3. If neither version loads, it tries `wsteam_orig.dll` to run without Nextural. A missing function returns 0.

See [the game folder](../../docs/spec/update.md#2-the-folder-of-the-game).

Updates leave the starter in place. Keep it small and restrict imports to functions that Foehn supports in `kernel32.dll` and `msvcrt.dll`.

Keep `known_by` for installers 1.0.0 to 1.0.2. Players may run them over a newer version.

- Its 1 MiB size keeps `wsteam.dll` above 1,000,000 bytes. Otherwise `install.cmd` mistakes it for the game's DLL and overwrites the real backup.
- It starts with `nextural start-up`, the text `nx-install` looks for.

## Tests

- `make test-starter` checks the size, the text and the imports.
- `make test-starter-wine` starts small stand-ins for the loader in Wine. It tests working, damaged, missing and crashing versions, malformed lines and an unwritable `tries.txt`.
- `tests/starter/cut.sh` stops the exchange of a version before every change on the disk and in the middle of every file (`cut.c` does the exchange with the code of the loader), and starts the real game after each stop. It needs the game and a test harness that is not part of this repository.
