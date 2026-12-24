# Security

**The security review of Nextural is not finished.** Until it is, use only mods from people you trust, and play only with people you trust. Faults that the review finds are repaired in later versions.

## Supported version

| Version | Repairs |
|-|-|
| the newest 1.0.x | yes |
| anything older | no |

Everybody should leave 1.0.0. The review found faults in it that a mod, a map, another player or code behind Foehn's fence could use, and 1.0.1 repairs them. On Linux, run `tools/nx-install install` of the new version again, also if you only make mods: it takes programs out of the game's folder that a mod could have replaced there.

## The review so far

The review goes in rounds. In each one, five reviewers attack the loader from different sides: scripts, the files of mods and maps, packets of other players, the saves and the installers, and Foehn. From the second round on, another reviewer repeats every fault before it counts. The review is finished when two rounds in a row find nothing. No round has been like that yet.

| Round | Looked at | Faults found | Of these serious | Repaired |
|-|-|-|-|-|
| 1, 24 December 2026 | the state before 1.0.0 | 35 | 4 | in 1.0.0, except one that is open. Round 2 got past three of the repairs. |
| 2, 25 December 2026 | 1.0.0 | 23 | 2 | in 1.0.1, all |
| 3, 25 December 2026 | 1.0.0 with the repairs of round 2 | 17 | 1 | in 1.0.1, except one that is open |
| 4, 25 December 2026 | 1.0.1 | 18 reported, being repeated now | none reported | not yet. It says that a few repairs of round 3 do not hold fully. |

The serious ones were a sound file, two maps and a model that made the game read or write outside its own data, a map that used up the memory, a mod with links that reached files outside its folder in Wine and Proton, and a script that got past a limit of the loader. No use of any of them against a player is known to us.

Two are open:

- A host who also has the join code of another session can pass on the Steam ticket of a player who joins him, and appear there under that player's name. We know no repair that can be tested without Steam. So join only hosts you know.
- After a fight with the monster Emperor Bloop the game reads memory that it has already given back when it loads the next map. That is a fault of the game itself, with and without mods. A crash is possible and was not seen in nine tries.

## Report a fault

Please report a security fault in private: open the [Security page](https://github.com/AtmospheresDream/Nextural/security) of the repository and choose **Report a vulnerability**. Only the maintainer sees the report. Do not open a public issue for it.

Say which version you use (it is on the **MODS** page and in the first lines of `mods/loader.log`), what somebody could do with the fault, and how to repeat it. A small mod, map or script that shows it helps most. Please do not attach files of the game.

## What the loader protects against

A mod and the other players in a session count as hostile. The loader is built so that they cannot:

- run programs or native code. A mod holds data files and Luau scripts, and never a DLL. Scripts are compiled by the loader itself, and ready-made bytecode is refused.
- read or write files outside the mod. Scripts have no file access apart from reading their own mod's texts and a small store that the loader writes. Paths with `..`, drives, links and Windows device names are refused.
- reach the network or the operating system. A script can only send messages with a fixed shape to the players of the running session.
- take the game down with a broken file. Pictures, sounds, models, maps and scripts are checked for size and structure before the game sees them, also files that only fit together, such as a model and its animation. Names in a map cannot lead out of the game's own folders for them, and only listed commands get into the game's own script language.
- hang the game or use up memory. Running time, memory, API calls, messages, pictures and the pieces that a map throws have limits, and a script that breaks its limits is stopped. That also holds while a script is compiled. The check of the files of all mods holds up the start of the game for about 3 seconds at most. Errors that another player's messages cause do not count against the mod.
- overwrite your normal saves or your Steam achievements. Both are kept apart while a mod is on. A store of a mod that cannot be read is kept as it is, and a host cannot make a player lose the store of a campaign.
- join your session without the join code. Every packet carries a check value made with the session's key.

These are the aims. The review that shows how well they are met is not finished.

## What it does not protect against

- **A replaced loader.** `wsteam.dll` is a program that runs with your rights. Take it only from the [releases page](https://github.com/AtmospheresDream/Nextural/releases) and compare it with `SHA256SUMS`. A "mod" that asks you to copy a DLL or start a program is not a Nextural mod.
- **Faults in the game itself.** The game was never made for files and packets from strangers. The checks block what is known to crash it. They cannot promise that nothing else does.
- **Listening in.** Packets between players are not encrypted. Somebody on the way can read them, and somebody who has the join code can join. The code contains the host's address.
- **A flood of packets.** The host drops them, but a flood larger than the connection still stops the game for everybody. The public address of the host is known to all who join.
- **A cheating player.** The host decides about monsters and level changes, but believes what the other players say about their own position and hits.
- **Annoying content.** A mod can still show rude pictures, make noise, or change the game so that it cannot be won.
- **Programs on your computer.** Anything that already runs with your rights can change the game and the loader.

`nextural-mcp`, the server for AI agents, writes only into its work folder and into mods that it installed itself. It does not protect you from what else an agent may do on your computer. On Linux do not start programs that you find in the game's folder. A mod that breaks out of the game could have put them there. The installer keeps its own tools outside that folder, and `tools/play` does not start from inside it.

Foehn, the program for Linux, keeps the game inside its folder when it opens files. It also puts a fence around the game: the game can start no programs, it cannot end, signal or trace your other programs, and it cannot change rights or times of files. On Linux 6.2 or newer it can read files only in its own folder, in `/tmp` and in the folders that hold the system, so your home folder, other disks and backups stay closed, whatever the path under which they appear. Of the devices it can open only those for graphics, sound and input, so not your other terminals. On an older Linux the files are open to it, and Foehn says so in its log.

That helps, but it is not a sealed box. The network, the display and the session bus stay open to the game's code, and it can see whether a file exists whose full name it knows. [What the game can reach](foehn/README.md#what-the-game-can-reach) has the details. On Windows and in Wine there is no such fence.

## Limits

The most important ones. [docs/spec/limits.md](docs/spec/limits.md) has all of them.

| What | Limit |
|-|-|
| File in a mod | 128 MiB |
| Files in a mod | 10,000, together 1 GiB, 16 folders deep |
| `mod.txt` | 64 KiB, 2,000 lines |
| Picture | 8,192 × 8,192, 256 MiB unpacked, all pictures of mods in one map together 1 GiB |
| Script memory | 32 MiB for each mod, 64 MiB if it asks for it, 128 MiB for all together |
| Script running time | 200 ms at the start, 20 ms for one event, 2 ms for each step of the game |
| Script calls into the game | 2,000 in one step |
| Mod store | 256 KiB |
| Packet | 1,200 bytes |
| Messages from one player | 256 in a second, 32 KiB in a second |
| Bad packets before a player is removed | 100 in 10 seconds |
| Players | 4, at most 8 |
