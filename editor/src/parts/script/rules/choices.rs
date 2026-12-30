use super::*;
use crate::code::names::{ENEMIES, GIFTS, INVENTORY};
use crate::desk::{Aimed, Want};
use crate::plan::{
    kinds::{LEVELS, kind_words},
    links, rows,
};
use crate::ui::Row;

const MENU: &str = "rules.pick";

pub const WHEN: &[(&str, &str)] = &[
    ("start", "the map starts"),
    ("entered", "the player walks into"),
    ("used", "the player uses"),
    ("dies", "dies"),
    ("all_dead", "are all dead"),
    ("taken", "the player picks up"),
    ("moves", "opens"),
    ("after", "the clock reaches"),
    ("reaches", "a counter reaches"),
    ("near", "the player comes near"),
    ("returns", "returns"),
];

const IF: &[(&str, &str)] = &[
    ("always", "no condition"),
    ("first", "it is the first time"),
    ("key", "the player has the key"),
    ("carrying", "the player has at least"),
    ("at_least", "a counter is at least"),
    ("skill", "the difficulty is"),
    ("players", "there are at least"),
];

const DO: &[(&str, &str)] = &[
    ("message", "show"),
    ("open", "open"),
    ("appear", "let enemies appear"),
    ("give", "give"),
    ("sound", "play a sound"),
    ("quake", "start an earthquake"),
    ("explosion", "set off an explosion"),
    ("field", "switch a force field"),
    ("move", "move an enemy"),
    ("teleport", "teleport the player"),
    ("wait", "wait"),
    ("count", "count up"),
    ("next", "choose the next map"),
    ("finish", "end the map"),
    ("close", "close"),
    ("stop", "stop"),
    ("lock", "lock"),
    ("unlock", "unlock"),
    ("keep_open", "keep open"),
    ("take", "take away"),
    ("set_inventory", "set the player's supplies"),
    ("pickup", "put down a pick-up"),
    ("hide", "hide"),
    ("show", "show a hidden thing"),
    ("freeze", "freeze"),
    ("wake", "wake"),
    ("music", "change the music"),
    ("light_on", "switch on"),
    ("light_off", "switch off"),
];

pub fn words(verb: &str) -> &'static str {
    WHEN.iter()
        .chain(IF)
        .chain(DO)
        .find(|v| v.0 == verb)
        .map_or("start", |v| v.1)
}

pub fn event(n: &Named) -> Option<&'static str> {
    ["dies", "taken", "entered", "used", "moves", "near"]
        .into_iter()
        .find(|what| fits(n, what))
}

fn fits(n: &Named, verb: &str) -> bool {
    match verb {
        "dies" | "all_dead" | "move" | "wake" | "freeze" => n.kind.starts_with("beast_"),
        "used" => n.is_switch() && n.kind != "exitbutton",
        "moves" => n.is_door() || matches!(n.class(), Some("xPathDest" | "xPathMover")),
        "taken" | "entered" | "near" | "returns" => n.is_seen() && n.whats().contains(&verb),
        "old_open" => n.is_door() || matches!(n.class(), Some("xPathDest" | "xPathMover")),
        "open" | "close" | "stop" | "lock" | "unlock" | "keep_open" => matches!(
            n.class(),
            Some(
                "xDoorClose"
                    | "xDoorFast"
                    | "xDoorKeep"
                    | "xDoorUse"
                    | "xDoorUseStay"
                    | "xDoorKeyRed"
                    | "xPathDest"
                    | "xVator"
            )
        ),
        "hide" | "show" => matches!(
            n.class(),
            Some("xOfficeChair" | "xCrate" | "xHardDeco" | "xDeco")
        ),
        "music" => n.kind == "setbgm",
        "light_on" | "light_off" => n.lamp.is_some(),
        "sound" => n.kind == "trigsound",
        "quake" => n.kind == "trigquake",
        "explosion" => n.kind == "trigexplo",
        "field" => n.kind == "energydoor",
        "signal" => matches!(
            n.kind.as_str(),
            "trigsound" | "trigquake" | "trigexplo" | "energydoor" | "setbgm" | "toastcounter"
        ),
        "at" => n.is_seen(),
        _ => false,
    }
}

