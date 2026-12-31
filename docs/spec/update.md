# Updates: how Nextural and the mods stay new

Nextural checks the signed list from nextural.dev in the background. When it prompts for an update and the player agrees, it downloads and verifies the new version, then offers to restart the game. It never replaces a file in use. If in doubt, it runs the old version. If there's no old version, the game runs without Nextural. See [get-mods.md](get-mods.md) for the list, signature and connection.

## 1. The list

After the opening lines, the list can contain one stable release section and one beta section. Each header includes the version.

```
[nextural 1.1.0]
loader = 1843200 <64 hex digits>
foehn = 412000 <64 hex digits>
news = Doors and lifts in co-op work for everybody.

[beta 1.1.1-beta.1]
loader = 1843900 <64 hex digits>
foehn = 412100 <64 hex digits>
news = A first try of the level editor.
```

| Rule | Reason |
|-|-|
| The header has two words | A reader without this part skips `[nextural 1.1.1]`, but refuses the whole list for `[nextural]` |
| A beta has a section of its own kind, never `[nextural 1.1.1-beta.1]` | beta.1, beta.2 and the Worker that is online refuse the whole list for that header, and Get mods would be dead in them. They skip `[beta ...]` and the key `news`. That was tried with the code of all three |
| A beta is higher than the finished version in the same list, or there is no finished version. Order: 1.1.1-beta.2, 1.1.1-beta.10, 1.1.1 | A beta that nobody needs any more is never offered. The tool takes it out by itself when a finished version passes it |
| The finished version stays beside a beta | A player with a beta can go back to it |
| `news` is 1 to 90 printable ASCII characters, and the tool takes only what fits two lines of 45 when it is broken at spaces | It stands in the question over the main menu |
| One version for both files, both are required | Two people who update get the same version |
| Size and SHA-256 of the archive, at most 16 MiB, unpacked at most 32 MiB. Served as `/files/<sha256>.zip` | The Worker, the fetch code and the helper of Foehn stay as they are |
| `loader` is for Windows, Proton and Foehn alike, `foehn` only for Foehn | The loader is one file everywhere |

Who is offered what: the finished version to everybody below it, also to the betas before it. The beta to everybody below it, and only with a question. Nothing lower than the running version is ever offered. Only the button on the page Updates goes back from a beta to the finished version.

`check_program` in `rust/src/get/archive.rs` reads these archives with the strict ZIP code of the mods, but takes exactly one name: `nextural/nextural.dll` (starts with `MZ`) or `nextural/foehn` (starts with `\x7fELF`). `check_archive` for mods goes on refusing every program. A publishing tool from before these parts drops the sections when it signs again, so only the new one may be used after the first release.

## 2. The folder of the game

| File | Written by | Holds |
|-|-|-|
| `wsteam.dll` | installer | the starter. Never changed by an update |
| `wsteam_orig.dll` | installer | the game's own |
| `nextural/<name>/nextural.dll` | installer, loader | a loader. `<name>` is its version, or `source` for one that was built from source. 1 to 32 of `0-9 A-Z a-z . -`, the first a letter or digit |
| `nextural/current.txt` | installer, loader | one or two lines `<name> <sha256 of nextural.dll>`: the one to use, and the one to fall back to |
| `nextural/tries.txt` | starter, loader | `<name> 1`, `<name> 2` or `<name> ok` |
| `nextural/update.txt` | loader | `choice = ask`, `itself` or `no`, `betas = no` if betas are switched off, `passed` (the beta the player said no to), `asked` (Unix seconds), `ran` (last version that reached the main menu). A missing file, a missing choice and `tell` of the first versions count as `ask` |
| `nextural/list.txt` | loader | the last signed list, byte for byte. It is checked like one from the network each time it is read |
| `nextural/starter.log` | starter | only when it did not take the first line: why |
| `nextural/for-foehn/list`, `foehn.zip`, `back.txt` | loader in Foehn | mere data for section 6 |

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

Going back from a beta puts the finished version in the same way: it becomes the first line and the beta the second. If the finished version fails twice, the beta runs again.

A single line in `current.txt` is started however often it failed: there is nothing to go back to, and safe mode does the rest. The starter, `tools/play` and `nextural-update` are only changed by an installer. A new loader must run in the Foehn of the version before.

