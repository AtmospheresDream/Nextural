use super::helper;
use super::names::{quoted, short, words_of};
use super::sheet::{Sheet, When};
use super::state::Paper;
use crate::plan::kinds::kind_words;
use std::ops::Range;

const STEP: &str = "    ";

#[derive(Clone, Debug, PartialEq)]
pub enum Deed {
    Say(String),
    Open(String),
    Start(String),
    Spawn(String, [f64; 3]),
    Give(String),
}

impl Deed {
    pub fn words(&self) -> &'static str {
        match self {
            Deed::Say(_) => "Show a message",
            Deed::Open(_) => "Open something",
            Deed::Start(_) => "Start a sound",
            Deed::Spawn(..) => "Let an enemy appear",
            Deed::Give(_) => "Give something",
        }
    }

    fn line(&self, sheet: &Sheet) -> String {
        match self {
            Deed::Say(words) => format!("map.say({})", quoted(words)),
            Deed::Open(name) => format!("{}:open()", thing(sheet, name)),
            Deed::Start(name) => format!("{}:start()", thing(sheet, name)),
            Deed::Spawn(kind, at) => format!("world.spawn(\"{kind}\", {})", place(*at)),
            Deed::Give(kind) => format!("player.give(\"{kind}\")"),
        }
    }
}

pub fn place(at: [f64; 3]) -> String {
    let [x, y, z] = at.map(|v| short(v.round()));
    format!("vector.create({x}, {y}, {z})")
}

pub fn thing(sheet: &Sheet, name: &str) -> String {
    match sheet.local_of(name) {
        Some(local) => local.into(),
        None => format!("map.thing({})", quoted(name)),
    }
}

fn indent(text: &str, line: &Range<usize>) -> String {
    let line = &text[line.clone()];
    line[..line.len() - line.trim_start().len()].into()
}

pub fn find<'a>(sheet: &'a Sheet, name: &str, what: &str) -> Option<&'a When> {
    let own = |w: &&When| w.thing == name && w.what == what;
    sheet.whens.iter().find(own)
}

pub fn add(
    text: &str,
    sheet: &Sheet,
    map: &str,
    name: &str,
    what: &str,
    deed: Option<&Deed>,
) -> (String, Range<usize>) {
    let line = deed.map(|d| d.line(sheet)).unwrap_or_default();
    let spot = |at: usize| match deed {
        Some(Deed::Say(words)) => {
            let from = at + "map.say(\"".len();
            from..from + quoted(words).len() - 2
        }
        _ => at + line.len()..at + line.len(),
    };
    if let Some(when) = find(sheet, name, what) {
        let body = &when.body;
        let outer = indent(text, &sheet.range(sheet.line(when.whole.start), text));
        let inner = format!("{outer}{STEP}");
        let kept = text[body.clone()].trim_end();
        let at = body.start + kept.len();
        if line.is_empty() {
            let at = if kept.is_empty() { body.start } else { at };
            return (text.into(), at..at);
        }
        let new = format!("{}\n{inner}", &text[..at]);
        let caret = new.len();
        let rest = format!("{line}\n{outer}{}", &text[body.end..]);
        return (new + &rest, spot(caret));
    }
    let mut new = String::new();
    if sheet.map(text).is_none() {
        new += &helper::head(map);
        if !text.trim().is_empty() {
            new.push('\n');
        }
    }
    new += text;
    let bare = new.trim_end().len();
    new.truncate(bare);
    let call = if name.is_empty() {
        format!("map.on(\"{what}\"")
    } else {
        format!("{}:when(\"{what}\"", thing(sheet, name))
    };
    let far = if what == "near" { ", 300" } else { "" };
    new += &format!("\n\n{call}, function()\n{STEP}");
    let caret = new.len();
    new += &format!("{line}\nend{far})\n");
    (new, spot(caret))
}

