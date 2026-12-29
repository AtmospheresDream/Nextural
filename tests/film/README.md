# The performer

`make performer` builds `build/win32/performer/wsteam.dll`, a loader for making films. It plays a written list of keys and mouse movements and films it. It is not part of a release.

Start a test run as described under [Test runs](../../docs/spec/layout-and-load-order.md#test-runs), with this file in place of the normal `wsteam.dll`. The loader then reads and writes these files in `mods`:

| File | Content |
|-|-|
| `test_walk.txt` | One line for each game step: `STEP KEYS ACROSS ALONG`. The steps have no gaps. ACROSS and ALONG are counts of the mouse. A line `fast` before them lets the game run as quickly as it can. |
| `test_film_<n>.yuv` | The pictures, 1920x1080, 60 in a second. `PERFORMER_WIDE=2560` makes them wider. |
| `test_state.log` | For each step where the player is and looks, his health and rounds, and the enemies within 5000 with their health. The last number of an enemy is 1 when the player can see him. |
| `test_curtain.txt`, `test_curtain.rgb` | Optional. `cover X Y Z REACH`, four corners, WIDE and TALL: what stands within REACH of the point is not drawn, and the picture hangs between the corners. With a WIDE of 0 nothing hangs there. |

KEYS is a word of these letters, or `-` for none: `w` `s` `a` `d` to walk, `j` jump, `c` duck, `r` run, `u` use, `k` kick, `h` first aid, `l` reload, `f` and `g` the two triggers, `2` pistol, `3` shotgun, `4` machine gun, `6` and `7` the heavy guns.
