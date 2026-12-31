# Security

**The security review of Nextural is not finished.** Until it is, use only mods from people you trust, and play only with people you trust. Faults that the review finds are repaired in later versions.

## Supported version

| Version | Repairs |
|-|-|
| the newest 1.5.x | yes |
| the newest 1.0.x | yes |
| the newest 1.1 beta | update to 1.5.1 |
| anything older | no |

Everybody should leave 1.0.0 and 1.0.1. The review found faults in them that a mod, a map, another player or code behind Foehn's fence could use, and 1.0.2 repairs them. On Linux, run `tools/nx-install install` of the new version again, also if you only make mods: it takes programs out of the game's folder that a mod could have replaced there.

1.0.x, 1.1.0-beta.1 and 1.1.0-beta.2 cannot update themselves, so you install the next version by hand one last time. After that the game asks when a repair is out, and loads it when you say yes.

## The review so far

The review goes in rounds. In each one, five reviewers attack the loader from different sides: scripts, the files of mods and maps, packets of other players, the saves and the installers, and Foehn. From the second round on, another reviewer repeats every fault before it counts. The review is finished when two rounds in a row find nothing. No round has been like that yet. The repairs of round 7 had only the small eighth look below.

| Round | Looked at | Faults found | Of these serious | Repaired |
|-|-|-|-|-|
| 1, 24 December 2026 | the state before 1.0.0 | 35 | 4 | in 1.0.0, except one that is open. Round 2 got past three of the repairs. |
| 2, 25 December 2026 | 1.0.0 | 23 | 2 | in 1.0.1, all |
| 3, 25 December 2026 | 1.0.0 with the repairs of round 2 | 17 | 1 | in 1.0.1, except one that is open |
| 4, 25 December 2026 | 1.0.1 | 17 | none | in 1.0.2, except a part of one. A few were ways around repairs of rounds 2 and 3. |
| 5, 25 December 2026 | 1.0.1 with the repairs of round 4 | 14 | none | in 1.0.2, except the open one in the game itself and a part of one. Again a few were ways around earlier repairs. |
| 6, 25 December 2026 | 1.0.1 with the repairs of round 5 | 19 | 1 | in 1.0.2, all |
| 7, 25 December 2026 | 1.0.1 with the repairs of round 6 | 13 | none | in 1.0.2. The eighth look found gaps in five of these repairs, see below. |

The serious ones were a sound file, two maps and a model that made the game read or write outside its own data, a map that used up the memory, a mod with links that reached files outside its folder in Wine and Proton, and two ways for a script to get past a limit of the loader. No use of any of them against a player is known to us.

Two are open, and a part of another:

- A host who also has the join code of another session can pass on the Steam ticket of a player who joins him, and appear there under that player's name. We know no repair that can be tested without Steam. So join only hosts you know. From 1.1.0-beta.7 on this is only left for direct connections and forwarded ports, because the game asks for no ticket on the other ways.
- After a fight with the monster Emperor Bloop, and now and then also without one, the game reads memory that it has already given back when it loads the next map. That is a fault of the game itself, with and without mods. A crash is possible. We saw none in the game as it is, only under a test tool that takes such memory away at once.
- On Linux, `LD_LIBRARY_PATH` or `LD_PRELOAD` with an empty or relative entry lets every program that you start from inside the game's folder take libraries from there, also Foehn. `tools/play` removes such entries, but only once it runs. Do not set them that way.

### What is new in 1.5.0

Online play with a short code, **Get mods**, **Sign in** and updating are newer than the rounds in the table, and so is most of the new co-op. Each was attacked on its own while it was built, and what was found there and mattered is repaired, but the rounds above do not cover them. None of it was tried on a real Windows computer. Before 1.1.0-beta.4 we tried updating only with a server and a key of our own.

### The eighth look, 26 December 2026

This was a small one: only the repairs of round 7 were looked at. It found one fault that could end a session, which is repaired in 1.0.2:

