**Seven bugs are gone, and Quarry explains itself in plainer words.** Maps open as before, and none of the example maps changed.

## Fixed

- **Play the campaign** works in endless campaigns. In Bottomless it asked for a plan of the first floor, but the game makes that floor by itself.
- Play works when a campaign lists several episodes on one line and one of them has no built map yet.
- A mod without maps says "This mod has no maps to play." Before, the game started and quit again.
- **Make ZIP** no longer replaces a file you weren't asked about. That could happen when you saved into the mod's own folder, or when another program made a file of the same name while the maps were being built.
- Adding a picture never replaces a picture that Quarry can't read.
- If a plan is deleted outside Quarry and you save, it comes back exactly as it was. Before, the text of the file was laid out in a new way.

## New words

The tour, the hints and the messages are shorter and clearer. Buttons, menus and keys keep their names. The guides under [docs/editor](https://github.com/AtmospheresDream/Nextural/tree/main/docs/editor) and [docs/sdk](https://github.com/AtmospheresDream/Nextural/tree/main/docs/sdk) got the same treatment, and a few wrong facts in them are corrected.

## How to start it

- **Linux:** unpack `quarry-0.2.4-linux.tar.gz` into a folder of its own and start `quarry`. It needs a distribution from 2022 or later (glibc 2.34). To play a map it also needs a few 32-bit libraries. The [table in the README](https://github.com/AtmospheresDream/Nextural#play-on-linux-without-wine) names the packages.
- **Windows:** unpack the whole `quarry-0.2.4-windows.zip` into a folder of its own and start `quarry.exe`. It needs Vista with Service Pack 2 or a newer Windows. Windows may warn you because the program isn't signed. Choose **More info**, then **Run anyway**.

If you changed one of the example maps, copy your folder of it out of the old Quarry first. Don't put the folder into the folder of the game.

It hasn't been tried on a real Windows computer.
