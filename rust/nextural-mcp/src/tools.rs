use crate::check::check;
use crate::docs;
use crate::image::{base64, from_base64};
use crate::maps::{self, Maps};
use crate::run::{Order, Report, Route, Runner, SECONDS_MAX};
use crate::validate::validate;
use crate::workspace::{FILE_MAX, NewMod, Workspace};
use nxparse::gamedata;
use nxrun::pilot::STEPS_MAX;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Mutex, PoisonError};

const TEXT_MAX: usize = 60_000;
const SHOTS_MAX: u64 = 6;

pub struct Tools {
    pub workspace: Workspace,
    pub checker: Option<PathBuf>,
    pub runner: Runner,
    pub maps: Maps,
    pub changes: Mutex<()>,
}

pub struct Answer {
    pub text: String,
    pub images: Vec<String>,
}

type Outcome = Result<Answer, String>;
type Progress<'a> = &'a dyn Fn(u64, u64, &str);

fn told(value: &Value) -> Outcome {
    let text = neat(value, 0);
    Ok(Answer {
        text,
        images: Vec::new(),
    })
}

pub fn neat(value: &Value, depth: usize) -> String {
    let short = value.to_string();
    if short.len() + depth * 2 <= 110 {
        return short;
    }
    let (pad, end) = ("  ".repeat(depth + 1), "  ".repeat(depth));
    let rows = |rows: Vec<String>| rows.join(&format!(",\n{pad}"));
    match value {
        Value::Array(items) => {
            let all = items.iter().map(|v| neat(v, depth + 1)).collect();
            format!("[\n{pad}{}\n{end}]", rows(all))
        }
        Value::Object(fields) => {
            let all = fields
                .iter()
                .map(|(k, v)| format!("{}: {}", json!(k), neat(v, depth + 1)))
                .collect();
            format!("{{\n{pad}{}\n{end}}}", rows(all))
        }
        _ => short,
    }
}

fn words<'a>(arguments: &'a Value, name: &str) -> &'a str {
    arguments
        .get(name)
        .and_then(Value::as_str)
        .unwrap_or_default()
}

fn count(arguments: &Value, name: &str, otherwise: u64) -> u64 {
    arguments
        .get(name)
        .and_then(Value::as_u64)
        .unwrap_or(otherwise)
}

fn tool(
    name: &str,
    title: &str,
    about: &str,
    reads: bool,
    fields: Value,
    needed: &[&str],
) -> Value {
    json!({
        "name": name,
        "title": title,
        "description": about,
        "inputSchema": {
            "type": "object",
            "properties": fields,
            "required": needed,
            "additionalProperties": false,
        },
        "annotations": {"readOnlyHint": reads, "destructiveHint": false, "openWorldHint": false},
    })
}

fn report(report: Report) -> Outcome {
    let mut answer = told(&report.text)?;
    answer.images = report.shots.iter().map(|s| base64(s)).collect();
    Ok(answer)
}

