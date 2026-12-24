# Ember Station

This campaign template supplies the `ember` campaign and the `ember1` episode. Both records live in `mod.txt`. The manifest format has no separate campaign or episode file.

Copy the whole folder to `mods/ember_station/`. Keep the three map directories. Each contains a placement note so discovery can find the directory on a fresh checkout. The episode needs your own complete custom maps before you choose **New**.

| Episode order | Put the map's files directly inside |
| --- | --- |
| First | `mods/ember_station/maps/map_ember_a/` |
| Second | `mods/ember_station/maps/map_ember_b/` |
| Boss | `mods/ember_station/maps/map_ember_boss/` |

Use the file set and names from your own working custom-map export. The spec does not document that format or define a fallback for incomplete maps. Keep the final `ending` in the episode list. It needs no folder. To add your own boss music, supply `music/ember_boss.ogg` and set `bgm = @music/ember_boss` under `[map ember_boss]`. The template uses default boss music until then.

On entering a campaign map, the script shows the arrival text for eight seconds and records a visit in the campaign store. Loading a save shows the text again. The example supplies an original text override at virtual path `data/ember_station/arrival.txt`. The script reads its own copy. To try a conflict, give a second mod the same virtual path. See the [asset guide](../../docs/sdk/assets.md).

The gameplay data gives brutes half as much health again. The damage of a single weapon cannot be changed with gameplay data. See the [campaign guide](../../docs/sdk/campaigns.md).
