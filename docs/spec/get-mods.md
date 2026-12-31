# Get mods: the list, the archive, the folder

“Get mods” installs mods from the mod service into `mods/`. The loader trusts only the owner's key, whose public half is built in. It treats the service, storage and connection as untrusted.

The owner's list authorises a second list for public submissions. See [open-list.md](open-list.md) for its format and rules. This page covers how the game checks the lists and archives and installs a mod.

| Part | Where |
|-|-|
| Reading and checking the list, the archive and the release | `rust/src/get/list.rs`, `rust/src/get/archive.rs`, also used by the website and the publishing tool |
| Reading and checking the open list, and the text that an author signs | `rust/src/get/open.rs` |
| What the game remembers about makers, `modsget/makers.txt` | `rust/src/get/makers.rs` |
| Looking at `mods/`, unpacking, moving, recovering | `rust/src/get/place.rs`, with the disk calls in `src/get/place.c` |
| Functions and types for the loader | `src/get/nx_get.h`, with the Rust side in `rust/src/get/ffi.rs` |
| The page in the MODS menu | `src/get/page.inc`, included by `src/loader/mod_menu.c` |
| The job beside the game | `src/get/job.c`, `src/get/nx_job.h` |
| Reading the ZIPs in `mods/from_disk` | `rust/src/get/ffi/disk.rs` and `rust/src/get/archive/ordinary.rs` |
| Updates of Nextural and of the mods, see [update.md](update.md) | `rust/src/get/versions.rs`, `rust/src/get/update.rs`, `src/get/update.c`, `src/get/update.inc` |
| The connection | `src/get/fetch.c`, `src/get/nx_fetch.h`, and `foehn/src/fetch.cpp` on Linux without Wine |
| Signature code | `third_party/ed25519-compact`, copied from crates.io, sources unchanged |

## From disk

