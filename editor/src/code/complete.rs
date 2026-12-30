use super::help;
use super::host::{After, Offer};
use super::lex::Kind;
use super::names::{ENEMIES, GIFTS, Known, whats, words_of};
use super::sheet::Sheet;
use crate::plan::kinds;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub label: String,
    pub about: String,
    pub after: After,
    pub fits: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    Nowhere,
    Code {
        from: usize,
        on: String,
    },
    Words {
        from: usize,
        to: usize,
        all: Vec<Item>,
    },
}

fn item(label: &str, about: &str) -> Item {
    Item {
        label: label.into(),
        about: about.into(),
        ..Item::default()
    }
}

fn says(kind: &str) -> &'static str {
    let is = |heads: &[&str]| heads.iter().any(|h| kind.starts_with(h));
    if is(&["beast_"]) {
        "enemy"
    } else if is(&["gun_", "ammo_", "food_", "armor_", "item_"]) {
        "to take"
    } else if kind == "xSwitch" {
        "switch"
    } else if matches!(kind, "xTrig" | "xTrigMulti") {
        "trigger box"
    } else if is(&["xDoor", "xWoodDoor", "xImpDoor"]) {
        "door"
    } else if is(&["xPath", "xVator"]) {
        "gate or lift"
    } else if kind == "xTrigSound" {
        "sound"
    } else {
        ""
    }
}

pub struct Around<'a> {
    pub known: Option<&'a Known>,
    pub modules: &'a [&'a str],
    pub maps: &'a [&'a str],
}

pub fn place(text: &str, sheet: &Sheet, caret: usize, around: &Around) -> Place {
    if let Some(range) = sheet.text_at(caret, text) {
        let words = &text[range.clone()];
        let shut = super::lex::closed(words);
        let to = range.end - usize::from(shut);
        if !words.starts_with(['"', '\'']) || caret > to {
            return Place::Nowhere;
        }
        let all = within(text, sheet, range.start, around);
        return if all.is_empty() {
            Place::Nowhere
        } else {
            Place::Words {
                from: range.start + 1,
                to,
                all,
            }
        };
    }
    let i = sheet.tokens.partition_point(|t| t.to < caret);
    let token = sheet.tokens.get(i).filter(|t| t.from < caret);
    if token.is_some_and(|t| matches!(t.kind, Kind::Note | Kind::Number | Kind::Text)) {
        return Place::Nowhere;
    }
    let from = token
        .filter(|t| matches!(t.kind, Kind::Name | Kind::Word))
        .map_or(caret, |t| t.from);
    let left = &text[..from];
    let on = if left.ends_with(['.', ':']) && !left.ends_with("..") {
        let own = |c: char| c.is_alphanumeric() || matches!(c, '_' | '.' | ':');
        left[left.trim_end_matches(own).len()..].to_owned()
    } else {
        String::new()
    };
    Place::Code { from, on }
}

fn known(kind: &str) -> Item {
    let says = kinds::of("actors", kind).map_or("", |k| k.says);
    item(kind, says)
}

fn within(text: &str, sheet: &Sheet, at: usize, around: &Around) -> Vec<Item> {
    let left = text[..at].trim_end();
    if left.ends_with("require(\"map\")(") {
        return around.maps.iter().map(|m| item(m, "map")).collect();
    }
    let Some((call, 0)) = sheet.call_at(at, text) else {
        return vec![];
    };
    let enemies = || {
        let all = ENEMIES.split_whitespace();
        all.map(|e| known(&format!("beast_{e}")))
    };
    let gifts = || GIFTS.split_whitespace().map(known);
    match call.as_str() {
        "map.thing" => {
            let names = around.known.into_iter().flat_map(|k| {
                k.names()
                    .filter(|n| !n.starts_with("sign of "))
                    .map(|n| item(n, says(k.kind(n).unwrap_or(""))))
                    .collect::<Vec<_>>()
            });
            names.collect()
        }
        "on" | "map.on" => {
            let events = help::GROUPS[1].1.iter().filter(|h| h.name != "on");
            events
                .map(|h| item(h.name.trim_matches('"'), h.words))
                .collect()
        }
        "world.spawn" => enemies().collect(),
        "world.find" => enemies().chain(gifts()).collect(),
        "player.give" | "world.pickup" => gifts().collect(),
        "player.take" | "player.inventory" | "player.set_inventory" => super::names::INVENTORY
            .split_whitespace()
            .chain((call == "player.take").then_some("everything"))
            .map(known)
            .collect(),
        "require" => {
            let own = around.modules.iter().map(|m| item(m, "script"));
            own.chain([item("zt/sync", "shared values, for playing together")])
                .collect()
        }
        "store.get" | "store.set" | "store.del" => {
            let mut all: Vec<Item> = vec![];
            for call in &sheet.calls {
                if let Some(first) = call.first.as_ref().filter(|_| call.on == "store")
                    && call.first_at.start != at
                    && !all.iter().any(|a| a.label == *first)
                {
                    all.push(item(first, "used in this script"));
                }
            }
            all
        }
        _ if call.ends_with(":when") || left.ends_with(":when(") => {
            let head = left.strip_suffix("(").unwrap_or(left);
            let head = head.strip_suffix(":when").unwrap_or(head);
            let thing = sheet.thing_before(head.len(), text);
            let kind = thing.and_then(|t| around.known?.kind(t));
            let all = match kind {
                Some(kind) => whats(kind),
                None => vec![
                    "dies", "taken", "used", "entered", "near", "moves", "returns",
                ],
            };
            all.into_iter()
                .map(|w| {
                    item(
                        w,
                        &format!("when it {}", words_of(w)).replace("it someone", "someone"),
                    )
                })
                .collect()
        }
        _ => vec![],
    }
}

