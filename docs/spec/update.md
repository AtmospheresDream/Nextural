# Updates: how Nextural and the mods stay new

Nextural asks nextural.dev for the signed list, loads what is newer in the background, and uses it from the next start on. It never swaps a file that is in use. In doubt the old version runs, and if there is none, the game runs without Nextural. List, signature and connection are those of [get-mods.md](get-mods.md).

## 1. The list

After the top lines, at most once: a section with the version in its header.

```
[nextural 1.1.1]
loader = 1843200 <64 hex digits>
foehn = 412000 <64 hex digits>
```

| Rule | Reason |
|-|-|
| The header has two words | A reader without this part skips `[nextural 1.1.1]`, but refuses the whole list for `[nextural]`. That was tried, and the Worker that is online is such a reader. It needs no new deploy |
| One version for both files, both are required | Two people who update get the same version |
| Size and SHA-256 of the archive, at most 16 MiB, unpacked at most 32 MiB. Served as `/files/<sha256>.zip` | The Worker, the fetch code and the helper of Foehn stay as they are |
| `loader` is for Windows, Proton and Foehn alike, `foehn` only for Foehn | The loader is one file everywhere |

`check_program` in `rust/src/get/archive.rs` reads these archives with the strict ZIP code of the mods, but takes exactly one name: `nextural/nextural.dll` (starts with `MZ`) or `nextural/foehn` (starts with `\x7fELF`). `check_archive` for mods goes on refusing every program. A publishing tool from before this part drops the section when it signs again, so only the new one may be used after the first release.

## 2. The folder of the game

| File | Written by | Holds |
|-|-|-|
| `wsteam.dll` | installer | the starter. Never changed by an update |
| `wsteam_orig.dll` | installer | the game's own |
| `nextural/<name>/nextural.dll` | installer, loader | a loader. `<name>` is its version, or `source` for one that was built from source. 1 to 32 of `0-9 A-Z a-z . -`, the first a letter or digit |
| `nextural/current.txt` | installer, loader | one or two lines `<name> <sha256 of nextural.dll>`: the one to use, and the one to fall back to |
| `nextural/tries.txt` | starter, loader | `<name> 1`, `<name> 2` or `<name> ok` |
| `nextural/update.txt` | loader | `choice = itself`, `tell` or `no`, `asked` (Unix seconds), `out` (newest version seen), `ran` (last version that reached the main menu) |
| `nextural/starter.log` | starter | only when it did not take the first line: why |
| `nextural/for-foehn/list`, `foehn.zip` | loader in Foehn | mere data for section 6 |

`nextural/` may already hold `nextural-mcp.exe` and other tools of 1.0.x. They stay. **The starter** (`src/starter/starter.c`, plain C, imports only kernel32 and msvcrt) has the five exports of `wsteam.def`. It does its work at the first call of any of them, never in `DllMain`. It is larger than 1,000,000 bytes, because `install.cmd` of 1.0.x tells by the size, and holds the text `nextural start-up`, because `nx-install` of 1.0.x looks for that. It knows no version number.

1. Read `current.txt` beside itself. Reading stops at the first line that is not exactly right.
2. Skip the first line if there is a second one and `tries.txt` says `<first> 2`.
3. For each line left: read `nextural.dll` and compare its SHA-256. Missing, held, wrong: next line.
4. If `tries.txt` does not say `<name> ok` and this is the first line: write `<name> 1`, or `2` if it said `1`, with flush. If that cannot be written and there is a second line: take the second line.
5. `LoadLibraryExW` with the full path, then all five exports. If one is missing: next line.
6. No line left: load `wsteam_orig.dll` and pass every call on. The game then runs without Nextural.

**The loader** finds `wsteam_orig.dll` beside the program of the game, no longer beside itself. It may still lie in the place of `wsteam.dll`, as in tests, and then updates only mods. It counts as installed if its own path is `nextural/<NX_VERSION>/nextural.dll`. **The main menu was reached** when `nx_menu_presented` runs for the first time, or when `nx_startup` ends in vanilla mode, because from there on Nextural does nothing. Then `nx_update_works` turns `tries.txt` into `<name> ok`, if it names this version, and only then `nx_update_read` is asked. Its `next` is the first line of `current.txt`, its `failed` the name in `tries.txt` that still says `2`. A version that is `ok` is never given up again, because after that a crash comes from a mod or the game.

