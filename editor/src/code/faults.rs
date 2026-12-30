use super::help;
use super::host::{Raw, Spot};
use super::lex::Kind;
use super::names::{ENEMIES, GIFTS, Known, OPENS, near, whats, words_of};
use super::sheet::Sheet;
use nxmap::letters;
use std::ops::Range;

#[derive(Clone, Debug, PartialEq)]
pub struct Fault {
    pub at: Range<usize>,
    pub line: usize,
    pub words: String,
    pub bad: bool,
    pub thing: Option<String>,
}

impl Fault {
    pub fn better(&self, text: &str) -> Option<String> {
        let word = self
            .words
            .rsplit_once("Did you mean ")?
            .1
            .strip_suffix('?')?;
        let word = word
            .strip_prefix('"')
            .and_then(|w| w.strip_suffix('"'))
            .unwrap_or(word);
        let word = if word == "not" { "not " } else { word };
        let old = text.get(self.at.clone())?;
        if let Some(quote) = text[..self.at.start]
            .chars()
            .next_back()
            .filter(|q| matches!(q, '"' | '\''))
            && text[self.at.end..].starts_with(quote)
        {
            return Some(super::names::escaped(word, quote));
        }
        Some(if old.starts_with(['"', '\'']) {
            super::names::quoted(word)
        } else {
            word.into()
        })
    }
}

const GLOBALS: &str = "world player game ghost ui store assets log net on print require assert error \
    ipairs pairs next select type typeof tonumber tostring rawequal rawget rawset rawlen \
    setmetatable getmetatable pcall xpcall unpack collectgarbage math string table utf8 bit32 \
    vector buffer coroutine";
const DEAF: [&str; 5] = [
    "damage",
    "pickup",
    "pickup_taken",
    "zone_enter",
    "secret_found",
];

fn of_type(name: &str) -> Option<(&str, &'static str)> {
    let bare = name.strip_suffix('?').unwrap_or(name);
    let known = [
        ("UI", "ui"),
        ("World", "world"),
        ("Player", "player"),
        ("Game", "game"),
        ("Ghost", "ghost"),
        ("Store", "store"),
        ("Assets", "assets"),
        ("Log", "log"),
        ("Net", "net"),
        ("Sync", "sync"),
        ("Map", "map"),
        ("Thing", "A thing of the map"),
        ("Entity", "A monster or thing"),
        ("MapInfo", "world.map_info()"),
        ("PeerInfo", "A player"),
        ("ShotInfo", "The report of a shot"),
        ("ReloadInfo", "The report of a reload"),
        ("RunInfo", "The report of a run"),
        ("TextOptions", "The options of ui.text"),
    ];
    if let Some(known) = known.iter().find(|k| k.0 == bare) {
        return Some((bare, known.1));
    }
    let library = bare.strip_prefix("typeof(")?.strip_suffix(')')?;
    let all = GLOBALS.split_whitespace();
    let name = all.into_iter().find(|g| *g == library)?;
    Some((bare, name))
}

fn keys_of(name: &str) -> &'static [&'static str] {
    match name {
        "map" => &[
            "thing",
            "on",
            "say",
            "rule",
            "trial",
            "wait",
            "message",
            "control",
            "pickup",
            "take",
            "set_inventory",
            "trigger",
            "count",
            "give",
            "appear",
            "move",
            "teleport",
        ],
        "Thing" => &[
            "when", "open", "start", "alive", "moved", "at", "name", "entity",
        ],
        "Entity" => &[
            "kind", "pos", "ori", "vel", "hp", "hp_max", "alive", "awake", "id", "peer", "set_hp",
            "set_pos", "hurt", "kill", "push",
        ],
        "ui" => &["message", "text", "rect", "image", "project", "aspect"],
        "world" => &[
            "spawn",
            "control",
            "pickup",
            "find",
            "secrets",
            "trigger",
            "raycast",
            "set_next_map",
            "map_name",
            "map_info",
        ],
        "player" => &[
            "get",
            "give",
            "view",
            "set_down",
            "inventory",
            "take",
            "set_inventory",
        ],
        "game" => &["time", "skill", "build", "steps", "practice"],
        "ghost" => &["race", "pose", "status"],
        "store" => &["get", "set", "del"],
        "assets" => &["read_text"],
        "log" => &["info", "warn"],
        "net" => &[
            "state",
            "is_host",
            "self",
            "peers",
            "request_host",
            "define",
            "send",
            "on",
            "kick",
        ],
        "math" => &[
            "abs", "floor", "ceil", "max", "min", "random", "round", "sqrt", "clamp", "pi", "huge",
            "sin", "cos", "pow", "sign", "rad", "deg",
        ],
        "string" => &[
            "format", "sub", "len", "find", "gsub", "match", "gmatch", "lower", "upper", "split",
            "rep", "byte", "char", "reverse",
        ],
        "table" => &[
            "insert", "remove", "sort", "concat", "find", "clear", "clone", "unpack", "pack",
            "freeze", "create",
        ],
        "vector" => &[
            "create",
            "magnitude",
            "normalize",
            "dot",
            "cross",
            "floor",
            "zero",
            "one",
            "angle",
            "min",
            "max",
            "abs",
            "clamp",
        ],
        _ => &[],
    }
}

