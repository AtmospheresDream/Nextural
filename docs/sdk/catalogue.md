# Find a game asset

In [Quarry](editor.md) you see most of it as pictures. Take **Thing** and type a word into the field with the magnifying glass. [Textures](../editor/textures.md) have a search of their own. Sounds and music are lists of names in the panel on the right. Type `door`, and all names with that word stay.

This page finds a sound by how it sounds and a model by how it looks, also where the name does not say it. It needs a terminal and the source code of Nextural. An [agent](agents.md) can do the same search with the tools in the download.

From the repository root, try a door sound with a low tone.

```sh
tools/mcp-call find_asset '{"query":"low door","kind":"sound","limit":5}'
```

The tool searches the tables built into nxmap. You can use it without a copy of the game. An exact name comes first. Rarer words carry more weight. The search also finds parts of names, so `door` finds `thickdoor_move`. Results can match just some of the words.

Leave out `kind` to search everything. The default limit is 8 and the most you can ask for is 30.

| Kind | Where to use the name |
| --- | --- |
| sound | Set `wname` on a `trigsound` or `ambient` actor. |
| music | Set `bgm` in the map section of `mod.txt`. |
| sky | Set `sky` in the same section. |
| thing | Look up the name with `list_entities` for its settings and use it as `kind` in the right part of the plan. |
| model | A path such as `mesh_item/gun_shotgun` identifies the mesh. To place the weapon, use the thing `gun_shotgun`. |

For example, put this actor in a [plan](levels.md) and have a switch send 5.

```json
{"kind":"trigsound","at":[128,0,128],"tag":5,"set":{"wname":"door5"}}
```

The sound plays at the actor. For the sky and music of the first campaign map, use `sky = prison` and `bgm = zortch19` in the [manifest](manifest.md).

## What the words are worth

The descriptions are our own. Gpt-6.3-astra wrote them, and only a sample was checked by hand. Models and skies were described from pictures drawn from the game files. Nobody listened to the sounds or the music. A sound that says "By its name" is described from its file name, so hear it in the game before you rely on it.

## What the facts mean

Sound lengths come from sample counts. Changes in volume, tone and repeated hits are estimates. `loops` means the WAV has a loop marker. `ends join` means the signal and volume at either end are close. Neither tells you how often an actor plays the sound.

Model sizes are the spans along X, Y and Z in game units. The generator uses the editor's standing pose and scale where known, otherwise the first frame and a scale of one. These are visible mesh bounds. A collision box can differ. Colours come from the picture. A grey model marked `skin unknown` has no colour estimate.

`used` names maps or actions where there is evidence for a use. It can be empty. Counts include custom maps and old levels, as in `list_entities`. The prefix `oldmap/` marks old levels.

## Check or rebuild the tables

Run the check against your own installation.

```sh
game="$HOME/.local/share/Steam/steamapps/common/Zortch"
build/tools/nxmap catalogue "$game"
```

It prints each missing kind and name and exits with 1 if it found any. A clean check prints nothing and exits with 0. A read error gives 2.

Use a clean installation to regenerate the facts. Loose tracks, scripts and maps under `custom/` count too. Only the developer example needs `ffmpeg`. Keep the pictures outside the repository.

```sh
cd rust/nxmap
cargo run --offline --locked --example catalogue -- "$game" catalogue/facts.tsv "$HOME/nextural-pictures"
```

Look in `model/` and `sky/` for the individual PNGs and in `sheets/` for labelled groups of 16. Rebuild nxmap and the MCP server after changing either table.

Both files in `rust/nxmap/catalogue/` use tabs, with no header. Sort by kind then name. Keep empty columns, including a final tab for an empty last column.

| File | Columns in order |
| --- | --- |
| `facts.tsv` | kind, name, facts, used |
| `words.tsv` | kind, name, what it is, possible uses, search words |

The generator writes only the facts table. Write descriptions in your own words. Each description needs a matching facts row. A facts row can stand alone.

In Rust, use `nxmap::catalogue::entries()` for the full table or `nxmap::find("low door", Some("sound"))` for ranked matches. Pass `None` for all kinds. `nxmap::catalogue::installed(game)` lists local items and `nxmap::catalogue::unknown(game)` returns those missing from the table. Both take a `&Path`.