**With `startup.lock`:** a crash at the first start leaves the lock, so the second start is in safe mode. If a mod was to blame, the second start reaches the menu and the version is `ok`. If the version itself is broken, the third start takes the old one. Both notes stay separate.

**Putting in a version** (`nx_update_put`), each file with flush, each rename with write-through:

1. `nextural/` must be a real folder. The line of the running version must be in `current.txt`. Room for the file and 16 MiB more.
2. Write `nextural/new-<n>/nextural.dll` and rename the folder to `nextural/<version>`. A folder there that has the right file is kept, another one is moved to `new-<m>` first.
3. Write `nextural/new-<n>.txt` with the new version and the running one, rename it to `current.txt`.
4. Delete `tries.txt` if it names the new version, then `new-*` and every folder with a plain version as its name that is not in `current.txt`. What cannot be deleted stays until the next time.

A cut before the rename in step 3 leaves the old choice, a cut after it the new one, and both lines always name whole files.

## 3. When something is in the way

| Case | What happens |
|-|-|
| Two games from one folder | Both may put in the same version: folders have names of their own, the last rename wins with the same content. A DLL in use cannot be deleted on Windows, so it stays. Two quick starts can use up both tries, then the first menu writes `ok` again |
| Read-only folder | `asked` is written before the server is asked. If that fails, nothing is asked by itself |
| Full disk | Nothing before the rename in step 3 is used. The page says what is missing |
| Virus scanner holds or removes a loader | The other line, else the game without Nextural. The next start tries again, and no try is counted |
| "Verify files" in Steam | Puts back the game's own `wsteam.dll`, as with 1.0.x. The installer repairs it |
| Installer 1.0.0 to 1.0.2 over 1.1 | Takes the starter for Nextural, replaces it with its loader and keeps `wsteam_orig.dll`. `nextural/` lies there unused |
| Uninstaller 1.0.0 to 1.0.2 over 1.1 | Puts back the game's own file. `nextural/<version>` stays as dead weight, and the uninstaller of 1.1 removes it |
| Installer 1.1 | Order: `nextural/<version>/nextural.dll`, `current.txt` with one line, then `wsteam.dll` as before. It leaves `tries.txt` and `update.txt` alone. This is also the way back to an older version |
| Uninstaller 1.1 | Game's own file back, then every `nextural/*/nextural.dll` with its folder, `foehn`, `new-*`, and the text files. `nextural/` itself only if it is empty |

A single line in `current.txt` is started however often it failed: there is nothing to go back to, and safe mode does the rest. The starter, `tools/play` and `nextural-update` are only changed by an installer. A new loader must run in the Foehn of the version before.

## 4. The job

All of it is one more kind of work on the thread of `src/get/job.c`, from the list to the last mod, so that it also works without frames. It starts at `nx_update_reached(quiet)`, never earlier, and only if `asked` is an hour old or lies in the future.

- `itself`: the list, then Foehn, then the loader, then the mods, one after the other. Foehn goes first, so that the new loader finds its Foehn at the same start.
- `tell`: the list and a look at the mods. `out` is kept, so the line in the menu is there in the next hour too. `no` or no choice yet: nothing.
- `nx_update_now` does the whole of `itself` at once, for every choice and without the hour.
- Nextural itself: only if the list has a higher version than `NX_VERSION`, the loader counts as installed, and the version is not the one in `failed`. `nx_update_now` tries that one again.
- Foehn: only in Foehn (`FoehnVersion` in kernel32), if its version is lower than the list's and `nx_update_handed` says no: `for-foehn` does not hold this very list and this archive.
- A mod: only if it is `NX_GET_UPDATE`, fits this Nextural, `saves_lost` is 0, and everything it `requires` is there in the right version. So changed mods, links, newer ones and mods that would lose saves are left alone. Loaded mods wait in `modsget/ready` as today. Get mods goes on asking for the rest.
- A list after `until`, a lower serial or a wrong clock: nothing. A failure at the start is written to the log and shown on the page Updates only.
- Nothing at all with `-nomods`, in a test run, without a key, and in a version with a word behind it, such as `1.1.0-beta.2`. Then `nx_update_there` is 0 and the page is missing. In vanilla mode because of an unknown game build only Nextural itself is updated, because then an update is needed most.
- `nx_update_end` stops it like `nx_job_end`: stop sign, two seconds.