fn exit(desk: &Desk) -> Option<i64> {
    let plan = desk.doc.plan();
    if plan["exit"]["kind"] == "tag" {
        return plan["exit"]["tag"].as_i64().filter(|n| *n != 0);
    }
    plan["actors"]
        .as_array()?
        .iter()
        .find(|a| a["kind"] == "exitmap" && a["editor"]["link"] == "rule_exit")?["tag"]
        .as_i64()
}

pub fn issue(desk: &Desk, c: &Clause) -> Option<String> {
    for arg in &c.args {
        if let Some(name) = arg.name() {
            let Some(n) = desk.script.code.names.get(name) else {
                return Some(format!(
                    "{} was deleted. Choose another.",
                    name.trim_end_matches(" (deleted)")
                ));
            };
            let verb = if matches!(arg, Value::At(_)) {
                "at"
            } else {
                &c.verb
            };
            if !fits(n, verb) {
                return Some(format!("{name} cannot do that. Choose another."));
            }
            if verb == "used" && desk.script.code.names.sign(n).is_none()
                || matches!(verb, "old_open" | "signal") && (n.tag == 0 || n.is_door())
            {
                return Some(format!("Choose {name} again to connect it."));
            }
        }
    }
    match (c.verb.as_str(), c.args.as_slice()) {
        ("finish", [Value::Number(n)]) if exit(desk) != Some(*n as i64) => {
            Some("The exit was deleted. Choose End the map again.".into())
        }
        ("next", [Value::Words(name)]) if !desk.doc.maps().any(|(m, _)| m.id == *name) => {
            Some(format!("There is no map called {name}. Choose another."))
        }
        ("message", [Value::Words(s)]) if s.is_empty() || s.len() > 128 => {
            Some("Write a message of 1 to 128 letters.".into())
        }
        ("take" | "set_inventory" | "carrying", [Value::Words(s), Value::Number(n)]) => {
            if c.verb == "take" && s == "everything" {
                return None;
            }
            if !INVENTORY.split_whitespace().any(|k| k == s) {
                return Some("Choose something the player can carry.".into());
            }
            let (min, max) = bounds(&c.verb, s);
            if *n < min || *n > max || n.fract() != 0.0 {
                return Some(format!("Choose a whole number from {min} to {max}."));
            }
            None
        }
        ("give" | "pickup", [Value::Words(s), ..]) if !GIFTS.split_whitespace().any(|k| k == s) => {
            Some("Choose something the player can take.".into())
        }
        ("appear", [Value::Words(s), _, _])
            if !ENEMIES
                .split_whitespace()
                .any(|k| Some(k) == s.strip_prefix("beast_")) =>
        {
            Some("Choose an enemy from the list.".into())
        }
        _ => None,
    }
}

pub fn bounds(verb: &str, kind: &str) -> (f64, f64) {
    let min = if verb == "set_inventory" && kind != "health" {
        0.0
    } else {
        1.0
    };
    let max = match kind {
        "health" if verb == "set_inventory" => 200.0,
        "armour" if verb == "set_inventory" => 600.0,
        "everything" => 1.0,
        "item_healthkit" if verb == "set_inventory" => 999.0,
        k if verb == "set_inventory" && k.starts_with("ammo_") => 999.0,
        k if k.starts_with("gun_") => 1.0,
        _ => 9999.0,
    };
    (min, max)
}

#[derive(Clone)]
enum Pick {
    Set(Clause, usize),
    NamedThing(Clause, usize, String),
    Aim(Clause, usize, Want, String),
    Example(usize),
    Door,
}

#[derive(Default)]
pub struct Choices {
    items: Vec<Pick>,
    reason: Option<String>,
    aim: Option<(Clause, usize, Want, String)>,
    rule: usize,
    part: usize,
    at: Area,
    from: Option<(String, Arc<str>, u64)>,
}

pub enum Answer {
    Change(usize, Change),
    Example(usize),
}

