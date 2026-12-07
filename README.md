# Nextural

Nextural is an unofficial mod loader and modding SDK for **Zortch**. It adds:

- Mod folders with new campaigns, episodes and levels, picked from an in-game menu, each with its own saves.
- Loose-file overrides for the game's textures, sounds, models, music and scripts.
- Data files to tweak enemy, weapon and item stats.
- Sandboxed [Luau](https://luau.org) scripting for game events, with a networking API for multiplayer mods. Scripts get no file, OS or raw network access.

With any mod active, Nextural blocks Steam achievements and stats. Unmodded play behaves exactly like the normal game.

> **Status: pre-release, in development.** Nextural has not had its security audit yet. Don't load mods from people you don't trust. There will be no binary releases until the audit is done.

## What this repository contains

This repository holds only Nextural's own code and documentation: the loader, the Luau SDK, the file-format docs and example mods. It contains no game files, game code or decompiled code. You need your own copy of Zortch.

## Not affiliated

Nextural is a fan project. It isn't made, endorsed or supported by Zortch's developer. The name "Zortch" appears only to say which game it works with.

## Licence

Nextural is released under the [PolyForm Noncommercial License 1.0.0](LICENSE.md). It's free for personal, hobby, research and other noncommercial use. You may not sell it or use it commercially. Third-party components, such as Luau (MIT), keep their own licences.

Required Notice: Copyright (c) 2026 Atmosphere Studios