1. Get the ZIP from the [mod's page](https://nextural.dev/mods). To check the signature, save [index](https://nextural.dev/api/v1/index). For mods on the open list, save [open](https://nextural.dev/api/v1/open) as well.
2. Copy them into `mods/from_disk` in the game's folder. Keep the ZIP packed. The lists are named `index.txt` and `open.txt`, or `index` and `open` without an ending. If both are there, the game reads the one with `.txt`. Opening **MODS → From disk** makes the folder if it is missing.
3. Choose **MODS → From disk**, pick the ZIP and choose **Install** or **Update**. Choose **Enable** for a new mod. Start the game again if asked.

The page works without a connection. **Check again** reads the folder again. Leave just one ZIP per mod, up to 320 ZIPs at a time. The ZIP stays in the folder after installation. If the game is using the mod, the new copy waits for the next start. You can still unpack a mod by hand into `mods`.

The game checks the same signed lists as **Get mods**. The owner's signature covers the releases in `index`. For a mod in `open`, the game checks the site key authorised by `index` and the maker's signature. Each list lasts until its own `until` time. A damaged, expired or older list stops the install. Get a fresh copy and choose **Check again**. A ZIP with the same id and version as a listed release must match its size and SHA-256.

Without a list, or for an unlisted release, **From disk** accepts a ZIP up to 64 MiB. The open list still limits downloads to 32 MiB. Both allow 128 MiB unpacked, 32 MiB per file and 10,000 entries. It shows whether scripts run and whether they can send multiplayer messages. A script can change play for everyone even without sending messages. Choose **Install unsigned** only if you trust the file. The game records no maker for that copy. It keeps the old folder in `modsget/kept` and warns if old saves may no longer load. This page never updates Nextural itself.

To make your own ZIP, pack one mod folder named after its id, or pack the contents with `mod.txt` at the top. The game takes the folder name from the id. Use ordinary ZIP compression or store the files without compression. The game leaves out `__MACOSX`, `.DS_Store` and `Thumbs.db`. Include the main script and game data named in `mod.txt`. Put files in each map folder, including maps listed only in an episode. The entrance to an endless campaign needs no folder. From disk can check up to 16 required mods. If the game cannot read a ZIP name, use short, different names such as `mod1.zip` and `mod2.zip`, then choose **Check again**.

If a version is already waiting, restart to install that one first. If a move fails, the page names both folders. Allow writes to `mods` and the other folder it names, then restart. If the old copy is still in `modsget/old`, allow writes to `modsget/kept` and restart to finish the move.

## The list

One file of at most 65,536 bytes, UTF-8, line feeds only:

```
NXLIST1
sign = <key id> <signature>
<empty line>
<body>
```

- One or two `sign` lines with exactly this spacing and lower-case hex. A key id is the first 8 bytes of the SHA-256 of the 32-byte public key.
- Ed25519 (RFC 8032). The signed message is the 20 bytes `nextural mod list 1\n` followed by the body up to the end of the file. The words in front make sure that a signature made for something else never counts.
- The list is taken if at least one line has a known key and every line with a known key is right. Two lines exist so that a key can be changed: a new Nextural knows both keys, the list carries both signatures, and later the old one goes.
- The signature is checked before a single line of the body is read.

The body follows the line rules of [manifest.md](manifest.md). Unknown keys and unknown kinds of section are skipped, so an old Nextural can read newer lists. A known key that comes twice, is missing or has a bad value refuses the whole list, because a list with one wrong entry was not made by the tool that makes lists.

| Place | Key | Value |
|-|-|-|
| top | `format` | `1` |
| | `serial` | 1 to 4294967295, larger with every publication |
| | `made`, `until` | Unix seconds, `until` after `made` by at most 400 days |
| `[nextural <version>]`, at most once, before the mods | `loader`, `foehn` | Size and SHA-256 of an archive, one space between them: the newest finished Nextural |
| | `news` | What is new, 1 to 90 printable ASCII characters, optional |
| `[beta <version>]`, at most once, before the mods | `loader`, `foehn`, `news` | The same for the newest beta, `MAJOR.MINOR.PATCH-beta.N` with N from 1 to 65535. It is higher than the finished version in the same list, otherwise the whole list is refused. `1.1.1` is higher than every beta of 1.1.1 |
| `[open <key>]`, at most two, before the mods | `until` | The public key of the site in 64 hex digits, and until when it may sign open lists ([open-list.md](open-list.md)). Older versions skip the section |
| `[mod <id>]` | `title`, `author`, `about` | as in `mod.txt`, the last two are optional |
| `[release <id>]`, after its mod, newest first | `version`, `nextural` | `MAJOR.MINOR.PATCH`. `nextural` is the oldest version that can run it |
| | `made` | Unix seconds |
| | `size`, `unpacked`, `files` | bytes of the archive, bytes of all files, number of files |
| | `sha256`, `tree`, `manifest` | 64 hex digits each: archive, folder, `mod.txt` |
| | `saves_from`, `requires` | as in `mod.txt`, optional |
| | `page` | 64 hex digits, optional: the SHA-256 of the file about its page on the website. The game does not use it, and older versions skip it |

**Mods that need a beta.** On the owner's list, use `[beta_release <id>]` with the same fields as `[release <id>]`, but give `nextural` as a full beta version. For example, `nextural = 1.1.0-beta.11` allows beta.11, later betas and the finished 1.1.0. A plain `[release]` minimum of 1.1.0 still includes every beta of 1.1.0.

Keep both kinds together in descending order of the mod version. They share the limit of eight releases. Each mod needs at least one ordinary release because older readers skip the whole beta section. For Outposts they keep seeing 1.1.1. After updating, the game reads the same signed list again and offers 1.2.0. The open list accepts only ordinary releases.

**Old lists.** A signature stays valid for ever, so an attacker could show an old list with an old, weak version of a mod. Three things stand against that. The highest `serial` ever seen is kept in `modsget/state.txt` and a lower one is refused. The loader has a smallest `serial` built in. After `until` the list can be read, but nothing can be installed from it. Whoever deletes `modsget/state.txt` falls back to the built-in smallest serial.

**`tree`.** For every file in the mod folder, in byte order of the lower-case path: the lower-case path with `/`, a zero byte, 64 hex digits of the file's SHA-256, a line feed. SHA-256 over all of that. `log.txt`, `store.dat` and the folder `save` at the top are left out. A link, a file over the limits or a name that is not plain ASCII gives a hash that no release has. The one exception is a link that leads nowhere under Wine, because Wine does not show it to programs.

## The archive

These rules describe signed mod ZIPs. The two archives of Nextural itself follow the same rules for headers, sizes and sums, but hold exactly one file, `nextural/nextural.dll` or `nextural/foehn`, see [update.md](update.md). Neither kind is taken for the other: `check_archive` refuses every program, and `check_program` everything else.

A strict kind of ZIP, which a player can also unpack into `mods/` by hand. Whatever is not named here is refused:

- Every name is `<id>/<path>`. The path passes the rules of [vfs.md](vfs.md), which allow only the folders and file types that the loader reads. So there are no programs, libraries, device names, drive letters, `..`, backslashes, or names that Windows would change. `readme`, `license` and `credits` with `.md` or `.txt` may lie at the top. At most 16 folders deep.
- `<id>/mod.txt` is there once, spelled like that, reads without an error, and has the id and the version of the list.
- Names rise strictly in lower-case byte order. So no two names are equal or differ only in case. A folder is spelled the same way in every name, and no file has the name of a folder. There are no entries for folders.
- Stored or deflated. Flags, extra fields, comments, disk numbers and attributes are 0. This leaves no room for links, encryption or 64-bit sizes.
- The first header is at byte 0, the entries follow each other without a gap, then the directory, then the 22 bytes of the end record, then nothing. The two headers of an entry agree in every byte.
- A file unpacks to exactly the size that is stated, uses all its packed bytes and has the right CRC. The unpacker stops as soon as the stated size would be passed.

For unsigned ZIPs, **From disk** also accepts entries for folders, times and file attributes, comments and data descriptors. It checks both headers against the contents and counts even the files it leaves out towards the limits. It orders the paths before working out the folder hash. The same checks on paths within the mod and file types apply.

## Joining with the host's mods

A [session offer](net.md#session-offers) gives only ids, versions and full tree hashes. The Get mods worker checks installed folders first, including disabled mods. It ignores saves, store.dat and log.txt. It reads the signed lists only for missing versions. The owner's list may still carry an older release. The open list must have the requested release and a valid maker signature. An unavailable release or a changed tree blocks the join. The host cannot supply an address, filename or ZIP.

Only **Join with these mods** starts archive transfers. Use the usual signed archive reader, including the open list's smaller limits and program ban. Limit the whole set to 256 MiB in transfers and 512 MiB unpacked. Recheck local copies as well. A visit does not approve the maker for future installs.

Create a new `modsget/visit-xxxxxxxx` for the session with its own `active.txt` and `loadorder.txt`. Never move it into `mods`. Before discovery the new process consumes the private, checksummed `mods/visit.txt` once. Check its age, restart mode, order, selection and every tree. The limit is ten minutes even for a manual restart. There is no second automatic restart on a failed join.

A visit holds the usual shared lock and leaves pending installs alone. Its scripts have no access to the player's normal store through the load and save hooks. Co-op saves follow the existing co-op rules. Ordinary startup ignores the temporary folder and removes marked visit directories under the exclusive recovery lock. A crash or partial write therefore needs no restoration of the normal selection.

## Installing

1. The archive is in memory and stays there, so that nobody can change it between the check and the use.
2. The folder in `mods/` is hashed again. If it is no longer what the player saw, nothing happens.
3. There must be room for the files and 16 MiB more.
4. Size, then SHA-256, then all rules above, then the sums, `tree` and `mod.txt` against the list. Until here nothing was written. A mod of the open list has lower limits: 32 MiB for the archive, 128 MiB unpacked, 32 MiB for one file.
5. The files are written into the new folder `modsget/new-<n>`. A file that is already there is an error, never overwritten.
6. A note with the hash of the new folder goes to `modsget/ready/<id>.txt`. For signed releases the game records the maker in `modsget/makers.txt`. Then it moves the folder to `modsget/ready/<id>`.
7. If the mod is not loaded and no other game with mods runs, the folder moves in now, otherwise at the next start.

**Moving in.** The waiting folder is hashed once more and must match its note. `mods/<id>` goes to `modsget/old/<id>`, the new folder to `mods/<id>`. If the second step fails, the first is undone. The old folder is deleted only if its hash is that of a release in the list, or the one that the game itself put there from the same maker, and it holds no `store.dat` and no `save` folder. Otherwise it goes to `modsget/kept/<id>-<n>`, and nothing ever deletes that.

**Makers.** `modsget/makers.txt` holds who made a mod, as section 4 of [open-list.md](open-list.md) says. The rules:

- An installed folder counts as a mod of a maker only if its hash is the remembered one. A changed folder, a folder without a line and a missing file all mean that nothing is known, and then the page asks.
- The line is written before the folder moves in, and the one for the folder that is still there stays beside it. So there can be two lines for a mod, the newer one first, and whichever folder a cut leaves behind has its line.
- A mod of another maker, also from an author to the owner's list or back, replaces nothing without its own question. The old folder always goes to `modsget/kept/`.
- `nx_get_install` checks this again and refuses without `NX_GET_TAKE_MAKER`. The page alone is not trusted with it.
- The file has at most 16,384 lines and 1 MiB. A line that cannot be read is dropped.

**After a cut.** `nx_get_begin` runs before the mods are searched. It finishes or undoes every move that was cut off and removes what is left in `modsget/new-*`. At any moment, `mods/<id>` is the whole old folder, the whole new one, or missing for the time between two renames, and in the last case the next start puts it right.

**Several games.** `mods/use.lock` has two bytes that are locked. Every game with mods shares byte 0 for as long as it runs. After unpacking, the game takes byte 1 alone and checks the waiting folder and its note again. It holds that lock while it records the maker and queues the new folder. Refreshing the open list takes the same lock to check and remember its serial. It leaves a different waiting release in place. To move a folder into `mods` it also changes byte 0 from shared to alone. Because of byte 1, no other game can move anything in the moment of the change. The lock works between Windows programs, between Wine and Foehn, and is gone when a game ends in any way.

**Links.** The installer never follows or replaces a linked mod folder, including a Unix link under Wine. Mod authors often use these while working. If `mods`, `modsget`, `modsget/ready` or `modsget/old` is a link, the installer neither installs nor queues anything. At startup all four must be real folders before the loader moves files, finishes or rolls back an installation, or deletes anything.

The loader also leaves file links in `modsget` alone. It only deletes regular files because under Wine deleting a file link deletes its target. The page identifies the problem path, whether it's `mods/<id>`, `mods` or a folder in `modsget`.

## The page

**Get mods** is a button on the MODS page. It is there only if a key is built in, see "Keys" below. The page lists each mod with version, size and state, first the owner's, then those of the open list with "by NAME" in the place of version and size. That can be 64 and 256 mods, six on a page. A mod's own page has its text and one button.

| State in the list | Button on the mod's page |
|-|-|
| not installed | Install |
| installed | Enable, if the mod is still off |
| update | Update to 1.2.0. If the new version cannot load the old saves, the page says so and asks first |
| yours is newer | none |
| yours is different, because the player changed it or because the version is not in the list | Replace mine. The page asks first, and the player's folder goes to `modsget/kept/` |
| has another maker: the installed one came from somebody else, or its author has a new key | Take it from NAME. The page says so, and the old folder goes to `modsget/kept/` |
| ready, restart | Enable, if the mod is still off |
| needs Nextural 1.3.0 | none |
| cannot be read | none |
| is a link, or mods is a link | none. The page says which folder it is, and that it is left alone |

- Before the first mod of an author who has none on this computer, the page asks once: "Your first mod by NAME.", what the site checks and what it does not, and **Install**. The **Back** button leaves the question. The questions about a folder that is replaced and about saves come after it, if they apply.
- If the open list cannot be loaded or is refused, the owner's mods are there as always, and below them stands "Mods by other makers cannot be loaded now." The reason is in `mods/loader.log`. Coming to the page again loads both lists again.
- If a mod has `requires` in the list and one of these mods is missing, off or in the wrong version, the page says so before and after the install, for example "Needs Horde Co-op 1.1.0 or newer." or "Needs Horde Co-op, which is not enabled yet." It names one mod at a time, the first that is not right, and the next one when that is settled. It installs nothing by itself, and **Install** works all the same.
- Choose **Enable** under Get mods or on the mod's page under **MODS**. A new folder appears in both lists before a restart. After an install or update the menu reads the manifests again and checks the order and requirements with the normal loader. For a replacement waiting in `modsget/ready` it keeps the signed release details even if a later request for the list fails. It checks the folder against the installation record and the signed release, then checks the manifest. This does not move the folder or run its scripts. The normal checks on the folder still run when it moves in.
- When joining a friend, finish the changes before you restart. **Multiplayer** shows what still needs doing. **Start & join** starts the game again once and tries the same code. If the host also sent a different order, **Use the host's order** does both jobs. See [what the joiner reads](net.md#what-the-joiner-reads).
- The page loads nothing from the network before the player opens it. Updates have a page and a choice of their own ([update.md](update.md)), and the two share the job: while it loads an update, this page shows how far it is. Each time the player comes to the page from MODS, the mods in `mods/` are looked at again, and the list is loaded again if it is older than five minutes or could not be loaded before. While the page stays open, nothing is loaded by itself.
- If the server does not hand out an archive, the job loads the list again. If the version is no longer in it, the page says so and shows the new list.
- "You have 1.0.0" stands on the page of an older, newer or different mod. The line is missing when the version cannot be read from `mod.txt`.
- The player may leave the page, the menu and the level while a mod is on its way. The page shows how far it is. **Stop** works at any time until the folder moves in.
- An update that the job loaded by itself has the state "ready, restart", like any other mod that waits for the next start.
- The words are the ones in `content/game.json` of the website, where a test checks them for length and letters.

## The job

One thread does one thing at a time: load and check both lists, load and install one mod, or go through all updates, from the list to the last mod. It never touches the game or the menu. The menu asks `nx_job_look` once per frame, which waits for nothing: bytes, phase and stop sign are atomic numbers, and the results are read only after the thread has ended. The thread runs below normal priority.

The open list is loaded right after the owner's and only if that one names a site key that is still good. The page sees the two together or, if the open one failed, the first alone. A job that looks for updates loads it only if a mod of the open list is installed, and never the hour after it asked the server, because then it reads the owner's list that it has kept. It counts the updates it finds among open mods as ones that ask first and loads none of them ([update.md](update.md)).

When the game ends, the job gets the stop sign and two seconds. If it needs longer, it ends with the game. What it leaves is only in `modsget/`, and the next start clears that up.

## The connection

On Windows and Wine it is WinHTTP, loaded from the system folder when the page is opened, not at the start. In Foehn it is the helper that is described in `foehn/README.md`. Both give the same errors.

WinHTTP has TLS 1.2 from Windows 7 on. Windows Vista has none, so there the transfer ends with `NX_FETCH_TOO_OLD` before anything is sent, and the page says "This Windows is too old for a safe connection" / "to nextural.dev. Open the site in a browser." Older TLS is not tried, because the certificate and the sign-in would no longer be safe with it. `winhttp.dll` is loaded by its full path, because the search flag for the system folder needs an update (KB2533623) on Vista and 7.

| Rule | Value |
|-|-|
| Addresses | `https://nextural.dev/api/v1/index`, `https://nextural.dev/api/v1/open` and `https://nextural.dev/files/<sha256>.zip`, nothing else |
| TLS | 1.2 or 1.3, and the certificate must be right |
| Answer | Only status 200. A redirect is an error and is not followed |
| Size | The list 65,536 bytes, the open list 524,288 bytes, an archive exactly what the signed list says. The transfer ends at the first byte too many |
| Time | 10 s for connecting, 20 s for each list, 15 minutes for an archive and at least 20 KiB in every 20 s |
| Sent about the player | Nothing. The agent name is `Nextural`, without a version. There are no cookies and no logins, also not at a proxy |

In Foehn, `nx_fetch_foehn` also tells the job which Foehn runs, from the function `FoehnBuild` in its kernel32. Nothing is sent for that.

WinHTTP runs in its asynchronous mode, because only then can a transfer that hangs be stopped at once.

## Keys

`src/get/nx_get_keys.h` holds the public keys. With `NX_GET_KEY_COUNT 0` the buttons **Get mods** and **Updates** are missing, nobody is asked about updates, `modsget/` is not made and WinHTTP is not loaded.

`make win32 GET_TEST=/path/nx_get_test.h` builds one file more, `build/get-test/wsteam.dll`, with another address and another key. It is for tests with a local service, says TEST on the page, writes the frame times beside a job to `mods/loader.log`, and holds the text `NX_GET_TEST_BUILD`, which `tools/release_scan` refuses. The website's `npm start` writes such a header to `.local/state-<port>/seed/nx_get_test.h`.

## What this does not do

- It does not judge what a mod does. A mod from the list runs with the same rights as one that was copied by hand, see [sandbox.md](sandbox.md).
- Another program of the same user can change `mods/` at any time, before and after.
- The site checks the files of an open mod and nobody plays it. What a stolen key of the site or of an author can do is in section 6 of [open-list.md](open-list.md).
- A stolen owner key can sign anything, also a program that runs on the computer of everybody who updates by himself. Only a new Nextural without that key helps, and the players have to get it by hand.

## Tests

| Command | What runs |
|-|-|
| `make test-get` | The job with a made-up connection, a made-up core and a clock that is moved, under the thread checker: every state, stop in every state, a list that is too old, a version that was withdrawn, the end of the game in the middle. The open list: loaded, not offered, damaged, stopped, and never without the owner's list. Also updates: the choices, the hour, betas, the way back, a changed mod, a mod that would lose saves, a version that did not start, and an open mod that is never updated by itself |
| `make test-loader-features` | The pages Get mods and Updates, and the questions about new versions: every state and every message, the questions about makers, 320 mods, the longest names, no two texts over each other, no button without a key |
| `make test-rust` | The vectors of RFC 8032, a list signed by Node, every byte of a list changed, every bit of an archive changed, about a hundred bad names, bad headers, bad sizes, random damage, and the install with a made-up disk that is full or stops at any call, with a second stop during the recovery. The open list: the examples in `tests/get/data/open`, twenty lists that must be refused, a full one, and makers with a stop at every call. Also an update of Nextural that is stopped at every call: `current.txt` always names a whole file |
| `make test-place` | The same functions on a real disk, with the address checker on: links, also a start and an install with links in `modsget`, six games at once, 150 games that die at a random moment. An open mod: installed, updated, from another maker, without `makers.txt`, with a program in the archive |
| `make test-place-wine` | The Windows build under Wine, without the random deaths. The starts with a link run a second time with the check for Unix links switched off, as on Windows |
| `make test-place-foehn` | The Windows build in Foehn behind its fence, also beside a Linux process that holds the lock. Needs `make -C foehn build/foehn build/load.exe` first |

`NX_GET_FUZZ=1000000 cargo test --release get::` in `rust/` makes the random damage longer. `NX_GET_WRITE=1 cargo test fixtures` writes the files in `tests/get/data` again after a change of the format. Their key is a throwaway one, made from a fixed seed in the test. The files in `tests/get/data/open` have a page of their own, [README.md](https://github.com/AtmospheresDream/Nextural/blob/main/tests/get/data/open/README.md).