pub fn sentence(paper: &Paper, when: &When) -> String {
    let (text, sheet) = (&paper.text, &paper.sheet);
    let head = format!("When it {}", words_of(&when.what));
    let head = if when.what == "near" {
        "When someone comes near".into()
    } else {
        head
    };
    let inside = |at: usize| when.body.contains(&at);
    let lines = text[when.body.clone()].trim();
    let count = lines.lines().filter(|l| !l.trim().is_empty()).count();
    if count == 0 {
        return format!("{head}: nothing yet");
    }
    let own = || {
        let s = if count == 1 { "line" } else { "lines" };
        format!("{head}: own code, {count} {s}")
    };
    let plain = sheet
        .tokens
        .iter()
        .filter(|t| inside(t.from))
        .all(|t| t.kind != super::lex::Kind::Word);
    if !plain {
        return own();
    }
    let mut all: Vec<(String, usize)> = vec![];
    let mut put = |words: String| match all.iter_mut().find(|a| a.0 == words) {
        Some(old) => old.1 += 1,
        None => all.push((words, 1)),
    };
    let mut done = 0;
    for call in sheet.calls.iter().filter(|c| inside(c.at.start)) {
        let first = call.first.as_deref().unwrap_or("");
        match (call.on.as_str(), call.name.as_str()) {
            ("map", "say") | ("ui", "message") => put("a message".into()),
            ("world", "spawn") => put(kind_words("actors", first)),
            ("player", "give") => put(format!("the player gets {}", kind_words("actors", first))),
            ("vector", _) => continue,
            (on, "open") => put(format!("{on} opens")),
            (on, "start") => put(format!("{on} starts")),
            _ => return own(),
        }
        done += 1;
    }
    if done < count {
        return own();
    }
    let many = |(words, n): (String, usize)| {
        let kind = words.chars().next().is_some_and(char::is_uppercase)
            && !words.ends_with(" opens")
            && !words.ends_with(" starts");
        match (kind, n) {
            (true, 1) => format!("a {words} appears"),
            (true, n) => format!("{n} {words}s appear"),
            (false, 1) => words,
            (false, n) if words == "a message" => format!("{n} messages"),
            (false, _) => words,
        }
    };
    let all: Vec<String> = all.into_iter().map(many).collect();
    format!("{head}: {}", all.join(", "))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::code::state::Paper;

    fn put(text: &str, name: &str, what: &str, deed: Deed) -> String {
        let (new, at) = add(text, &Sheet::new(text), "hall", name, what, Some(&deed));
        assert!(new.is_char_boundary(at.start) && at.end <= new.len());
        if let Deed::Say(words) = deed {
            assert_eq!(&new[at], words);
        }
        new
    }

    #[test]
    fn pieces_grow_into_a_script() {
        let text = put("", "Lever", "used", Deed::Say("Click.".into()));
        assert_eq!(
            text,
            "local map = require(\"map\")(\"hall\")\n\nmap.thing(\"Lever\"):when(\"used\", function()\n    map.say(\"Click.\")\nend)\n"
        );
        let text = put(
            &text,
            "Lever",
            "used",
            Deed::Spawn("beast_sawbot".into(), [300.4, 0.0, -20.0]),
        );
        let text = put(
            &text,
            "Lever",
            "used",
            Deed::Spawn("beast_sawbot".into(), [1.0, 0.0, 2.0]),
        );
        assert!(text.ends_with(
            "    map.say(\"Click.\")\n    world.spawn(\"beast_sawbot\", vector.create(300, 0, -20))\n    world.spawn(\"beast_sawbot\", vector.create(1, 0, 2))\nend)\n"
        ), "{text}");
        let text = put(&text, "gate", "near", Deed::Open("bars".into()));
        assert!(text.ends_with("map.thing(\"gate\"):when(\"near\", function()\n    map.thing(\"bars\"):open()\nend, 300)\n"));
        let text = put(&text, "", "map_start", Deed::Give("gun_pistol".into()));
        assert!(text.ends_with(
            "map.on(\"map_start\", function()\n    player.give(\"gun_pistol\")\nend)\n"
        ));
        assert_eq!(text.matches("require").count(), 1);
    }

    #[test]
    fn a_handler_on_one_line_opens_up() {
        let text = "local map = require(\"map\")(\"hall\")\nlocal a = map.thing(\"Lever\")\na:when(\"used\", function() end)\n";
        let new = put(text, "Lever", "used", Deed::Start("horn".into()));
        assert!(
            new.ends_with("a:when(\"used\", function()\n    map.thing(\"horn\"):start()\nend)\n"),
            "{new}"
        );
    }

    #[test]
    fn a_script_reads_as_a_sentence() {
        let say = |body: &str| {
            let text = format!("map.thing(\"Lever\"):when(\"used\", function()\n{body}\nend)\n");
            let paper = Paper::of(&text);
            sentence(&paper, &paper.sheet.whens[0])
        };
        assert_eq!(
            say(
                "map.say(\"a\")\nui.message(\"b\")\nworld.spawn(\"beast_sawbot\", vector.create(1, 2, 3))\nworld.spawn(\"beast_sawbot\", vector.create(1, 2, 3))"
            ),
            "When it is used: 2 messages, 2 Sawbots appear"
        );
        assert_eq!(
            say("map.thing(\"gate\"):open()"),
            "When it is used: gate opens"
        );
        assert_eq!(say(""), "When it is used: nothing yet");
        assert_eq!(
            say("if a then\nui.message(\"a\")\nend"),
            "When it is used: own code, 3 lines"
        );
        assert_eq!(say("a = 5"), "When it is used: own code, 1 line");
    }
}