impl Tools {
    pub fn list(&self) -> Vec<Value> {
        let id = json!({"type": "string", "maxLength": 32, "description": "The mod's id."});
        let map = json!({"type": "string", "maxLength": 58, "description": "A map of the mod, such as yard, or a stock map, such as e1m2. Default: the mod's first map, or e1m1."});
        let skill =
            json!({"type": "string", "enum": nxrun::SKILLS, "description": "Default warrior."});
        let from = json!({"type": "array", "minItems": 3, "maxItems": 3, "items": {"type": "number"}, "description": "A floor point [x, y, z] of the map. The player is put there first, to look at a far part of the level without the way to it. He then lacks what lies on that way: keys, guns and open doors."});
        vec![
            tool(
                "search_docs",
                "Search the docs",
                "Searches the Nextural SDK guide, the Luau API, the file formats, the design rules and the examples. Use it before you write a script, a manifest or a plan, to find the exact call, key or limit. Returns matching sections with their path and line.",
                true,
                json!({
                    "query": {"type": "string", "maxLength": 200, "description": "Words to look for, such as: spawn enemy, on damage event, sky"},
                    "limit": {"type": "integer", "minimum": 1, "maximum": 30, "description": "How many results. Default 8."},
                }),
                &["query"],
            ),
            tool(
                "read_doc",
                "Read a document",
                "Returns one document of the SDK, or the list of documents when path is left out. Start with docs/sdk/README.md.",
                true,
                json!({
                    "path": {"type": "string", "maxLength": 200, "description": "A path from the list or from search_docs, such as docs/sdk/scripting.md"},
                    "from_line": {"type": "integer", "minimum": 1, "maximum": 100_000, "description": "Where to start. Long documents come in parts of 400 lines."},
                }),
                &[],
            ),
            tool(
                "list_gameplay_keys",
                "List gameplay values",
                "Lists what a mod can change in gamedata/*.gd files, including weapons, ammunition, pick-ups, movement, monsters and difficulty. Each key has a description, type, limits and stock value.",
                true,
                json!({"search": {"type": "string", "maxLength": 80, "description": "Only keys whose section or name holds this text, such as beast or damage."}}),
                &[],
            ),
            tool(
                "find_asset",
                "Find a game asset",
                "Search the stock catalogue by name, measurements, use or description. Returns names to use in plans or mod.txt. Model names are paths. Use list_entities for placement settings.",
                true,
                json!({
                    "query": {"type": "string", "minLength": 1, "maxLength": 200, "description": "Words to look for, such as low door or shotgun."},
                    "kind": {"type": "string", "enum": nxmap::catalogue::KINDS},
                    "limit": {"type": "integer", "minimum": 1, "maximum": 30, "description": "Default 8."}
                }),
                &["query"],
            ),
            tool(
                "list_entities",
                "List things to place",
                "Lists what can be placed in a map or spawned by a script: enemies, weapons, ammunition, health, switches, triggers, doors, lifts, lights and scenery, each with how often the stock maps use it, example maps, its settings and its stock health. Read from the player's own game.",
                true,
                json!({"search": {"type": "string", "maxLength": 80, "description": "Only types whose name, group or kind holds this text: enemy, weapon, health, mover, zone, beast_brute"}}),
                &[],
            ),
            tool(
                "list_stock_maps",
                "List the game's maps",
                "Lists the maps in the player's own copy of the game with their size, triangles and number of enemies, and the music and the sky that the campaign gives them. Use it to pick a map to study with describe_map.",
                true,
                json!({}),
                &[],
            ),
            tool(
                "describe_map",
                "Look into a map",
                "Describes a stock map, or a map of your mod when id is given: size, start, ways out, everything placed, triggers and textures. With at, describes that one place instead: floor and ceiling, the distance to the walls in eight directions, light, textures and the things around it. With search, lists every thing of one type with its place and settings.",
                true,
                json!({
                    "map": {"type": "string", "maxLength": 40, "description": "A name such as e1m1, or a map of your mod, such as yard."},
                    "id": id,
                    "at": {"type": "array", "minItems": 3, "maxItems": 3, "items": {"type": "number"}, "description": "A position [x, y, z] in the map. y is up. 64 units are about a player's width."},
                    "radius": {"type": "integer", "minimum": 64, "maximum": 8192, "description": "How far around at to look. Default 1024."},
                    "search": {"type": "string", "maxLength": 80, "description": "Only things whose type, kind or group holds this text, such as energydoor, water or enemy. Without at, in the whole map."},
                }),
                &["map"],
            ),
            tool(
                "show_textures",
                "Look at textures",
                "Shows the game's textures as pictures on one sheet, each with its name, its size, its average brightness from 0 to 1, where the stock maps mostly use it and how many of them do. Use it to choose textures that fit together before you write a plan. Give on for the ones the stock maps put on floors, walls or ceilings, the most used first, or on sky for the skies. Give names to compare a few. With the id of a mod, the textures of the mod come first.",
                true,
                json!({
                    "on": {"type": "string", "enum": ["floor", "wall", "ceiling", "sky"]},
                    "names": {"type": "array", "minItems": 1, "maxItems": 48, "items": {"type": "string", "maxLength": 64}, "description": "Exactly these, such as [\"tile17\", \"crate1\"]."},
                    "search": {"type": "string", "maxLength": 64, "description": "Only names that hold this text, such as light, crate or door."},
                    "page": {"type": "integer", "minimum": 1, "maximum": 1000, "description": "A page has 48 textures. Default 1."},
                    "id": id,
                }),
                &[],
            ),
            tool(
                "list_sounds",
                "List sounds, music and skies",
                "Lists the names of the game's sounds, music tracks and skies, and says how a map or a mod uses them.",
                true,
                json!({"search": {"type": "string", "maxLength": 64, "description": "Only names that hold this text, such as door."}}),
                &[],
            ),
            tool(
                "create_mod",
                "Create a mod",
                "Starts a new mod from a template in the work folder. Kind mod changes the game as it is. Kind campaign adds a new campaign with the maps you name; make each of them with build_map.",
                false,
                json!({
                    "id": {"type": "string", "maxLength": 32, "description": "Folder name: a letter, then lower case letters, digits and single underscores."},
                    "title": {"type": "string", "maxLength": 48, "description": "Name shown in the MODS menu."},
                    "description": {"type": "string", "maxLength": 400, "description": "One line shown in the menu."},
                    "kind": {"type": "string", "enum": ["mod", "campaign"]},
                    "maps": {"type": "array", "minItems": 1, "maxItems": 64, "items": {"type": "string", "maxLength": 24}, "description": "For a campaign: map names in playing order, such as [\"yard\", \"vault\"]."},
                }),
                &["id", "title", "kind"],
            ),
            tool(
                "read_mod",
                "Look into a mod",
                "Without an id, lists the mods in the work folder. With an id, lists that mod's files. With a path too, returns that text file.",
                true,
                json!({
                    "id": id,
                    "path": {"type": "string", "maxLength": 240, "description": "A file in the mod, such as scripts/main.luau"},
                }),
                &[],
            ),
            tool(
                "write_file",
                "Write a file",
                "Writes or replaces one file inside a mod made with create_mod: mod.txt, scripts/*.luau, gamedata/*.gd, pictures, sounds. Give text, or base64 for pictures and sounds. Map files are easier to make with build_map.",
                false,
                json!({
                    "id": id,
                    "path": {"type": "string", "maxLength": 240, "description": "Path inside the mod, such as scripts/main.luau or gamedata/tuning.gd"},
                    "text": {"type": "string", "maxLength": FILE_MAX, "description": "The whole new content, as text."},
                    "base64": {"type": "string", "maxLength": FILE_MAX / 3 * 4 + 4, "description": "The whole new content, as base64."},
                }),
                &["id", "path"],
            ),
            tool(
                "delete_file",
                "Delete a file",
                "Deletes one file, or a folder such as maps/map_yard with everything in it, from a mod in the work folder. The installed copy changes with the next install_mod.",
                false,
                json!({
                    "id": id,
                    "path": {"type": "string", "maxLength": 240, "description": "Path inside the mod."},
                }),
                &["id", "path"],
            ),
            tool(
                "build_map",
                "Build a map",
                "Writes a playable map into the mod from a plan: rooms, corridors, tunnels, doors, windows, stairs, ramps, walls, pillars and props, sky, lights, textures, enemies and items, movers, triggers, the start and the exit. Read docs/sdk/levels.md and examples/two_rooms/plan.json first; that plan works as it is. Replaces the map if it exists. Returns warnings and measurements, or what is wrong with the plan. The plan is kept in the mod as maps/map_<name>/plan.txt. To change a map, give change instead of plan.",
                false,
                json!({
                    "id": id,
                    "map": {"type": "string", "maxLength": 24, "description": "The map's name in the mod, such as yard."},
                    "plan": maps::plan_fields(),
                    "change": {"type": "object", "description": "Instead of plan, for a map that was built before: only those keys of the plan that change, each with its whole new value. For example {\"lights\": [...]} replaces all lights and keeps everything else. null takes a key out."},
                }),
                &["id", "map"],
            ),
            tool(
                "check_mod",
                "Check a mod",
                "Checks a mod with the loader's own code: the manifest, every file, the scripts, the gameplay values and that each map of the campaign exists. Returns passed and the list of problems. Call it after each round of changes.",
                true,
                json!({"id": id}),
                &["id"],
            ),
            tool(
                "install_mod",
                "Install a mod",
                "Checks the mod and copies it into the game's mods folder. An earlier copy that this server installed is replaced and its saves are kept. Does not switch the mod on for the player; run_game and walk_through do that for their own run only.",
                false,
                json!({"id": id}),
                &["id"],
            ),
            tool(
                "uninstall_mod",
                "Take a mod out of the game",
                "Removes the copy that install_mod put into the game's mods folder. The player's saves in it are kept, and so is the mod in the work folder, unless delete_source is true.",
                false,
                json!({
                    "id": id,
                    "delete_source": {"type": "boolean", "description": "Also deletes the mod from the work folder, for good. Default false."},
                }),
                &["id"],
            ),
            tool(
                "run_game",
                "Play a mod",
                "Plays an installed mod in the real game and returns the problems, the script log and pictures. With steps, the player walks, looks, uses, jumps, shoots and waits as you say, and each step returns the position, health, ammunition, keys and time. The run ends after the last step. Without steps, the player stands at the start for the given seconds. Use it to look at one thing. To find out whether a level can be finished, use walk_through. The player's own mod settings are put back afterwards. The game window opens on the X server that the server's DISPLAY names. A test run is silent, so sounds cannot be judged from it.",
                false,
                json!({
                    "id": id,
                    "map": map,
                    "skill": skill,
                    "steps": {
                        "type": "array", "minItems": 1, "maxItems": STEPS_MAX,
                        "description": "What the player does, in order. A step that fails ends the run. Example: [{\"do\": \"go\", \"at\": [0, 0, -300]}, {\"do\": \"look\", \"at\": [0, 120, -600]}, {\"do\": \"use\"}, {\"do\": \"wait\", \"for\": \"still\"}, {\"do\": \"picture\"}]",
                        "items": {
                            "type": "object", "required": ["do"], "additionalProperties": false,
                            "properties": {
                                "do": {"type": "string", "enum": ["go", "put", "look", "use", "jump", "kick", "fire", "fight", "heal", "weaken", "wait", "picture"], "description": "go walks to at and finds the way itself, with jumps, running jumps, stairs, lifts and dives, but it does not unlock doors. put stands the player on the floor at at without the way to it, so one run can show many places: put, picture, put, picture. look turns to at. use turns to the nearest switch, exit button, vending machine or door within 180 units, or to at, and presses the use key. used in its answer names the thing. The step fails when there is none. fire shoots, at at when it is given. fight shoots the enemies within 1500 units until none is left that it can hit. The player stands still for it, does not take cover, and leaves an enemy alone that he could not hurt for two seconds. When its seconds are over, the next step comes. Without a gun he runs to them with the wrench, which can lead into another room. heal uses the first-aid kit. weaken is only for tests: every enemy on the map then dies from the next hit, so you can quickly see what happens when all are dead. picture shows the view, towards at when it is given. After go it looks where the view is longest."},
                                "at": {"type": "array", "minItems": 3, "maxItems": 3, "items": {"type": "number"}, "description": "A place [x, y, z] in the map. For go, y is the floor. For look, the player's eyes are 141 above the floor."},
                                "seconds": {"type": "number", "minimum": 0, "maximum": SECONDS_MAX, "description": "For fire and wait, how long. Default 1. For fight, and wait with for, the longest. Default 20."},
                                "for": {"type": "string", "enum": ["moved", "still", "clear"], "description": "Ends a wait early: moved when the player was carried 40 units, still when the player rests, clear when no enemy is near."},
                            },
                        },
                    },
                    "seconds": {"type": "integer", "minimum": 1, "maximum": SECONDS_MAX, "description": "How long to play after the map has loaded. Default 15. With steps, the longest time for all of them, default 120."},
                    "screenshots": {"type": "integer", "minimum": 0, "maximum": SHOTS_MAX, "description": "Without steps, how many pictures, spread over the run. Default 2."},
                    "from": from,
                    "large_pictures": {"type": "boolean", "description": "Returns the pictures in the full size of the game window instead of half of it. For at most 6 pictures."},
                }),
                &["id"],
            ),
            tool(
                "walk_through",
                "Test a level",
                "Tests whether a level of an installed mod can be finished. A test player walks from the start to the exit in the real game: it fetches keys, presses switches, opens doors, rides lifts and shoots what stands in the way. Returns whether it reached the exit, or where and why it got stuck, what it did, the damage it took, the rooms that are not on the way, and pictures of the way. Its health is topped up unless real_health is true. Call it after each change to a map.",
                false,
                json!({
                    "id": id,
                    "map": map,
                    "skill": skill,
                    "seconds": {"type": "integer", "minimum": 10, "maximum": SECONDS_MAX, "description": "The longest time in the level. Default 600."},
                    "from": from,
                    "real_health": {"type": "boolean", "description": "Plays with the health a person has: the player takes the weapons on the way, fights every enemy he can hit and heals when he carries first aid. He does not dodge or take cover, so when he lives, a person can. Dying does not prove the fights unfair. Default false."},
                }),
                &["id"],
            ),
            tool(
                "stop_run",
                "Stop the game",
                "Stops the run that is going, if there is one, and returns what it has produced. When none is going, returns the result of the last run again.",
                false,
                json!({}),
                &[],
            ),
        ]
    }