pub fn taken(all: Vec<Offer>, on: &str) -> Vec<Item> {
    const NOISE: [&str; 16] = [
        "getfenv",
        "setfenv",
        "loadstring",
        "newproxy",
        "gcinfo",
        "_G",
        "_VERSION",
        "os",
        "debug",
        "class",
        "export",
        "type",
        "continue",
        "typeof",
        "rawequal",
        "xpcall",
    ];
    let word = |o: &Offer| {
        matches!(
            o.kind.as_str(),
            "binding" | "keyword" | "property" | "string"
        )
    };
    let all = all.into_iter().filter(word);
    let all = all.filter(|o| !on.is_empty() || !NOISE.contains(&o.label.as_str()));
    let mut out: Vec<Item> = all
        .map(|o| {
            let name = format!("{on}{}", o.label);
            let about = match help::of(&name) {
                Some(help) => format!("{}{}", o.label, help.shape),
                None if o.kind == "keyword" => String::new(),
                None => plain(&o.about),
            };
            Item {
                label: o.label,
                about,
                after: o.after,
                fits: o.fits,
            }
        })
        .collect();
    out.sort_by(|a, b| b.fits.cmp(&a.fits).then_with(|| a.label.cmp(&b.label)));
    out
}

fn plain(kind: &str) -> String {
    let bare = kind.trim_matches(['(', ')']);
    match bare {
        "string" => "a text".into(),
        "number" => "a number".into(),
        "boolean" => "true or false".into(),
        "vector" => "a place".into(),
        "Thing" => "a thing of the map".into(),
        "Entity" | "Entity?" => "a monster or thing".into(),
        "Map" => "this map".into(),
        _ if bare.contains("->") => "function".into(),
        _ if bare.starts_with('{') || bare.starts_with("typeof") => "table".into(),
        _ if bare.len() > 24 || bare.contains('*') => String::new(),
        _ => bare.into(),
    }
}

pub fn fitting(all: &[Item], word: &str) -> Vec<usize> {
    let low = word.to_lowercase();
    let mut out: Vec<(usize, usize)> = vec![];
    for (i, item) in all.iter().enumerate() {
        let label = item.label.to_lowercase();
        let bare = label.find('_').map_or("", |at| &label[at + 1..]);
        let rank = if item.label.starts_with(word) {
            0
        } else if label.starts_with(&low) {
            1
        } else if bare.starts_with(&low) {
            2
        } else if label.contains(&low) || item.about.to_lowercase().contains(&low) && low.len() > 2
        {
            3
        } else {
            continue;
        };
        out.push((rank, i));
    }
    out.sort();
    out.into_iter().map(|o| o.1).collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn labels(marked: &str) -> Vec<String> {
        let caret = marked.find('|').unwrap();
        let text = marked.replacen('|', "", 1);
        let known = Known::read(
            "return { [\"Lever\"] = { kind = \"xSwitch\" }, [\"Blue key\"] = { kind = \"item_bluekey\" } }",
        );
        let around = Around {
            known: Some(&known),
            modules: &["tools"],
            maps: &["hall"],
        };
        match place(&text, &Sheet::new(&text), caret, &around) {
            Place::Words { all, .. } => all.into_iter().map(|i| i.label).collect(),
            Place::Code { from, on } => vec![format!("{from} {on}")],
            Place::Nowhere => vec![],
        }
    }

    #[test]
    fn each_place_offers_what_can_stand_there() {
        assert_eq!(labels("map.thing(\"|\")"), ["Lever", "Blue key"]);
        assert_eq!(
            labels("map.thing(\"Blue key\"):when(\"|\")"),
            ["taken", "near"]
        );
        assert_eq!(
            labels("local a = map.thing(\"Lever\")\na:when(\"|"),
            ["used", "near"]
        );
        assert!(labels("on(\"t|\", f)").contains(&"tick".into()));
        assert!(labels("world.spawn(\"|\")").contains(&"beast_gunbot".into()));
        assert!(!labels("player.give(\"|\")").contains(&"beast_gunbot".into()));
        assert_eq!(labels("local map = require(\"map\")(\"|\")"), ["hall"]);
        assert_eq!(labels("store.set(\"a\", 1) store.get(\"|\")"), ["a"]);
        assert_eq!(labels("ui.message(\"a|\")"), Vec::<String>::new());
        assert_eq!(labels("ui.me|"), ["3 ui."]);
        assert_eq!(labels("a = lo|"), ["4 "]);
        assert_eq!(labels("-- a|"), Vec::<String>::new());
        assert_eq!(labels("a = 12|"), Vec::<String>::new());
    }

    #[test]
    fn the_best_match_stands_first() {
        let all = [
            item("beast_gunbot", ""),
            item("gun", ""),
            item("Gunner", ""),
            item("shotgun", ""),
        ];
        assert_eq!(fitting(&all, "gun"), [1, 2, 0, 3]);
        assert_eq!(fitting(&all, "x"), Vec::<usize>::new());
    }
}