## 5. What the player sees

New pages `ASK` and `UPDATES` in `mod_menu.c`, drawn by `src/get/update.inc`. The texts go to `content/game.json` of the site under `updates`, at most 45 characters a line.

| Where | What |
|-|-|
| `ASK`, over the first main menu while the choice is missing, not in safe mode | "Keep Nextural and your mods up to date?" with **By itself**, **Only tell me**, **No**. Beside them: "New versions load while you play\nand run from the next start on." / "The main menu says when\nsomething is out." / "The game asks nobody." Below: "The game asks nextural.dev for the list, at\nmost once an hour. Change it under\nMODS, Updates." No **Back** |
| Button **Updates** on `LIST`, 350 8 114. If "Not loaded" is there too: 156, that one at 276 and 208 wide, Get mods at 490 and 130 wide, and the title without the version | Opens `UPDATES`. No other button moves, because test scripts click on them |
| `UPDATES` | "You have Nextural 1.1.0.", the three choices with `[on]` before the chosen one, one state, and **Update** if something is out, otherwise **Look now** |
| States | "Looking for new versions ..." / "Nextural 1.1.1 is out." / "Nextural 1.1.1\n1.2 MB of 1.8 MB downloaded" / "Nextural 1.1.1 is ready.\nStart the game again to use it." / "New versions of 2 mods are out." / "2 mods are ready.\nStart the game again to use them." / "Get mods has 2 updates that ask first." below, if an update would lose saves / "You have the newest versions." / "Nextural 1.1.1 did not start twice.\nYour old version runs." / "This Nextural was not installed in the\nnew way. Only mods are updated." Failures as in `get_failure` |
| Line in the main menu, after all present ones | "Nextural 1.1.1 is new. See Changes on nextural.dev." once, if `ran` names another version / "Nextural 1.1.1 is out, see MODS, Updates." / "... is ready. Start the game again to use it." / "... did not start twice, so 1.1.0 runs." |
| Multiplayer, after a refusal `version` or `mods` on either side, or other floors | Button **Update**: opens `UPDATES` and calls `nx_update_now`. If nothing newer is there: "You have the newest versions. Your friend\nmay have to update." |

There is no button that opens a browser, because Foehn may not start programs. If the choice cannot be written, the page says "Could not write nextural/update.txt." and it counts as No until the game ends.

## 6. Foehn

The game loads the list and `foehn.zip` as data and lays them into `nextural/for-foehn/`. Before the next start `tools/play` calls `bin/nextural-update GAME_FOLDER bin/foehn`, which runs outside the fence, asks no network, and prints the path of the Foehn to start. `nx_update_outside` does the work:

1. The folder `${XDG_DATA_HOME:-~/.local/share}/nextural/versions` must belong to the user, be closed to others (0700), and lie outside the game's folder and `/tmp`. Otherwise it prints the given path.
2. Read both files without following links, real files only, at most the allowed size. Check the signature with the built-in key, serial (at least the highest one in `versions/state.txt`), `made`, `until`, size, SHA-256, archive.
3. If the version is higher than the given one and than all lines in `versions/current.txt`, or is in there but its file is lost or damaged and it has not failed twice: put in as in section 2, as `versions/<version>/foehn`, mode 0755.
4. Choose as the starter does, from `versions/current.txt` and `versions/tries.txt`, but only versions higher than the given one. No line left: the given path.

After the game `tools/play` calls `bin/nextural-update --ended PROGRAM` if the status was 0, which writes `ok`. Two starts of a new version without that bring back the one before.

`nextural-update` is built with the keys of `nx_get_keys.h`, or those of `GET_TEST` in a test build. The choice of the player is not shared: Foehn's file is only there if the loader fetched it. A mod that broke out can delete or damage the two files or crash twice, and so stop an update. It can also lay there a list and a Foehn that the owner has signed, against a No, but never another program and never an older one. The download and an installed copy use the same `versions`, so `tools/play` from an unpacked download is updated too. A Foehn from source is not: there `bin/nextural-update` is missing. `nx-install install` and `uninstall` delete `versions/`, so an installer always brings its own Foehn.

## 7. Publishing