    pub fn cancel_run(&self) {
        self.runner.cancel();
    }

    pub fn call(
        &self,
        name: &str,
        arguments: &Value,
        cancel: &AtomicBool,
        progress: Progress,
    ) -> Option<Outcome> {
        let tools = self.list();
        let known = tools
            .iter()
            .find(|t| t.get("name").and_then(Value::as_str) == Some(name))?;
        let schema = known.get("inputSchema").unwrap_or(&Value::Null);
        let arguments = &renamed(schema, arguments);
        Some(
            validate(schema, arguments, "arguments")
                .and_then(|()| self.work(name, arguments, cancel, progress)),
        )
    }

    fn work(&self, name: &str, a: &Value, cancel: &AtomicBool, progress: Progress) -> Outcome {
        let _one = matches!(
            name,
            "create_mod"
                | "write_file"
                | "delete_file"
                | "install_mod"
                | "uninstall_mod"
                | "build_map"
        )
        .then(|| self.changes.lock().unwrap_or_else(PoisonError::into_inner));
        let w = &self.workspace;
        let id = words(a, "id");
        match name {
            "search_docs" => told(&docs::search(
                words(a, "query"),
                count(a, "limit", 8) as usize,
            )),
            "read_doc" => match a.get("path").and_then(Value::as_str) {
                None => told(&docs::list()),
                Some(path) => Ok(Answer {
                    text: docs::read(path, count(a, "from_line", 1) as usize)?,
                    images: Vec::new(),
                }),
            },
            "list_gameplay_keys" => told(&keys(words(a, "search"))),
            "find_asset" => {
                if words(a, "query").trim().is_empty() {
                    return Err("Give a name or words to search for.".into());
                }
                let found = nxmap::find(words(a, "query"), a.get("kind").and_then(Value::as_str))?;
                let rows = found
                    .into_iter()
                    .take(count(a, "limit", 8) as usize)
                    .map(|e| {
                        let mut row = serde_json::Map::new();
                        row.insert("kind".into(), json!(e.kind));
                        row.insert("name".into(), json!(e.name));
                        row.insert("facts".into(), json!(e.facts));
                        for (key, text) in [("used", e.used), ("what", e.what), ("uses", e.uses)] {
                            if !text.is_empty() {
                                row.insert(key.into(), json!(text));
                            }
                        }
                        Value::Object(row)
                    })
                    .collect();
                told(&Value::Array(rows))
            }
            "list_entities" => told(&self.maps.entities(w, words(a, "search"))?),
            "list_stock_maps" => told(&self.maps.list(w)?),
            "describe_map" => {
                let map = words(a, "map");
                told(&self.maps.describe(w, id, map, a, cancel)?)
            }
            "show_textures" => {
                let mut found = self.maps.textures(w, id, a, cancel)?;
                let picture = found.as_object_mut().and_then(|f| f.remove("picture"));
                let mut answer = told(&found)?;
                answer.images = picture
                    .and_then(|p| p.as_str().map(str::to_owned))
                    .into_iter()
                    .collect();
                Ok(answer)
            }
            "list_sounds" => told(&maps::sounds(w, words(a, "search"))?),
            "delete_file" => told(&json!({"deleted": w.delete(id, words(a, "path"))?})),
            "uninstall_mod" => {
                let source = a.get("delete_source") == Some(&Value::Bool(true));
                told(&w.uninstall(id, source)?)
            }
            "build_map" => told(&maps::build(w, id, a, cancel)?),
            "create_mod" => self.create(a),
            "read_mod" => self.look(a),
            "write_file" => {
                let text = a.get("text").and_then(Value::as_str);
                let coded = a.get("base64").and_then(Value::as_str);
                let data = match (text, coded) {
                    (Some(text), None) => text.as_bytes().to_vec(),
                    (None, Some(coded)) => {
                        from_base64(coded).ok_or("base64 is not valid base64.")?
                    }
                    _ => return Err("Give either text or base64.".into()),
                };
                let path = w.write(id, words(a, "path"), &data)?;
                told(&json!({
                    "written": path,
                    "bytes": data.len(),
                    "next": "Call check_mod, then install_mod. The game keeps using the installed copy until then.",
                }))
            }
            "check_mod" => told(&check(w, self.checker.as_ref(), id, cancel)?),
            "install_mod" => {
                let found = check(w, self.checker.as_ref(), id, cancel)?;
                if found.get("passed") != Some(&Value::Bool(true)) {
                    return Err(format!(
                        "Not installed, the check found problems:\n{found:#}"
                    ));
                }
                let summary = w.summary(id)?;
                w.install(id)?;
                told(&json!({
                    "installed": id,
                    "title": summary.title,
                    "needs": summary.requires,
                    "next": "Call walk_through to test a level, or run_game to see the mod in the game. The player switches it on in the MODS menu.",
                }))
            }
            "run_game" | "walk_through" => {
                let summary = w.installed(id)?;
                let first = summary
                    .campaigns
                    .iter()
                    .flat_map(|c| &c.episodes)
                    .flat_map(|e| &e.1)
                    .find(|m| *m != "ending");
                let map = match words(a, "map") {
                    "" => first.map_or("e1m1", String::as_str),
                    map if map.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') => map,
                    _ => return Err("A map name has only letters, digits and underscores.".into()),
                };
                let skill = match words(a, "skill") {
                    "" => "warrior",
                    skill => skill,
                };
                let steps = a.get("steps").cloned();
                if steps.is_some() && count(a, "screenshots", 0) > 0 {
                    return Err("screenshots is only for a run without steps. Take pictures with the step {\"do\": \"picture\"}.".into());
                }
                if steps.is_none() && name == "run_game" && a.get("from").is_some() {
                    return Err("from is only for a run with steps.".into());
                }
                let walk = name == "walk_through";
                let route = (walk || steps.is_some())
                    .then(|| {
                        let from = a.get("from").cloned();
                        let mortal = a.get("real_health") == Some(&Value::Bool(true));
                        maps::installed(w, id, map).map(|map| Route {
                            map,
                            steps,
                            from,
                            mortal,
                        })
                    })
                    .transpose()?;
                let (seconds, shots) = match (walk, &route) {
                    (true, _) => (SECONDS_MAX, 0),
                    (_, Some(_)) => (120, 0),
                    _ => (15, 2),
                };
                let order = Order {
                    id,
                    map,
                    skill,
                    seconds: count(a, "seconds", seconds),
                    shots: count(a, "screenshots", shots),
                    large: a.get("large_pictures") == Some(&Value::Bool(true)),
                    route,
                };
                report(self.runner.run(w, &order, cancel, progress)?)
            }
            "stop_run" => match self.runner.stop() {
                Some(last) => report(last),
                None => told(&json!({"result": "Nothing is running and nothing has run yet."})),
            },
            _ => Err("This tool is not ready.".into()),
        }
    }

