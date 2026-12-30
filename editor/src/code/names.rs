use super::lex;
use super::sheet::{Sheet, inner};
use crate::plan::kinds::LEVELS;
use crate::plan::links::SIGN;
use crate::plan::rows;
use nxmap::{Geometry, Place, Zone};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fmt::Write;

pub const ENEMIES: &str = "bat bigeye biginsect bloop brainprime brainsucker brainsuckerboss \
    brainsuckinv brute ceilturret creep creepboss deepmine dino dinoblue dinoshade dinosmall \
    fembrute femflame femhoming feminvis femlaunch femmach femrocket femshot fishy flamebot \
    flamebrute floater frogboss globule greenbrute gunbot hollow hunter insect invader jelly \
    jumpbrute jumpbruteflame jumpbruteinvis jumpbrutelaunch jumpbrutemach jumpbruteshot \
    largebloop launchbot launchbrute lizard lizardred minibloop minibrute monsthand \
    monsthandleft orbbot plasmbot rocketbot rocketslug rocketslug_small sawbot shotbrute skull \
    smalleye spiderbomb spiderclimb spiderfall splaser turret unclimb undead wasp waspbrute \
    waspnest zombiecow";

pub const GIFTS: &str = "gun_tool gun_pistol gun_shotgun gun_shotgun_low gun_subgun gun_remote \
    gun_launcher gun_launcher_low gun_flame gun_bloop ammo_pistol ammo_shell ammo_shell3 \
    ammo_mach ammo_remote ammo_grenade ammo_grenade3 ammo_grenadebox ammo_flame ammo_tripmine \
    ammo_bloop ammo_box item_healthkit item_hp item_heart item_chocbar item_redkey item_bluekey \
    item_greenkey item_boot item_scuba item_nightvision food_soda food_burger food_sixpack \
    armor_low armor_med armor_high powerup_bucket powerup_damage powerup_sphere";

pub const INVENTORY: &str = "health armour item_redkey item_bluekey item_greenkey gun_tool gun_pistol gun_shotgun gun_subgun gun_remote gun_launcher gun_flame gun_tripmine gun_bloop item_healthkit ammo_pistol ammo_shell ammo_mach ammo_remote ammo_grenade ammo_flame ammo_tripmine ammo_bloop";

const CLASSES: [(&str, &str); 45] = [
    ("exitbutton", "xSwitch"),
    ("destpathvator_trig", "xPathDest"),
    ("destpathvator", "xPathDest"),
    ("vator", "xVator"),
    ("vator_backforth", "xVatorBackForth"),
    ("pathvator", "xPathMover"),
    ("pathvator_backforth", "xPathBackForth"),
    ("closedoor", "xDoorClose"),
    ("fastdoor", "xDoorFast"),
    ("keepdoor", "xDoorKeep"),
    ("usedoor", "xDoorUse"),
    ("usedoorstay", "xDoorUseStay"),
    ("swingdoor", "xWoodDoor"),
    ("wooddoor", "xWoodDoor"),
    ("keydoor_blue", "xDoorKeyRed"),
    ("keydoor_red", "xDoorKeyRed"),
    ("keydoor_green", "xDoorKeyRed"),
    ("energydoor", "xEnergyDoor"),
    ("glass", "xGlass"),
    ("explowall", "xDeco"),
    ("rotdoor", "xImpDoor"),
    ("trig", "xTrig"),
    ("trig_multi", "xTrigMulti"),
    ("secret", "xSecret"),
    ("zone", "xActZone"),
    ("toastcounter", "xTrigToast"),
    ("trigcounter", "xTrigCounter"),
    ("timed_trig", "xTimeTrig"),
    ("trigsound", "xTrigSound"),
    ("trigquake", "xTrigQuake"),
    ("trigexplo", "xTrigExplo"),
    ("setbgm", "xSetBgm"),
    ("explobarrel", ""),
    ("explocrate", ""),
    ("crate", "xCrate"),
    ("officechair", "xOfficeChair"),
    ("harddeco", "xHardDeco"),
    ("hardcrate", ""),
    ("trashcrate", ""),
    ("trigcrate", ""),
    ("emptycrate", "xCrate"),
    ("firebarrel", ""),
    ("smallglass", ""),
    ("xgen", ""),
    ("wgen", ""),
];