- The messages of a joined player could get a busy but honest script of the host stopped. The time that other players cause now has an account of its own, and their messages wait before it is full.

It also found small faults that are still open, most of them in repairs of round 7. None of them lets a mod or a player change files or run programs. The two that matter for you: a player can still choose a name that looks much like that of another, and code that has broken out of a mod on Linux can still find out when you type in another window, though not what.

## Report a fault

Please report a security fault in private: open the [Security page](https://github.com/AtmospheresDream/Nextural/security) of the repository and choose **Report a vulnerability**. Only the maintainer sees the report. Do not open a public issue for it.

Say which version you use (it is on the **MODS** page and in the first lines of `mods/loader.log`), what somebody could do with the fault, and how to repeat it. A small mod, map or script that shows it helps most. Please do not attach files of the game.

## What the loader protects against

A mod and the other players in a session count as hostile. The loader is built so that they cannot:

- run programs or native code. A mod holds data files and Luau scripts, and never a DLL. Scripts are compiled by the loader itself, and ready-made bytecode is refused.
- read or write files outside the mod. Scripts have no file access apart from reading their own mod's texts and a small store that the loader writes. Paths with `..`, drives, links and Windows device names are refused.
- reach the network or the operating system. A script can only send messages with a fixed shape to the players of the running session.
- take the game down with a broken file. Pictures, sounds, models, maps and scripts are checked for size and structure before the game sees them, also files that only fit together, such as a model and its animation. Names in a map cannot lead out of the game's own folders for them, and only listed commands get into the game's own script language.
- hang the game or use up memory. Running time, memory, API calls, messages, pictures, sounds and the pieces that a map throws have limits, and a script that breaks its limits is stopped. That also holds while a script is compiled, and for several scripts that only together slow the game down or take turns. The check of the files of all mods holds up the start of the game for about 3 seconds at most, also when a single file takes long, and the search for missing files of maps for one to three more. What was not checked by then is checked when the game asks for it, so a mod with very large files can still make a map load for several seconds longer. After the check the loader reads every file of the mods that are on once, to find out whether two players have the same ones. That takes about 5 seconds for 1 GiB, the most that one mod may hold. What other players cause, with messages, by joining and leaving or by what they kill and use, does not count against the mod.
- overwrite your normal saves or your Steam achievements. Both are kept apart while a mod is on. A store of a mod that cannot be read is kept as it is, and a host cannot make a player lose the store of a campaign.
- join your session without the join code. Every packet carries a check value made with the session's key.

These are the aims. The review that shows how well they are met is not finished.

## What it does not protect against

- **A replaced loader.** `wsteam.dll` and `nextural/<version>/nextural.dll` are programs that run with your rights. Take them only from the [releases page](https://github.com/AtmospheresDream/Nextural/releases), or from the page **Updates** in the game, and compare the download with `SHA256SUMS`. A "mod" that asks you to copy a DLL or start a program is not a Nextural mod.
- **Faults in the game itself.** The game was never made for files and packets from strangers. The checks block what is known to crash it. They cannot promise that nothing else does.
- **A stolen key.** Nextural can load new versions of itself from 1.1.0-beta.3 on. It takes only what is in the list that the maintainer has signed on his own computer, and never a file with another check sum. It goes to a lower version only if you press the button that leads from a beta back to the finished version of that list. So a break-in at nextural.dev is not enough. But whoever steals the key can run a program on the computer of everybody who chose **By itself** or accepts an update. The key file can have a password. If you do not want to depend on that, choose **Never** and take new versions from the releases page.
- **Listening in.** Packets between players are not encrypted. Somebody on the way can read them, and somebody who has the join code can join. On the relay, that includes Cloudflare.
- **Your IP address, in part.** With a short code the games play through Steam or through a relay of Cloudflare, and no player sees your address. Valve or Cloudflare sees it, and nextural.dev sees it when you host or join. The address of the relay can hint at the part of the world you are in. While Steam runs, the others can see your SteamID. The other side sees your address if you say yes to a direct connection, if you host with a forwarded port or if you join with a long code. The long code contains the address of the host. The game asks each time before it opens such a connection.
- **A flood of packets.** The host drops them, but a flood larger than the connection still stops the game for everybody. Who joins with a short code does not learn the address of the host. A flood can then only go to the relay, and the host's game takes another relay address up to three times an hour. With a direct connection or a forwarded port the address of the host is known to all who join that way.
- **A cheating player.** The host decides about monsters and picks the maps, but believes what the other players say about their own position and hits. A player who says he reached the exit starts the wait set by the host. A player who says the map itself ended the level can still end it for everyone at once. In that case the host sees no name. The host can remove a player with **Kick** on the Multiplayer page. The game adds a number to a repeated name or a prefix to matching verified names. A name that only looks much like another, such as one with a full stop behind it, is not noticed.
- **Annoying content.** A mod can still show rude pictures, make noise, or change the game so that it cannot be won.
- **Programs on your computer.** Anything that already runs with your rights can change the game and the loader.

`nextural-mcp`, the server for AI agents, writes only into its work folder and into mods that it installed itself. For a test run it also moves your list of mods aside inside `mods/`, and moves it back afterwards. If that fails, the next start of the server or the next test run does it. If you have switched on other mods by then, your new list stays and the old one lies beside it. It does not protect you from what else an agent may do on your computer. On Linux do not start programs that you find in the game's folder. A mod that breaks out of the game could have put them there. The installer keeps its own tools outside that folder, and `tools/play` does not start from inside it. A new Foehn that the game has loaded lies there only as data. `bin/nextural-update` checks its signature again, outside the fence, before it is used. The same goes for `/tmp`, so do not unpack Nextural there.

Foehn, the program for Linux, keeps the game inside its folder when it opens files. It also puts a fence around the game: the game can start no programs, it cannot end, signal or trace your other programs, it cannot change rights or times of files, it cannot build a world of its own with other files in it, it cannot read the most direct counters that tell when you type in other programs, and it cannot reach the terminal that started it. On Linux 6.2 or newer it can read files only in its own folder and in the folders that hold the system, so your home folder, other disks and backups stay closed, whatever the path under which they appear. Of the devices it can use only those for graphics, sound and input, so not your other terminals or a camera. Before Linux 6.2 the files are open to it, and Foehn says so in its log. The game also sees every environment variable that it was started with. So do not start it from a shell that exports passwords or access tokens.

That helps, but it is not a sealed box. The network, the display and the session bus stay open to the game's code, and it can see whether a file exists whose full name it knows. [What the game can reach](https://github.com/AtmospheresDream/Nextural/blob/main/foehn/README.md#what-the-game-can-reach) has the details. On Windows and in Wine there is no such fence.

## Limits

The most important ones. [docs/spec/limits.md](docs/spec/limits.md) has all of them.

| What | Limit |
|-|-|
| File in a mod | 128 MiB |
| Files in a mod | 10,000, together 1 GiB, 16 folders deep |
| `mod.txt` | 64 KiB, 2,000 lines |
| Picture | 8,192 × 8,192, 256 MiB unpacked, all pictures of mods in one map together 1 GiB |
| Sounds | all sounds of mods in one map together 512 MiB unpacked |
| Script memory | 32 MiB for each mod, 64 MiB if it asks for it, 128 MiB for all together |
| Script running time | 200 ms at the start, 20 ms for one event, 2 ms for each step of the game, and all scripts together half of the time over some seconds |
| Script calls into the game | 2,000 in one step |
| Mod store | 256 KiB |
| Packet | 1,200 bytes |
| Messages from one guest | 256 a second, 32 KiB a second |
| Messages from the host with co-op | 496 a second, 104 KiB a second |
| Broken packets and messages before a player is removed | more than 100 in 10 seconds |
| Players | 8 including the host |
