# Make a Zortch mod

A mod can bring new maps and campaigns, change numbers of the game, replace pictures and sounds, and run scripts. You need your own copy of the game. The [security review](../../SECURITY.md) is not finished, so use only your own mods or ones from people you trust.

## Make a map

Maps and campaigns are made in [Quarry](editor.md), the map editor. It is a download of its own for Windows and Linux. You draw rooms, put doors and enemies into them, and play the map with one key. For that you do not even have to install Nextural.

[Make a map](make-a-map.md) leads you from the download to a small map that you can give to a friend. If you would rather write a map as a text file, take [Without the editor](without-the-editor.md).

## Install

To play mods, and for a mod without a map, install the loader as the [README](../../README.md#install) says. That makes a `mods` folder in the game's folder, beside `Zortch.exe`. The download also holds these documents, the [examples](../../examples), the [editor types](../../sdk/README.md) and three programs for authors in `bin`: `nextural-check` finds mistakes in a mod, `nxmap` builds and checks [levels](levels.md) without the editor, and `nextural-mcp` serves [agents](agents.md). On Windows their names end in `.exe`. Run them in a terminal in the unpacked folder:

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

4. In **MODS**, enable **Hello World** and restart the game. Look for `Hello World loaded` in `mods/hello_world/log.txt`. Start a map: the greeting stands in the upper half of the screen for eight seconds. Change the greeting and restart to try your edit. Saves made before an edit are refused after it, see [Mods changed since this save](troubleshooting.md).

With any mod active, achievements and Steam stat changes are blocked until exit. Modded slots and progress use separate folders, so the game's own Load page does not list vanilla saves while a mod is on. To return to them, disable the mods and restart, or start with `-nomods`.

## Next steps

- [Quarry, the map editor](editor.md): what is where, and how to make a whole campaign without writing files by hand. The pages after it: [a first level](../editor/first-level.md), [rooms, doors and lifts](../editor/building.md), [things and connections](../editor/things.md), [textures and light](../editor/textures.md), [a whole mod](../editor/campaign.md) and [scripts](../editor/scripts.md).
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