fn simple(name: &str) -> Option<&'static str> {
    let bare = name.strip_suffix('?').unwrap_or(name);
    let bare = bare.trim_matches(['(', ')']);
    Some(match bare {
        "number" => "a number",
        "string" => "a text",
        "boolean" => "true or false",
        "vector" => "a place, such as vector.create(0, 0, 0)",
        "nil" => "nothing (nil)",
        "true" => "true",
        "false" => "false",
        "Entity" => "a monster or thing",
        _ if bare.starts_with('"') && !bare.contains('|') => "a text",
        _ if bare.starts_with('{') => "a list",
        _ if bare.contains("->") => "a function",
        _ => return None,
    })
}

fn choice(name: &str) -> Option<Vec<&str>> {
    let bare = name
        .strip_suffix('?')
        .unwrap_or(name)
        .trim_matches(['(', ')']);
    let all: Vec<&str> = bare.split(" | ").map(str::trim).collect();
    let quoted = |w: &&str| w.starts_with('"') && w.ends_with('"') && w.len() > 1;
    (all.len() > 1 && all.iter().all(quoted)).then_some(all)
}

fn list(all: &[&str]) -> String {
    match all {
        [] => String::new(),
        [one] => (*one).into(),
        [first @ .., last] => format!("{} or {last}", first.join(", ")),
    }
}

fn did_you_mean<'a>(word: &str, all: impl Iterator<Item = &'a str>) -> String {
    near(word, all).map_or(String::new(), |w| format!(" Did you mean {w}?"))
}

fn syntax(words: &str) -> String {
    let words = words.replace("<eof>", "the end of the file");
    if let Some(rest) = words.strip_prefix("Expected ") {
        if let Some((what, after)) = rest.split_once(" (to close ") {
            let (opened, _) = after.split_once(')').unwrap_or((after, ""));
            let (open, place) = opened.split_once(" at ").unwrap_or((opened, ""));
            return if let Some(line) = place.strip_prefix("line ") {
                format!("{what} is missing. It closes {open} in line {line}.")
            } else {
                format!("{what} is missing. It closes {open}.")
            };
        }
        if let Some((what, got)) = rest.split_once(", got ") {
            if what.starts_with("identifier when parsing expression") {
                return format!("Something is missing before {got}.");
            }
            let what = what.split(" when ").next().unwrap_or(what);
            return match what {
                _ if what.contains("<string>") => {
                    "Nothing is called here yet. Put () behind the name.".into()
                }
                "identifier" => format!("Write a name here, not {got}."),
                _ => format!("{what} is missing before {got}."),
            };
        }
    }
    if words.starts_with("Incomplete statement") {
        return "This line does nothing yet. Call it with (), or put a value into it with =."
            .into();
    }
    if words.starts_with("Malformed string") {
        return "The quotation mark at the end of this text is missing.".into();
    }
    if let Some((old, new)) = words
        .strip_prefix("Unexpected ")
        .and_then(|w| w.split_once("; did you mean "))
    {
        let new = new.replace(['\'', '?'], "");
        return format!("Luau does not know {old}. Did you mean {new}?");
    }
    if let Some((what, _)) = words.split_once(" statement must be inside a loop") {
        return format!("{what} only works inside a loop.");
    }
    let plain = [
        ("Malformed number", "This number is not written right."),
        (
            "Malformed interpolated",
            "A ` or a } is missing in this text.",
        ),
        (
            "String literal contains",
            "In this text a \\ stands before a letter that does not go with it. Write \\\\ for a plain \\.",
        ),
        (
            "Interpolated string literal contains",
            "In this text a \\ stands before a letter that does not go with it. Write \\\\ for a plain \\.",
        ),
        (
            "Assigned expression must",
            "Nothing can be put into this. To compare two things write ==.",
        ),
        ("Exceeded allowed recursion", "This is nested too deeply."),
    ];
    let known = plain.iter().find(|p| words.starts_with(p.0));
    known.map_or(words, |p| p.1.into())
}

fn lint(raw: &Raw) -> String {
    match raw.word(0) {
        "UnreachableCode" => "This never runs: the lines before leave the function.".into(),
        "MultiLineStatement" => {
            "This goes on from the line before. Put a ; there if that is not meant.".into()
        }
        "DuplicateCondition" => "The same condition stands here twice.".into(),
        "DuplicateFunction" => "A function with this name is there already.".into(),
        "UninitializedLocal" => "This has no value yet.".into(),
        "MisleadingAndOr" => {
            "This can give the wrong value. Write if a then b else c instead.".into()
        }
        "ForRange" => "This loop does not run as it looks: check where it starts and ends.".into(),
        _ => raw.word(1).trim_end_matches('.').to_owned() + ".",
    }
}