    fn create(&self, a: &Value) -> Outcome {
        let maps: Option<Vec<&str>> = a
            .get("maps")
            .and_then(Value::as_array)
            .map(|m| m.iter().filter_map(Value::as_str).collect());
        let campaign = words(a, "kind") == "campaign";
        if campaign != maps.is_some() {
            return Err(if campaign {
                "A campaign needs maps: the names of its maps in playing order."
            } else {
                "Only a campaign takes maps. Use kind campaign."
            }
            .into());
        }
        let new = NewMod {
            id: words(a, "id"),
            title: words(a, "title"),
            description: words(a, "description"),
            maps,
        };
        let files = self.workspace.create(&new)?;
        let files: Vec<&String> = files.iter().map(|f| &f.0).collect();
        told(&json!({
            "created": new.id,
            "folder": self.workspace.work.join(new.id).display().to_string(),
            "files": files,
            "next": if campaign { "Make each map with build_map, then check_mod." } else { "Change scripts/main.luau with write_file, then check_mod." },
        }))
    }

    fn look(&self, a: &Value) -> Outcome {
        let w = &self.workspace;
        let id = words(a, "id");
        if id.is_empty() {
            return told(&json!({"mods": w.list(), "folder": w.work.display().to_string()}));
        }
        let Some(path) = a.get("path").and_then(Value::as_str) else {
            let files: Vec<Value> = w
                .files(id)?
                .into_iter()
                .take(1000)
                .map(|(path, bytes)| json!({"path": path, "bytes": bytes}))
                .collect();
            return told(&json!({"mod": id, "files": files}));
        };
        let data = w.read(id, path)?;
        let text = String::from_utf8(data).map_err(|_| "This file is not text.")?;
        if text.len() > TEXT_MAX {
            return Err(format!(
                "This file has {} bytes, more than can be shown here.",
                text.len()
            ));
        }
        Ok(Answer {
            text,
            images: Vec::new(),
        })
    }
}