## 4. The job

The job is one more kind of work on the thread of `src/get/job.c`, from the list to the last mod, so that it also works without frames. At `nx_update_reached(quiet)` the automatic check uses the saved list unless `asked` is at least an hour old or lies in the future. If the server could not be reached, `asked` is set back, so that a start five minutes later asks again. Every other failure waits out the hour.

- **Looking** (`ask`): the list and a look at the mods. No archive is loaded. Within the hour the job reads `list.txt` instead of asking the server, so the question can come again at the next start and the server is still asked at most once an hour.
- **A yes** (`nx_update_yes`): a fresh list, then the version the player said yes to, then the mods. If the fresh list no longer has that version, nothing is loaded, and the page asks about the version that is out now. This happens when a finished version takes the place of the beta in the question, because the question can come from a list that is an hour old. A yes to a version takes back an earlier no to it. The bytes of Foehn and the loader are counted as one download.
- `itself`: the same without the question, but only for a finished version and for mods. **A beta always asks**, also after "By itself" and also if a beta runs already.
- `no`: nothing. **Look now** (`nx_update_now`) asks the server for every choice and without the hour.
- Foehn comes before the loader, forward and back, and if it cannot be loaded, the loader is left alone. Only the first line of `current.txt` counts: `nextural-update` takes a Foehn from `for-foehn` if this line names the same version. So an update that is cut off at any moment, by a lost connection, a full disk or the end of the game, changes neither of the two.
- What is asked about: the finished version if it is higher than the running one, otherwise a higher beta, if betas are not switched off and the player has not said no to this one or a higher one. A version that failed twice is not asked about again, **Update** on the page Updates still tries it.
- Mods that can be updated are counted in the same question. If only mods are new, the question names them. After a no to a beta the page Updates offers the mods first and the beta again after the next start, so nobody has to take a beta for a mod.
- **Back** (`nx_update_back`): only in a beta, only to the version in `[nextural]` of the list, and only by the button. It also counts as a no to the beta that is out.
- Nextural itself: only if the loader counts as installed.
- Foehn: only in Foehn (`FoehnBuild` in kernel32, which knows betas), if its version is not the one that was chosen and `nx_update_handed` says no: `for-foehn` does not hold this very list and this archive.
- A mod: only if it is `NX_GET_UPDATE`, fits this Nextural, `saves_lost` is 0, everything it `requires` is there in the right version, and it stands in the owner's list. A mod of the open list ([open-list.md](open-list.md)) never comes by itself, whatever the choice is, and the question about a new Nextural does not count for it. The page Updates and the title page say that **Get mods** has an update that asks first. So changed mods, links, newer ones and mods that would lose saves are left alone. Loaded mods wait in `modsget/ready` as today. Get mods goes on asking for the rest.
- A list after `until`, a lower serial or a wrong clock: nothing. With a list after `until` neither the page nor the window of the system asks, because a yes would load nothing. A failure at the start is written to the log and shown on the page Updates only.
- Nothing at all with `-nomods`, in a test run, without a key, and in a version that is neither `1.2.3` nor `1.2.3-beta.4`. Then `nx_update_there` is 0 and the page is missing. 1.1.0-beta.1 and 1.1.0-beta.2 do not update themselves, so 1.1.0-beta.3 is the last version installed by hand.
- In vanilla mode because of an unknown game build there is no menu to ask in, but an update is needed most. The first start loads the list. At the next start a plain window of the system asks, with Yes and No, and only for a finished version. With `itself` it is loaded without a window.
- `nx_update_end` stops it like `nx_job_end`: stop sign, two seconds.

## 5. What the player sees

Pages `ASK` and `UPDATES` in `mod_menu.c`, drawn by `src/get/update.inc`. The first start asks nothing. The texts stand in `content/game.json` of the site under `updates`, at most 45 characters a line.

`ASK` opens by itself over the main menu, once in a session at most. It does not open in safe mode, in a level, in a co-op session or while online play is joining. Without a mod that is switched on, the loader does not hook the start and the end of a level. `nx_level_runs` then reads the name of the map: behind the title it is `menu` and a digit. In the first half second its buttons do nothing, because the player may be about to click something in the main menu. The same holds when the download starts or ends, because **Start again** and **Try again** then come up where **Go on** stood.

