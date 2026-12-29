# Nextural

Nextural is an unofficial mod loader for **Zortch**. It puts a **MODS** button in the game's main menu. With it you can:

- play new campaigns and levels made by others, each with its own saves,
- play the normal game, a campaign or a co-op mod together with friends,
- change textures, sounds, music, weapons, pick-ups, how you move and the health of monsters, or write scripts of your own.

You need your own copy of Zortch. Nextural holds no files of the game, and your normal saves stay as they are.

> **The security review of Nextural is not finished. Only use mods from people you trust, and only play with people you trust.** [SECURITY.md](SECURITY.md) says what the loader protects you from and what not.

## Install

**1.1 is a beta for now.** This page describes the beta, [1.1.0-beta.8](https://github.com/AtmospheresDream/Nextural/releases/tag/v1.1.0-beta.8), with online play and Get mods. The last finished version is [1.0.2](https://github.com/AtmospheresDream/Nextural/releases/tag/v1.0.2).

Get the archive for your computer from the [releases page](https://github.com/AtmospheresDream/Nextural/releases) and unpack it into a folder of its own, not into the game's folder. Close the game first.

### Windows

You need Windows Vista with Service Pack 2, Windows 7 with Service Pack 1, or a newer Windows, 32-bit or 64-bit, on a processor with SSE2 (Pentium 4, Athlon 64 or newer). On the two old ones [a few things are different](#windows-vista-and-windows-7).

1. Unpack all of `nextural-1.1.0-beta.8-windows.zip` into a new folder of its own. Do not unpack it into the game's folder, and do not start the installer from inside the ZIP file.
2. Double-click `install.cmd`. It looks for the game in your Steam libraries, next to its own folder, on the desktop and in `C:\Games`. If it does not find it, drag `Zortch.exe` from the game's folder onto the file `install.cmd`. In Steam, a right-click on Zortch and **Manage → Browse local files** opens that folder.
3. Start the game in Steam as usual. **MODS** is at the bottom right of the main menu.

Windows may warn about a file from the internet, because the files are not signed. `install.cmd` is a short text file, so you can read it first. Then choose **Run**, or from Windows 8 on **More info** and **Run anyway**.

If the installer cannot change the game's folder, right-click `install.cmd` and choose **Run as administrator**. It still knows the folder.

By hand it is three steps in the game's folder, the one with `Zortch.exe`:

1. Rename `wsteam.dll` to `wsteam_orig.dll`.
2. Copy the `wsteam.dll` and the folder `nextural` of Nextural there.
3. Make a folder named `mods` there.

### Windows Vista and Windows 7

So far Nextural has only been tried in Wine set to these two, not on a real computer with them. If you have one, tell us how it goes and add `mods/loader.log`.

- Windows Vista has no TLS 1.2 by itself, and a safe connection to nextural.dev needs it. So on Vista the game cannot open **Get mods**, look for updates, host or join with a short code, or link an account, and Quarry and `nextural-publish` cannot publish. You can [install mods from disk](#install-mods-from-disk), run the installer of a new version by hand and play together with **Host with a forwarded port** and the old join code.
- Microsoft's update [KB4056564](https://www.catalog.update.microsoft.com/Search.aspx?q=KB4056564) for Windows Server 2008 may add TLS 1.2 to Vista. We have not tried it, so please [tell us](https://github.com/AtmospheresDream/Nextural/issues) if it works for you.
- Internet Explorer on Vista lacks TLS 1.2 too, so it cannot open nextural.dev. Firefox 52.9 ESR, the last one for Vista, brings its own.
- There is no way back from this beta to 1.0.2 on Vista and 7, because 1.0.2 needs Windows 8.
- Windows 7 has TLS 1.2. If the game says that the connection is not safe, install the updates of Windows and set the clock.
- If the download page does not open in the browser of the old computer, load the ZIP file on another one and copy it over.
- Notepad shows some text files as one long line there, for example `mod.txt` and `loader.log`. WordPad shows them right.
- Quarry, the map editor, needs OpenGL 2.1 or later. It tries OpenGL 3.3 first. If the window looks wrong, try `quarry.exe --gl21`.

### Linux, with Steam and Proton

Unpack `nextural-1.1.0-beta.8-linux.tar.gz` in your home folder, open a terminal in the new folder and run:

```bash
tools/nx-install install
```

If it does not find the game, name the folder: `tools/nx-install install "/path/to/Zortch"`. Then start the game in Steam as usual.

Do not unpack it in `/tmp`. The game may write there, so a bad mod could replace the programs before you install them. If the archive or its folder has been in `/tmp` while the game ran, download it again.

### After an update or a repair of the game

Steam's **Verify integrity of game files** puts the original `wsteam.dll` back. Run the installer again afterwards. Nextural knows one version of the game, Steam build 17658549. With any other version it changes nothing, the game runs as normal, and there is no **MODS** button.

### Updates

When a new version is out, the main menu asks: **Update** or **Later**. After **Update** the game loads and checks it, and **Start again** brings you back with the new version. Your mods from **Get mods** are updated with it.

A beta asks too, and says that it is one. Betas are less tested, and to play together both players need the same version. **Later** asks again at another start, **Not this one** skips that beta, and **Never ask about betas** switches these questions off. A beta is never loaded without your yes. If you have one and want the finished version back, choose **MODS → Updates → Back to** and its number. If that button is missing, run the installer of the finished version.

The same page has three choices. **Ask me** is the one at the start. **By itself** loads finished versions and mods while you play and uses them from the next start on. **Never** does not look for anything. The game loads a signed list from nextural.dev for it, at most once an hour, and sends nothing about you. If it could not reach the server, it can ask again at a start five minutes later. nextural.dev sees your IP address, like every web server.

If a new version does not reach the main menu twice in a row, the one before runs again. In Foehn, only a game that was started with `tools/play` uses a new version of Foehn. The small `wsteam.dll`, the installer and `tools/play` themselves only change when you run the installer of a new download.

1.0.x, 1.1.0-beta.1 and 1.1.0-beta.2 cannot do this. From them you run the installer of a new download by hand one last time.

## Your first campaign

[Outposts](https://github.com/AtmospheresDream/Nextural/tree/main/examples/outposts) has nine levels in three episodes. It is a download of its own, on [nextural.dev](https://nextural.dev/mods/outposts) or in the game under **MODS → Get mods**. Get mods needs no unpacking.

1. Unpack it into the `mods` folder in the game's folder, so that `mods/outposts/mod.txt` exists.
2. Start the game and choose **MODS → Outposts → Enable**. Close the game and start it again.
3. Choose **MODS → Campaigns → Outposts**. Pick an episode and a skill, then **New**.

**Bottomless** is already there: the installer puts this campaign without an end into `mods`, and if you install by hand, copy it there from `examples/bottomless`. An update replaces it, unless you changed something in its folder. Switch it on under **MODS → Bottomless → Enable**, start the game again and choose **MODS → Campaigns → Bottomless → New** for floors that nobody has seen before, each harder than the last. **Continue** and **Slots** bring you back to your own floors. Bottomless has been played much less than the rest, so expect rough floors.

## Install mods from disk

1. Download the ZIP from the [mod's page](https://nextural.dev/mods) on any computer. For a signature check, save [index](https://nextural.dev/api/v1/index) too. For a mod by another maker, also save [open](https://nextural.dev/api/v1/open).
2. Copy the files to `mods/from_disk` in the game's folder. Leave the ZIP packed. The lists may be called `index` and `open`, or `index.txt` and `open.txt`.
3. Choose **MODS → From disk**, pick the ZIP and choose **Install** or **Update**. Enable a new mod and start the game again.

The ZIP stays there. For an update, take the old ZIP out first and choose **Check again**. If you make your own ZIP, put `mod.txt` at the top or in a folder named after the mod id. If the game cannot find a signature for your ZIP, it tells you what the mod can do and asks before it installs anything. Only agree if you trust the file. You can still unpack a mod into `mods` by hand.

## Play with mods

- **Install a mod:** put its folder into `mods`, so that `mods/<name>/mod.txt` exists. If something is wrong with it, **MODS → Not loaded** names it and says what to do. `examples/hello_world` in the download is the smallest mod to try: it greets you in every map.
- **Turn it on or off:** choose it under **MODS**, then **Enable** or **Disable**. A change always needs a restart of the game.
- **Campaigns** are under **MODS → Campaigns**. **Continue** loads the newest save, **Slots** lists all of them. While you play, save and load with the game's own pause menu and quick save keys.
- **Saves need the same mods.** After you add, remove or update a mod, older modded saves are refused, and the message names what is missing. The exception is an update whose maker says that it still takes the saves of the version before, as Outposts 1.0.1 does. Update Nextural first and the mod after it: with only the mod updated, Nextural 1.0.0 refuses those saves until you update Nextural too, and nothing is lost. Otherwise put the mods back as they were, or finish the campaign before you change them. If you want to load such a save anyway, add the line `allow_hash_mismatch = 1` to `mods/active.txt`. The game may then behave oddly.
- **Two mods that replace the same file:** the one lower in the list wins. [Gameplay changes](docs/sdk/gamedata.md) can also add up. **Move up** and **Move down** on a mod's page change the order, **Conflicts** shows what it shares with others.
- **Your normal saves** are not in the **Load Game** list while a mod is on. They are safe, and they are back once every mod is off and the game has been restarted.
- **Achievements** and Steam statistics are off while a mod is on.
- **Without mods for once:** start the game with the launch option `-nomods`.

## Play with a friend

**Multiplayer** needs at least one mod that is on. Everybody needs the same versions of Zortch and Nextural and the same mods in the same versions. The order can differ unless two mods change the same thing. If that keeps you out, choose **Use the host's order**. **My order back** brings yours back afterwards.

`examples/hello_world` is enough for playing the normal game together. [Horde Co-op](examples/horde_coop) is a separate download for 1.1.0-beta.5 or newer. Everyone installs it, enables it and restarts. The host holds **USE** to start the fight.

1. One of you hosts: **MODS → Multiplayer → Host → Host online → Copy code**, then sends the code to the others, for example in a chat. It has twelve letters and digits, so it can also be read out and typed. The others can join while your game is in the background, but it stands still for all until its window is in front again.
2. The others copy the code and choose **MODS → Multiplayer → Join → Paste → Join session**.
3. The host goes back to the main menu and starts a map, or a campaign under **MODS → Campaigns**. The others come along.

If the game lists different mods, open **Get mods**. Install or update the mods your friend uses, then choose **Enable** for each new mod. Check whether it needs another mod. You can also switch mods on or off under **MODS**.

Go back to **Multiplayer** and choose **Start & join** or **Use the host's order**. The game starts again once and tries the same code. If you see **Save code**, choose it and restart the game yourself. **Cancel join** clears the saved code. If the session has ended, ask your friend for a new code. With an older host or a very long list of mods, the game may only find out about a different order when it tries to join again.

Up to eight people can play, and nobody has to change a router. The games find each other through nextural.dev. After that a server in between passes everything on, so no player sees the IP address of another. If Steam runs for both of you, it is a server of Steam. If it does not run for one of you, that player goes through a server of Cloudflare, which the game calls the relay, and the others stay on Steam. Steam or Cloudflare sees your IP address, and nextural.dev sees it when you host or join. While Steam runs, the others can see your SteamID, the number that leads to a public Steam profile. If the connection breaks off, a joined game tries to come back by itself. With **Only signed-in players: on** the host lets in only players whose game is linked with an account on nextural.dev.

An account is not needed to play. With one, the others see your Steam name with a tick. Choose **MODS → Sign in**: your browser opens nextural.dev, you sign in there with Steam, which makes the account the first time, press **Link my game** and go back to the game. This works the same when you start the game without Steam. If no browser opens, choose **Copy address** and paste it into one, or open nextural.dev/account/link yourself and type the code from there into the game.

The relay has a limit for each day and each month. When most of it is used, the rest is kept for games that are already running. The game says so, and you can still play when both of you have Steam running.

You can also connect directly, without a server in between. The other side then sees your IP address and you see theirs, so nothing happens before both of you have said yes: the host switches on **Direct connections** on the page **Host**, the guest on the page **Join**. Both switches are off again after a restart. Some pairs of networks do not let two games meet directly, mostly when one of them is a mobile network.

The old way still works too, and it needs no service: the host's router forwards UDP port 27960 to the host's computer, the host chooses **Host → Host with a forwarded port**, replaces the shown address with the public IPv4 address, and sends the longer code from **Start hosting → Copy join code**. The others join with it as with the short one. The code contains that address, so give it only to people you want to play with.

When a player reaches the exit, the others read his name and have 10 seconds to come too. The level ends sooner if everyone still on their feet has arrived. The host can change that time with **Exit waits** on the Multiplayer page, from at once to waiting for everybody. The next map starts when all have pressed fire, or 10 seconds after the first one did. With **Exit ends at once** the first press is enough. If the host dies, the map starts again for everybody. If another player dies, only that player starts again, next to the host. **End Game** takes a joined player out of the session, and **Join the last session again** on the Multiplayer page leads back in. Hosting again makes a new code. The host can remove a player with **Kick**. The [multiplayer guide](docs/sdk/multiplayer.md#what-the-loader-already-shares) lists what is shared.

## Play on Linux without Wine

The Linux download also holds Foehn. It runs the unchanged game directly on Linux, with or without mods, and players in Foehn and in the normal game can join each other:

```bash
tools/play "/path/to/Zortch"
```

Keep the unpacked folder outside the game's folder and outside `/tmp`, for the same reason. `tools/play` and the installer refuse to start there.

It needs an x86-64 computer with Linux 5.6 and glibc 2.34 or newer (Ubuntu 22.04, Debian 12, Fedora 35 or anything later), and these 32-bit libraries. If one is missing, `tools/play` names the package.

| | Debian, Ubuntu | Arch | Fedora |
|-|-|-|-|
| C library | `libc6:i386` | `lib32-glibc` | `glibc.i686` |
| SDL 2 | `libsdl2-2.0-0:i386` | `lib32-sdl2` | `SDL2.i686` |
| OpenAL | `libopenal1:i386` | `lib32-openal` | `openal-soft.i686` |
| OpenGL | `libgl1:i386` | `lib32-libglvnd` | `libglvnd-glx.i686` |
| Graphics driver, Intel and AMD | `libglx-mesa0:i386` `libgl1-mesa-dri:i386` | `lib32-mesa` | `mesa-libGL.i686` |

On Debian and Ubuntu, run `sudo dpkg --add-architecture i386 && sudo apt update` first if you have never installed a 32-bit package. In Foehn the game has no Steam achievements and no overlay, but online play uses your Steam if it runs (not the Flatpak or Snap of Steam). On Linux 6.2 or newer it also fences the game off from your other files, [which helps but is not a sealed box](https://github.com/AtmospheresDream/Nextural/blob/main/foehn/README.md#what-the-game-can-reach). [More about Foehn](https://github.com/AtmospheresDream/Nextural/blob/main/foehn/README.md).

## Remove it

- Windows: double-click `uninstall.cmd`. By hand: delete `wsteam.dll` in the game's folder and the folder `nextural`, and rename `wsteam_orig.dll` to `wsteam.dll`.
- Linux: `tools/nx-install uninstall`, with the game's folder behind it if you named it for the installation.

The game is then as before. These folders stay: `mods`, with your mods, `modsaves`, with their saves, `modsget`, with old copies of mods that **Get mods** has kept, and `online`, with the last players you met and the link to your nextural.dev account if you have one. Delete them if you do not want them. The link itself you end on the page Account in the game or at nextural.dev/account.

## What is known not to work

- Nextural was tested mostly in Wine and in Foehn. It was tried on one real Windows computer so far, and not yet on a real Vista or Windows 7.
- Playing together was mostly tested with two players and both games on one computer. Two people have played over the internet three times: a whole campaign with 1.0.1, about an hour with 1.1.0-beta.1, and one morning with 1.1.0-beta.3. When this version was packed, nobody had played it over the internet yet, neither through Steam nor through the relay. [What was repaired since](https://github.com/AtmospheresDream/Nextural/blob/main/docs/releases/1.1.0-beta.7.md) stands in the notes of the release.
- In co-op, trains and lifts that run by themselves still run separately. You cannot see another player's pistol shield or wall mine. Some objects still break separately, including jumping barrels and cracked walls. See [what the loader shares](docs/sdk/multiplayer.md#what-the-loader-already-shares).
- A level can have at most 512 monsters when you play together.
- At a screen shape of 4:3 the **MODS** button covers a part of the ammunition number in the pause menu.
- Mods cannot replace the weapons in your hands, most monster models, or sprites.

If something goes wrong, `mods/loader.log` and `mods/<name>/log.txt` say what happened, and [troubleshooting](docs/sdk/troubleshooting.md) explains the messages. If it looks like a fault in Nextural, [open an issue](https://github.com/AtmospheresDream/Nextural/issues) and add `loader.log`. If you have started the game again since, take the older file: the logs of the nine starts before are kept in `mods/`, as `loader-<date>-<time>Z.log` (UTC). If something blocks `loader.log`, look for `loader-2.log` to `loader-4.log` in the same folder.

## Make your own mod

**Quarry** is the map editor, a program of its own for Linux and for Windows from Vista on. You draw rooms on a plan and see them in 3D at once, put enemies, doors and lifts into them, connect things and write scripts, and F9 starts the map in the game. A tour shows where everything is and makes the first map with you. Download it from the [releases page](https://github.com/AtmospheresDream/Nextural/releases). The [guide with pictures](docs/sdk/editor.md) shows how it works.

[![Quarry with a level of Ember Station](docs/sdk/pictures/window.png)](docs/sdk/editor.md)

Start with [Make a map](docs/sdk/make-a-map.md). It leads you from the download to a small map that you can give to a friend. The [SDK guide](docs/sdk/README.md) has everything else: numbers, pictures, sounds and scripts. A map can also be written as a text file, see [Without the editor](docs/sdk/without-the-editor.md).

The download of Nextural holds the documents, the examples and three programs in `bin`: `nextural-check` finds mistakes in a mod, `nxmap` builds and measures maps, and `nextural-mcp` lets an AI agent such as Claude Code make a mod from a request in plain words. The [agent guide](docs/sdk/agents.md) says how to set it up. `examples/ember_station` is a template for a campaign. It has no maps, so it cannot be played as it is. The finished campaign, three levels, is a download of its own, on [nextural.dev](https://nextural.dev/mods/ember_station) or in the game under **MODS → Get mods**.

For a timed course, see the plans for [Outskirts](https://github.com/AtmospheresDream/Nextural/tree/main/examples/outskirts).

To build Nextural itself, see [building](https://github.com/AtmospheresDream/Nextural/blob/main/docs/building.md).

## Not affiliated

Nextural is a fan project. It is not made, endorsed or supported by Zortch's developer. The name "Zortch" appears only to say which game it works with.

## Licence

Nextural is released under the [PolyForm Noncommercial License 1.0.0](LICENSE.md). It is free for personal, hobby, research and other noncommercial use. You may not sell it or use it commercially. Third-party components, such as Luau (MIT), keep their own licences, see [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).

Required Notice: Copyright (c) 2026 Atmosphere Studios