fn changed(c: &Clause, j: usize, v: Value) -> Pick {
    let mut new = c.clone();
    if j == new.args.len() {
        new.args.push(v);
    } else {
        new.args[j] = v;
    }
    Pick::Set(new, j)
}

impl Choices {
    fn list(&mut self, ui: &mut Ui, at: Area, rows: Vec<(String, Pick)>) {
        self.at = at;
        self.items.clear();
        let rows = rows
            .into_iter()
            .enumerate()
            .map(|(i, (words, item))| {
                self.items.push(item);
                Row::new(&words, i)
            })
            .collect();
        ui.open_popup(MENU, at, rows, 0);
    }

    pub fn examples(&mut self, ui: &mut Ui, at: Area) {
        self.list(
            ui,
            at,
            vec![
                ("Welcome the player".into(), Pick::Example(0)),
                (
                    "Wait five seconds, then give a shotgun".into(),
                    Pick::Example(1),
                ),
                ("Count to three, then say Run!".into(), Pick::Example(2)),
            ],
        );
    }

    pub fn warning(
        &self,
        desk: &Desk,
        paper: &state::Paper,
        rule: usize,
        part: usize,
    ) -> Option<&str> {
        if self.rule == rule && self.part == part && self.current(desk, paper) {
            self.reason.as_deref()
        } else {
            None
        }
    }

    fn current(&self, desk: &Desk, paper: &state::Paper) -> bool {
        self.from.as_ref().is_some_and(|(f, t, v)| {
            *f == paper.file && *t == paper.text && *v == desk.doc.version()
        })
    }

    pub fn explain(&mut self, desk: &mut Desk, why: &str) {
        desk.say(why);
        self.reason = Some(why.into());
    }

    pub fn bind(&mut self, desk: &Desk, paper: &state::Paper, rule: usize, part: usize) {
        self.reason = None;
        self.rule = rule;
        self.part = part;
        self.from = Some((paper.file.clone(), paper.text.clone(), desk.doc.version()));
    }

    pub fn verbs(&mut self, ui: &mut Ui, at: Area, desk: &Desk, part: usize) {
        use Value::*;
        let counter = || Words("Score".into());
        let point = || Point(rows::numbers(desk.doc.plan()["start"].get("at")).unwrap_or_default());
        let kinds = match part {
            0 => WHEN,
            1 => IF,
            _ => DO,
        };
        let mut choices = vec![];
        for &(verb, title) in kinds {
            let args = match verb {
                "after" | "wait" => vec![Number(5.0)],
                "count" | "reaches" | "at_least" => vec![counter(), Number(1.0)],
                "players" => vec![Number(2.0)],
                "skill" => vec![Number(2.0)],
                "message" => vec![Words("Run!".into())],
                "key" => vec![Words("item_redkey".into())],
                "take" | "carrying" | "set_inventory" => {
                    vec![Words("ammo_shell".into()), Number(1.0)]
                }
                "pickup" => vec![Words("item_healthkit".into()), point()],
                "give" => vec![Words("gun_shotgun".into())],
                "appear" => vec![Words("beast_brute".into()), Number(1.0), point()],
                "teleport" => vec![point()],
                "next" => {
                    let here = desk.doc.map_row();
                    let Some((map, _)) = desk
                        .doc
                        .maps()
                        .find(|(m, _)| here.is_none_or(|h| h.id != m.id))
                    else {
                        continue;
                    };
                    vec![Words(map.id.clone())]
                }
                "finish" => vec![Number(
                    exit(desk)
                        .unwrap_or_else(|| links::free(desk.doc.plan(), desk.script.code.sent()))
                        as f64,
                )],
                "always" | "first" | "start" => vec![],
                "near" => vec![Name(String::new()), Number(300.0)],
                "move" => vec![Name(String::new()), point()],
                _ => vec![Name(String::new())],
            };
            let signal = matches!(verb, "sound" | "quake" | "explosion" | "field" | "music");
            let c = Clause::new(if signal { "signal" } else { verb }, args);
            let pick = if matches!(c.args.first(), Some(Name(_))) {
                Pick::NamedThing(c, 0, verb.into())
            } else {
                Pick::Set(c, 0)
            };
            let label = match verb {
                "after" => "a few seconds pass",
                "dies" => "an enemy dies",
                "moves" => "a door opens",
                "all_dead" => "all these enemies are dead",
                "returns" => "something returns",
                "message" => "show a message",
                "open" => "open a door",
                "give" => "give the player something",
                "start" => "the map starts",
                _ => title,
            };
            choices.push((label.into(), pick));
        }
        self.list(ui, at, choices);
    }