const HEADS: [&str; 5] = ["beast_", "gun_", "ammo_", "food_", "armor_"];

#[derive(Clone, Debug, PartialEq)]
pub struct Named {
    pub name: String,
    pub place: Place,
    pub kind: String,
    pub at: [f64; 3],
    pub tag: i64,
    pub sends: i64,
    pub skill: i64,
    pub lamp: Option<String>,
}

impl Named {
    pub fn class(&self) -> Option<&'static str> {
        if self.kind.starts_with("switch_") {
            return Some("xSwitch");
        }
        let known = CLASSES.iter().find(|c| c.0 == self.kind);
        known.map(|c| c.1).filter(|c| !c.is_empty())
    }

    fn own_kind(&self) -> bool {
        HEADS.iter().any(|h| self.kind.starts_with(h)) || self.kind.starts_with("item_")
    }

    pub fn is_seen(&self) -> bool {
        self.class().is_some() || self.own_kind()
    }

    fn in_script(&self) -> bool {
        self.lamp.is_some() || self.is_seen()
    }

    pub fn is_switch(&self) -> bool {
        self.class() == Some("xSwitch")
    }

    pub fn is_door(&self) -> bool {
        self.place.list == "doors"
            && self.class().is_some_and(|c| c.starts_with("xDoor"))
            && !self.kind.starts_with("keydoor_")
    }

    pub fn opens(&self) -> bool {
        self.is_door() || self.class().is_some_and(|c| OPENS.contains(&c))
    }

    pub fn seen_as(&self) -> &str {
        self.class().unwrap_or(&self.kind)
    }

    pub fn whats(&self) -> Vec<&'static str> {
        whats(self.seen_as())
    }

    pub fn missing_on(&self) -> Vec<&'static str> {
        let on = |l: &&(&'static str, i64)| self.skill & l.1 == 0;
        let out: Vec<_> = LEVELS.iter().filter(on).map(|l| l.0).collect();
        if out.len() == LEVELS.len() {
            vec![]
        } else {
            out
        }
    }
}

pub const OPENS: [&str; 9] = [
    "xPathDest",
    "xPathMover",
    "xEnergyDoor",
    "xTrigSound",
    "xTrigQuake",
    "xTrigExplo",
    "xTrigToast",
    "xTrigCounter",
    "xSetBgm",
];

pub fn whats(kind: &str) -> Vec<&'static str> {
    if kind == "lamp" {
        return vec![];
    }
    let is = |heads: &[&str]| heads.iter().any(|h| kind.starts_with(h));
    let mut out = vec![];
    if is(&["beast_", "xGlass", "xDeco"]) {
        out.push("dies");
    }
    if is(&["gun_", "ammo_", "food_", "armor_", "item_"]) {
        out.push("taken");
    }
    if kind == "xSwitch" {
        out.push("used");
    }
    if matches!(kind, "xTrig" | "xTrigMulti") {
        out.push("entered");
    }
    if is(&["xPath", "xVator", "xDoor", "xWoodDoor", "xImpDoor"]) {
        out.extend(["moves", "returns"]);
    }
    out.push("near");
    out
}

pub fn words_of(what: &str) -> &'static str {
    match what {
        "dies" => "dies",
        "taken" => "is taken",
        "used" => "is used",
        "entered" => "is walked into",
        "near" => "someone comes near",
        "moves" => "opens or leaves",
        "returns" => "is back in its place",
        _ => "",
    }
}

#[derive(Default, Debug)]
pub struct Names {
    pub all: Vec<Named>,
    pub twice: Vec<String>,
    index: HashMap<String, usize>,
}

