# Make a Zortch mod

A mod can be as small as a new sound for the shotgun or as big as a campaign with its own maps and scripts. You can replace pictures and change game settings too. You need your own copy of the game. The [security review](../../SECURITY.md) is not finished, so use only your own mods or ones from people you trust.

## Make a map

Download [Quarry](editor.md) separately for Windows or Linux to make maps and campaigns. Draw a room, put an enemy behind a door and press F9 to play. You can try your map without installing Nextural.

Follow [Make a map](make-a-map.md) to build a small map you can send to a friend. To write the map as a text file, see [Without the editor](without-the-editor.md).

## Install

To play mods or make one without a map, install the loader as described in the [README](../../README.md#install). The installer creates `mods` beside `Zortch.exe`.

The download includes these guides, the [examples](../../examples) and the [editor types](../../sdk/README.md). You'll also find three tools in `bin`. Use `nextural-check` to find mistakes in a mod and `nxmap` to build and check [levels](levels.md) outside Quarry. For [agents](agents.md), use `nextural-mcp`. On Windows the names end in `.exe`. Open a terminal in the unpacked folder and try the checker.

```sh
bin/nextural-check examples/hello_world
```

The `-nomods` launch option starts the game without mods and without uninstalling anything. Check `mods/loader.log` if the MODS menu is missing.

## Your first mod with a script

1. Create `mods/hello_world/scripts/`. Place the following two files in it and its parent, or copy the whole [hello_world folder](../../examples/hello_world) into `mods/`.
2. Save this as `mods/hello_world/mod.txt`:

   ```ini
   format = 1
   id = hello_world
   title = Hello World
   version = 1.0.0
   script = scripts/main.luau
   ```

3. Save this as `mods/hello_world/scripts/main.luau`:

   ```luau
   print("Hello World loaded")

   local shown_until = 0

   on("map_start", function()
       shown_until = game.time() + 8
   end)

   on("ui_draw", function()
       if game.time() < shown_until then
           ui.text(0.5, 0.3, "Hello from Nextural!", { size = 0.05, align = "center" })
       end
   end)
   ```

4. In **MODS**, enable **Hello World** and restart the game. Look for `Hello World loaded` in `mods/hello_world/log.txt`. Start a map. The greeting appears in the top half of the screen for eight seconds. Change the greeting and restart to try your edit. After an edit the game won't load earlier saves. See [Mods changed since this save](troubleshooting.md).

With any mod active, achievements and Steam stat changes are blocked until exit. Modded slots and progress use separate folders, so the game's own Load page does not list vanilla saves while a mod is on. To return to them, disable the mods and restart, or start with `-nomods`.

## Next steps

- [Quarry, the map editor](editor.md): find your way round and build a campaign without editing files by hand. Individual guides cover [a first level](../editor/first-level.md), [rooms, doors and lifts](../editor/building.md), [things and connections](../editor/things.md), [textures and light](../editor/textures.md), [a whole mod](../editor/campaign.md) and [scripts](../editor/scripts.md).
- [Count shots, time a map or race a ghost](runs.md).
- [Recipes](recipes.md): small mods to copy and change, from a clock on the screen to a lever for two players.
- Choose a [manifest and folder layout](manifest.md), [replace a picture or a sound](assets.md), [build an episode](campaigns.md) or look up what a [level](levels.md) can hold.
- Pick enemies from the [monster trials](monsters.md): how soon each one hits, and how hard.
- [Find a sound, model or sky](catalogue.md) by what it is.
- Change a [gameplay value](gamedata.md), write an [event handler](scripting.md), or [share state between peers](multiplayer.md).
- [Set up editor types and run the checker](../../sdk/README.md).
- [Without the editor](without-the-editor.md): a map with a text editor and a terminal, from an empty folder to a map in the game.
- [Let an agent make the mod](agents.md): one line sets up Claude Code or another MCP client.
- Look up an [error message](troubleshooting.md), or see [where to find what](reference.md).
