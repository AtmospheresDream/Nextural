# Nextural SDK tools

## Editor types

Install the Luau Language Server extension for VS Code. Open the unpacked download or a checkout. Add the following to your workspace's `.vscode/settings.json` and run **Luau: Reload Language Server**:

```json
{
  "luau-lsp.platform.type": "standard",
  "luau-lsp.fflags.enableNewSolver": true,
  "luau-lsp.types.definitionFiles": {
    "@nextural": "sdk/nextural.d.luau"
  }
}
```

If the mod has its own workspace, use the absolute path to `nextural.d.luau` instead. Other clients can pass the same platform, solver and definition-file settings to luau-lsp. The declarations describe globals and the return types of literal `require("zt/...")` calls. Local script modules can return any author-defined value. The file belongs to the editor. Keep it outside the installed mod.

With luau-lsp 1.70.1 on your path, check the examples from the folder that holds `sdk` and `examples`:

```sh
luau-lsp analyze --flag:LuauSolverV2=true --platform=standard \
  --definitions=@nextural=sdk/nextural.d.luau examples/*/scripts/main.luau
```

See the [language server settings](https://github.com/JohnnyMorganz/luau-lsp/blob/master/editors/code/package.json) and the [author guide](../docs/sdk/README.md).

## Check a mod folder

`nextural-check` is in the `bin` folder of the download and in the folder `nextural` in the game's folder:

```sh
bin/nextural-check examples/hello_world
```

Pass one or more mod directories to the checker. The last path component must be the manifest ID. A failing directory gives a nonzero exit status and a diagnostic. In a checkout, `make tools` builds it as `build/tools/nextural-check`, and `make test-sdk` checks the examples.

The checker reads the real manifest, indexes mod assets, runs content checks and checks declared file references. It knows every gameplay key of game build 17658549, and any other section, key or bad value fails the check, as do removed game commands and pictures with 16 bits per channel. It also checks that `mover.script` fits the meshes in `moverData.mdv4`, and that a map has its files and the music and sky that it takes from the mod. Every `.luau` and `.lua` source in the supplied folder is checked and compiled. The loader itself accepts only `.luau` scripts under `scripts/`.

A passing check verifies the supplied files. The checker does not know the files of the game: it prints the names of pictures, music and skies that the mod does not have, and `nxmap check` looks for the pictures in the game. Map playability, build-specific features and live multiplayer need the game. See the [three examples](../examples).