fn renamed(schema: &Value, arguments: &Value) -> Value {
    let mut out = arguments.clone();
    for (given, wanted) in [("search", "query"), ("query", "search")] {
        let takes = |name: &str| schema.pointer(&format!("/properties/{name}")).is_some();
        if let Some(fields) = out.as_object_mut()
            && takes(wanted)
            && !takes(given)
            && !fields.contains_key(wanted)
            && let Some(value) = fields.remove(given)
        {
            fields.insert(wanted.to_owned(), value);
        }
    }
    out
}

fn keys(search: &str) -> Value {
    let search = search.to_lowercase();
    gamedata::keys()
        .filter(|k| {
            format!("{}.{}", k.section, k.key)
                .to_lowercase()
                .contains(&search)
        })
        .map(|k| {
            json!({
                "section": k.section,
                "key": k.key,
                "about": k.about,
                "type": k.kind,
                "min": k.min,
                "max": k.max,
                "stock": k.vanilla,
                "times_boss_health_of_the_skill": k.scales_with_difficulty,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gameplay_search_includes_the_description() {
        let result = keys("gun_shotgun.pellets");
        let row = result.get(0);
        assert_eq!(row.and_then(|r| r.get("stock")), Some(&json!(13.0)));
        assert!(
            row.and_then(|r| r.get("about"))
                .and_then(Value::as_str)
                .is_some_and(|s| !s.is_empty())
        );
    }

    #[test]
    fn find_asset_works_without_the_game() -> Result<(), String> {
        let tools = crate::server(crate::Options {
            work: Some(std::env::temp_dir()),
            game: None,
            check: None,
            host: crate::Host::default(),
        })?;
        let ask = |args: Value| {
            tools
                .call("find_asset", &args, &AtomicBool::new(false), &|_, _, _| {})
                .ok_or("missing tool")?
        };
        let result = ask(json!({"query":"door5","kind":"sound","limit":1}))?;
        let rows: Value = serde_json::from_str(&result.text).map_err(|e| e.to_string())?;
        assert_eq!(rows.as_array().map(Vec::len), Some(1));
        assert_eq!(rows.pointer("/0/name"), Some(&json!("door5")));
        assert!(ask(json!({"query":"door","limit":31})).is_err());
        assert!(ask(json!({"query":"door","kind":"texture"})).is_err());
        Ok(())
    }

    #[test]
    fn search_and_query_mean_the_same() {
        let schema = json!({"properties": {"query": {}}});
        let out = renamed(&schema, &json!({"search": "door", "limit": 2}));
        assert_eq!(out, json!({"query": "door", "limit": 2}));
        assert_eq!(renamed(&json!({"properties": {}}), &out), out);
    }
}