| Question | Text | Buttons |
|-|-|-|
| Finished version | "Nextural 1.1.1 is out. Update now?", the line `news`, "2 mods are updated with it.", "MODS, Updates can switch this question off." | **Update**, **Later** |
| Beta | "Nextural 1.2.0-beta.1 is out. It is a beta.", `news`, the mods, "Betas are less tested and can have faults.\nTo play together, both players need the same\nversion. MODS, Updates has a button that\nbrings back the finished version." If the list has no finished version yet, the last sentence is "To go back to a finished version,\nrun its installer." If the finished version does not run on this Windows, there is no last sentence. Below it, above the buttons: "Do you want to update to the beta?" | **Get the beta**, **Later**, below them **Not this one**, **Never ask about betas** |
| Only mods | "New versions of 2 mods are out. Update now?" and their names | **Update**, **Later** |

**Later** asks again at another start. **Not this one** never asks about this beta or an older one again. **Never ask about betas** is the switch **Betas** on the page.

Once the player agrees, the page shows download progress. **Go on** returns to the menu, which shows "The update is loading." When the download finishes, the page reopens with "Nextural 1.1.1 is ready.\nStart the game again to use it." The buttons are **Start again** and **Later**. During a session or level, "Leave the session first." or "End the level first." replaces **Start again**. If the update fails, the page gives the reason and offers **Try again**.

| Where else | What |
|-|-|
| Button **Updates** on `LIST`, 350 8 114. If "Not loaded" is there too: 156, that one at 276 and 208 wide, Get mods at 490 and 130 wide, and the title without the version | Opens `UPDATES`. No other button moves, because test scripts click on them |
| `UPDATES` | "You have Nextural 1.1.0.", the choices **Ask me**, **By itself** and **Never** with `[on]` before the chosen one, the switch **Betas**, one state, and **Look now**, **Update**, **Get the beta** or **Start again**. In a beta also **Back to 1.1.0**, or "To go back to a finished version,\nrun its installer." Versions before 1.1.0-beta.5 need Windows 8, so on Vista and 7 there is no button for them, but "The last finished version needs\nWindows 8 or newer." |
| States | "Looking for new versions ..." / "Nextural 1.1.1 is out." / "Nextural 1.1.1\n1.2 MB of 1.8 MB downloaded" / "Nextural 1.1.1 is ready.\nStart the game again to use it." / "New versions of 2 mods are out." / "2 mods are ready.\nStart the game again to use them." / "Get mods has 2 updates that ask first." below, if an update would lose saves / "You have the newest versions." / "Nextural 1.1.1 failed to start twice.\nYou're back on the previous version." / "Run the installer to update Nextural." Failures as in `get_failure` |
| Line in the main menu, after all present ones | "Nextural 1.1.1 is new. See Changes on nextural.dev." once, if `ran` names another version / "Nextural 1.1.1 is out, see MODS, Updates." / "... is ready. Start the game again to use it." / "... failed to start twice. Back on 1.1.0." |
| Multiplayer, when this player has the older Nextural or the joiner has an older mod, or the floors differ | Button **Update**: opens `UPDATES` and calls `nx_update_now`. Nothing is loaded before the next press. If nothing newer is there: "You have the newest versions. Your friend\nmay have to update." After a refusal `version` or other floors the page also names the beta, because the other player may have it (`nx_update_beta`), even if betas are switched off or this one was passed. With a finished version: "Your friend may have the beta\n1.2.0-beta.1, or may need to update." and **Get the beta**, which leads to the question with the warning. If a finished version is out too, both stand there, with **Update** and **Get the beta**. In a beta: "You have a beta. Your friend needs it too,\nor you can go back to 1.1.1." and **Back to 1.1.1** |

**Start again** (`src/get/again.c`). On Windows and in Wine the game starts its own program once more with the same command line and closes its window. The new process finds the number of the old one in `NEXTURAL_AFTER` and waits up to 20 seconds for its end, before it touches a file. In Foehn the function `FoehnAgain` in kernel32 is asked. The game ends with status 75 and `tools/play` runs itself again, with everything that belongs to a start, also the choice of a new Foehn. Without `tools/play` the button is missing. It is also missing in a level and in a session. If the player started the game through Steam, the second start is not one of Steam's: whether the overlay and the playing time go on was not tried.