pub struct Around<'a> {
    pub files: &'a [&'a str],
    pub maps: &'a [&'a str],
    pub known: &'a dyn Fn(&str) -> Option<&'a Known>,
}

struct Reader<'a> {
    text: &'a str,
    sheet: &'a Sheet,
    out: Vec<Fault>,
    locals: Vec<&'a str>,
    made: std::collections::HashSet<&'a str>,
}

impl Reader<'_> {
    fn spot(&self, at: Spot) -> usize {
        let line = self.sheet.range(at.0, self.text);
        let mut to = (line.start + at.1).min(line.end);
        while !self.text.is_char_boundary(to) {
            to -= 1;
        }
        to
    }

    fn put(&mut self, at: Range<usize>, words: String, bad: bool) {
        let line = self.sheet.line(at.start);
        self.out.push(Fault {
            at,
            line,
            words,
            bad,
            thing: None,
        });
    }

    fn put_thing(&mut self, at: Range<usize>, words: String, name: &str) {
        self.put(at, words, true);
        if let Some(fault) = self.out.last_mut() {
            fault.thing = Some(name.into());
        }
    }

    fn ours(&self, call: &str) -> bool {
        let head = call.split(['.', ':']).next().unwrap_or("");
        let last = call.rsplit(['.', ':']).next().unwrap_or("");
        GLOBALS.split_whitespace().any(|g| g == head)
            || head == "map"
            || call.contains(':')
                && keys_of("Thing")
                    .iter()
                    .chain(keys_of("Entity"))
                    .any(|k| *k == last)
    }

    fn raw(&mut self, raw: &Raw, around: &Around) {
        let at = self.spot(raw.from)..self.spot(raw.to);
        match raw.kind.as_str() {
            "name" => {
                let name = raw.word(0);
                if self.made.contains(name) {
                    return;
                }
                let own = self.locals.iter().copied().filter(|w| *w != name);
                let all = own.chain(GLOBALS.split_whitespace());
                let more = did_you_mean(name, all);
                self.put(at, format!("{name} is not known here.{more}"), true);
            }
            "part" => {
                let Some((kind, on)) = of_type(raw.word(0)) else {
                    return;
                };
                let key = raw.word(1);
                let own = if keys_of(kind).is_empty() {
                    keys_of(on)
                } else {
                    keys_of(kind)
                };
                let more = did_you_mean(key, own.iter().copied());
                let from = self.text[at.clone()].rfind(key).unwrap_or(0) + at.start;
                self.put(from..at.end, format!("{on} has no {key}.{more}"), true);
            }
            "count" => {
                let whole = &self.text[at.clone()];
                let call = match whole.rfind(')') {
                    Some(end) if whole[end + 1..].starts_with(':') => &whole[end + 1..],
                    _ => whole.split('(').next().unwrap_or(""),
                };
                if !self.ours(call) {
                    return;
                }
                let own = usize::from(call.contains(':'));
                let number = |i: usize| raw.word(i).parse::<usize>().ok();
                let (Some(least), Some(got)) = (number(0), number(2)) else {
                    return;
                };
                let least = least.saturating_sub(own);
                let got = got.saturating_sub(own);
                let most = number(1).map(|m| m - own.min(m));
                let shape = help::of(call).map_or("", |h| h.shape);
                let call = call.trim_start_matches(':');
                let words = if got < least {
                    let s = if least == 1 { "value" } else { "values" };
                    format!("{call} needs {least} {s} and has {got}: {call}{shape}")
                } else {
                    let most = most.unwrap_or(least);
                    format!("{call} takes only {most} and has {got}: {call}{shape}")
                };
                self.put(at, words, true);
            }
            "wrong" => {
                let (want, got) = (raw.word(0), raw.word(1));
                if let Some(all) = choice(want) {
                    if !(got.starts_with('"') && got.ends_with('"')) {
                        return;
                    }
                    if self
                        .sheet
                        .whens
                        .iter()
                        .any(|w| w.what_at.start.abs_diff(at.start) <= 1)
                    {
                        return;
                    }
                    let more = format!("This can be {}, not {got}.", list(&all));
                    self.put(at, more, true);
                    return;
                }
                let strict = ["number", "vector", "boolean", "Entity"];
                if !strict.contains(&want.strip_suffix('?').unwrap_or(want)) && want != "string" {
                    return;
                }
                let basic = [
                    "number", "string", "boolean", "vector", "nil", "true", "false",
                ];
                let plain = basic.contains(&got) || simple(got).is_some_and(|s| s == "a text");
                let given = self.sheet.call_at(at.start, self.text).is_some();
                let guessed = !given || got == "nil" && &self.text[at.clone()] != "nil";
                if !plain || guessed || want == "string" && got == "number" {
                    return;
                }
                if let (Some(want), Some(got)) = (simple(want), simple(got))
                    && want != got
                {
                    self.put(at, format!("This has to be {want}, not {got}."), true);
                }
            }
            "fixed" if of_type(raw.word(0)).is_some_and(|t| t.0 == "Entity") => {
                let more = match raw.word(1) {
                    "hp" => " Use :set_hp(health).",
                    "pos" => " Use :set_pos(place).",
                    _ => "",
                };
                self.put(at, format!("{} can only be read.{more}", raw.word(1)), true);
            }
            "nil" if raw.word(0) == "Entity?" => {
                let name = &self.text[at.clone()];
                let name = name.rfind(['.', ':']).map_or(name, |i| &name[..i]);
                let plain = name.chars().all(|c| c.is_alphanumeric() || c == '_');
                let ask = if plain {
                    format!("Ask first: if {name} then")
                } else {
                    "Put it into a local and ask first: if it then".into()
                };
                self.put(at, format!("This can be nothing (nil). {ask}"), false);
            }
            "file" => {
                let name = raw.word(0);
                let bare: Vec<&str> = around
                    .files
                    .iter()
                    .filter_map(|f| super::host::module(f))
                    .collect();
                if name.is_empty() || bare.contains(&name) || name == super::host::HELPER {
                    return;
                }
                let words = if name.starts_with('.') || name.contains("/.") {
                    let plain = name.trim_start_matches(['.', '/']);
                    format!("The game takes no dots here. Write require(\"{plain}\").")
                } else {
                    let more = did_you_mean(name, bare.into_iter());
                    format!("There is no scripts/{name}.luau.{more}")
                };
                self.put(at, words, true);
            }
            "lint" => self.put(at, lint(raw), false),
            "other" if raw.word(0) == "39" => {
                let words = raw.word(1);
                let plain = words
                    .split_once("operands of types ")
                    .and_then(|w| w.1.split_once(';'))
                    .and_then(|w| w.0.split_once(" and "));
                let sure = |t: &str| !t.contains('?') && !t.starts_with("{ read ");
                let sign = words.split('\'').nth(1).unwrap_or("");
                let seen = self.has_sign(&at, sign);
                let plain = plain.filter(|(a, b)| seen && sure(a) && sure(b));
                if let Some((a, b)) = plain.and_then(|(a, b)| Some((simple(a)?, simple(b)?)))
                    && a != b
                    && ![a, b].contains(&"nothing (nil)")
                {
                    self.put(at, format!("{a} and {b} do not go together here."), true);
                }
            }
            _ => {}
        }
    }

    fn has_sign(&self, at: &Range<usize>, sign: &str) -> bool {
        let tokens = self.sheet.tokens.iter();
        let here = tokens.filter(|t| at.contains(&t.from));
        let mut deep = 0;
        let mut found = false;
        for word in here.map(|t| &self.text[t.range()]) {
            match word {
                "[" => return false,
                "(" | "{" => deep += 1,
                ")" | "}" => deep -= 1,
                _ => found |= deep == 0 && word == sign,
            }
        }
        found
    }

    fn own(&mut self, around: &Around) {
        let sheet = self.sheet;
        let map = sheet.map(self.text);
        let known = match &map {
            Some((name, at)) => {
                if !around.maps.contains(&name.as_str()) {
                    let more = did_you_mean(name, around.maps.iter().copied());
                    let words = format!("This mod has no map {name}.{more}");
                    self.put(at.clone(), words, true);
                }
                (around.known)(name)
            }
            None => None,
        };
        if let Some(known) = known {
            for named in &sheet.things {
                if known.kind(&named.name).is_none() {
                    let more = near(&named.name, known.names())
                        .map_or(String::new(), |n| format!(" Did you mean \"{n}\"?"));
                    let words = format!("This map has no \"{}\".{more}", named.name);
                    self.put(named.at.clone(), words, true);
                }
            }
        }
        for when in &sheet.whens {
            if when.thing.is_empty() {
                self.event(when);
                continue;
            }
            let kind = known.and_then(|k| k.kind(&when.thing));
            let Some(kind) = kind else {
                if words_of(&when.what).is_empty()
                    && sheet.things.iter().any(|t| t.name == when.thing)
                {
                    let words = format!(
                        "\"{}\" is none of the words that can stand here: dies, taken, used, entered, near, moves, returns.",
                        when.what
                    );
                    self.put(when.what_at.clone(), words, true);
                }
                continue;
            };
            let can = whats(kind);
            if can.is_empty() {
                self.put(
                    when.what_at.clone(),
                    format!("{} is a light. It has no events.", when.thing),
                    true,
                );
            } else if !can.contains(&when.what.as_str()) {
                let can: Vec<String> = can.iter().map(|w| format!("\"{w}\"")).collect();
                let can: Vec<&str> = can.iter().map(String::as_str).collect();
                let words = format!(
                    "{} knows no \"{}\", only {}.",
                    when.thing,
                    when.what,
                    list(&can)
                );
                self.put(when.what_at.clone(), words, true);
            } else if when.what == "used" && known.is_some_and(|k| !k.has_sign(&when.thing)) {
                let words = format!(
                    "{} moves nothing, so a script cannot see that it is used yet.",
                    when.thing
                );
                self.put_thing(when.what_at.clone(), words, &when.thing);
            }
        }
        for (i, what, name) in sheet.sets_off(self.text) {
            let Some((kind, known)) = known.and_then(|k| Some((k.kind(name)?, k))) else {
                continue;
            };
            let at = sheet.tokens[i].range();
            if what == "open" && kind.starts_with("xDoor") && !kind.starts_with("xDoorKey") {
                let words =
                    format!("{name} opens for the player, it does not wait for a script yet.");
                self.put_thing(at, words, name);
            } else if !OPENS.contains(&kind) {
                let words = format!(
                    "A script cannot {what} {name}. It can open doors, gates and force fields, and start sounds, earthquakes and explosions."
                );
                self.put(at, words, true);
            } else if !known.has_tag(name) {
                let words = format!("{name} has no number yet, so a script cannot {what} it.");
                self.put_thing(at, words, name);
            }
        }
        for call in &sheet.calls {
            let Some(first) = &call.first else {
                continue;
            };
            let at = call.first_at.start + 1..call.first_at.end - 1;
            match (call.on.as_str(), call.name.as_str()) {
                ("on", "") | ("map", "on") if help::event(first).is_none() => {
                    let all = help::GROUPS[1].1.iter().map(|h| h.name.trim_matches('"'));
                    let more = did_you_mean(first, all.filter(|n| *n != "on"));
                    self.put(at, format!("There is no event \"{first}\".{more}"), true);
                }
                ("world", "spawn") => {
                    let bare = first.strip_prefix("beast_");
                    if bare.is_some_and(|b| !ENEMIES.split_whitespace().any(|e| e == b)) {
                        let more = did_you_mean(bare.unwrap_or(""), ENEMIES.split_whitespace());
                        let more = more.replace("mean ", "mean beast_");
                        self.put(at, format!("There is no monster {first}.{more}"), true);
                    } else if GIFTS.split_whitespace().any(|g| g == first) {
                        self.put(at, "Only monsters can appear like this. Things to take come with player.give.".into(), true);
                    } else if ENEMIES.split_whitespace().any(|e| e == first) {
                        self.put(
                            at,
                            format!("There is no monster {first}. Did you mean beast_{first}?"),
                            true,
                        );
                    }
                }
                ("player", "give") | ("world", "pickup")
                    if !GIFTS.split_whitespace().any(|g| g == first) =>
                {
                    let more = did_you_mean(first, GIFTS.split_whitespace());
                    self.put(
                        at,
                        format!("The player cannot be given \"{first}\".{more}"),
                        true,
                    );
                }
                _ => {}
            }
        }
    }

    fn event(&mut self, when: &super::sheet::When) {
        if !DEAF.contains(&when.what.as_str()) {
            return;
        }
        let first = self
            .sheet
            .calls
            .partition_point(|c| c.at.start < when.body.start);
        for call in self.sheet.calls[first..]
            .iter()
            .take_while(|c| c.at.start < when.body.end)
        {
            let name = format!("{}.{}", call.on, call.name);
            let deaf = matches!(
                name.as_str(),
                "world.spawn"
                    | "world.trigger"
                    | "player.give"
                    | "world.pickup"
                    | "world.control"
                    | "player.set_inventory"
                    | "player.take"
            );
            if deaf {
                let words = format!(
                    "{name} does nothing inside \"{}\". Note that it happened and do it in the next \"tick\".",
                    when.what
                );
                self.put(call.at.clone(), words, false);
            }
        }
    }
}

