**Quarry is a map editor for Zortch: you draw rooms, put doors, enemies and lifts into them, and play the map with one key.** This is its first version, so expect faults and please [tell me](https://github.com/AtmospheresDream/Nextural/issues) about them.

You need your own copy of Zortch from Steam. Quarry finds it by itself and only reads it. You do not have to install Nextural first, because Quarry brings the one it needs along.

![The window of Quarry with a level of Ember Station](https://raw.githubusercontent.com/AtmospheresDream/Nextural/main/docs/sdk/pictures/window.png)

## How to start it

- **Linux:** unpack `quarry-0.1.0-linux.tar.gz` into a folder of its own and start `quarry`. It needs a distribution from 2022 or later (glibc 2.34). To play a map it also needs a few 32-bit libraries. The [table in the README](https://github.com/AtmospheresDream/Nextural#play-on-linux-without-wine) names the packages.
- **Windows:** unpack the whole `quarry-0.1.0-windows.zip` into a folder of its own and start `quarry.exe`. Windows may warn about it, because the program is not signed. Choose **More info**, then **Run anyway**.

Do not put the folder into the folder of the game. If Quarry does not find Zortch, choose **Tools, Folder of Zortch**.

The `README.md` in the folder leads you through a first level in twelve small steps. The [guide with pictures](https://github.com/AtmospheresDream/Nextural/blob/main/docs/sdk/editor.md) shows the rest.

## What it can do

- Draw rooms, tunnels, pits, doors, windows, blocks, stairs, ramps and lifts in four views, one of them in 3D with the textures, models and light of the game. Everything can be undone.
- Connect things with two clicks: an enemy that dies opens a door, a switch starts a lift.
- Write scripts beside the map. For the usual things you choose a thing, when it should happen and what, and Quarry writes the script.
- Say what is wrong with a map, and repair some of it (F7).
- Start the game where you stand in the 3D view (F9). It runs in a copy of the game, so your saved games and your settings stay as they are.
- Put several maps in order, with story texts, music, sky and your own numbers for enemies and weapons, and pack all of it into one ZIP file for your friends. They need Nextural.
- Keep unsaved work through a crash, and a copy of each file before it is saved.

## What it cannot do

- New monsters, new weapons and achievements. No mod for Zortch can have them today.
- Slanted ceilings and hilly ground.
- Open or change the maps of the game itself.
- Upload a mod. The page Publish is there, but uploading to nextural.dev is not open yet.

## Known problems

- The first F9 takes longer than the later ones, because Quarry makes its copy of the game. The copy needs about 300 MB.
- The game has only plain English letters. Quarry writes `ue` for `ü` and says so, and it names the place if an odd letter comes in from outside.
- Doors and lifts are not lit by lamps. A door is as bright as its texture, also in a dark room. The field Brightness makes a door darker.
- Beside a very bright lamp the other lamps do not show.
- When a script is repaired while the game runs, the old red lines stay in the log until the next start.
- The Nextural beside Quarry is made for testing maps. It does not look for updates. For playing with friends install the [published one](https://github.com/AtmospheresDream/Nextural/releases).

## What was not tested

- A real Windows computer. The Windows program was only tried in Wine.
- An AMD graphics card.
- Maps from Quarry in Nextural 1.0.2. One mod was played to its end in 1.1.0-beta.4.
- It was used by its makers and by our own tests so far, not by other people.
