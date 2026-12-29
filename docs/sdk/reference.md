# Where to find what

| I want to | Guide | All the details |
| --- | --- | --- |
| Install Nextural and try a first mod | [First mod](README.md) | [Startup and modes](../spec/overview.md) |
| Draw a first map | [Make a map](make-a-map.md) | [Quarry, the map editor](editor.md) |
| Write a map as a text file | [Without the editor](without-the-editor.md) | [Level plans](levels.md) |
| Make one ZIP for other players | [Give it to a friend](make-a-map.md#7-give-it-to-a-friend) | [Make ZIP](../editor/campaign.md#make-zip) |
| Package a mod by hand and set priority | [Manifest and folders](manifest.md) | [Manifest keys](../spec/manifest.md), [load order and hash](../spec/layout-and-load-order.md) |
| Replace a texture, sound or script | [Assets and conflicts](assets.md) | [VFS paths, formats and script commands](../spec/vfs.md) |
| Register maps and keep saves separate | [Campaigns](campaigns.md) | [Campaign model](../spec/campaigns.md), [saves and menu](../spec/saves-and-menu.md) |
| Change a stat | [Gameplay data](gamedata.md) | [Schema and resolution](../spec/gamedata.md) |
| Handle an event or save script state | [Scripting](scripting.md) | [API signatures](../spec/luau-api.md), [sandbox](../spec/sandbox.md) |
| Count `beast_*` matches, read `hp_max` or count secrets | [Script a mod](scripting.md) | [Entities](../spec/luau-api.md#entities), [world](../spec/luau-api.md#world) |
| Tell a save from a fresh start or hear a successful pickup | [Pick an event](scripting.md#pick-an-event) | [`map_start` and `pickup_taken`](../spec/luau-api.md#events) |
| Keep a picture square after a resize | [Draw a page](scripting.md#draw-a-page) | [`ui.aspect()`](../spec/luau-api.md#ui) |
| Change music when a switch is pressed | In Quarry the thing **Music** and a [connection](../editor/things.md), by hand [`setbgm`](levels.md#change-the-music-with-a-tag) | [Manifest](manifest.md) |
| Share a score or join a host | [Multiplayer](multiplayer.md) | [Network and sync API](../spec/net.md) |
| Understand an error message or start without mods | [Troubleshooting](troubleshooting.md) | [Safe mode](../spec/saves-and-menu.md#safe-mode), [achievement blocking](../spec/achievements.md), [feature availability](../spec/hook-points.md#missing-hooks) |
| Look up a limit | [Script budgets](scripting.md#stay-within-a-tick) | [Limits](../spec/limits.md). Use this table if two numbers disagree. |
| Check a folder or set up an editor | [SDK tools](../../sdk/README.md) | [Luau declarations](../../sdk/nextural.d.luau) |

Start from [Hello World](../../examples/hello_world) or [Ember Station](../../examples/ember_station), or copy one of the [recipes](recipes.md). For team scores and rescues, see [Horde Co-op](../../examples/horde_coop). The [specification](../spec/README.md) lists open questions. The security review may still tighten limits.
