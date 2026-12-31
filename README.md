# Nextural

Nextural is an unofficial mod loader for **Zortch**. Click the **MODS** button on the main menu to play other people's levels and campaigns. Each campaign has its own saves.

You can play the normal game with friends, take them through a campaign or try a co-op mod.

Mods can change anything from the sound of a shotgun to how much damage a monster can take. You can replace textures and music, change weapons, pick-ups and movement, or write your own scripts.

You'll need your own copy of Zortch. Nextural includes no game files and leaves your normal saves alone.

> **The security review of Nextural is not finished. Only use mods from people you trust, and only play with people you trust.** [SECURITY.md](SECURITY.md) explains what the loader can and can't protect you from.

## Install

[Nextural 1.5.1](https://github.com/AtmospheresDream/Nextural/releases/tag/v1.5.1) fixes the light beams you see when you look up. Already on 1.5.0, beta.3 or a later beta? Choose **MODS → Updates → Look now**. You can leave **Betas** off.

Close the game. Download the archive for your computer from the [releases page](https://github.com/AtmospheresDream/Nextural/releases) and unpack it into a new folder outside the game's folder.

### Windows

You need Windows Vista with Service Pack 2, Windows 7 with Service Pack 1, or a later version of Windows. Both 32-bit and 64-bit work. Your processor needs SSE2 (Pentium 4, Athlon 64 or newer). On Vista and Windows 7 [a few things are different](#windows-vista-and-windows-7).

1. Unpack all of `nextural-1.5.1-windows.zip` into a new folder of its own. Do not unpack it into the game's folder, and do not start the installer from inside the ZIP file.
2. Double-click `install.cmd`. It looks for the game in your Steam libraries, next to its own folder, on the desktop and in `C:\Games`. If it does not find it, drag `Zortch.exe` from the game's folder onto `install.cmd`. To find that folder in Steam, right-click Zortch and choose **Manage → Browse local files**.
3. Start the game in Steam as usual. **MODS** is at the bottom right of the main menu.

Windows may warn you because the files are unsigned and came from the internet. `install.cmd` is a short text file, so you can read it first. Then choose **Run**, or on Windows 8 and later choose **More info** and **Run anyway**.

If the installer cannot change the game's folder, right-click `install.cmd` and choose **Run as administrator**. The installer remembers the folder.

To install by hand, open the folder that contains `Zortch.exe`.

1. Rename `wsteam.dll` to `wsteam_orig.dll`.
2. Copy `wsteam.dll` and the `nextural` folder from the download into that folder.
3. Make a folder named `mods` there.

### Windows Vista and Windows 7

We've only tested these versions of Windows by setting Wine to Vista or Windows 7. If you try either on a real machine, let us know how it goes and include `mods/loader.log`.

- A secure connection to nextural.dev needs TLS 1.2. Vista doesn't include it, so you can't open **Get mods**, look for updates, host or join with a short code, or link an account. Publishing from Quarry and `nextural-publish` won't work either. You can [install mods from disk](#install-mods-from-disk), install updates by hand and play together with **Host with a forwarded port** and the old join code.
- Microsoft's update [KB4056564](https://www.catalog.update.microsoft.com/Search.aspx?q=KB4056564) for Windows Server 2008 may add TLS 1.2 to Vista. We have not tried it, so please [tell us](https://github.com/AtmospheresDream/Nextural/issues) if it works for you.
- Internet Explorer on Vista lacks TLS 1.2 too, so it cannot open nextural.dev. Firefox 52.9 ESR, the last release for Vista, includes its own support for TLS 1.2.
- There is no way back from 1.5.1 to 1.0.2 on Vista and 7, because 1.0.2 needs Windows 8.
- Windows 7 has TLS 1.2. If the game says that the connection is not safe, install any Windows updates and check the clock.
- If the download page won't open on the old computer, download the ZIP file on another computer and copy it over.
- If Notepad shows `mod.txt` or `loader.log` as one long line, open it in WordPad.
- Quarry, the map editor, needs OpenGL 2.1 or later. It tries OpenGL 3.3 first. If the window looks wrong, try `quarry.exe --gl21`.

### Linux, with Steam and Proton

Unpack `nextural-1.5.1-linux.tar.gz` in your home folder, open a terminal in the new folder and run:

```bash
tools/nx-install install
```

If it can't find the game, give it the path to the game folder with `tools/nx-install install "/path/to/Zortch"`. Then start the game in Steam as usual.

Do not unpack it in `/tmp`. The game may write there, so a bad mod could replace the programs before you install them. If the archive or its folder has been in `/tmp` while the game ran, download it again.

### After an update or a repair of the game

Steam's **Verify integrity of game files** puts the original `wsteam.dll` back. Run the installer again afterwards. Nextural only recognises Steam build 17658549. It leaves any other build alone. The game runs as usual without the **MODS** button.

### Updates

When an update is ready, choose **Update** on the main menu to download and check it. Choose **Start again** to run the new version. This also updates your mods from **Get mods**. Choose **Later** to put it off.

The game tells you if the update is a beta and always asks before downloading it. Betas have had less testing. Use the same beta as your friends.

Choose **Later** for a reminder next time you start the game. **Not this one** skips that beta. **Never ask about betas** turns off beta prompts.

To go back to a stable release, choose **MODS → Updates → Back to** and the version number. If the button is missing, run the installer for that release.

Under **MODS → Updates**, **Ask me** is the default. **By itself** downloads stable releases and mod updates while you play and applies them next time you start the game. **Never** turns off update checks.

For each check the game downloads a signed list from nextural.dev, at most once an hour. If the server was unreachable, the game can try again on a later start after five minutes. It sends no information about you. Like any web server, nextural.dev sees your IP address.

If a new version does not reach the main menu twice in a row, the game goes back to the previous version. To use an updated version of Foehn, start the game with `tools/play`. The small `wsteam.dll`, the installer and `tools/play` themselves only change when you run the installer of a new download.

If you're on 1.0.x, 1.1.0-beta.1 or 1.1.0-beta.2, download the new version and run its installer by hand one last time.

## Your first campaign

[Outposts](https://github.com/AtmospheresDream/Nextural/tree/main/examples/outposts) has nine levels in three episodes. Download it separately from [nextural.dev](https://nextural.dev/mods/outposts) or in the game under **MODS → Get mods**. If you use Get mods, skip step 1.

1. Unpack it into the `mods` folder in the game's folder, so that `mods/outposts/mod.txt` exists.
2. Start the game and choose **MODS → Outposts → Enable**. Close the game and start it again.
3. Choose **MODS → Campaigns → Outposts**. Pick an episode and a skill, then **New**.

The installer puts **Bottomless**, an endless campaign, in `mods`. If you installed by hand, copy it there from `examples/bottomless`. Updates replace Bottomless unless you've changed something in its folder.

Choose **MODS → Bottomless → Enable**, restart the game and choose **MODS → Campaigns → Bottomless → New**. You get a fresh set of floors, each harder than the last. **Continue** and **Slots** take you back to yours. Bottomless has had much less playtesting than the rest, so expect some rough floors.

## Install mods from disk

1. Download the ZIP from the [mod's page](https://nextural.dev/mods) on any computer. For a signature check, save [index](https://nextural.dev/api/v1/index) too. For someone else's mod, also save [open](https://nextural.dev/api/v1/open).
2. Copy the files to `mods/from_disk` in the game's folder. Leave the ZIP packed. The lists may be called `index` and `open`, or `index.txt` and `open.txt`.
3. Choose **MODS → From disk**, pick the ZIP and choose **Install** or **Update**. Enable a new mod and start the game again.

The ZIP stays there. For an update, take the old ZIP out first and choose **Check again**. If you make your own ZIP, put `mod.txt` at the top or in a folder named after the mod id. If the game cannot find a signature for your ZIP, it tells you what the mod can do and asks before it installs anything. Only agree if you trust the file. You can still unpack a mod into `mods` by hand.

## Play with mods

- **Install a mod:** put its folder into `mods`, so that `mods/<name>/mod.txt` exists. If something is wrong with it, **MODS → Not loaded** names it and says what to do. `examples/hello_world` in the download is the smallest mod to try: it greets you in every map.
- **Turn it on or off:** choose it under **MODS**, then **Enable** or **Disable**. Restart the game after each change.
- **Campaigns** are under **MODS → Campaigns**. **Continue** loads the newest save, **Slots** lists all of them. While you play, save and load with the game's own pause menu and quick save keys.
- **Saves need the same mods.** If you add, remove or update a mod, the game usually won't load older modded saves. It tells you what's missing. A mod author can mark an update as compatible with the previous version's saves, as Outposts 1.0.1 does. Update Nextural first, then the mod. Nextural 1.0.0 won't load those saves until you update it too. Nothing is lost.

  Otherwise, put the mods back as they were or finish the campaign before changing them. To try loading a mismatched save anyway, add `allow_hash_mismatch = 1` on a line of its own in `mods/active.txt`. The game may then behave oddly.

- **Two mods that replace the same file:** the one lower in the list wins. [Gameplay changes](docs/sdk/gamedata.md) can also add up. **Move up** and **Move down** on a mod's page change the order. **Conflicts** shows where mods overlap.
- **Your normal saves** are not in the **Load Game** list while a mod is on. They are safe, and they are back once every mod is off and the game has been restarted.
- **Achievements** and Steam statistics are off while a mod is on.
- **Skip mods for one game:** start the game with the launch option `-nomods`.

## Play with a friend

The host needs at least one mod enabled. Guests can join from a fresh install. Use the same version of Zortch. Nextural 1.5.0 and 1.5.1 work together. For floors the game builds as you play, such as Bottomless, use the same version of Nextural too.

For a game with new players, the host can get a mod under **MODS → Get mods**, enable it and restart. For example, try [Horde Co-op](examples/horde_coop). In Horde, the host holds **USE** to start the fight.

1. To host, choose **MODS → Multiplayer → Host → Host online → Copy code**. Send the code in chat or read it out. It's twelve letters and digits. Friends can join while you have the game in the background, but play pauses for everyone until you bring the window back to the front.
2. The others copy the code and choose **MODS → Multiplayer → Join → Paste → Join session**.
3. The host goes back to the main menu and starts a map, or a campaign under **MODS → Campaigns**. The others come along.

If your mods differ, check the makers, versions and download size. **Join with these mods** gets the missing files from the signed lists, restarts the game and joins you automatically. You can join partway through a map. Press **Escape** to stop a download. If asked to start the game yourself, do it within ten minutes.

Your installed versions, switches and load order stay as they were. If you lose the connection, open **MODS** and choose **Join the last session again** to return without downloading the mods again. To leave the host's set, choose **Back to my mods** or start the game normally next time. The host sees **getting mods** while a place is held. Choose the name and **Give place away** to release it early. **Back** or **Escape** returns the place straight away if the host can still be reached. Otherwise it expires after ten minutes.

For a private mod or a version the site no longer has, ask the host to upload it or share the ZIP. Check who made it before using **From disk**. A mod can run scripts. On Vista, get the ZIP on another computer. An older game or a host with more than 13 mods uses the original list of differences. Match those mods under **MODS** and use **Start & join** or **Use the host's order** if offered.

Up to 25 people can play together, including the host. Before hosting, set **Player limit** on the Multiplayer page to any number from 2 to 25. The game remembers your choice. A mod can set a lower limit.

The host sees **Upload limit. Sending fewer updates.** when the game reaches its upload budget or the connection slows down. Nearby players and monsters take priority.

The games find each other through nextural.dev. A server then passes the traffic between you so nobody sees another player's IP address.

If you're both running Steam, the server belongs to Steam. Anyone playing without Steam goes through a Cloudflare server (the relay). Everyone else stays on Steam. **The relay isn't switched on yet**, so for now you both need Steam running unless you connect directly. Steam or Cloudflare sees your IP address. So does nextural.dev when you host or join. While Steam is running, other players can see your SteamID, which links to your public Steam profile.

If you lose the connection after joining, the game tries to reconnect. With **Only signed-in players: on**, the host only admits players who've linked their game to an account on nextural.dev.

You can play without an account. Sign in and other players see a tick beside your Steam name.

Choose **MODS → Sign in**. Your browser opens nextural.dev. Sign in with Steam to create your account the first time. Press **Link my game** and return to the game. This works even if you started the game without Steam. If your browser doesn't open, choose **Copy address** and paste it into your browser, or go to nextural.dev/account/link and type the code from that page into the game.

The relay has daily and monthly limits. As it approaches either limit, it reserves the remaining traffic for games already in progress. The game says so, and you can still play when both of you have Steam running.

You can also connect directly. You'll see each other's IP addresses, so both of you have to agree first. Switch on **Direct connections** under **Host** if you're hosting or **Join** if you're joining. Both switches reset when you restart. A direct connection isn't always possible, especially over a mobile network.

You can still host without either service. Forward UDP port 27960 on your router to your computer. Choose **Host → Host with a forwarded port** and replace the address shown with your public IPv4 address. Send your friends the longer code from **Start hosting → Copy join code**. They use it the same way as the short one. The code contains your address, so give it only to people you want to play with.

### Find the others

With more than six players the list on the right shows six at a time. You see people who are down or badly hurt first, then those nearest you. Use **Page Up** and **Page Down** to see the rest. You can also open **MODS → Multiplayer** during play.

Look towards someone to see their name. In a crowd you see at most three names over heads and three arrows at the edge. You can pass each other in doors and lifts. If the start is cramped, give the others room to come in.

### Talk to the other players

Press **T** to write to everyone in the game. **Enter** sends the line. **Esc** throws it away. Hold **Backspace** to rub out several letters. While you type, you stand still and the monsters keep moving.

Open chat again to read the last ten messages. If they don't all fit, use **Page Up** and **Page Down** to scroll. You can write up to 120 characters at a time, with up to five messages in ten seconds. Use plain English letters, numbers and punctuation. Accents and emoji aren't supported yet.

**MODS → Multiplayer → Text chat** turns chat off for you. To change the key, close the game and put `on Y` in `mods/chat.txt`, for example. Choose a free letter from A to Z. The default is `on T`.

### Finish a level

When someone reaches the exit, everyone else sees their name and has 10 seconds to catch up. The level ends sooner if everyone still alive gets there. The host can adjust **Exit waits** on the Multiplayer page. You can end the level immediately or wait 10, 20, 30 or 60 seconds. **Wait for everyone** gives groups of five or more up to a minute.

The next map starts when everyone has pressed fire, or 10 seconds after the first player does. With **Exit ends at once** the first press is enough. If the host dies, everyone restarts the map. If a guest dies, only that player respawns. The game looks for a spot near the host if the start is too far away or right on top of them. In a group of five or more, guests who have no room wait for a clear spot.

If you joined a game, choose **End Game** to leave. **Join the last session again** on the Multiplayer page takes you back. Hosting again creates a new code. As host, press **Escape**, choose **Players**, then a name. **Mute** hides their chat from everyone until they leave or you unmute them. **Kick** lets them return. **Ban** keeps them out. See **Banned players** to lift a ban. The [multiplayer guide](docs/sdk/multiplayer.md#what-the-loader-already-shares) lists what players share.

## Play on Linux without Wine

The Linux download includes Foehn. It runs the unchanged game directly on Linux, with or without mods, and you can play with friends who run the game normally.

```bash
tools/play "/path/to/Zortch"
```

Keep the unpacked folder outside the game's folder and outside `/tmp`, for the same reason. `tools/play` and the installer refuse to start there.

Foehn needs an x86-64 computer with Linux 5.6 and glibc 2.34 or newer (Ubuntu 22.04, Debian 12, Fedora 35 or anything later), and these 32-bit libraries. If one is missing, `tools/play` names the package.

| | Debian, Ubuntu | Arch | Fedora |
|-|-|-|-|
| C library | `libc6:i386` | `lib32-glibc` | `glibc.i686` |
| SDL 2 | `libsdl2-2.0-0:i386` | `lib32-sdl2` | `SDL2.i686` |
| OpenAL | `libopenal1:i386` | `lib32-openal` | `openal-soft.i686` |
| OpenGL | `libgl1:i386` | `lib32-libglvnd` | `libglvnd-glx.i686` |
| Graphics driver, Intel and AMD | `libglx-mesa0:i386` `libgl1-mesa-dri:i386` | `lib32-mesa` | `mesa-libGL.i686` |

On Debian and Ubuntu, run `sudo dpkg --add-architecture i386 && sudo apt update` first if you have never installed a 32-bit package. In Foehn the game has no Steam achievements and no overlay, but online play uses Steam if it's running (except the Flatpak and Snap versions). On Linux 6.2 or newer it also fences the game off from your other files, [which helps but is not a sealed box](https://github.com/AtmospheresDream/Nextural/blob/main/foehn/README.md#what-the-game-can-reach). [More about Foehn](https://github.com/AtmospheresDream/Nextural/blob/main/foehn/README.md).

## Remove it

- Windows: double-click `uninstall.cmd`. By hand: delete `wsteam.dll` in the game's folder and the folder `nextural`, and rename `wsteam_orig.dll` to `wsteam.dll`.
- Linux: `tools/nx-install uninstall`, followed by the path to the game folder if you gave one when you installed.

The game is back to normal. You can keep or delete the folders left behind.

- `mods` holds your mods and `modsaves` holds their saves.
- `modsget` contains old copies of mods kept by **Get mods**.
- `online` lists recent players and stores the link to your nextural.dev account if you have one. To end the link itself, use the Account page in the game or visit nextural.dev/account.

## What is known not to work

- Nextural was tested mostly in Wine and in Foehn. It was tried on one real Windows computer so far, and not yet on a real Vista or Windows 7.
- The largest local test used a host, a guest and 23 simulated guests. Some frames ran long, especially in Horde. Nobody has tried a full game with 25 people over the internet yet. Two people have played over the internet three times: a whole campaign with 1.0.1, about an hour with 1.1.0-beta.1, and one morning with 1.1.0-beta.3. See the [1.5.0 release notes](https://github.com/AtmospheresDream/Nextural/releases/tag/v1.5.0) for what we tested.
- In co-op, trains and lifts that run by themselves still run separately. You cannot see another player's pistol shield or wall mine. Some objects still break separately, including jumping barrels and cracked walls. See [what the loader shares](docs/sdk/multiplayer.md#what-the-loader-already-shares).
- A level can have at most 512 monsters when you play together.
- On a 4:3 screen the **MODS** button covers part of the ammo count in the pause menu.
- Mods cannot replace the weapons in your hands, most monster models, or sprites.

If something goes wrong, `mods/loader.log` and `mods/<name>/log.txt` say what happened, and [troubleshooting](docs/sdk/troubleshooting.md) explains the messages. If it looks like a fault in Nextural, [open an issue](https://github.com/AtmospheresDream/Nextural/issues) and add `loader.log`. If you have started the game again since, use the log from the affected session. The game keeps the previous nine logs in `mods/`, as `loader-<date>-<time>Z.log` (UTC). If something blocks `loader.log`, look for `loader-2.log` to `loader-4.log` in the same folder.

## Make your own mod

**Quarry** is a separate map editor for Linux and Windows (Vista onwards). Draw a room on the plan and you'll see it in 3D straight away. Choose **View → Rules** to tell a door when to open. Press **F9** to play inside Quarry and **F10** to release the mouse.

The tour walks you through your first map and shows you where to find the tools. Download [Quarry 1.0.1](https://github.com/AtmospheresDream/Nextural/releases/tag/quarry-1.0.1) or have a look at the [guide with pictures](docs/sdk/editor.md).

Choose **File → Publish...** to share a mod on [nextural.dev](https://nextural.dev). Sign in with Steam in your browser. Mods by strangers appear in **Get mods** after automatic checks. The security review is not finished. Only use mods from people you trust.

[![Quarry with a level of Ember Station](docs/sdk/pictures/window.png)](docs/sdk/editor.md)

Start with [Make a map](docs/sdk/make-a-map.md). It leads you from the download to a small map that you can give to a friend. The [SDK guide](docs/sdk/README.md) has everything else: numbers, pictures, sounds and scripts. A map can also be written as a text file, see [Without the editor](docs/sdk/without-the-editor.md).

The Nextural download includes the docs, examples and three tools in `bin`. Use `nextural-check` to find mistakes in a mod and `nxmap` to build and measure maps. With `nextural-mcp` you can ask an AI agent such as Claude Code to make a mod. The [agent guide](docs/sdk/agents.md) explains how to set it up.

`examples/ember_station` is a campaign template. It has no maps, so you can't play it as it stands. Get the finished three-level campaign separately from [nextural.dev](https://nextural.dev/mods/ember_station) or in the game under **MODS → Get mods**.

For a timed course, see the plans for [Outskirts](https://github.com/AtmospheresDream/Nextural/tree/main/examples/outskirts).

To build Nextural itself, see [building](https://github.com/AtmospheresDream/Nextural/blob/main/docs/building.md).

## Not affiliated

Nextural is a fan project. It is not made, endorsed or supported by Zortch's developer. The name "Zortch" appears only to say which game it works with.

## Licence

Nextural is released under the [PolyForm Noncommercial License 1.0.0](LICENSE.md). It is free for personal, hobby, research and other noncommercial use. You may not sell it or use it commercially. Third-party components, such as Luau (MIT), keep their own licences, see [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).

Required Notice: Copyright (c) 2026 Atmosphere Studios
