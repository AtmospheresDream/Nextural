use super::helper;
use super::lex::{Kind, Token};
use super::names::quoted;
use super::sheet::{Sheet, inner};
use std::ops::Range;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Name(String),
    Words(String),
    Number(f64),
    Point([f64; 3]),
    At(String),
}

impl Value {
    pub fn name(&self) -> Option<&str> {
        match self {
            Self::Name(s) | Self::At(s) => Some(s),
            _ => None,
        }
    }

    pub fn source(&self) -> String {
        match self {
            Self::Name(s) => format!("map.thing({})", quoted(s)),
            Self::At(s) => format!("map.thing({}).at", quoted(s)),
            Self::Words(s) => quoted(s),
            Self::Number(n) => n.to_string(),
            Self::Point([x, y, z]) => format!("vector.create({x}, {y}, {z})"),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Clause {
    pub verb: String,
    pub args: Vec<Value>,
}

impl Clause {
    pub fn new(verb: &str, args: Vec<Value>) -> Self {
        Self {
            verb: verb.into(),
            args,
        }
    }

    pub fn source(&self) -> String {
        let args: Vec<_> = self.args.iter().map(Value::source).collect();
        let words = args.join(", ");
        match self.verb.as_str() {
            "always" => "nil".into(),
            "open" | "close" | "stop" | "lock" | "unlock" | "keep_open" | "hide" | "show"
            | "freeze" | "wake" | "light_on" | "light_off" => {
                format!("map.control({words}, {})", quoted(&self.verb))
            }
            "old_open" | "signal" => {
                let verb = if self.verb == "old_open" {
                    "open"
                } else {
                    "start"
                };
                format!("{words}:{verb}()")
            }
            "next" => format!("world.set_next_map({words})"),
            "finish" => format!("map.trigger(\"{words}\")"),
            "wait" => format!("end, map.wait({words}), function()"),
            "take" | "set_inventory" | "pickup" | "message" | "give" | "appear" | "teleport"
            | "move" | "count" => {
                format!("map.{}({words})", self.verb)
            }
            _ => {
                let comma = if words.is_empty() { "" } else { ", " };
                format!("{{{}{comma}{words}}}", quoted(&self.verb))
            }
        }
    }

    fn valid(&self, part: usize) -> bool {
        use Value::*;
        let args = self.args.as_slice();
        match (part, self.verb.as_str(), args) {
            (0, "start", [])
            | (0, "after", [Number(_)])
            | (0, "reaches", [Words(_), Number(_)])
            | (0, "entered" | "used" | "dies" | "taken" | "moves" | "returns", [Name(_)])
            | (0, "near", [Name(_), Number(_)])
            | (1, "always" | "first", [])
            | (1, "key", [Words(_)])
            | (1, "at_least" | "carrying", [Words(_), Number(_)])
            | (1, "players" | "skill", [Number(_)])
            | (2, "message" | "give" | "next", [Words(_)])
            | (2, "wait" | "finish", [Number(_)])
            | (
                2,
                "open" | "old_open" | "signal" | "close" | "stop" | "lock" | "unlock" | "keep_open"
                | "hide" | "show" | "freeze" | "wake" | "light_on" | "light_off",
                [Name(_)],
            )
            | (2, "take" | "set_inventory", [Words(_), Number(_)])
            | (2, "pickup", [Words(_), Point(_) | At(_)])
            | (2, "count", [Words(_), Number(_)])
            | (2, "appear", [Words(_), Number(_), Point(_) | At(_)])
            | (2, "teleport", [Point(_) | At(_)])
            | (2, "move", [Name(_), Point(_) | At(_)]) => true,
            (0, "all_dead", [_, _, ..]) => args.iter().all(|v| matches!(v, Name(_))),
            _ => false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Rule {
    pub at: Range<usize>,
    pub clauses: Vec<Clause>,
    pub ranges: Vec<Range<usize>>,
    pub enabled: bool,
    pub legacy: bool,
    body: Range<usize>,
    call: Range<usize>,
}

pub fn source(clauses: &[Clause]) -> String {
    let mut out = format!(
        "map.rule({}, {}, function()\n",
        clauses[0].source(),
        clauses[1].source()
    );
    for step in &clauses[2..] {
        out.push_str(&format!("    {}\n", step.source()));
    }
    out + "end)"
}

pub fn trial(rule: &Rule, map_id: &str) -> Result<String, String> {
    if rule.clauses.len() <= 2 {
        return Err("Add a step before trying this rule.".into());
    }
    if rule.legacy {
        return Err("Edit this older piece in Rules before trying it.".into());
    }
    let mut script = format!(
        "local map = require(\"map\")({})\nmap.trial(function()\n",
        quoted(map_id)
    );
    for c in &rule.clauses[2..] {
        let line = if c.verb == "wait" {
            format!("map.wait({})", c.args[0].source())
        } else {
            c.source()
        };
        script.push_str(&format!("    {line}\n"));
    }
    Ok(script + "end)\n")
}

pub fn append(text: &str, map: &str, clauses: &[Clause]) -> String {
    let sheet = Sheet::new(text);
    let line = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let at = sheet
        .parts
        .iter()
        .find_map(|part| {
            let from = sheet.starts[part.start];
            let end = sheet.starts.get(part.end).copied().unwrap_or(text.len());
            let first = sheet.tokens.partition_point(|t| t.from < from);
            let token = sheet.tokens[first..]
                .iter()
                .take_while(|t| t.from < end)
                .find(|t| t.kind != Kind::Note)?;
            (&text[token.range()] == "return").then_some(from)
        })
        .unwrap_or(text.len());
    let mut out = text[..at].to_owned();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push_str(line);
    }
    if sheet.map(text).is_none() {
        out.push_str(&helper::head(map).replace('\n', line));
    }
    out.push_str(line);
    out.push_str(&source(clauses).replace('\n', line));
    out.push_str(line);
    out.push_str(&text[at..]);
    out
}

pub fn needs_update(text: &str) -> bool {
    read(&Sheet::new(text), text).iter().any(|entry| {
        matches!(entry, Entry::Sentence(rule) if rule.clauses.iter().any(|c| matches!(c.verb.as_str(),
            "key" | "carrying" | "take" | "set_inventory" | "pickup" | "open" | "close" | "stop"
            | "lock" | "unlock" | "keep_open" | "hide" | "show" | "freeze" | "wake" | "light_on" | "light_off")))
    })
}

pub fn uses_rules(text: &str) -> bool {
    text.contains("rule")
        && read(&Sheet::new(text), text)
            .iter()
            .any(|e| matches!(e,Entry::Sentence(r) if !r.legacy))
}

pub enum Change {
    Set(usize, Clause),
    Move(usize, usize),
    Swap(Range<usize>),
    Remove(usize),
    Copy,
    Toggle,
    Delete,
}

impl Rule {
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.clauses
            .iter()
            .flat_map(|c| &c.args)
            .filter_map(Value::name)
    }

    pub fn edit(&self, text: &str, change: Change) -> String {
        let mut out = text.to_owned();
        let line = if text.contains("\r\n") { "\r\n" } else { "\n" };
        match change {
            Change::Set(i, clause) if self.legacy => {
                let mut clauses = self.clauses.clone();
                if i == clauses.len() {
                    clauses.push(clause);
                } else {
                    clauses[i] = clause;
                }
                out.replace_range(self.call.clone(), &source(&clauses).replace('\n', line));
            }
            Change::Set(i, clause) => {
                if let Some(at) = self.ranges.get(i) {
                    out.replace_range(at.clone(), &clause.source());
                } else {
                    let at = self
                        .ranges
                        .last()
                        .filter(|_| i > 2)
                        .map_or(self.body.start, |r| r.end);
                    out.insert_str(at, &format!("{line}    {}", clause.source()));
                }
            }
            Change::Swap(other) => {
                let (a, b) = if other.start < self.at.start {
                    (other, self.at.clone())
                } else {
                    (self.at.clone(), other)
                };
                out.replace_range(b.clone(), &text[a.clone()]);
                out.replace_range(a, &text[b]);
            }
            Change::Move(i, j) => {
                let a = self.ranges[i.min(j)].clone();
                let b = self.ranges[i.max(j)].clone();
                out.replace_range(b.clone(), &text[a.clone()]);
                out.replace_range(a, &text[b]);
            }
            Change::Remove(i) => {
                let mut at = self.ranges[i].clone();
                let start = text[..at.start].rfind('\n').map_or(0, |i| i + 1);
                if text[start..at.start].trim().is_empty() {
                    at.start = start;
                    at.end += text[at.end..].starts_with(line) as usize * line.len();
                }
                out.replace_range(at, "");
            }
            Change::Copy => out.insert_str(
                self.at.end,
                &format!("{line}{line}{}", &text[self.at.clone()]),
            ),
            Change::Toggle if self.enabled => {
                out.insert_str(self.at.end, &format!("{line}end"));
                out.insert_str(self.at.start, &format!("if false then{line}"));
            }
            Change::Toggle => out.replace_range(self.at.clone(), &text[self.call.clone()]),
            Change::Delete => out.replace_range(self.at.clone(), ""),
        }
        out
    }
}

struct Reader<'a> {
    text: &'a str,
    tokens: &'a [Token],
    i: usize,
}

impl Reader<'_> {
    fn peek(&self) -> &str {
        self.tokens
            .get(self.i)
            .map_or("", |t| &self.text[t.range()])
    }

    fn start(&self) -> Option<usize> {
        Some(self.tokens.get(self.i)?.from)
    }

    fn end(&self) -> usize {
        self.tokens[self.i - 1].to
    }

    fn eat(&mut self, word: &str) -> bool {
        if word.is_empty() || self.peek() != word {
            return false;
        }
        self.i += 1;
        true
    }

    fn need(&mut self, words: &[&str]) -> Option<()> {
        words.iter().all(|w| self.eat(w)).then_some(())
    }

    fn string(&mut self) -> Option<String> {
        let s = inner(self.peek())?;
        if s.chars().any(char::is_control) {
            return None;
        }
        self.i += 1;
        Some(s)
    }

    fn number(&mut self) -> Option<f64> {
        let negative = self.eat("-");
        let n = self.peek().parse::<f64>().ok()?;
        self.i += 1;
        n.is_finite().then_some(if negative { -n } else { n })
    }

    fn thing(&mut self) -> Option<String> {
        self.need(&["map", ".", "thing", "("])?;
        let s = self.string()?;
        self.need(&[")"])?;
        Some(s)
    }

    fn value(&mut self) -> Option<Value> {
        if self.peek() == "map" {
            let name = self.thing()?;
            if self.eat(".") {
                self.need(&["at"])?;
                return Some(Value::At(name));
            }
            return Some(Value::Name(name));
        }
        if self.eat("vector") {
            self.need(&[".", "create", "("])?;
            let x = self.number()?;
            self.need(&[","])?;
            let y = self.number()?;
            self.need(&[","])?;
            let z = self.number()?;
            self.need(&[")"])?;
            return Some(Value::Point([x, y, z]));
        }
        if let Some(s) = self.string() {
            return Some(Value::Words(s));
        }
        Some(Value::Number(self.number()?))
    }

    fn table(&mut self) -> Option<Clause> {
        self.need(&["{"])?;
        let verb = self.string()?;
        let mut args = vec![];
        while self.eat(",") {
            args.push(self.value()?);
        }
        self.need(&["}"])?;
        Some(Clause::new(&verb, args))
    }

    fn step(&mut self, legacy: bool) -> Option<Clause> {
        let owner = self.peek().to_owned();
        self.need(&[&owner, "."])?;
        let func = self.peek().to_owned();
        self.need(&[&func, "("])?;
        let mut args = vec![self.value()?];
        while self.eat(",") {
            args.push(self.value()?);
        }
        self.need(&[")"])?;
        let verb = match (owner.as_str(), func.as_str()) {
            ("map", "thing") if args.len() == 1 => {
                let Value::Words(s) = args.pop()? else {
                    return None;
                };
                args.push(Value::Name(s));
                self.need(&[":"])?;
                let verb = if self.eat("open") {
                    "old_open"
                } else {
                    self.need(&["start"])?;
                    "signal"
                };
                self.need(&["(", ")"])?;
                verb
            }
            ("map", "say") if legacy => "message",
            ("player", "give") if legacy => "give",
            ("world", "spawn") if legacy && args.len() == 2 => {
                args.insert(1, Value::Number(1.0));
                "appear"
            }
            ("map", "control") if !legacy && args.len() == 2 => {
                let Value::Words(verb) = args.pop()? else {
                    return None;
                };
                if !matches!(
                    verb.as_str(),
                    "open"
                        | "close"
                        | "stop"
                        | "lock"
                        | "unlock"
                        | "keep_open"
                        | "hide"
                        | "show"
                        | "freeze"
                        | "wake"
                        | "light_on"
                        | "light_off"
                ) {
                    return None;
                }
                return Some(Clause::new(&verb, args));
            }
            (
                "map",
                "take" | "set_inventory" | "pickup" | "message" | "give" | "appear" | "wait"
                | "count" | "move" | "teleport",
            ) if !legacy => &func,
            ("world", "set_next_map") if !legacy => "next",
            ("map", "trigger") if !legacy && args.len() == 1 => {
                let Value::Words(s) = args.pop()? else {
                    return None;
                };
                args.push(Value::Number(f64::from(s.parse::<i32>().ok()?)));
                "finish"
            }
            _ => return None,
        };
        Some(Clause::new(verb, args))
    }

    fn read(mut self) -> Option<Rule> {
        let first = self.start()?;
        let enabled = !self.eat("if");
        if !enabled {
            self.need(&["false", "then"])?;
        }
        let begin = self.start()?;
        let mut ranges = vec![];
        let mut clauses = vec![];
        let mut legacy = false;
        let mut near = false;
        if self
            .tokens
            .get(self.i + 2)
            .is_some_and(|t| &self.text[t.range()] == "rule")
        {
            self.need(&["map", ".", "rule", "("])?;
            let event = self.start()?;
            clauses.push(self.table()?);
            ranges.push(event..self.end());
            self.need(&[","])?;
            let condition = self.start()?;
            clauses.push(if self.eat("nil") {
                Clause::new("always", vec![])
            } else {
                self.table()?
            });
            ranges.push(condition..self.end());
        } else {
            legacy = true;
            let event = if self
                .tokens
                .get(self.i + 2)
                .is_some_and(|t| &self.text[t.range()] == "on")
            {
                self.need(&["map", ".", "on", "("])?;
                if self.string()? != "map_start" {
                    return None;
                }
                Clause::new("start", vec![])
            } else {
                let name = self.thing()?;
                self.need(&[":", "when", "("])?;
                let what = self.string()?;
                near = what == "near";
                Clause::new(&what, vec![Value::Name(name)])
            };
            clauses.push(event);
            clauses.push(Clause::new("always", vec![]));
            ranges.extend([begin..self.end(), self.end()..self.end()]);
        }
        self.need(&[",", "function", "(", ")"])?;
        let body = self.end();
        loop {
            let from = self.start()?;
            if self.peek() == "end" {
                if legacy
                    || !self
                        .tokens
                        .get(self.i + 1)
                        .is_some_and(|t| &self.text[t.range()] == ",")
                {
                    break;
                }
                self.need(&["end", ",", "map", ".", "wait", "("])?;
                clauses.push(Clause::new("wait", vec![Value::Number(self.number()?)]));
                self.need(&[")", ",", "function", "(", ")"])?;
            } else {
                clauses.push(self.step(legacy)?);
            }
            ranges.push(from..self.end());
        }
        let end = self.start()?;
        self.need(&["end"])?;
        if near {
            let distance = if self.eat(",") { self.number()? } else { 300.0 };
            clauses[0].args.push(Value::Number(distance));
        }
        self.need(&[")"])?;
        let call = begin..self.end();
        if !enabled {
            self.need(&["end"])?;
        }
        if self.i != self.tokens.len()
            || !clauses.iter().enumerate().all(|(i, c)| c.valid(i.min(2)))
        {
            return None;
        }
        Some(Rule {
            at: first..self.end(),
            clauses,
            ranges,
            enabled,
            legacy,
            body: body..end,
            call,
        })
    }
}

#[derive(Clone, Debug)]
pub enum Entry {
    Sentence(Rule),
    Own(Range<usize>),
}

pub fn read(sheet: &Sheet, text: &str) -> Vec<Entry> {
    let mut entries = vec![];
    for part in &sheet.parts {
        let from = sheet.starts[part.start];
        let to = sheet.range(part.end - 1, text).end;
        let start = sheet.tokens.partition_point(|t| t.from < from);
        let end = sheet.tokens.partition_point(|t| t.from < to);
        let tokens = &sheet.tokens[start..end];
        if tokens.len() == 10
            && text[from..to].trim().starts_with("local map = require(")
            && let Some((map, _)) = sheet.map(text)
            && text[from..to].trim() == helper::head(&map).trim()
        {
            continue;
        }
        if let Some(rule) = (Reader { text, tokens, i: 0 }).read() {
            entries.push(Entry::Sentence(rule));
        } else if let Some(Entry::Own(lines)) = entries.last_mut() {
            lines.end = part.end;
        } else {
            entries.push(Entry::Own(part.clone()));
        }
    }
    entries
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::Value::*;
    use super::*;

    fn only(text: &str) -> Rule {
        let rows = read(&Sheet::new(text), text);
        assert_eq!(rows.len(), 1, "{rows:?}");
        rows.into_iter()
            .find_map(|e| {
                if let Entry::Sentence(r) = e {
                    Some(r)
                } else {
                    None
                }
            })
            .unwrap()
    }

    #[test]
    fn control_and_supply_steps_survive_a_script_edit() {
        let mut clauses = vec![
            Clause::new("start", vec![]),
            Clause::new("carrying", vec![Words("ammo_shell".into()), Number(2.0)]),
            Clause::new("take", vec![Words("ammo_shell".into()), Number(2.0)]),
            Clause::new("wait", vec![Number(0.25)]),
            Clause::new("set_inventory", vec![Words("armour".into()), Number(0.0)]),
            Clause::new("pickup", vec![Words("item_redkey".into()), At("A".into())]),
        ];
        for verb in [
            "open",
            "close",
            "stop",
            "lock",
            "unlock",
            "keep_open",
            "freeze",
            "wake",
            "hide",
            "show",
            "light_on",
            "light_off",
        ] {
            clauses.push(Clause::new(verb, vec![Name("A".into())]));
        }
        let text = source(&clauses);
        assert!(needs_update(&text));
        let rule = only(&text);
        assert_eq!(rule.clauses, clauses);
        let moved = rule.edit(&text, Change::Move(3, 4));
        assert_eq!(only(&moved).edit(&moved, Change::Move(3, 4)), text);
        let changed = text.replace("0.25", "3.5");
        assert_eq!(only(&changed).clauses[3].args[0], Number(3.5));
        let taken = rule.edit(&text, Change::Remove(3));
        assert_eq!(only(&taken).clauses.len(), clauses.len() - 1);
        assert!(!needs_update(
            "map.rule({'start'},nil,function() map.message('open') end)"
        ));
        let own = text.replace("\"open\"", "\"other\"");
        assert!(
            read(&Sheet::new(&own), &own)
                .iter()
                .all(|e| !matches!(e, Entry::Sentence(_)))
        );
    }

    #[test]
    fn trial_runs_just_the_steps() {
        let s = "map.rule({'start'}, {'first'}, function()\n map.wait(1)\n map.message('Go')\nend)";
        let rule = only(s);
        assert_eq!(
            trial(&rule, "rooms").unwrap(),
            "local map = require(\"map\")(\"rooms\")\nmap.trial(function()\n    map.wait(1)\n    map.message(\"Go\")\nend)\n"
        );
    }

    #[test]
    fn hand_edits_and_undo_keep_the_other_lines() {
        let s = "map.rule( { 'entered', map.thing('In') }, nil, function()\r\n\tmap.wait( 0.25 )\r\n\tmap.message('go')\r\nend)";
        let rule = only(s);
        let off = rule.edit(s, Change::Toggle);
        assert!(!only(&off).enabled);
        assert_eq!(only(&off).edit(&off, Change::Toggle), s);
        let first = rule.edit(s, Change::Set(1, Clause::new("first", vec![])));
        assert_eq!(first, s.replace("nil", "{\"first\"}"));
        let moved = rule.edit(s, Change::Move(3, 2));
        assert_eq!(only(&moved).edit(&moved, Change::Move(2, 3)), s);
        let words = "quote \" and \\";
        let changed = rule.edit(
            s,
            Change::Set(3, Clause::new("message", vec![Words(words.into())])),
        );
        assert_eq!(only(&changed).clauses[3].args, [Words(words.into())]);
        let custom = s.replace("map.wait", "-- don't move this\nmap.wait");
        let full = format!("local x = 2\n{custom}\n{s}\nprint(x)\n");
        let rows = read(&Sheet::new(&full), &full);
        assert!(
            matches!(
                &rows[..],
                [Entry::Own(_), Entry::Sentence(_), Entry::Own(_)]
            ),
            "{rows:?}"
        );
        let Entry::Sentence(r) = &rows[1] else { return };
        assert_eq!(
            r.edit(&full, Change::Delete),
            format!("local x = 2\n{custom}\n\nprint(x)\n")
        );
    }

    #[test]
    fn changing_the_order_preserves_hand_written_lines_and_line_endings() {
        let clauses = vec![
            Clause::new("all_dead", vec![Name("A".into()), Name("B".into())]),
            Clause::new("players", vec![Number(2.0)]),
            Clause::new(
                "appear",
                vec![Words("beast_brute".into()), Number(3.0), At("Gate".into())],
            ),
            Clause::new("move", vec![Name("C".into()), Point([3.0, -5.5, 8.0])]),
            Clause::new("signal", vec![Name("Sound".into())]),
            Clause::new("open", vec![Name("Door".into())]),
            Clause::new("teleport", vec![At("Gate".into())]),
            Clause::new("give", vec![Words("gun_shotgun".into())]),
            Clause::new("count", vec![Words("Score".into()), Number(2.0)]),
            Clause::new("next", vec![Words("part2".into())]),
            Clause::new("finish", vec![Number(15.0)]),
        ];
        let code = source(&clauses);
        assert_eq!(only(&code).clauses, clauses);
        assert!(!uses_rules(&code.replace("map.trigger", "world.trigger")));
        let returned = "--[[ result ]] return {}";
        assert!(append(returned, "hall", &clauses).ends_with(returned));
        let first = append("local x = 3\r\nreturn(x)\r\n", "hall", &clauses);
        let both = append(&first, "hall", &clauses[..3]);
        assert!(!both.replace("\r\n", "").contains('\n'));
        let entries = read(&Sheet::new(&both), &both);
        let (a, b) = match &entries[..] {
            [
                Entry::Own(_),
                Entry::Sentence(a),
                Entry::Sentence(b),
                Entry::Own(_),
            ] => Some((a, b)),
            _ => None,
        }
        .unwrap();
        let swapped = a.edit(&both, Change::Swap(b.at.clone()));
        assert!(swapped.starts_with("local x = 3\r\n"));
        assert!(swapped.ends_with("return(x)\r\n"));
        assert!(swapped.find("map.move").unwrap() > swapped.rfind("map.appear").unwrap());
    }

    #[test]
    fn pieces_read_back_and_dynamic_code_stays_own() {
        let text = "map.thing('A'):when('dies',function() map.say('yes') end)";
        let rule = only(text);
        assert!(rule.legacy);
        let more = rule.edit(text, Change::Set(3, Clause::new("wait", vec![Number(2.0)])));
        assert_eq!(only(&more).clauses.len(), 4);
        for code in [
            "map.say('a'..'b')",
            "print('aha')",
            "map.thing(n):open()",
            "map.say('yes') -- keep",
            "map.say(\x60{x}\x60)",
        ] {
            let t = text.replace("map.say('yes')", code);
            assert!(matches!(&read(&Sheet::new(&t), &t)[..], [Entry::Own(_)]));
        }
        let new = append("", "hall", &rule.clauses);
        assert_eq!(only(&new).clauses, rule.clauses);
    }
}