impl Names {
    pub fn new(plan: &Value, geometry: &Geometry, titles: &HashMap<Place, String>) -> Names {
        let places = rows::places(plan);
        let mut zones: HashMap<Place, &Zone> = HashMap::new();
        let movers = geometry.movers.iter().map(|m| &m.zone);
        for zone in geometry.things.iter().chain(movers) {
            if let Some(place) = zone.place {
                let whole = Place {
                    part: None,
                    ..place
                };
                zones.entry(whole).or_insert(zone);
            }
        }
        let mut out = Names::default();
        let mut signs = vec![];
        for place in places {
            let row = rows::row(plan, &place);
            let lamp = row
                .and_then(|r| {
                    let name = r["editor"]["name"]
                        .as_str()
                        .filter(|s| s.len() <= 64 && !s.contains('\0'));
                    if place.list == "lights" {
                        r["name"].as_str().or(name)
                    } else if crate::plan::kinds::emits(r) {
                        name.filter(|s| !s.is_empty())
                            .or_else(|| r["set"]["wname"].as_str())
                    } else {
                        None
                    }
                })
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
            if place.list == "lights" && lamp.is_some() {
                if let (Some(title), Some(at)) = (
                    titles.get(&place),
                    rows::numbers(row.and_then(|r| r.get("at"))),
                ) {
                    if out.index.contains_key(title) {
                        out.twice.push(title.clone());
                        continue;
                    }
                    out.index.insert(title.clone(), out.all.len());
                    out.all.push(Named {
                        name: title.clone(),
                        place,
                        kind: "lamp".into(),
                        at,
                        tag: 0,
                        sends: 0,
                        skill: 0,
                        lamp,
                    });
                }
                continue;
            }
            let Some(zone) = zones.get(&place) else {
                continue;
            };
            let Some(title) = titles.get(&place) else {
                let mark = rows::row(plan, &place).and_then(|r| rows::note(r, "link"));
                if mark.is_some_and(|m| m == SIGN) {
                    signs.push((place, *zone));
                }
                continue;
            };
            if place.list == "lights" || zone.kind == "start" {
                continue;
            }
            if out.index.contains_key(title) {
                out.twice.push(title.clone());
                continue;
            }
            out.index.insert(title.clone(), out.all.len());
            out.all.push(Named {
                name: title.clone(),
                lamp,
                place,
                kind: zone.kind.clone(),
                at: zone.at.map(f64::from),
                tag: zone.tag,
                sends: zone.sends,
                skill: zone.skill,
            });
        }
        for (place, zone) in signs {
            let Some(of) = out.all.iter().find(|n| n.sends == zone.tag) else {
                continue;
            };
            out.all.push(Named {
                name: format!("sign of {}", of.name),
                lamp: None,
                place,
                kind: zone.kind.clone(),
                at: zone.at.map(f64::from),
                tag: zone.tag,
                sends: 0,
                skill: zone.skill,
            });
        }
        out
    }

    pub fn get(&self, name: &str) -> Option<&Named> {
        self.index.get(name).and_then(|i| self.all.get(*i))
    }

    pub fn at(&self, place: &Place) -> Option<&Named> {
        self.all.iter().find(|n| n.place == *place)
    }

    pub fn sign(&self, thing: &Named) -> Option<&Named> {
        if !thing.is_switch() || thing.sends == 0 {
            return None;
        }
        let of = |class: &str| {
            self.all
                .iter()
                .find(|n| n.tag == thing.sends && n.class() == Some(class))
        };
        of("xVator").or_else(|| of("xPathDest"))
    }

