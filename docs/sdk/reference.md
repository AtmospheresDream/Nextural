# Author reference

| I need to… | Guide | Exact v1 contract |
| --- | --- | --- |
| Install Nextural and try a first mod | [First mod](README.md) | [Startup and modes](../spec/overview.md) |
| Package a mod and set priority | [Manifest and folders](manifest.md) | [Manifest keys](../spec/manifest.md), [load order and hash](../spec/layout-and-load-order.md) |
| Replace a texture, sound or script | [Assets and conflicts](assets.md) | [VFS paths, formats and script commands](../spec/vfs.md) |
| Register maps and keep saves separate | [Campaigns](campaigns.md) | [Campaign model](../spec/campaigns.md), [saves and menu](../spec/saves-and-menu.md) |
| Change a stat | [Gameplay data](gamedata.md) | [Schema and resolution](../spec/gamedata.md) |
| Handle an event or save script state | [Scripting](scripting.md) | [API signatures](../spec/luau-api.md), [sandbox](../spec/sandbox.md) |
| Share a wave counter or join a host | [Multiplayer](multiplayer.md) | [Network and sync API](../spec/net.md) |
| Interpret an error or restart safely | [Troubleshooting](troubleshooting.md) | [Safe mode](../spec/saves-and-menu.md#safe-mode), [achievement blocking](../spec/achievements.md), [feature availability](../spec/hook-points.md#missing-hooks) |
| Find a cap | [Script budgets](scripting.md#stay-within-a-tick) | [Limits](../spec/limits.md) takes precedence when numbers differ. |
| Check a folder or configure an editor | [SDK tools](../../sdk/README.md) | [Luau declarations](../../sdk/nextural.d.luau) |

Start from [Hello World](../../examples/hello_world), [Ember Station](../../examples/ember_station) or [Horde Co-op](../../examples/horde_coop). The [spec index](../spec/README.md) identifies pending confirmations. The security review may still tighten the limits.
