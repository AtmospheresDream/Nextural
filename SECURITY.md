# Security

**The security review of Nextural is not finished.** Until it is, use only mods from people you trust, and play only with people you trust. Faults that the review finds are repaired in later versions.

## Supported version

| Version | Repairs |
|-|-|
| 1.0.x | yes |
| anything older | no |

## Report a fault

Please report a security fault in private: open the [Security page](https://github.com/AtmospheresDream/Nextural/security) of the repository and choose **Report a vulnerability**. Only the maintainer sees the report. Do not open a public issue for it.

Say which version you use (it is on the **MODS** page and in the first lines of `mods/loader.log`), what somebody could do with the fault, and how to repeat it. A small mod, map or script that shows it helps most. Please do not attach files of the game.

## What the loader protects against

A mod and the other players in a session count as hostile. The loader is built so that they cannot:

- run programs or native code. A mod holds data files and Luau scripts, and never a DLL. Scripts are compiled by the loader itself, and ready-made bytecode is refused.
- read or write files outside the mod. Scripts have no file access apart from reading their own mod's texts and a small store that the loader writes. Paths with `..`, drives, links and Windows device names are refused.
- reach the network or the operating system. A script can only send messages with a fixed shape to the players of the running session.
- take the game down with a broken file. Pictures, sounds, models, maps and scripts are checked for size and structure before the game sees them, and only listed commands get into the game's own script language.
- hang the game or use up memory. Running time, memory, API calls and messages have limits, and a script that breaks them is stopped.
- overwrite your normal saves or your Steam achievements. Both are kept apart while a mod is on.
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

`nextural-mcp`, the server for AI agents, writes only into its work folder and into mods that it installed itself. It does not protect you from what else an agent may do on your computer. Foehn, the program for Linux, keeps the game inside its folder when it opens files. On Linux 6.2 or newer it also fences the game off from the files in your home folder and lets it start no programs. That helps, but it is not a sealed box: the network, the display and the session bus stay open to the game's code.

## Limits

The most important ones. [docs/spec/limits.md](docs/spec/limits.md) has all of them.

| What | Limit |
|-|-|
| File in a mod | 128 MiB |
| Files in a mod | 10,000, together 1 GiB, 16 folders deep |
| `mod.txt` | 64 KiB, 2,000 lines |
| Picture | 8,192 × 8,192, 256 MiB unpacked |
| Script memory | 32 MiB for each mod, 64 MiB if it asks for it, 128 MiB for all together |
| Script running time | 200 ms at the start, 20 ms for one event, 2 ms for each step of the game |
| Script calls into the game | 2,000 in one step |
| Mod store | 256 KiB |
| Packet | 1,200 bytes |
| Messages from one player | 256 in a second, 32 KiB in a second |
| Bad packets before a player is removed | 100 in 10 seconds |
| Players | 4, at most 8 |