`tools/package` also writes `build/update/nextural.dll` and `build/update/foehn`, byte for byte those of the release. Loader and Foehn hold the text `nextural version <VERSION>` with a zero byte behind it.

| Command | What |
|-|-|
| `tools/mods nextural 1.1.1 build/update` | Refuses if a file is missing, has another version in it, the version is not higher than the one in the list, or the loader does not hold the public key that signs. Shows the version before and after, sizes and sums, asks, signs. Then `push --remote` as for a mod |
| `tools/mods withdraw nextural` | Takes the section out. Nobody gets that version any more, whoever has it keeps it. `add` refuses mods with the id `nextural` or `foehn` |
| `tools/mods password` | Asks twice for a new password and writes the key file again. An empty one takes the password away. The file of today goes on working |

A key file with a password: `NXKEY1`, then `salt` (32 hex), `rounds` (2000000), `public` (64 hex), `seed` (64 hex: the seed XOR PBKDF2-HMAC-SHA256 of the password, 32 bytes). A wrong password gives another public key and is refused. The new file is written beside the old one, read back and compared, then renamed. `show`, `check` and `push` know the two archives as `nextural-<version>.zip` and `foehn-<version>.zip`.

## 8. Who changes what

| | A: starter, installers, Foehn | B: job and menu | C: Rust, publishing, texts |
|-|-|-|-|
| Loader tree | `src/starter/`, `src/loader/{proxy,startup}.c`, `Makefile`, `mk/{starter,loader,tools,install}.mk`, `tools/{nx-install,package,release_scan,accept,windows}`, `tools/update/`, `foehn/`, `tests/{starter,install,loader/test_*}`, `docs/spec/overview.md`, `docs/building.md` | `src/get/{job.c,nx_job.h,update.c,update.inc,nx_update.h,page.inc}`, `src/loader/{mod_menu,mod_net,mod_mods}.c`, `src/loader/nx_state.h`, `mk/get.mk`, `tests/get/`, `tests/loader/features.c`, `docs/spec/{get-mods,saves-and-menu}.md` | `rust/src/get/`, `README.md`, `SECURITY.md`, `docs/spec/limits.md` |
| Site tree | | `content/game.json` | `tools/publish/`, both `Cargo.toml` and `Cargo.lock`, `workers/catalog/`, `tools/test/publish.test.js`, `docs/DEPLOY.md`, all other `content/` |

Shared, changed only after a word in the room: `src/get/nx_get.h` (the Rust side: list, notes, put, hand, outside), `src/get/nx_update_start.h` (loader to job), `src/get/nx_fetch.h` (`FoehnVersion(uint16_t out[3])`), this page. The calls in `startup.c` are in place. In a test run `quiet` is 1: the note about the tries is written, and nothing is asked.

Scripts that start the game write `nextural/update.txt` with `choice = no` first, or the question covers the menu: `foehn/tools/{duo,edges,online,playthrough}` (A). The keys in `nx_get_keys.h` are still empty. The public key of the owner goes in before the release, otherwise all of this is off.

## 9. Tests

| What | Who |
|-|-|
| Starter in Wine with small stand-in loaders: first line, damaged, missing, two failed tries, `ok`, no `current.txt`, `tries.txt` that cannot be written, no loader at all. Its size and text. Installers: 1.0.2 over 1.1 and back, uninstall, both systems | A |
| Job with a made-up connection: the four choices, the hour, a changed mod, a mod that loses saves, a failed version. The pages for length and overlap | B |
| `put` and `outside` on the made-up disk, stopped at every call: `current.txt` always names a whole file, or is the old one. `outside` with a wrong key, an old serial, a link, a lower version. Publishing with a test key into a local store, password on and off | C |
| Together, once in Foehn and once in Wine, against `npm start` with a test key: 1.1.0 asks, **By itself**, next start runs 1.1.1 and says so. Then a 1.1.2 that crashes at start: after two starts 1.1.1 runs | whoever is done first |

A second version: `make BUILD=build/next RUST_TARGET_DIR=$PWD/build/rust NX_VERSION='-DNX_VERSION=\"1.1.1\"' GET_TEST=/absolute/path/nx_get_test.h build/next/get-test/wsteam.dll`. `npm start` of the site writes that header and `nx_online_test.h` beside it.