    fn things(&mut self, ui: &mut Ui, at: Area, desk: &mut Desk, c: &Clause, j: usize, verb: &str) {
        let spot = verb == "at";
        let mut all: Vec<_> = desk
            .script
            .code
            .names
            .all
            .iter()
            .filter(|n| fits(n, verb) && desk.script.code.names.get(&n.name).is_some())
            .filter(|n| {
                verb != "all_dead"
                    || !c
                        .args
                        .iter()
                        .enumerate()
                        .any(|(k, v)| j != k && v.name() == Some(&n.name))
            })
            .map(|n| {
                let name = n.name.clone();
                let value = if spot {
                    Value::At(name.clone())
                } else {
                    Value::Name(name.clone())
                };
                (name, changed(c, j, value))
            })
            .collect();
        all.sort_by(|a, b| a.0.cmp(&b.0));
        if all.is_empty() && !spot {
            if verb == "open" {
                self.list(
                    ui,
                    at,
                    vec![("Make a door between rooms".into(), Pick::Door)],
                );
            } else {
                self.explain(
                    desk,
                    match verb {
                        "entered" => "Put a trigger box on the map first.",
                        "used" => "Put a switch on the map first.",
                        "all_dead" | "dies" | "move" => "Put another enemy on the map first.",
                        "taken" => "Put something to take on the map first.",
                        "sound" => "Put a Sound on the map first.",
                        "quake" => "Put an Earthquake on the map first.",
                        "explosion" => "Put an Explosion on the map first.",
                        "field" => "Make a force field first.",
                        "music" => "Add Music and choose a track in its properties.",
                        "light_on" | "light_off" => "Give a switchable lamp a name first.",
                        "close" | "stop" | "lock" | "unlock" | "keep_open" => {
                            "Add a door, gate or lift first."
                        }
                        "hide" | "show" => "Add a crate, office chair or solid decoration first.",
                        _ => "There is nothing for this yet. Add a thing in the Toolbox.",
                    },
                );
            }
            return;
        }
        let want = if spot { Want::Spot } else { Want::Thing };
        all.insert(
            0,
            (
                "Click in a view".into(),
                Pick::Aim(c.clone(), j, want, verb.into()),
            ),
        );
        if verb == "all_dead" && c.args.len() > 2 && j < c.args.len() {
            let mut new = c.clone();
            new.args.remove(j);
            all.push(("Remove from this group".into(), Pick::Set(new, j)));
        }
        self.list(ui, at, all);
    }