    pub fn file(&self) -> String {
        let mut out = String::from("return {\n");
        for thing in self.all.iter().filter(|n| n.in_script()) {
            let kind = thing.seen_as();
            let [x, y, z] = thing.at.map(short);
            let _ = write!(
                out,
                "    [{}] = {{ kind = \"{kind}\", at = vector.create({x}, {y}, {z})",
                quoted(&thing.name)
            );
            if let Some(lamp) = &thing.lamp {
                let _ = write!(out, ", lamp = {}", quoted(lamp));
            }
            if thing.tag != 0 {
                let _ = write!(out, ", tag = {}", thing.tag);
            }
            if let Some(sign) = self.sign(thing) {
                let _ = write!(out, ", sign = {}", quoted(&sign.name));
            }
            out.push_str(" },\n");
        }
        out + "}\n"
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Known {
    rows: Vec<Row>,
}

#[derive(Clone, Default, PartialEq, Debug)]
struct Row {
    name: String,
    kind: String,
    sign: bool,
    tag: bool,
}

impl Known {
    pub fn of(names: &Names) -> Known {
        let seen = names.all.iter().filter(|n| n.in_script());
        let row = |n: &Named| Row {
            name: n.name.clone(),
            kind: n.seen_as().to_owned(),
            sign: names.sign(n).is_some(),
            tag: n.tag != 0,
        };
        Known {
            rows: seen.map(row).collect(),
        }
    }

    pub fn read(text: &str) -> Known {
        let mut rows: Vec<Row> = vec![];
        let tokens = lex::read(text);
        let word = |i: usize| tokens.get(i).map_or("", |t: &lex::Token| &text[t.range()]);
        for i in 0..tokens.len() {
            let value = |i: usize| inner(word(i));
            if word(i) == "[" && word(i + 2) == "]" {
                rows.extend(value(i + 1).map(|name| Row {
                    name,
                    ..Row::default()
                }));
            } else if let (Some(row), "=") = (rows.last_mut(), word(i + 1)) {
                match word(i) {
                    "kind" => row.kind = value(i + 2).unwrap_or_default(),
                    "sign" => row.sign = true,
                    "tag" => row.tag = true,
                    _ => {}
                }
            }
        }
        Known { rows }
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.rows.iter().map(|r| r.name.as_str())
    }

    fn row(&self, name: &str) -> Option<&Row> {
        self.rows.iter().find(|r| r.name == name)
    }

    pub fn kind(&self, name: &str) -> Option<&str> {
        self.row(name).map(|r| r.kind.as_str())
    }

    pub fn has_sign(&self, name: &str) -> bool {
        self.row(name).is_some_and(|r| r.sign)
    }

    pub fn has_tag(&self, name: &str) -> bool {
        self.row(name).is_some_and(|r| r.tag)
    }
}

pub fn short(value: f64) -> String {
    let value = (value * 10.0).round() / 10.0;
    if value == 0.0 {
        "0".into()
    } else {
        value.to_string()
    }
}

pub fn quoted(words: &str) -> String {
    format!("\"{}\"", escaped(words, '"'))
}

pub fn escaped(words: &str, quote: char) -> String {
    let mut out = String::new();
    for c in words.chars() {
        match c {
            c if c == quote || c == '\\' => out.extend(['\\', c]),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

pub fn renamed(text: &str, sheet: &Sheet, new: &HashMap<String, String>) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    for named in &sheet.things {
        let Some(new) = new.get(&named.name) else {
            continue;
        };
        out.push_str(&text[from..named.at.start]);
        let quote = text.as_bytes()[named.at.start - 1] as char;
        out.push_str(&escaped(new, quote));
        from = named.at.end;
    }
    if from == 0 {
        return None;
    }
    out.push_str(&text[from..]);
    Some(out)
}

pub fn near<'a>(word: &str, all: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let most = (word.chars().count() / 3).clamp(1, 3);
    let word = word.to_lowercase();
    let length = word.chars().count();
    let mut seen = HashSet::new();
    all.filter(|w| seen.insert(*w))
        .filter(|w| length.abs_diff(w.chars().count()) <= most)
        .map(|w| (steps(&word, &w.to_lowercase()), w))
        .filter(|w| w.0 <= most)
        .min_by_key(|w| w.0)
        .map(|w| w.1)
}

fn steps(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut rows = vec![vec![0; b.len() + 1]; 3];
    for (k, cell) in rows[0].iter_mut().enumerate() {
        *cell = k;
    }
    for i in 1..=a.len() {
        let (here, last, before) = (i % 3, (i + 2) % 3, (i + 1) % 3);
        rows[here][0] = i;
        for k in 1..=b.len() {
            let same = a[i - 1] == b[k - 1];
            let mut best = rows[last][k - 1] + usize::from(!same);
            best = best.min(rows[last][k] + 1).min(rows[here][k - 1] + 1);
            if i > 1 && k > 1 && a[i - 1] == b[k - 2] && a[i - 2] == b[k - 1] {
                best = best.min(rows[before][k - 2] + 1);
            }
            rows[here][k] = best;
        }
    }
    rows[a.len() % 3][b.len()]
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use serde_json::json;

    pub fn hall() -> Value {
        json!({
            "start": {"at": [0, 0, 200]},
            "exit": {"kind": "button", "at": [0, 0, -480], "angle": 180, "tag": 9},
            "rooms": [{"name": "hall", "min": [-512, 0, -512], "max": [512, 384, 512]}],
            "blocks": [{"min": [-64, 0, -64], "max": [64, 64, 64]}],
            "actors": [
                {"kind": "beast_sawbot", "at": [100, 0, 100], "skill": 252},
                {"kind": "beast_sawbot", "at": [200, 0, 100]},
                {"kind": "switch_1", "at": [-300, 0, -500], "angle": 180, "sends": 5},
                {"kind": "switch_8", "at": [-100, 0, -500], "angle": 180}
            ],
            "movers": [
                {"kind": "destpathvator_trig", "name": "gate", "min": [300, 0, 300], "max": [340, 200, 400], "tag": 5, "path": [{"by": [0, 200, 0], "seconds": 1}]}
            ],
            "triggers": [{"kind": "trig_multi", "min": [0, 0, 300], "max": [64, 64, 400], "sends": 9}]
        })
    }

    fn names(plan: &Value) -> Names {
        let titles = crate::plan::kinds::titles(plan, &rows::places(plan));
        Names::new(plan, &nxmap::geometry(plan), &titles)
    }

    #[test]
    fn switchable_lights_keep_the_name_the_game_uses() {
        let mut plan = hall();
        plan["lights"] =
            json!([{"name":"Ceiling","at":[0,300,0],"colour":[255,255,255],"reach":512}]);
        plan["actors"][0]["glow"] = json!("on");
        plan["actors"][0]["editor"] = json!({"name":"Guard"});
        plan["actors"][1]["set"] = json!({"wname":"Other","glow":"on"});
        let names = names(&plan);
        let file = names.file();
        let known = Known::of(&names);
        assert_eq!(known, Known::read(&file));
        let light = names.all.iter().find(|n| n.place.list == "lights").unwrap();
        assert_eq!(known.kind(&light.name), Some("lamp"));
        for name in ["Ceiling", "Guard", "Other"] {
            assert!(file.contains(&format!("lamp = {}", quoted(name))), "{file}");
        }
    }

    #[test]
    fn a_light_can_use_its_editor_name() {
        let mut plan = hall();
        plan["lights"] = json!([{"editor":{"name":"Bay"},"at":[0,300,0]}]);
        let list = names(&plan);
        assert_eq!(
            list.all
                .iter()
                .find(|n| n.name == "Bay")
                .and_then(|n| n.lamp.as_deref()),
            Some("Bay")
        );
        assert!(list.file().contains("lamp = \"Bay\""));
    }

    #[test]
    fn automatic_lamps_are_in_the_script() {
        let mut plan = hall();
        plan["actors"] = json!([{"kind":"vending","editor":{"name":"Drink"},"at":[0,0,0]},
          {"kind":"vending","editor":{"name":"Dark"},"at":[128,0,0],"glow":"off","set":{"glow":1}}]);
        let file = names(&plan).file();
        assert!(file.contains("lamp = \"Drink\""));
        assert!(!file.contains("lamp = \"Dark\""));
    }

    #[test]
    fn lamps_do_not_have_entity_events() {
        assert!(whats("lamp").is_empty());
    }

    #[test]
    fn a_script_sees_things_and_no_walls() {
        let names = names(&hall());
        let all: Vec<&str> = names.all.iter().map(|n| n.name.as_str()).collect();
        for name in [
            "Exit",
            "Sawbot",
            "Sawbot 2",
            "Lever",
            "Push button",
            "gate",
            "Trigger, again",
        ] {
            assert!(all.contains(&name), "{name}: {all:?}");
        }
        assert!(names.get("Block").is_none() && names.get("hall").is_none());
        let lever = names.get("Lever").unwrap();
        assert_eq!(lever.whats(), ["used", "near"]);
        assert_eq!(names.sign(lever).unwrap().name, "gate");
        assert!(names.sign(names.get("Push button").unwrap()).is_none());
        assert_eq!(
            names.get("Sawbot").unwrap().missing_on(),
            ["Visitor", "Pushover"]
        );
    }

    #[test]
    fn the_names_file_holds_a_line_for_each() {
        let file = names(&hall()).file();
        assert!(file.starts_with("return {\n") && file.ends_with("}\n"));
        assert!(file.contains("[\"Lever\"] = { kind = \"xSwitch\", at = vector.create(-300, "));
        assert!(file.contains("sign = \"gate\" },"), "{file}");
        assert!(file.contains("[\"gate\"] = { kind = \"xPathDest\""));
        assert!(file.contains("tag = 5 },"));
        assert_eq!(Known::read(&file), Known::of(&names(&hall())));
    }

    #[test]
    fn the_hidden_lift_of_a_switch_is_known_to_scripts_only() {
        let mut plan = hall();
        plan["actors"][3]["sends"] = json!(6);
        let lift = json!({"kind": "vator", "editor": {"link": SIGN}, "min": [900, 0, 0], "max": [916, 16, 16], "tag": 6, "path": [{"by": [0, 8, 0], "seconds": 0.1, "wait": 1}]});
        plan["movers"].as_array_mut().unwrap().push(lift);
        let found = names(&plan);
        let button = found.get("Push button").unwrap();
        let sign = found.sign(button).unwrap();
        assert_eq!(sign.name, "sign of Push button");
        assert!(found.file().contains("sign = \"sign of Push button\" },"));
        assert_eq!(crate::plan::links::out(&plan, &button.place), []);
        let (button, sign) = (button.place, sign.place);
        assert_eq!(
            crate::live::bodies(&plan, &nxmap::geometry(&plan))
                .iter()
                .filter(|b| b.place == sign)
                .count(),
            0
        );
        rows::remove(&mut plan, &[button]);
        assert_eq!(plan["movers"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn quoted_names_follow_their_thing() {
        let name = r#"A "B" \ C"#;
        let text = format!("map.thing({}):when(\"dies\", function() end)", quoted(name));
        let sheet = Sheet::new(&text);
        assert_eq!(sheet.whens[0].thing, name);
        let more = format!(
            "return {{ [{}] = {{ kind = \"beast_brute\" }} }}",
            quoted(name)
        );
        assert_eq!(Known::read(&more).kind(name), Some("beast_brute"));
        let new = HashMap::from([(name.into(), "plain".into())]);
        assert_eq!(
            renamed(&text, &sheet, &new).unwrap(),
            "map.thing(\"plain\"):when(\"dies\", function() end)"
        );
        let text = "map.thing('plain')";
        let new = HashMap::from([("plain".into(), "Lee's".into())]);
        let text = renamed(text, &Sheet::new(text), &new).unwrap();
        assert_eq!(Sheet::new(&text).things[0].name, "Lee's");
    }

    #[test]
    fn names_change_places_in_one_go() {
        let text = "local a = map.thing(\"Sawbot\") map.thing(\"Sawbot 2\"):when(\"dies\", f) x(\"Sawbot\")";
        let new = [("Sawbot", "Sawbot 2"), ("Sawbot 2", "The \"big\" one")]
            .map(|(a, b)| (a.to_owned(), b.to_owned()));
        let out = renamed(text, &Sheet::new(text), &new.into()).unwrap();
        assert_eq!(
            out,
            "local a = map.thing(\"Sawbot 2\") map.thing(\"The \\\"big\\\" one\"):when(\"dies\", f) x(\"Sawbot\")"
        );
        assert_eq!(renamed(text, &Sheet::new(text), &HashMap::new()), None);
    }

    #[test]
    fn a_small_slip_finds_the_right_word() {
        let all = ["message", "image", "text", "rect"];
        assert_eq!(near("mesage", all.into_iter()), Some("message"));
        assert_eq!(near("txet", all.into_iter()), Some("text"));
        assert_eq!(near("banana", all.into_iter()), None);
    }
}
