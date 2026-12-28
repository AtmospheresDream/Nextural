# Foehn

Foehn runs your own copy of Zortch natively on Linux, without Wine. It is a 32-bit Linux program that maps the game's Windows executable at its fixed address, answers its Windows imports with native code, and jumps to the entry point. It contains no game code or files.

Status: the unmodified game plays from the menu through every campaign map to the ending, with sound, saves, options, custom maps and the mod loader. It has been played on a normal desktop, and the checks below run on a private display that draws on the integrated Intel graphics.

## Build and run

The [Linux download](https://github.com/AtmospheresDream/Nextural/releases/latest) holds Foehn as a finished program with the same `tools/play`, which also starts a newer one if the game has loaded it, see [Updates](#updates). The rest of this page is about the source.

Needs `gcc` and `g++` with `-m32` support, the SDL2 and OpenGL headers (on Debian and Ubuntu the packages `g++`, `gcc-multilib`, `libsdl2-dev` and `libgl-dev`), and the i386 runtime libraries of SDL2, OpenGL and OpenAL. The built program needs glibc 2.34 or newer, also when it was built with a later one: the Makefile renames four number-parsing calls to the names they had before glibc 2.38. Without the OpenAL library (`libopenal1:i386` on Debian and Ubuntu) the game runs silently and Foehn prints one line that says so.

```bash
tools/play /path/to/game-folder
```

That checks for the 32-bit libraries, builds Foehn if needed and starts the game on your desktop with your normal graphics driver, sound and the game's own settings. If a library is missing it names the package for Debian, Arch and Fedora. The game's messages go to `~/.local/state/foehn/last.log`, with a `?` for every control character. The last 1 MiB of each of the nine starts before is kept beside it as `last-<date>-<time>Z.log` (UTC). If the game stops with an error the end of that file is printed. If the file cannot be written, `play` says so and starts the game without a log.

To run the program directly:

```bash
make
build/foehn /path/to/Zortch.exe
```

Foehn enters the game's folder first, because the game opens its files relative to it. It writes its saves and settings there too, so point it at a copy.

`FOEHN_TRACE` prints what happens, to stderr. It takes `all`, or a list of topics: `imports`, `modules`, `files`, `window`, `input`, `frames`, `seh`, `process`, `sockets`, `heap` (refused frees), `fixes`, `fetch`, or the name of a DLL to log each call to it (`FOEHN_TRACE=kernel32,files`).

## Checks

- `make test` builds small Windows programs with MinGW and runs them in Foehn. `seh`, `kernel`, `files` and `dll` also pass unchanged under Wine, which is how the expected answers were checked.
  - `tests/seh.c`: raising, continuing and unwinding; memory, division, x87, breakpoint and illegal instruction faults; stack overflow; nested and colliding unwinds; a fault inside a system call; the last-chance filter; three threads at once; and the report after an unhandled fault.
  - `tests/kernel.c`: threads, events, waitable timers, `VirtualAlloc`, the heap, text and console.
  - `tests/close.c`: a thread goes on writing into 2000 blocks of memory that the main thread gives back after the program has said it is ending. The program must still end with its own status, and the same fault in a thread before that moment must end it with a report.
  - `tests/files.c`: names, folders, searches and error codes, and attempts to leave the game folder through `..`, absolute paths, drives and symbolic links, also by way of the DLL C runtime and `LoadLibrary`. The outside checks are skipped under Wine.
  - `tests/dll.c` loads the same DLL (`tests/part.c`) under two names and checks moving a DLL to a new address, exports by name, number and forward, thread-local storage, `DllMain`, `setjmp`, page protection, memory queries, UDP sockets and a thread that waits for datagrams.
  - `tests/damage.c` makes some forty damaged copies of that DLL, and `tests/load.c` tries to load each. They must be refused with a reason, or their broken exports must not be found.
  - `tests/links.cpp` raises the fence in made-up systems, one of them with `/home`, `/mnt`, `/srv` and `/root` as links into `/usr`, and tries the closed folders on both ways, and also bind mounts, disks and backups under other names. It also tries them from a thread that is older than the fence. It checks whether the game can see a device added to a USB bus after the fence went up.
  - `tests/sound.c` runs with a library named like OpenAL in its own folder and with unsafe entries in `LD_LIBRARY_PATH`; the library must never run.
  - `tests/beneath.cpp` opens made-up paths through a tree of links, and gets the same answer as from Linux itself.
  - `tests/fence.c` asks Linux directly for files outside, for a program and for a signal, also with calls of 64-bit programs, and is refused. It checks clocks, Netlink sockets and what a new thread can read in `/proc`. It reports missing kernel files separately. The same test sees the difference with `FOEHN_FENCE=off`.
  - `tests/fetch.cpp` starts the helper of **Get mods** (see below) as the game does and plays both ends of its life: `tests/server.c` is a web server with 20 ways to answer, among them endless, dripping, silent, cut off, moved and larger than announced. Sixty-nine wrong or random packets must end the helper. The helper is killed, the game exits, crashes and is killed, and nothing may be left running. `tests/curl.c` takes the place of curl and tries what curl must not do. With `openssl` and `setpriv` at hand a server with a self-made certificate must be refused too. The same program goes through the calls of online play: every body arrives as it was sent, wrong answers end in the right number, three lanes and a list run at the same time, and fourteen wrong packets end the helper.
  - `tests/get.c` is a DLL that loads the list and an archive from behind the real fence and then tries to reach the helper. `tests/run` compares `/proc` of the game with and without a helper: the same filters and rights, one open file more.
  - `tests/signin.cpp` starts the helper of **Sign in** (see below) with `tests/opener.c` in the place of `xdg-open` and plays the browser: a wrong state, the right answer, Cancel, wrong packets, a game that dies, five seconds between two browsers, ten per start, and ten minutes on a fast clock. The stand-in writes down its open files, its rights and the names of its environment. Behind the fence the game must not get a listener and must not start a program. The wrong requests themselves are in `../tests/online/test_callback.c`.
  - `make test GAME=/path/to/Zortch.exe` adds `tests/runtime.c` and `tests/throw.cpp`. They map the game, let its own statically linked C++ runtime start, and then throw and catch through that runtime across frames, with destructors, rethrows and nested throws, on three threads. This part needs `clang` for its MSVC-compatible exception tables.
- `make soak GAME=/path/to/Zortch.exe` runs the game for 60 seconds on its own free Xvfb display, saves screenshots in `build/soak`, and fails if the game exits, stops drawing or has a Wine library mapped. `tools/soak GAME.exe 90 folder` changes the length and the output folder. `FOEHN_DISPLAY=:1200` picks another display. The test tools reserve displays from `:704` upwards. If you set one yourself, use `:10` or higher. Sound goes to OpenAL's null driver unless `ALSOFT_DRIVERS` says otherwise.
- `make sound GAME=/path/to/Zortch.exe MUSIC=track.ogg SECS=60` is a soak that writes the sound to `build/sound/out.wav` instead of playing it, then compares each second with the decoded track (`tests/wave.cpp`, needs `ffmpeg`). `table.txt` lists peak and RMS level, correlation with the track, gain, what is left after the track is removed (menu sounds and noise), and the slip in samples. It fails on silence, on other music, or on a speed error above 100 parts per million. Without `MUSIC` it only fails on silence. `SETMUTE` must be 0 in the game's `settings.conf`.
- `make controls GAME=/path/to/Zortch.exe` tries every kind of input on its own Xvfb display with openbox and xdotool: new game, walk, look, jump, change weapon, fire, pause, bind a key, fullscreen and back, lose and regain focus, and a gamepad that is plugged in and pulled out. It saves a screenshot of each step in `build/controls` and fails if the player, the menu, the window or the settings file did not change as expected. The gamepad also goes through every page of the pause menu and the title menu, back into the game, and starts a new game. `FOEHN_SESSION=wayland tools/controls GAME.exe` does all of it over native Wayland instead of X11, see below. The check uses `build/foehn-test`, which is Foehn plus `tests/drive.cpp`: a pipe named by `FOEHN_TEST` that takes `state`, `world`, `quest`, `cursor`, `watch`, `nearest NAME`, `monsters`, `heap`, `route FILE`, `attach`, `detach`, `axis N V` and `button N V`. None of that is in `build/foehn`. The pipe and the recorded sound lie outside the game folder, so the checks that use them run without the fence, unless `FOEHN_FENCE=on` and the output folder is in `~/.cache/foehn`. The script puts its own `settings.conf` in the game folder and restores yours at the end.
- `make playthrough GAME=/path/to/game-folder` plays the way a person would and checks the result of each step from outside: the player's position, map, health and ammunition, the window, the saved files and the recorded sound. It prints one line per step and leaves screenshots, logs and sound in `build/playthrough`. It never changes the folder you name; it plays copies made of hard links beside it. `tools/playthrough FOLDER OUTPUT "plain load"` runs only some parts:
  - `plain`: menu, new game, walk, look, jump, a second map, pick up a gun, fire, change weapon, save, end the game, the Exit button.
  - `load`: start again, load the save, compare map, health, ammunition and position.
  - `options`: volume, sound off and on, bind a key, fullscreen, a smaller window, and that all of it is still there after a restart.
  - `custom`: a map from the Custom Map menu.
  - `levels`: finishes maps by playing them, without the console, see below.
  - `maps`: every campaign map in order, up to the ending. It skips from map to map with the console, so it shows that maps load and draw, not that they can be finished.
  - `mods`: what a player does. The unmodified game is started with `tools/play` and saved, `tools/nx-install` puts the loader in, Ember Station is switched on in the MODS menu, its campaign is played, saved and continued, a custom map runs beside it, then Ember is switched off again, the first save is loaded, and `nx-install uninstall` puts the original `wsteam.dll` back. It checks that the normal saves never change. `LOADER` names the loader DLL and `WRAPPER` the original `wsteam.dll`, when the game folder does not hold it. Ember has no maps of its own yet, so a custom map stands in for all three.
- `make measure GAME=/path/to/game-folder` starts the game in turn in Foehn and in the Wine named by `WINE` and `WINEPREFIX`, and prints start time, frames a second, processor time per frame and memory. `tests/frames.cpp` counts frames from outside, through the X damage extension, so both are measured the same way.
- `tools/edges GAME_FOLDER 1920x1080 [OUTPUT]` takes pictures of every text of the mod loader at one screen size: every page of Multiplayer with its errors, a session with seven more players who have the longest allowed name (`../tests/accept/crowd.c`, players without a game), the news lines, the pointers to players out of sight, kicks and bans. With `LETTERS=1` it shows what mods can draw through `ui.text`: every letter of the font, long lines and texts at every edge. The tool only fails when a step does not happen, so look at the pictures. What can be checked without the game, `make test-loader-edges` checks: no text leaves the screen or covers another one at any size. `LOADER` names another `wsteam.dll`, `CROWD` and `ACCEPT` the program and the folder of the mod `text_probe`. The tool picks a free display and port unless you set `FOEHN_DISPLAY` or `PORT`. `GUESTS` says how many of the seven must get in: 3 without it, because a host has room for four players.
- `tools/longrun GAME_FOLDER 30` repeats the demo loop at the title, a new game, seven maps and End Game for 30 minutes. `table.txt` lists the program's own memory, graphics memory, open files, threads, frames a second and the longest gap between two frames. Memory at the title can rise by some megabytes for a few rounds, when one small block keeps the C library from giving memory back, so the check compares lowest values: it fails if the lowest of the last four returns to the title takes noticeably more than the lowest of the first four, not counting the first round (`tools/grown.awk`).
- `tools/closes GAME_FOLDER 40` starts the game 40 times and closes it at a random moment: as the title appears, at the title, just after End Game, and with Exit in the menu. Every close must end with status 0. It also counts the closes in which a background thread was stopped quietly, which is allowed.
- `tools/accept [CRITERIA]` runs the mod loader's own acceptance checks (`../tests/accept`) with Foehn in the place of Wine: campaigns, the title picture, refused files, script limits, two players, bad packets, the Steam wrapper and safe mode. The checks themselves are the same. The tool only gives the smoke harness a `wine` that starts Foehn (`tools/as-wine`). It needs a test harness that is not part of this repository: `Z` names its folder, and you can set `FOEHN_DISPLAY` and `JOIN_DISPLAY` to choose two free displays.
- `tools/duo GAME_FOLDER` joins two games over loopback with the mod loader: one hosts, the other pastes the code that the first one copied to the clipboard and joins with it, both walk in the first map and the second leaves. With `WINE` and `WINEPREFIX` the second one runs in Wine, which was the last run.
- `tools/order GAME_FOLDER OUTPUT_FOLDER PART` lets two games with different mod folders meet over loopback. `calm`: other load orders that change nothing, the guest gets in. `clash`: two mods set the same value, the guest is refused, looks at the reason a second time with **See why**, presses **Use the host's order**, joins automatically after one restart and gets his own order back. `mods`: missing, additional and newer mods are named. `lacks`: the guest puts the missing mod into his folder, switches it on and joins automatically after one restart. `version`: `GUEST_LOADER` or `LOADER` is the loader of another release. `FOEHN_DISPLAY` and `JOIN_DISPLAY` must be two free displays.
- `tools/online GAME_FOLDER SITE_FOLDER PART` plays online without a forwarded port, `whole` from the website's sign-in to the record on the profile: two to eight games, each on its own display, find each other through the Workers of the website (`npm start` there) and its pretended routers. `../docs/spec/online.md` names the parts and the two test builds it needs. `INWINE="1"` with `WINE` and `WINEPREFIX` puts players into Wine.

**Finishing a level.** `tests/route.inc` is a small player inside `build/foehn-test`. It gets a list of steps such as `go X Y Z`, `use`, `clear RADIUS` and `rise HEIGHT`, looks at the player and the monsters once a step, and answers with key presses and mouse motion that go into SDL's queue like real ones. It opens doors, rides lifts, turns to monsters and shoots them, but it never changes the game's memory. The routes are in `tests/routes`, with floor heights as `Y`.

`playthrough levels` starts a new game, plays the first map to the middle, saves in the menu and closes the program. A second start loads that save and plays on: energy generators, lifts, glass, a lever, the red key and its door, monsters, the exit and the loading of map 2. Then it plays two custom maps in a row to the next one, with a boss, a blue key and an exit button, and in the first of them it lets the player die. The routes make a quick save (F6) after each hard part, unless the player has less than 100 health left (200 is the start). When the player dies or gets stuck, the check does what a person would, goes back to that save (F9 twice, or Y after dying) and tries again, up to 15 times. Monsters do not always do the same thing, so the number of tries differs from run to run and is printed. The check fails when a route does not reach the exit.

**The test player.** `tools/stuntman GAME_FOLDER MAP OUTPUT_FOLDER LIST...` plays lists of keys in a level and writes down where the player is after every step. Use it to measure a jump, to try a way through a level again and again, and to take pictures from any place. `make build/foehn-test` builds the game host for it, and `tests/keys.inc` is the player. MAP is the folder of a built level, a mod folder with `mod.txt` (then `LOADER` and `WRAPPER` name the loader and the original `wsteam.dll`, `MAP=name` the level, and `WITH="folder folder"` more mods to switch on; `MAP=e1m1` is a level of the game and `MAP=practice__yard` one of another mod), or the name of a level of the game. It plays a copy made of hard links beside GAME_FOLDER and removes it afterwards. It takes a free display above `:600`, or the one in `FOEHN_DISPLAY`. `SPEED=8` runs the clock of the game faster, as far as the computer keeps up: the player still gets one decision for each step of 1/60 second, so the result is the same. The clock is 4 times faster without it. A mod runs at 1, because the loader measures the time of its script with the same clock.

A list is a text file with one order per line. A `#` starts a line that is not read.

| Order | What happens |
| --- | --- |
| `put X Y Z YAW` | The player stands on the floor at this place. Angles are in degrees, as in a plan: 0 looks along −Z, 90 along −X |
| `90 w sprint yaw=0` | These keys for 90 steps. Keys: `w` `a` `s` `d` `jump` `duck` `sprint` `use` `kick` `fire` `alt` |
| `60 w sprint z<-300 ground` | The same until all of it is true, for at most 60 steps. If it never is, the list says `missed` and the tool ends with status 1 |
| `shot NAME` | A picture of this moment, `OUTPUT_FOLDER/NAME.jpg`. `SIZE=1280x960` sets its size |
| `mark NAME` | Prints place, speed and health |
| `heal`, `slay` | Full health, or no monsters |

Other words in a line with keys: `yaw=`, `turn=`, `pitch=` and `to=X,Z` move the mouse. `hop` presses jump every fourth step and `kicks` kicks whenever it is ready. `hang` holds the player in the air, for a picture from above. Things to wait for: `x` `y` `z` (feet), `v` (speed over the ground), `up`, `hp` and `far` (distance to the point of `to=`), each with `<` or `>`, and `ground` and `air`.

The path of `LIST.txt` is in `OUTPUT_FOLDER/LIST.csv`, one line per step. For a mod, `log.txt` and `loader.log` lie there too. If `log.txt` says `CPU budget`, drawing in software was so slow that the loader stopped the script: use a display with a graphics chip behind it, or a smaller `SIZE`. With `-` in the place of a list the names of lists come from the standard input, so the game stays open between them. The first seconds of a level are dark, so wait 120 steps before the first picture. `put`, `heal`, `slay` and `hang` change the game's memory. Everything else is a key or the mouse.

`tests/stunts` holds the lists behind [How the player moves](../docs/design/movement.md) and `hall.json`, the plan of the hall they are played in.

**Wayland.** `tests/wayland.c` stands in for a desktop, because none can run in the background here. It speaks the parts of Wayland that SDL uses: one window, dma-buf pictures, keyboard, pointer, relative motion, pointer lock, fullscreen and decorations. It takes its orders on stdin and writes the picture that the game last handed over to a file. It shows that Foehn asks for the right things and reacts to the answers. It is not a real compositor, so scaling, several monitors and the quirks of GNOME, KDE or wlroots are not covered.

## What the game can reach

The first wall is in the mod loader: a Luau script has no files, no programs and no raw network. The Windows calls that Foehn answers are the second, and they keep the game and its DLLs inside the game folder, see **Files** below. Neither holds code that is no longer a script, for example after a bug in the loader or in the way the game reads a map. Such code can ask Linux directly, with all the rights of the player who started the game. The same is true on Windows and in Wine, where nothing else stands in its way.

Foehn therefore puts a fence around itself, right before the game's first instruction. Landlock guards the files, and a seccomp filter refuses the calls to Linux that the game never needs. Behind it, whatever asks:

- Files can be read only in the game folder and in the folders that hold the system itself: `/usr`, `/etc`, `/opt`, `/lib*`, `/bin`, `/sbin`, `/proc`, `/sys`, their counterparts in NixOS, Guix, Flatpak, Snap and Steam's containers, a few folders in `/run` and `/var` that the graphics, sound and window libraries use, and the folders named by `LD_LIBRARY_PATH`, unless one of them is `/` or lies in a home.
- In `/proc` the game can list its threads and read the main thread's `children` file. It cannot read the folders of other programs or the kernel's list of connections, even through `/proc/self/net` or a thread's `net` folder. Foehn also closes `interrupts`, `softirqs`, `stat`, `schedstat`, `sched_debug`, `timer_list`, `loadavg`, `pressure`, `vmstat`, `diskstats`, `uptime` and `locks` at the top of `/proc`.
- Foehn closes `/sys/fs/cgroup`, `/sys/kernel/irq` and `/sys/kernel/debug`. The game cannot read another program's processor clock, set a timer on it or wait on it. It cannot open performance counters with `perf_event_open`.
- The game can still see the system load, processor speeds and idle times, device power use and network traffic counts. The transfer count of a USB keyboard can give away when you press a key. Closing the USB device folders could hide a gamepad you plug in while playing. On X11 any program on the display can ask which keys are down.
- Your home folder, other disks, backups and everything else cannot be read, whatever the path under which they are mounted, unless you mount them inside one of those folders. Exceptions are the few settings that the libraries need, such as `~/.config/pulse`, `~/.drirc`, `~/.icons` and the file named by `XAUTHORITY`. Homes, `/root`, `/mnt`, `/media` and `/srv` stay closed also where they are links into a system folder.
- Files can be changed only in the game folder and in `~/.cache/foehn`, where the graphics drivers keep the game's shaders. `TMPDIR` names that folder too, for libraries that need a temporary file. `/tmp` is closed, because other programs, such as a compiler, keep files there and trust them. The caches that they share between all other programs are closed, because those programs run what they find there. Symbolic links cannot be made anywhere.
- Of the devices in `/dev`, only those for graphics, sound and input (`dri`, `nvidia*`, `dxg`, `snd`, `dsp`, `input`) and the plain ones such as `null` and `urandom` can be opened. Other terminals, cameras, security keys and the shared memory in `/dev/shm` cannot. Linux would still open them, and any closed file, for a program that asks for access neither to read nor to write, and such a program could for example wait for the key presses in another terminal. So this kind of opening is refused everywhere, together with the newer call `openat2`, whose request a filter cannot see. Gamepads are read through `/dev/input` and never through `/dev/hidraw`.
- Rights, owners, times and attributes of files cannot be changed anywhere, no folder can be watched for new files, and no lease can be taken on a file, which would make other programs wait for it.
- What stays possible in the closed folders: whoever knows or guesses the full name of a file there can see that it exists, how large it is, when it was changed and where a link points. Programs that listen on a socket there can be reached.
- The game cannot wait for connections over TCP or on a socket in a file (`listen`). UDP, which the game's own multiplayer uses, stays open.
- No program can be started, neither from a file nor from memory, and the game cannot split off a copy of itself that goes on after it has ended. The terminal that started the game is out of its reach: a small helper process outside the fence writes the game's messages there, or into the log, with a `?` for every control character, the standard input is empty, and other files that were open when Foehn started are closed. No program can raise its rights (`no_new_privs`).
- No other program can be signalled, also not through a file, pipe or connection that sends signals by itself, and none can be ended by a limit on its processor time, memory or files. The game can still change the priority of your other programs and so make them slower.
- No other program can be traced, and the memory and open files of other programs cannot be read or changed.
- The game cannot make a world of its own: no user, mount, network or other namespace, no mount and no other root folder. On many systems every program may make a user namespace and has all rights inside it. With an overlay mount from there it could replace files in folders that Landlock closes.
- The game sees every environment variable that it was started with, as any program does. Foehn does not take any out, because the graphics, sound and window libraries read a long and changing list of them. If your shell exports passwords or access tokens, start the game from the menu of your desktop, or name them: `env -u MY_TOKEN tools/play PATH/TO/GAME`.
- The game can open local sockets (`AF_UNIX`), IPv4 and IPv6 sockets. Of the kernel's Netlink sockets, only `NETLINK_ROUTE` for network settings and `NETLINK_KOBJECT_UEVENT` for device changes are open. Socket pairs must be local. Older 32-bit programs open connections through a call that a filter cannot see into, so that call is refused, and Foehn gives its libraries a `socket` of its own. The search for host names inside the C library still uses the old call. So a sound server or a display on another computer must be named by its address, not by its name.
- The keys that the kernel keeps for you and the message queues of other programs are out of reach, also through the kernel's ciphers, and so is the old System V shared memory. The latter stays open on a system without PulseAudio or PipeWire, because ALSA then mixes the sound of all programs in it.

Everything in the game's process is behind the fence. If a library that you load into the game with `LD_PRELOAD` has started a thread before, Linux 7.0 and newer put that thread behind it too. On an older Linux Foehn does not start then and says so. It also does not start if such a thread has put a filter for calls around itself, because Linux then lets nobody else add one.

The game may change what lies in its own folder, and a program there that you start later runs without the fence. So `tools/play` does not start from inside the game's folder or `/tmp`, and the installer puts the tools for mod makers into `~/.local/share/nextural`. Do not start programs that you find in the game's folder. For the same reason `tools/play` takes empty and relative entries, the game's folder and `/tmp` out of `LD_LIBRARY_PATH` and `LD_PRELOAD`, and Foehn does the same with `LD_LIBRARY_PATH` before it loads the graphics and sound libraries. That cannot help the programs that start before: with an empty entry in one of the two, such as a colon at the end, every program that you start from inside the game's folder, even `ls`, takes libraries from there. So do not set them that way.

It is a fence and not a sealed box. The network, the display, the sound server and the session bus stay open, because the game and its libraries need them, and through the display or the session bus a skilled attacker can still make other programs act for him. So the rule for mods stays the same: do not install what you do not trust.

The fence around the files needs Linux 6.2 or newer with Landlock, which most distributions switch on. Without it only the filter for calls is left, and one line in the log says so: the game can still start no program, signal none and trace none, but it can read and change every file that you can, and through files such as `/proc/PID/mem` or your shell's start files it can reach your other programs too. If a driver or a tool of yours does not work behind it, `FOEHN_FENCE=off` leaves it out. `FOEHN_TRACE=files` and `strace` show what was refused.

## The helper of Get mods

The mod loader's page "Get mods" needs two lists and archives from one web address. The game cannot start programs, and it stays that way. So Foehn splits off a small helper before it does anything else, before the game's file is even read, and the fence goes up after that. The game gets one open file more, a socket to the helper, and no other right.

The helper can do one thing. It takes packets of exactly 48 bytes: load the list, load the open list, load the archive with these 32 bytes as its SHA-256, or stop. A packet of another size or kind, with a wrong number, a limit out of range or anything in the unused field ends the helper, and the page says that the download program has stopped. The game never names an address or a file. The address is part of the program, and the file name is made from the 32 bytes as 64 digits. The packets are described in `../src/get/nx_fetch.h` and `src/fetch.cpp`.

For each transfer the helper starts `/usr/bin/curl`, without a shell, with an empty environment, without a settings file, over HTTPS only and without following redirects. Curl gets a limit in bytes, 20 seconds for a list, 15 minutes for an archive, 10 seconds to connect, and gives up below 1 KiB a second over 20 seconds. The helper counts bytes and time itself as well, and only the answer 200 counts. A refusal with a page that is larger than the limit still counts as a refusal, so the caller hears its number. Curl is started only when the page asks for something. Whether the bytes are the right ones is checked in the loader, with the signature of each list and the SHA-256 of each archive.

Both are fenced in themselves, also with `FOEHN_FENCE=off`:

- The helper can read and start what lies outside the closed folders above, change no file, and open connections over TCP only to the port of the address and to port 53 for names. It does not share memory or open files with the game or with the process that writes its messages, and the game can neither signal nor trace it.
- Curl can read `/usr`, `/etc`, the certificates and the settings for names, and nothing else, not even `/proc`. It cannot write to any file, split itself, send a signal or open other sockets than those of the internet. So it can never start a second program. At most it can replace itself with another program that it can read, through the system's loader, and that program stays behind the same fence. `tests/curl.c` does this and checks the fence again from there. Curl holds three open files: the empty input, its output and its messages.
- Both end with the game, also when the game is killed or crashes. The helper leaves when its socket closes or when the kernel says that the game has ended, which it watches with a process handle (`pidfd`, Linux 5.3 or newer). The second way counts when something else still holds the game's end of the socket. The helper then ends curl, and if the helper itself is killed, the kernel ends curl with it (`PR_SET_PDEATHSIG`). That signal cannot do the same between the game and the helper from Linux 6.12 on, because the fence of the game holds back the signals of the game, also this one.

What this does not do: Landlock knows ports and not addresses, and it does not cover UDP. A curl that was taken over by a hostile server could send what it can read, the readable parts of `/etc` and `/usr`, to another address on the same port. The rules for ports need Linux 6.7 and those for signals and hidden sockets Linux 6.12; on older kernels the lists of refused calls still hold. They also refuse the calls that send a signal to another program, directly or through the owner of a file.

### Online play

Online play asks nextural.dev nine fixed questions and has to know the IPv4 addresses of one name, the server that tells a player's public address. Three more helpers of the same kind do that, one for each lane of the loader's web client, because a host's `wait` stays open for up to 50 seconds while other questions go on. They run only in a build that has an address in `../src/online/nx_online_keys.h`, and the game gets three open files more and no other right.

A helper for calls takes packets of exactly 112 bytes: the number of the call, the number of the transfer, the size of the body and the body. The size has to be the one in the table `NX_CALLS` in `../src/online/nx_call.h`, and the path, the time limit and the largest answer come from the same table in the helper. The game cannot name a path, a header or an address. A packet with anything else ends the helper, and the page says that the site does not answer. Curl reads the body from its standard input, so no code and no token stands in a list of processes. The answer goes back with the HTTP status; the game never sees where a redirect points to.

The name is looked up by a short-lived copy of the helper with `getaddrinfo`, behind the same fence, and the game gets at most four addresses. The datagrams themselves are the game's: they use the UDP socket that the session has anyway.

### Sign in

**Sign in** on the first page of MODS opens the player's browser, and the browser brings the answer to a listener on 127.0.0.1. The game can do neither, so one more helper does both (`src/signin.cpp`). It runs in the builds that have the helpers of online play, and the game gets one open file more. [online.md](../docs/spec/online.md#sign-in-through-the-browser) says what goes through the browser.

The game can say two things, "start" and "stop", each with a number, in packets of exactly 8 bytes. Anything else ends the helper. It gets back the address for **Copy address**, then the code, or that it failed or took too long. It never names an address, a program or a port: the helper builds the address itself and starts `/usr/bin/xdg-open` with this one word, without a shell. It does so at most once in five seconds and ten times per start of the game, so a mod cannot fill the screen with browsers.

This helper has no fence of its own, unlike the others. A browser would inherit it, and with it `no_new_privs`, and the browsers of Ubuntu and Zorin OS that come as Snap or Flatpak start only through programs that raise their rights. So it is small, reads only packets of one size and requests of one form, and holds no secret but the state of the running sign-in.

The browser goes on when the game ends. It has a session of its own, `/dev/null` as input and output, no open file or socket of the game or the helper, and the environment that Foehn was started with, except the variables that are meant for the game and its libraries: `DRI_PRIME` and all that begin with `LD_`, `__`, `SDL_`, `FOEHN_` or `ALSOFT_`. `xdg-open` finds the browser through `PATH`, outside the fence, so `tools/play` takes the game's folder, `/tmp` and every entry that is not a full path out of it. Without `xdg-open` no browser comes up, and **Copy address** or a typed code still works.

A start costs 0.1 to 0.2 ms more with the helper (300 starts each of a small test program, on a busy machine).

A build without a key in `../src/get/nx_get_keys.h` starts no helper. For tests `make GET_TEST=/absolute/path/nx_get_test.h` builds `build/get-test/foehn` with the address and key from that file, and with those of `nx_online_test.h` for online play if that file lies beside it. It says so in its first line, and `tools/release_scan` refuses it. No variable, argument or file changes the address of a normal build. `FOEHN_TRACE=fetch` shows each transfer.

## Updates

A new Foehn is a program, so it must never come from a place where a mod can write. The game does not put it in place itself. It loads the signed list and one archive through the helper above and lays both into `nextural/for-foehn` in its own folder, as mere data. That happens in the background, after the player has said yes in the main menu or on the page Updates.

At the next start `tools/play` runs `bin/nextural-update` first, outside the fence. It asks no network. It believes nothing in the game's folder:

- The signature of the list has to fit the key that is built into this program. A list that has expired, or that is older than the last one it took, is refused.
- Size and SHA-256 of the archive have to be those of the list, and the archive has to hold exactly one file, `nextural/foehn`. The strict ZIP reader of Get mods opens it. Both files are read into memory once and without following a link, so a game that is still running cannot change them between the check and the use.
- The version has to be higher than that of `bin/foehn` and of every version that is there already. The one exception is the button that leads from a beta back to the finished version. Then the game also lays down `back.txt` with the version of the beta that runs, and only the finished version of the list is taken, and only if exactly that beta runs.

Then it puts the program into `~/.local/share/nextural/versions/1.1.1/foehn` (or below `XDG_DATA_HOME`) and prints which Foehn to start. The folder `versions` is open to you alone, and the fence does not let the game see or change it. If it belongs to somebody else, is open to others, or lies in the game's folder or in `/tmp`, it is not used. On a Linux without Landlock there is no fence around the files, so a mod could change this folder like every other file of yours.

| File in `versions` | Holds |
|-|-|
| `current.txt` | one or two lines with a version and its SHA-256: the one to start, and the one to fall back to. The sum is compared at every start |
| `tries.txt` | how often the new version was started: `1.1.1 1`, `1.1.1 2`, or `1.1.1 ok` after the game ended with status 0 or 75 once |
| `state.txt` | the highest serial number of a list, and after a step back the beta it started from |

The button **Start again** ends the game with status 75, and `tools/play` then runs itself once more, with this check included. A Foehn that you start without `tools/play` does not offer the button.

A new version that was started twice and never ended well is given up, and the one before runs again. A damaged or missing one is put back from the files that the game has loaded, or skipped if they are gone. In the end there is always `bin/foehn` from your download. The reason stands in `~/.local/state/foehn/last.log`. If you stop the game with Ctrl+C in the terminal, that counts as a start that did not end well.

What a mod can still do if it has taken over the game: delete or damage the two files, or crash the game twice, and so stop an update. It can also lay a newer Foehn or a beta there without your yes, or lead a beta back to the finished version, but only with files that the owner of Nextural has signed.

With no version in the folder this costs less than 1 ms at a start, and about 4 ms with one, most of it for the SHA-256. The whole start up to the main menu took 2.42 s with a server that takes the connection and never answers, and 2.42 s with no server at all (median of 8 starts each, in turn, on a busy machine), because the game asks only after the main menu is there.

A Foehn that you built yourself, or that you start without `tools/play`, is never updated. It tells the loader no version, so nothing is loaded for it. `tools/play` and `bin/nextural-update` only change with a new download. `tools/nx-install install` and `uninstall` remove the folder `versions`, so the Foehn of the download runs after them.

`make test-update-foehn` at the top of the repository tries this with a key of its own: a good update, a program in place of the game that attacks these files with direct calls to Linux, eleven lists and archives that must be refused, versions that do not start, and a game that asks to be started again.

## Compared with Wine

Same copy of the game, same private display on the integrated graphics (Intel UHD of a Core i9-13950HX), 640x480, sound muted, five starts each in turn at the lowest priority on the efficiency cores, on a laptop that was busy with other work (load 7 to 12), 24 December 2026:

| | Foehn | Wine (Proton build) |
|-|-|-|
| window on screen after | 0.3 to 0.4 s | 1.5 to 1.9 s, once 7.8 s |
| main menu drawn after | 1.9 to 2.6 s | 3.3 to 4.0 s, once 10.8 s |
| memory at the menu, without graphics memory | 178 to 180 MB | 204 to 299 MB, all Wine processes together |
| processor time per frame | 2.4 to 3.0 ms | 2.7 to 3.1 ms |
| frames a second | 60 | 62 |
| longest gap between two frames | 19 ms | 21 to 30 ms |

The game makes at most about 60 steps a second and draws once per step, so the frame rate says that both keep up, not which is faster. The NVIDIA card was left alone and has not been measured.

In `tools/longrun` the program's own memory at the title stayed between 182 and 193 MB for 31 minutes and 13 rounds, and was 186 MB at the end after 185 MB in the first round, with 14 open files and 11 threads throughout. 160 of 169 samples showed 60 frames a second. The others were taken while more games ran on the same graphics; the longest gap between two frames was 85 ms. In Wine the same kind of round, four maps and a return to the title, adds about 17 MB each time, from 207 MB after the first to 431 MB after the fourteenth.

## How it works

| File | Job |
|-|-|
| `src/main.cpp` | maps images, binds imports, thread block, tracing |
| `src/seh.cpp` | `RaiseException`, `RtlUnwind`, processor faults, stack guard, the unhandled filter, crash report |
| `src/kernel.cpp` | threads, events, timers, locks, heap, virtual memory, modules, process |
| `src/files.cpp` | files, folders, searches, console |
| `src/beneath.cpp` | opens a path without leaving the game folder |
| `src/locale.cpp` | code page 1252: conversion, character classes, case, comparison |
| `src/fixes.cpp`, `src/address.h` | corrections to the game itself |
| `src/user.cpp` | window, pixel formats, WGL and timers, on SDL2 |
| `src/input.cpp`, `src/keys.inc` | messages, keyboard, mouse, cursor, gamepad |
| `src/gl.cpp`, `src/gl_names.inc` | OpenGL shims |
| `src/al.cpp` | binds OpenAL, or silent stand-ins when the library is missing |
| `src/modules.cpp` | loading DLLs, exports, thread-local storage |
| `src/kernel_dll.cpp` | KERNEL32, NTDLL, USER32 and random-number calls that only DLLs use |
| `src/msvcrt.cpp` | the C runtime for DLLs, on glibc |
| `src/winsock.cpp` | sockets |
| `src/fence.cpp`, `src/calls.h` | the fences of the game, the helper and curl: Landlock rules and filters for calls to Linux |
| `src/calls64.cpp` | the filter for curl, which is a 64-bit program |
| `src/fetch.cpp` | the helpers of Get mods and online play, and the nine functions that the mod loader calls, two of them for the version of Foehn and one to start the game again |
| `src/signin.cpp` | the helper of Sign in, and its three functions |

**Imports.** Each file has a table of names and functions. An import that no table has gets a small generated stub that stops the program and prints the import's name and caller. A traced import gets a stub that logs the call and then jumps to the real function.

**DLLs.** `LoadLibrary` and imports look in the game folder. A DLL is mapped at the address it asks for, or moved with its relocation table when that range is taken. Every offset and size in the file is checked against the size of the image before it is used, and nothing may change the header page after it was read, so a damaged or half-copied file is refused with a line that names it. Each section then gets its own page protection, because the mod loader refuses to write to pages that should be code. `DllMain` and the TLS callbacks run when the DLL loads and when a thread starts or ends. Names that only DLLs use sit in separate tables, and the game itself never sees them, so it takes the same paths with and without DLLs. Whether a caller is a DLL is decided by its return address. `steam_api.dll` is refused on purpose, which makes a real Steam install behave as if Steam were not running.

**Sockets.** A socket handle is a file handle, 0x30000 plus the Linux descriptor. Only IPv4 and IPv6 sockets can be made. Error codes, options and `select` are translated, everything else goes straight to Linux. `WSAEventSelect` works for arriving data only: one thread waits for all watched sockets with `epoll` and sets the event of the one that got something. The mod loader's network thread sleeps on that event.

**Calling conventions.** Windows code keeps the stack aligned to 4 bytes and Linux libraries expect 16, so everything is compiled with `-mincoming-stack-boundary=2`. OpenGL is stdcall in the game and cdecl on Linux: a template makes each shim from the prototype in the system headers, and `tools/gl-names` writes the list of names from the imports and strings of the game and the mod loader. OpenAL is cdecl on both sides and needs no shims. Its functions realign the stack themselves.

**Thread block.** 32-bit glibc uses `gs`, so `fs` is free. Each thread that runs game code gets its own block through `set_thread_area`, and the Windows default x87 control word (53-bit precision).

**Memory.** Foehn links at 0x24000000. The game needs 0x400000 to 0x1143000, moved DLLs go to 0x10000000 and up, and `VirtualAlloc` hands out regions from 0x60000000 upwards. `VirtualQuery` asks the kernel for one mapping (Linux 6.11 or newer) and reads all of `/proc/self/maps` on older kernels, which is much slower. `mmap` is turned off in malloc and only one arena is used, so the game's heap stays below 2 GB as it would on Windows. Allocations are zeroed and have 16 zero bytes after them, because the game scans at least one buffer for a terminator that is not part of it. `CRITICAL_SECTION` and the i386 `pthread_mutex_t` are both 24 bytes, so locks are stored in place. One bit per 16 bytes of address space records which heap blocks are live. `HeapFree` refuses anything else with error 87, as Windows does, because the game does free stale pointers.

**Corrections to the game.** `src/fixes.cpp` holds a table of small patches. Each is applied to the mapped image only when a hash of the bytes there matches, so another build of the game is left alone. There is one. When a game ends, the music stop routine frees its decoder but keeps the pointer, and the next music change closes the same decoder again. On Windows that reads memory that is usually still intact. With the Linux allocator the memory has been reused by then, and the second close freed live blocks: every "End Game" crashed at once or a little later. The patch clears the pointer. The return instruction inside the patched range stays where it was, because the routine jumps to it when no music is loaded, which is always the case with `SETMUTE 1`.

**Exceptions.** A fault arrives as a Linux signal on a separate signal stack. The handler rewrites the interrupted state so that the thread continues in the dispatcher on its own stack, with the Windows exception record and a full context (registers, x87, SSE). The dispatcher walks the `fs:0` chain as Windows does. `RaiseException`, `RtlUnwind` and resuming a context use the same path through an illegal instruction at a known address, so a handler that edits the context is always obeyed. Each handler call has its own guard frame, which is what makes nested and colliding unwinds work. The lowest 64 KB of each game stack are closed; touching them opens them and raises a stack overflow. A fault nobody handles goes to the game's last-chance filter, and without one Foehn prints the exception, the registers and the code addresses on the stack, and exits with 5. A fault on a thread that does not run game code ends the program. A background thread that faults while the game ends is stopped without a report, see below.

**The end of the game.** When the game ends, its main thread destroys all global data while its background threads still run. Two of them can be busy: the one that loads models and sounds in the first second, and the one that opens the next piece of music. The first one adds nodes to a tree that the main thread is taking apart, and the second one closes the music decoder at the same time as the main thread, so both free the same blocks. On Linux such a write or second free lands in memory that the allocator has reused, and the game ended with a report or with `corrupted double-linked list`. So from the moment the game is ending, Foehn keeps every block that the game gives back: nothing is reused, and late reads and writes hit the old block. The memory goes when the process ends. The moment is `timeEndPeriod`, which the game calls once, after its last pass through the main loop, or `UnregisterClass` without a window, when it is closed while the title still loads. Before that nothing is kept and every fault is reported, also in the last pass after the window has gone. A background thread that faults after it is stopped, and the main thread gets up to three seconds to finish as usual.

**Waiting.** Threads, events and timers share one table, one lock and one condition variable. Handles are 0x40000 and up, files 0x30000 and up, so a handle of one kind is never taken for the other.

**Files.** A Windows path is first reduced without touching the disk: slashes, `.`, `..`, trailing dots and spaces. It must then lie inside the game folder, either relative or as the absolute path the game was told (`GetModuleFileNameA`, drive `Z:` or none). Each part is matched exactly first and then without case. Foehn then goes down from the game folder one folder at a time, holds each one open, and never lets Linux follow a link: it reads the link itself and goes on from there (`src/beneath.cpp`). So a symbolic link that leads out of the folder is refused too, also when it appears between the check and the open. Links that stay inside work. The result is the same as that of the call `openat2` with `RESOLVE_BENEATH`, which the fence does not allow, and `tests/beneath.cpp` compares the two with 300,000 made-up paths, also for new files. A program that asks for a file that must not exist yet never gets one through a link. The game's searches skip links that lead out or lead nowhere. A search by a DLL (`FindFirstFileW`) names them as links without a size, so Nextural finds them in a mod and refuses it, as it does under Wine. DLLs and the files of the DLL C runtime are opened the same way. A name that starts with `\\?\` must go on with a drive letter. Only ordinary files can be opened, so a named pipe cannot make the game wait for ever. A refused path looks like a missing one to the game. `FOEHN_TRACE=files` shows every request. When the output is a terminal, control characters in the game's messages are shown as `?`, because names from a map end up in them.

**Input.** `PeekMessageA` takes one SDL event at a time and turns it into the Windows messages the game expects. `src/keys.inc` has one row per key: SDL scancode, Windows key code, scan code (0x100 marks an extended key) and the name for the options screen. A key is matched by the character it types first and by its position second, so letters follow the keyboard layout, as they do on Windows.

The game holds the mouse for looking around by hiding the cursor, clipping it and putting it back in the centre each step. Wayland allows none of that, so while a clip is set Foehn uses SDL relative mode, sends the motion as raw input, and keeps a cursor position of its own that `GetCursorPos` and `SetCursorPos` work on. The real cursor is moved there when the clip ends.

**Gamepad.** The game asks for `Xinput1_4.dll` once, at start, and reads the pad only through `XInputGetState`; it ignores the WinMM joystick data. So XInput is always present, `joyGetNumDevs` finds nothing, and the first SDL game controller is reported as pad 0 whenever it is plugged in. The main thread copies its state after each round of messages and the game's pad thread reads that copy.

**Window.** The game's fullscreen is a frameless window as large as the desktop. `SetWindowPos` recognises that and asks SDL for desktop fullscreen; anything else gets the frame its style asks for. The game asks for antialiasing after it has a window and then makes a second one. SDL fixes the pixel format when a window is created, so `wglChoosePixelFormatARB` tries each sample count on a hidden window and later windows use the highest that worked. The game goes on drawing for a moment after its window is destroyed when that happens during loading, so a destroyed window stays a valid handle and drawing to it does nothing. While the game is inactive its loop has no pause, so `PeekMessageA` sleeps 4 ms.

**Loading and `glFinish`.** The game calls `glFinish` while it loads a level. In Mesa that waits for the graphics card and then for the X server's message that the last picture was shown. Under Xwayland that message sometimes did not come, and the game stood still for good on the loading picture. Foehn puts a fence into the stream of commands instead and waits for that, so the game still waits until everything is drawn, but no longer for the X server. Without fences in the driver the real `glFinish` is called.

**Sound.** The game's OpenAL imports, all by name, point straight at `libopenal.so.1`, except the three described at the end of this paragraph, so mixing, resampling and device choice are OpenAL Soft's, as on Windows. The game opens the default device; on a desktop that is PulseAudio, or PipeWire through its PulseAudio server. `ALSOFT_LOGLEVEL=3` prints which driver was taken, `ALSOFT_DRIVERS=null` turns sound off. OpenAL's own threads never run game code: no callback is registered, neither the library nor PulseAudio's touches `fs`, and the game's 53-bit x87 setting is harmless there because the library calculates with SSE and restores the control word where it changes it. If no device opens, the game carries on without sound. When a new map brings new sounds, the game deletes the old buffers even if a source still holds them. OpenAL refuses that, and the game forgets the buffer, so every few maps cost some megabytes, on Windows and in Wine too. Foehn remembers the refused buffers and deletes them with the next ones, once nothing holds them. Nothing that still plays is cut off, and `alGetError` answers as before. `alcOpenDevice` empties that list.

## Known limits

- `steam_api.dll` is refused, so there are no Steam achievements and no overlay.
- "Get mods" needs `/usr/bin/curl` as a 64-bit program, version 7.63 or newer. Without it the page says so. On systems that keep curl elsewhere, such as NixOS, the page does not work.
- `LockFileEx` takes and tests locks at once or waits in the call; it knows no overlapped waiting.
- Needs Linux 5.6 or later.
- The most negative number divided by -1 is reported as a division by zero, and a privileged instruction as an access violation. Wine does the first as well.
- The code page is always 1252. The code page argument is ignored.
- A file that one program writes without `FILE_SHARE_WRITE` cannot be opened for writing, replaced or deleted by a second one, with error 32 as on Windows, because `flock` guards it. That is how the mod loader notices a second running game. Finer rules, such as `FILE_SHARE_DELETE` or a reader that is shut out, are accepted and not enforced.
- `GetTimeZoneInformation` gives the current offset only, without a daylight saving rule.
- `SetWaitableTimer` accepts a callback but never calls it, because the game never waits in an alertable state. Missed periods are collapsed into one.
- `ExitThread`, `SuspendThread` and the rest of the Win32 thread calls are missing, because the game does not import them.
- The process affinity request is accepted and ignored.
- `FreeLibrary` never removes a DLL, and `DllMain` gets no call when the program ends.
- Handlers given to `AddVectoredExceptionHandler` are accepted and never called.
- `longjmp` in a DLL does not run the exception frames it leaves.
- `%p` and `%ls` in the DLL C runtime print as Linux does.
- A file from `_fdopen` is a record of Foehn's own that names the file of glibc. MinGW's `fprintf` locks a file through a critical section that it expects 32 bytes after the start. In a file of glibc the end of the buffer lies there, so long output ran past the buffer and the game ended with `free(): invalid next size`.
- The mod loader also imports process, pipe, console, name lookup and file mapping calls that nothing in it uses. They are listed by `FOEHN_TRACE=imports` and stop the program if they are ever called. `make test-loader-foehn` at the top of the repository compares what the loader's own code calls with Foehn's tables.
- The "Windows" mouse method gets the same raw motion as "Raw", without the desktop's pointer acceleration.
- `GetSystemMetrics` reports one monitor, so the option to stretch over several monitors does not appear.
- On Wayland with display scaling the compositor scales the picture, because the window does not ask for native pixels.
- Typed text reaches the console as ASCII only, which is all it accepts.
- No gamepad rumble: the game never asks for it.
