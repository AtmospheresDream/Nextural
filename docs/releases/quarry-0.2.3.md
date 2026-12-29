**Play works again in campaigns with more than one episode, and Outposts has all its textures.** If you use 0.2.2 or older, please take this one. Maps open as before.

## Repaired

- In a campaign with two or more episodes, Play stopped with "Build these maps first", because the other episodes had no built map yet. Now the map you work on starts, whatever the others look like.
- The example Outposts came without its own textures. Quarry showed errors like "No texture called amberlamp", and Play did not start. They are in the folder now.

## How to start it

- **Linux:** unpack `quarry-0.2.3-linux.tar.gz` into a folder of its own and start `quarry`. It needs a distribution from 2022 or later (glibc 2.34). To play a map it also needs a few 32-bit libraries. The [table in the README](https://github.com/AtmospheresDream/Nextural#play-on-linux-without-wine) names the packages.
- **Windows:** unpack the whole `quarry-0.2.3-windows.zip` into a folder of its own and start `quarry.exe`. It needs Vista with Service Pack 2 or a newer Windows. Windows may warn about it, because the program is not signed. Choose **More info**, then **Run anyway**.

If you changed one of the example maps, copy your folder of it out of the old Quarry first. Do not put the folder into the folder of the game.

It was not tried on a real Windows computer.