    pub fn field(&mut self, ui: &mut Ui, at: Area, desk: &mut Desk, c: &Clause, j: usize) {
        let words = |s: &str| changed(c, j, Value::Words(s.to_owned()));
        let mut list: Vec<_> = match c.args.get(j) {
            Some(Value::Point(_) | Value::At(_)) => return self.things(ui, at, desk, c, j, "at"),
            None | Some(Value::Name(_)) => return self.things(ui, at, desk, c, j, &c.verb),
            _ => match c.verb.as_str() {
                "skill" => LEVELS
                    .iter()
                    .map(|(label, bit)| {
                        (
                            label.to_string(),
                            changed(c, j, Value::Number(bit.trailing_zeros() as f64)),
                        )
                    })
                    .collect(),
                "next" => desk
                    .doc
                    .maps()
                    .map(|(m, _)| (m.id.clone(), words(&m.id)))
                    .collect(),
                "key" => ["item_redkey", "item_bluekey", "item_greenkey"]
                    .iter()
                    .map(|s| (kind_words("actors", s), words(s)))
                    .collect(),
                "take" | "carrying" | "set_inventory" => INVENTORY
                    .split_whitespace()
                    .chain((c.verb == "take").then_some("everything"))
                    .map(|s| {
                        let mut next = c.clone();
                        next.args[0] = Value::Words(s.into());
                        if let Value::Number(n) = &mut next.args[1] {
                            let (min, max) = bounds(&c.verb, s);
                            *n = n.clamp(min, max);
                        }
                        (display(&next, 0), Pick::Set(next, j))
                    })
                    .collect(),
                "give" | "pickup" => GIFTS
                    .split_whitespace()
                    .map(|s| (kind_words("actors", s), words(s)))
                    .collect(),
                "appear" => ENEMIES
                    .split_whitespace()
                    .map(|s| {
                        let kind = format!("beast_{s}");
                        (kind_words("actors", &kind), words(&kind))
                    })
                    .collect(),
                _ => vec![],
            },
        };
        if c.verb != "skill" {
            list.sort_by(|a, b| a.0.cmp(&b.0));
        }
        self.list(ui, at, list);
    }

    pub fn answer(&mut self, ui: &mut Ui, desk: &mut Desk, paper: &state::Paper) -> Option<Answer> {
        let pick = if let Some(i) = ui.picked(MENU) {
            self.items.get(i)?.clone()
        } else {
            let got = desk.aimed(MENU)?;
            let (c, j, want, verb) = self.aim.take()?;
            match got {
                Aimed::Thing(place) => {
                    let name = desk.title(&place);
                    let named = desk.script.code.names.get(&name);
                    if !named.is_some_and(|n| fits(n, &verb))
                        || c.verb == "all_dead" && c.args.iter().any(|v| v.name() == Some(&name))
                    {
                        self.aim = Some((c, j, want, verb));
                        desk.aim_at(MENU, want);
                        self.explain(
                            desk,
                            "That one cannot be used here. Click another, or press Esc.",
                        );
                        return None;
                    }
                    changed(&c, j, Value::Name(name))
                }
                Aimed::Spot(at) => changed(&c, j, Value::Point(super::super::floor(desk, at))),
            }
        };
        if !self.current(desk, paper) {
            desk.say("The map or script changed. Choose again.");
            return None;
        }
        self.reason = None;
        match pick {
            Pick::Door => desk.order(Do::Door),
            Pick::Example(i) => return Some(Answer::Example(i)),
            Pick::NamedThing(c, j, verb) => self.things(ui, self.at, desk, &c, j, &verb),
            Pick::Aim(c, j, want, verb) => {
                self.aim = Some((c, j, want, verb));
                desk.wide_script = false;
                desk.aim_at(MENU, want);
                desk.say(if matches!(want, Want::Spot) {
                    "Click a place in a view. Esc cancels."
                } else {
                    "Click a matching thing in a view. Esc cancels."
                });
            }
            Pick::Set(c, j) => {
                if c.verb == "all_dead" && c.args.len() == 1 {
                    self.things(ui, self.at, desk, &c, 1, "all_dead");
                } else {
                    if let Some(name) = c.args.get(j).and_then(Value::name) {
                        super::super::show(desk, name);
                    }
                    return Some(Answer::Change(self.rule, Change::Set(self.part, c)));
                }
            }
        }
        None
    }
}

pub fn prepare_exit(desk: &mut Desk, words: &str, c: &Clause) -> bool {
    if c.verb != "finish" || exit(desk).is_some() {
        return false;
    }
    let [Value::Number(n)] = c.args.as_slice() else {
        return false;
    };
    desk.doc.change(words,|plan|{
        let mut at=rows::numbers::<3>(plan["start"].get("at")).unwrap_or_default();
        at[1]+=48.0;
        rows::add(plan,"actors",serde_json::json!({"kind":"exitmap","at":at,"tag":*n as i64,"editor":{"link":"rule_exit"}}));
    });
    true
}
