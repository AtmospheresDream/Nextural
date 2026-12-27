# Nextural SDK tools

## Check a mod folder

Run `nextural-check` from the unpacked download. The Linux installer also copies it to `${XDG_DATA_HOME:-$HOME/.local/share}/nextural/`.

```sh
bin/nextural-check examples/hello_world
```

Pass one or more mod directories to the checker. The last path component must be the manifest ID. A failing directory gives a nonzero exit status and a diagnostic. In a checkout, `make tools` builds it as `build/tools/nextural-check`, and `make test-sdk` checks the examples and the recipes.

The checker reads the manifest and indexes assets. It checks declared files and rejects invalid content, including removed game commands and 16-bit PNGs.

- Gameplay data must use valid sections, keys and values for game build 17658549.
- Maps need their files and any music or sky supplied by the mod. `mover.script` must match `moverData.mdv4`.
- The checker compiles every `.luau` and `.lua` source in the folder. The loader accepts only `.luau` under `scripts/`.

The checker lists pictures, music and skies the game must supply. Use `nxmap check` with the game folder to look up pictures. Test playability, build-specific features and live multiplayer in the game. See the [examples](../examples) and the [recipes](../docs/sdk/recipes.md).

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
  --definitions=@nextural=sdk/nextural.d.luau examples/*/scripts/main.luau examples/recipes/*/scripts/main.luau
```

See the [language server settings](https://github.com/JohnnyMorganz/luau-lsp/blob/master/editors/code/package.json) and the [author guide](../docs/sdk/README.md).
