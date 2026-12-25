# Horde Co-op

Two to eight players against waves of brutes, on any map of the base game.

Enable this folder on every computer and restart. Use the same game build and mod files. Choose **Host** on one computer and **Join** on the others. Share the host's join code privately. Then the host starts a map.

- The goal is to survive twelve waves. The waves start when the host first walks. The top left corner shows the wave, how many brutes are left and the seconds to the next wave.
- A wave comes every 15 seconds of play. The first ones are a single brute. Every third wave adds one, up to four at a time, and no more than eight live at once. When the last wave is beaten, everybody reads that you survived. The next map starts a new run.
- If the host dies, the run is over: the screen shows the wave you reached and the best one so far, which the store of the mod keeps on each computer. Press fire to try again.
- Brutes appear where the host has walked before, 300 to 1,500 units away. If he has not moved, they appear right beside him. A brute that has not moved for 20 seconds, on a ledge for example, is put in such a place again, so that nobody has to look for the last one.
- With each wave every player gets something at his feet: a pistol, a shotgun, a sub-machine gun, a chocolate bar, shells, bullets, and then the same again. A player who joins late or restarts after dying gets up to six of them at once.
- No wave comes while the host is dead or has the menu open. When the host dies and restarts, the map and the waves begin again for everybody. A client who dies restarts next to the host, and the waves go on.
- The game never clears bodies away. After 256 brutes in one level, dead ones included, no more come until the next map or restart.

The script only decides on waves and gifts. The loader shows the players to each other and shares the brutes, see the [multiplayer guide](../../docs/sdk/multiplayer.md).

The host counts the waves. He sends the number in a reliable `wave_started` message, also to a player who joins, and clients accept it only from peer 1. The brutes that are left, the seconds to the next wave and the state of the run are `zt/sync` variables, which every joiner gets by itself.