pub fn read(text: &str, sheet: &Sheet, rows: &[Raw], around: &Around) -> Vec<Fault> {
    let mut reader = Reader {
        text,
        sheet,
        out: vec![],
        locals: vec![],
        made: Default::default(),
    };
    let broken: Vec<&Raw> = rows.iter().filter(|r| r.kind == "syntax").collect();
    if broken.is_empty() {
        if rows.iter().any(|r| r.kind == "name") {
            let word = |i| {
                sheet
                    .tokens
                    .get(i)
                    .map_or("", |t: &super::lex::Token| &text[t.range()])
            };
            for (i, token) in sheet
                .tokens
                .iter()
                .enumerate()
                .filter(|(_, t)| t.kind == Kind::Name)
            {
                let before = if i > 0 { word(i - 1) } else { "" };
                let name = &text[token.range()];
                if before == "function" || word(i + 1) == "=" {
                    reader.made.insert(name);
                }
                if matches!(before, "local" | "function" | "(" | "," | "for") {
                    reader.locals.push(name);
                }
            }
        }
        for row in rows {
            reader.raw(row, around);
        }
        reader.own(around);
    } else {
        for row in broken {
            let at = reader.spot(row.from)..reader.spot(row.to);
            if reader.out.last().is_none_or(|f| f.line != row.from.0) {
                reader.put(at, syntax(row.word(0)), true);
            }
        }
    }
    for token in sheet.tokens.iter().filter(|t| t.kind == Kind::Text) {
        let words = &text[token.range()];
        if let Some((at, odd)) = words.char_indices().find(|c| !c.1.is_ascii()) {
            let from = token.from + at;
            reader.put(from..from + odd.len_utf8(), letters::about(odd), false);
        }
    }
    let mut out = reader.out;
    out.sort_by_key(|f| (f.at.start, !f.bad));
    out.dedup_by(|b, a| a.at == b.at);
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::code::host::Checker;

    fn found(text: &str) -> Vec<Fault> {
        let checker = Checker::new().unwrap();
        checker.put("map", Some(crate::code::helper::TYPES));
        checker.put("main", Some(text));
        let known = Known::read(
            "return {\n [\"Lever\"] = { kind = \"xSwitch\", at = vector.create(1, 2, 3), sign = \"gate\" },\n [\"Button\"] = { kind = \"xSwitch\" },\n [\"gate\"] = { kind = \"xPathDest\", tag = 5 },\n [\"Ceiling\"] = { kind = \"lamp\" },\n [\"Gunbot\"] = { kind = \"beast_gunbot\" },\n [\"horn\"] = { kind = \"xTrigSound\" },\n [\"door\"] = { kind = \"xDoorClose\" },\n}\n",
        );
        let around = Around {
            files: &["scripts/main.luau", "scripts/tools.luau"],
            maps: &["hall"],
            known: &|name: &str| (name == "hall").then_some(&known),
        };
        let sheet = Sheet::new(text);
        read(text, &sheet, &checker.check("main"), &around)
    }

    fn look(text: &str) -> Vec<(usize, String, bool)> {
        let all = found(text).into_iter();
        all.map(|f| (f.line + 1, f.words, f.bad)).collect()
    }

    fn one(text: &str) -> String {
        let all = look(text);
        assert_eq!(all.len(), 1, "{text}: {all:?}");
        all[0].1.clone()
    }

    #[test]
    fn broken_scripts_keep_every_mark_on_a_letter() {
        use crate::code::complete::{self, Place};
        let checker = Checker::new().unwrap();
        let near = complete::Around {
            known: None,
            modules: &[],
            maps: &[],
        };
        let around = Around {
            files: &[],
            maps: &[],
            known: &|_| None,
        };
        let check = |text: &str| {
            let sheet = Sheet::new(text);
            checker.put("main", Some(text));
            for token in &sheet.tokens {
                assert!(!text[token.range()].is_empty());
            }
            for fault in read(text, &sheet, &checker.check("main"), &around) {
                assert!(
                    text.get(fault.at.clone()).is_some(),
                    "{fault:?} in {text:?}"
                );
                fault.better(text);
            }
            for caret in [text.floor_char_boundary(text.len() / 2), text.len()] {
                match complete::place(text, &sheet, caret, &near) {
                    Place::Code { from, on } => {
                        let line = sheet.line(caret);
                        let all = checker.complete("main", (line, caret - sheet.starts[line]));
                        complete::fitting(&complete::taken(all, &on), &text[from..caret]);
                    }
                    Place::Words { from, to, all } => {
                        complete::fitting(&all, &text[from..caret]);
                        assert!(text.get(caret..to).is_some());
                    }
                    Place::Nowhere => {}
                }
            }
        };
        let bits = [
            "\r\n",
            "\t",
            "ö",
            "閂",
            "𐐀",
            "\0",
            "\\",
            "\"",
            "=",
            "(",
            ")",
            "[",
            "'",
            "--",
            "}",
            "end ",
            "function(",
            "map.thing(",
            "ui.",
            "1e-",
            "local ",
            " ",
            "on(",
            ",",
            "if ",
            ":",
            "return ",
            "world.spawn(\"",
        ];
        let mut seed = 39_u32;
        for n in 1..=256 {
            let mut text = String::new();
            for _ in 0..n % 51 {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                text.push_str(bits[seed as usize % bits.len()]);
            }
            check(&text);
        }
        check(&format!("-- {}\r\n\tui.mesage(\"ß\")", "閂".repeat(50_000)));
        check(&"print(1)\r\n".repeat(20_000));
    }

    #[test]
    fn letters_the_game_does_not_have_are_told() {
        assert_eq!(
            look("-- Größe\nprint(\"ok\")\nprint(\"Die Tür, schön\")"),
            [(3, "The game has no ü. Write ue for it.".into(), false)]
        );
    }

    #[test]
    fn mistakes_are_told_in_plain_words() {
        for (text, words) in [
            (
                "ui.mesage(\"a\")",
                "ui has no mesage. Did you mean message?",
            ),
            (
                "ui.message()",
                "ui.message needs 1 value and has 0: ui.message(words)",
            ),
            (
                "ui.message(\"a\", 2)",
                "ui.message takes only 1 and has 2: ui.message(words)",
            ),
            (
                "world.spawn(\"beast_gunbot\", 5)",
                "This has to be a place, such as vector.create(0, 0, 0), not a number.",
            ),
            (
                "world.spawn(\"beast_gunbt\", vector.create(1, 2, 3))",
                "There is no monster beast_gunbt. Did you mean beast_gunbot?",
            ),
            (
                "player.give(\"soda\")",
                "The player cannot be given \"soda\".",
            ),
            (
                "player.give(\"food_sodda\")",
                "The player cannot be given \"food_sodda\". Did you mean food_soda?",
            ),
            (
                "on(\"tik\", function() end)",
                "There is no event \"tik\". Did you mean tick?",
            ),
            (
                "on(\"deth\", function() end)",
                "There is no event \"deth\". Did you mean death?",
            ),
            (
                "on(\"damage\", function() world.trigger(\"5\") end)",
                "world.trigger does nothing inside \"damage\". Note that it happened and do it in the next \"tick\".",
            ),
            (
                "on(\"pickup_taken\", function() world.trigger(\"5\") end)",
                "world.trigger does nothing inside \"pickup_taken\". Note that it happened and do it in the next \"tick\".",
            ),
            ("local a = 1.5x", "This number is not written right."),
            ("break", "break only works inside a loop."),
            (
                "local a = 1 && 2",
                "Luau does not know '&&'. Did you mean and?",
            ),
            ("pirnt(1)", "pirnt is not known here. Did you mean print?"),
            (
                "local me = player.get()\nprint(me.hp)",
                "This can be nothing (nil). Ask first: if me then",
            ),
            (
                "local me = player.get()\nif me then me.hp = 5 end",
                "hp can only be read. Use :set_hp(health).",
            ),
            (
                "require(\"tols\")",
                "There is no scripts/tols.luau. Did you mean tools?",
            ),
            (
                "require(\"./tools\")",
                "The game takes no dots here. Write require(\"tools\").",
            ),
            (
                "world:w",
                "Nothing is called here yet. Put () behind the name.",
            ),
            ("ui.message(\"a\"", "')' is missing. It closes '('."),
            (
                "on(\"tick\", function()\nprint(1)\n",
                "'end' is missing. It closes 'function' in line 1.",
            ),
            (
                "ui.message(\"a)",
                "The quotation mark at the end of this text is missing.",
            ),
            (
                "on(\"zone_enter\", function() player.give(\"food_soda\") end)",
                "player.give does nothing inside \"zone_enter\". Note that it happened and do it in the next \"tick\".",
            ),
        ] {
            assert_eq!(one(text), words);
        }
    }

    #[test]
    fn a_name_that_is_put_together_is_not_a_mistake() {
        let at = "vector.create(0, 0, 0)";
        let text = format!("local all = {{ \"sawbot\" }}\nworld.spawn(\"beast_\" .. all[1], {at})");
        assert_eq!(look(&text), []);
        let text = "local own = {}\nown.dead = true\non(\"tick\", function() own.dead = nil end)";
        assert_eq!(look(text), []);
        let text = "local function hit(hp: number)\n    if hp < 1 then return false end\n    return hp - 1\nend\nreturn hit";
        assert_eq!(look(text), []);
        assert_eq!(
            one("world.spawn(\"beast_sawbot\", nil)"),
            "This has to be a place, such as vector.create(0, 0, 0), not nothing (nil)."
        );
    }

    #[test]
    fn a_place_known_only_by_its_use_goes_with_a_place() {
        let text = "local up = vector.create(0, 1, 0)\nlocal function over(at)\n    if at.y > 5 then return at + up end\n    return nil\nend\nreturn over\n";
        assert_eq!(look(text), []);
        let text = "local function wide(lines)\n    for i = 1, #lines do\n        local s: string = lines[i][1]\n        print(s, lines[i][2] / 2)\n    end\nend\nreturn wide\n";
        assert_eq!(look(text), []);
        assert_eq!(
            one("local a = { 1 } + vector.create(0, 1, 0)"),
            "a list and a place, such as vector.create(0, 0, 0) do not go together here."
        );
    }

    #[test]
    fn a_wrong_word_has_a_better_one() {
        let better = |text: &str| found(text)[0].better(text);
        assert_eq!(better("pirnt(1)").as_deref(), Some("print"));
        assert_eq!(better("ui.mesage(\"a\")").as_deref(), Some("message"));
        assert_eq!(better("ui.aspet()").as_deref(), Some("aspect"));
        assert_eq!(better("world.secrts()").as_deref(), Some("secrets"));
        assert_eq!(
            better("local me = player.get()\nif me then print(me.hp_mx) end").as_deref(),
            Some("hp_max")
        );
        assert_eq!(
            better("world.spawn(\"beast_gunbt\", vector.create(1, 2, 3))").as_deref(),
            Some("beast_gunbot")
        );
        assert_eq!(better("player.give(\"soda\")"), None);
        for (text, new) in [
            ("if 1 != 2 then end", "if 1 ~= 2 then end"),
            ("if 1 == 2 || true then end", "if 1 == 2 or true then end"),
            (
                "local a = true\nlocal b = !a",
                "local a = true\nlocal b = not a",
            ),
        ] {
            let fault = &found(text)[0];
            let (from, to) = (fault.at.start, fault.at.end);
            let word = fault.better(text).unwrap();
            assert_eq!([&text[..from], &word, &text[to..]].concat(), new);
        }
        let text = "local map = require(\"map\")(\"hall\")\nmap.thing(\"Levr\"):open()";
        let fault = &found(text)[0];
        let new = [
            &text[..fault.at.start],
            &fault.better(text).unwrap(),
            &text[fault.at.end..],
        ]
        .concat();
        assert!(new.ends_with("map.thing(\"Lever\"):open()"), "{new}");
    }

    #[test]
    fn names_of_the_map_are_checked() {
        let with = |rest: &str| format!("local map = require(\"map\")(\"hall\")\n{rest}");
        let fine = with(
            "map.thing(\"Lever\"):when(\"used\", function() map.thing(\"gate\"):open() end)\nmap.thing(\"Gunbot\"):when(\"near\", function() end, 200)",
        );
        assert_eq!(look(&fine), []);
        for (text, words) in [
            (
                "map.thing(\"Levr\"):open()",
                "This map has no \"Levr\". Did you mean \"Lever\"?",
            ),
            (
                "map.thing(\"Ceiling\"):when(\"near\", function() end, 200)",
                "Ceiling is a light. It has no events.",
            ),
            (
                "map.thing(\"Gunbot\"):when(\"taken\", function() end)",
                "Gunbot knows no \"taken\", only \"dies\" or \"near\".",
            ),
            (
                "map.thing(\"Lever\"):when()",
                "when needs 2 values and has 0: when(what, function, distance)",
            ),
            (
                "local l = map.thing(\"Lever\")\nl:open()",
                "A script cannot open Lever. It can open doors, gates and force fields, and start sounds, earthquakes and explosions.",
            ),
            (
                "map.thing(\"door\"):open()",
                "door opens for the player, it does not wait for a script yet.",
            ),
            (
                "map.thing(\"horn\"):start()",
                "horn has no number yet, so a script cannot start it.",
            ),
            (
                "if map.thing(\"Gunbot\").entity.hp == 1 then end",
                "This can be nothing (nil). Put it into a local and ask first: if it then",
            ),
            (
                "map.thing(\"Lever\"):opn()",
                "A thing of the map has no opn. Did you mean open?",
            ),
        ] {
            assert_eq!(one(&with(text)), words);
        }
        assert!(
            one(&with(
                "map.thing(\"Button\"):when(\"used\", function() end)"
            ))
            .contains("moves nothing")
        );
        assert_eq!(
            one("local map = require(\"map\")(\"hal\")"),
            "This mod has no map hal. Did you mean hall?"
        );
    }

    #[test]
    fn the_scripts_we_ship_have_no_mistakes() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples");
        let recipes = std::fs::read_dir(root.join("recipes")).unwrap();
        let recipes = recipes.map(|r| r.unwrap().path());
        let ours = [
            "ember_station",
            "outposts",
            "horde_coop",
            "hello_world",
            "bottomless",
        ];
        for folder in ours.iter().map(|n| root.join(n)).chain(recipes) {
            let name = folder.display().to_string();
            let folder = folder.join("scripts");
            let checker = Checker::new().unwrap();
            let mut files = vec![];
            for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
                let file = entry.file_name().to_string_lossy().into_owned();
                let text = std::fs::read_to_string(entry.path()).unwrap_or_default();
                files.push((format!("scripts/{file}"), text));
            }
            for (file, text) in &files {
                checker.put(crate::code::host::module(file).unwrap_or(""), Some(text));
            }
            let all: Vec<&str> = files.iter().map(|f| f.0.as_str()).collect();
            let around = Around {
                files: &all,
                maps: &[],
                known: &|_| None,
            };
            for (file, text) in &files {
                let rows = checker.check(crate::code::host::module(file).unwrap_or(""));
                let found = read(text, &Sheet::new(text), &rows, &around);
                let bad: Vec<_> = found.iter().filter(|f| f.bad).collect();
                assert!(bad.is_empty(), "{name}/{file}: {bad:?}");
            }
        }
    }
}