There is no button that opens a browser, because Foehn may not start programs. If the choice cannot be written, the page says "Could not write nextural/update.txt." and it counts as Never until the game ends.

## 6. Foehn

For a [one-session mod set](get-mods.md#joining-with-the-hosts-mods), `tools/play` exports `FOEHN_AGAIN=ready`. Only the start after exit code 75 carries `FOEHN_AFTER=1`. Windows uses the existing child process handover. A normal start discards an unused automatic handover. Older launchers with `FOEHN_AGAIN=on` cannot distinguish those starts and use the same ten-minute limit as a manual restart.

The game loads the list and `foehn.zip` as data and lays them into `nextural/for-foehn/`. Before the next start `tools/play` calls `bin/nextural-update GAME_FOLDER bin/foehn`, which runs outside the fence, asks no network, and prints the path of the Foehn to start. `nx_update_outside` does the work:

1. The folder `${XDG_DATA_HOME:-~/.local/share}/nextural/versions` must belong to the user, be closed to others (0700), and lie outside the game's folder and `/tmp`. Otherwise it prints the given path.
2. Read both files without following links, real files only, at most the allowed size. Check the signature with the built-in key, serial (at least the highest one in `versions/state.txt`), `made`, `until`, size, SHA-256, archive.
3. If the first line of `nextural/current.txt` in the game's folder names another version, take nothing: the loader's half of the update is missing. A name that is no version, such as `source`, or no such file does not count.
4. If the version is higher than the one that runs, put it in as in section 2, as `versions/<version>/foehn`, mode 0755. The same if it is in there, has not failed twice, and its file is lost or damaged or a lower version runs: then the player went back from this beta and has taken it again. The one that runs is the first in `versions/current.txt` that has not failed twice, or the given one. A beta that the player left or that failed twice is not it, so a finished version below that beta is taken.
5. If `for-foehn/back.txt` is there and says `from = <version>`: put in the finished version of the list although it is lower. Only if a beta runs, `from` is exactly that beta, and the finished version has not failed twice. `versions/state.txt` keeps `from`, so that the lower version stays chosen.
6. Choose as the starter does, from `versions/current.txt` and `versions/tries.txt`, but only versions higher than the given one, or the one that step 5 chose. If the first line has not failed twice and is not higher, it is the given path: the second line is then a beta that the player left, or older than the download. No line left: the given path.

After the game `tools/play` calls `bin/nextural-update --ended PROGRAM` if the status was 0 or 75, which writes `ok`. Two starts of a new version without that bring back the one before.

`nextural-update` is built with the keys of `nx_get_keys.h`, or those of `GET_TEST` in a test build. The choice of the player is not shared: Foehn's file is only there if the loader fetched it. A mod that broke out can delete or damage the two files or crash twice, and so stop an update. It can also lay there a list and a Foehn that the owner has signed, without a yes: a newer one, a beta, or `back.txt` for the step from a beta to the finished version of the newest list. It can never bring a program that the owner has not signed, and never one from a list older than the last one that was taken. The download and an installed copy use the same `versions`, so `tools/play` from an unpacked download is updated too. A Foehn from source is not: there `bin/nextural-update` is missing. `nx-install install` and `uninstall` delete `versions/`, so an installer always brings its own Foehn.

## 7. Publishing

`tools/package` also writes `build/update/nextural.dll` and `build/update/foehn`, byte for byte those of the release. Loader and Foehn hold the text `nextural version <VERSION>` with a zero byte behind it, in a beta for example `nextural version 1.1.0-beta.3`.

| Command | What |
|-|-|
| `tools/mods nextural 1.1.1 build/update --news "..."` | The version says whether it is a beta. Refuses if a file is missing, has another version in it, the loader does not hold the public key that signs, the version is not higher than the one of its kind in the list, or a beta is not higher than the finished version. A finished version takes a beta below it out of the list. Shows the list before and after, sizes, sums and who is offered what, asks, signs. Then `push --remote` as for a mod |
| `tools/mods withdraw nextural [VERSION]` | Takes one of the two out. The version is needed if both are there. Nobody gets that version any more, whoever has it keeps it. `add` refuses mods with the id `nextural` or `foehn` |
| `tools/mods show` | Also says who is offered what |
| `tools/mods password` | Asks twice for a new password and writes the key file again. An empty one takes the password away. The file of today goes on working |

A key file with a password: `NXKEY1`, then `salt` (32 hex), `rounds` (2000000), `public` (64 hex), `seed` (64 hex: the seed XOR PBKDF2-HMAC-SHA256 of the password, 32 bytes). A wrong password gives another public key and is refused. The new file is written beside the old one, read back and compared, then renamed. `show`, `check` and `push` know the archives as `nextural-<version>.zip` and `foehn-<version>.zip`.

## 8. Who changes what

| | A: starter, installers, Foehn | B: job and menu | C: Rust, publishing, texts |
|-|-|-|-|
| Loader tree | `src/starter/`, `src/loader/{proxy,startup}.c`, `Makefile`, `mk/{starter,loader,tools,install}.mk`, `tools/{nx-install,package,release_scan,accept,windows}`, `tools/update/`, `foehn/`, `tests/{starter,install,loader/test_*}`, `docs/spec/overview.md`, `docs/building.md` | `src/get/{job.c,nx_job.h,update.c,update.inc,nx_update.h,page.inc}`, `src/loader/{mod_menu,mod_net,mod_mods}.c`, `src/loader/nx_state.h`, `mk/get.mk`, `tests/get/`, `tests/loader/features.c`, `docs/spec/{get-mods,saves-and-menu}.md` | `rust/src/get/`, `README.md`, `SECURITY.md`, `docs/spec/limits.md` |
| Site tree | | `content/game.json` | `tools/publish/`, both `Cargo.toml` and `Cargo.lock`, `workers/catalog/`, `tools/test/publish.test.js`, `docs/DEPLOY.md`, all other `content/` |

Shared, changed only after a word in the room: `src/get/nx_get.h` (the Rust side: list, notes, put, hand, outside), `src/get/nx_update_start.h` (loader to job), `src/get/nx_fetch.h` (`FoehnBuild(uint16_t out[4])`, the fourth number is the beta or 0. `FoehnVersion` with three numbers stays for loaders before beta.3), this page. The calls in `startup.c` are in place. In a test run `quiet` is 1: the note about the tries is written, and nothing is asked.

Scripts that start the game write `nextural/update.txt` with `choice = no` first, or a question covers the menu as soon as something is out: `foehn/tools/{duo,edges,online,playthrough}` (A). The keys in `nx_get_keys.h` are still empty. The public key of the owner goes in before the release, otherwise all of this is off.

## 9. Tests

| What | Who |
|-|-|
| Starter in Wine with small stand-in loaders: first line, damaged, missing, two failed tries, `ok`, no `current.txt`, `tries.txt` that cannot be written, no loader at all. Its size and text. Installers: 1.0.2 over 1.1 and back, uninstall, both systems | A |
| Job with a made-up connection: the three choices, the hour and the kept list, a yes to a version that is gone, betas offered, passed, switched off and left again, a changed mod, a mod that loses saves, a failed version, the plain window. The pages for length and overlap | B |
| `put` and `outside` on the made-up disk, stopped at every call: `current.txt` always names a whole file, or is the old one. `outside` with a wrong key, an old serial, a link, a lower version. Publishing with a test key into a local store, password on and off | C |
| Together, once in Foehn and once in Wine, against `npm start` with a test key: 1.1.0 asks, **Update**, **Start again**, 1.1.1 runs and says so. A beta: **Get the beta**, start, **Back to 1.1.1**, start. Then a 1.1.2 that crashes at start: after two starts 1.1.1 runs | whoever is done first |

A second version: `make BUILD=build/next RUST_TARGET_DIR=$PWD/build/rust NX_VERSION='-DNX_VERSION=\"1.1.1\"' GET_TEST=/absolute/path/nx_get_test.h build/next/get-test/wsteam.dll`. `npm start` of the site writes that header and `nx_online_test.h` beside it.
