**This version repairs a false alarm of 0.1.1.** Maps open as before.

## Repaired

- When switches or levers feed a counter that opens the way on, Problems said "Nothing the player can reach opens it, so the map cannot be finished". Such a map could be played, but not made into a ZIP or published. Now it can.
- You no longer need Mode "open" on switches that feed a counter. Maps that have it keep working.

What came with 0.1.1, above all the version for Windows and enemies that wait for a call, is in the [notes of 0.1.1](https://github.com/AtmospheresDream/Nextural/releases/tag/quarry-0.1.1).

## How to start it

- **Linux:** unpack `quarry-0.1.2-linux.tar.gz` into a folder of its own and start `quarry`. It needs a distribution from 2022 or later (glibc 2.34). To play a map it also needs a few 32-bit libraries. The [table in the README](https://github.com/AtmospheresDream/Nextural#play-on-linux-without-wine) names the packages.
- **Windows:** unpack the whole `quarry-0.1.2-windows.zip` into a folder of its own and start `quarry.exe`. It needs Vista with Service Pack 2 or a newer Windows. Windows may warn about it, because the program is not signed. Choose **More info**, then **Run anyway**.

Do not put the folder into the folder of the game.

The known problems of 0.1.1 are still there, apart from the one above. It was not tried on a real Windows computer.
