use super::lex::{self, Kind, Token};
use std::collections::HashMap;
use std::ops::Range;

#[derive(Clone, PartialEq, Debug)]
pub struct Named {
    pub name: String,
    pub at: Range<usize>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct When {
    pub thing: String,
    pub what: String,
    pub what_at: Range<usize>,
    pub whole: Range<usize>,
    pub body: Range<usize>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Call {
    pub on: String,
    pub name: String,
    pub first: Option<String>,
    pub at: Range<usize>,
    pub first_at: Range<usize>,
}

#[derive(Default)]
pub struct Sheet {
    pub tokens: Vec<Token>,
    pub pairs: Vec<Option<usize>>,
    pub starts: Vec<usize>,
    pub things: Vec<Named>,
    pub locals: HashMap<String, String>,
    pub whens: Vec<When>,
    pub calls: Vec<Call>,
    pub parts: Vec<Range<usize>>,
}

pub fn inner(word: &str) -> Option<&str> {
    let quote = word.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    word.strip_prefix(quote)?.strip_suffix(quote)
}

impl Sheet {
    pub fn plain(text: &str) -> Sheet {
        let mut starts = vec![0];
        starts.extend(text.match_indices('\n').map(|m| m.0 + 1));
        Sheet {
            starts,
            ..Sheet::default()
        }
    }

    pub fn new(text: &str) -> Sheet {
        let tokens = lex::read(text);
        let pairs = lex::pairs(text, &tokens);
        let mut out = Sheet {
            tokens,
            pairs,
            ..Sheet::plain(text)
        };
        out.understand(text);
        out.divide(text);
        out
    }

    pub fn line(&self, at: usize) -> usize {
        self.starts.partition_point(|s| *s <= at).max(1) - 1
    }

    pub fn lines(&self) -> usize {
        self.starts.len()
    }

    pub fn range(&self, line: usize, text: &str) -> Range<usize> {
        let from = self.starts.get(line).copied().unwrap_or(text.len());
        let to = self.starts.get(line + 1).map_or(text.len(), |n| n - 1);
        from..to.max(from)
    }

    pub fn token_at(&self, at: usize) -> Option<usize> {
        let i = self.tokens.partition_point(|t| t.to <= at);
        self.tokens.get(i).filter(|t| t.from <= at).map(|_| i)
    }

    fn understand(&mut self, text: &str) {
        let own: Vec<usize> = (0..self.tokens.len())
            .filter(|i| self.tokens[*i].kind != Kind::Note)
            .collect();
        let word = |k: usize| own.get(k).map_or("", |i| &text[self.tokens[*i].range()]);
        let kind = |k: usize| own.get(k).map(|i| self.tokens[*i].kind);
        let at = |k: usize| own.get(k).map_or(0..0, |i| self.tokens[*i].range());
        let thing = |k: usize| -> Option<(Named, usize)> {
            if word(k) != "map" || word(k + 1) != "." || word(k + 2) != "thing" {
                return None;
            }
            let (text, end) = if word(k + 3) == "(" {
                (k + 4, k + 6)
            } else {
                (k + 3, k + 4)
            };
            let name = inner(word(text)).filter(|_| kind(text) == Some(Kind::Text))?;
            let place = at(text);
            let named = Named {
                name: name.into(),
                at: place.start + 1..place.end - 1,
            };
            Some((named, end))
        };
        let (mut things, mut locals) = (vec![], HashMap::new());
        let (mut whens, mut calls) = (vec![], vec![]);
        for k in 0..own.len() {
            let found = thing(k);
            if let Some((named, _)) = &found {
                if k >= 3
                    && word(k - 1) == "="
                    && word(k - 3) == "local"
                    && kind(k - 2) == Some(Kind::Name)
                {
                    locals.insert(word(k - 2).to_owned(), named.name.clone());
                }
                things.push(named.clone());
            }
            let (on, next) = match found {
                Some((named, end)) => (named.name, end),
                None if kind(k) == Some(Kind::Name) && !matches!(word(k.max(1) - 1), "." | ":") => {
                    let name = word(k);
                    let known = locals.get(name).cloned();
                    (known.unwrap_or_else(|| name.into()), k + 1)
                }
                None => continue,
            };
            let (name, open) = if matches!(word(next), ":" | ".") {
                (word(next + 1), next + 2)
            } else {
                ("", next)
            };
            if word(open) != "(" || kind(k) != Some(Kind::Name) {
                continue;
            }
            let alone = matches!(word(open + 2), "," | ")" | "");
            let first =
                inner(word(open + 1)).filter(|_| alone && kind(open + 1) == Some(Kind::Text));
            calls.push(Call {
                on: on.clone(),
                name: name.into(),
                first: first.map(Into::into),
                at: at(k).start..at(open - 1).end,
                first_at: at(open + 1),
            });
            let runs = word(open + 2) == "," && word(open + 3) == "function";
            let event = name.is_empty() && on == "on" || name == "on" && on == "map";
            if let (true, Some(what)) = (runs && (name == "when" || event), first) {
                let head = own[open + 4..].iter().find_map(|i| self.pairs[*i]);
                let from = head.map_or(at(open + 3).end, |i| self.tokens[i].to);
                let end = self.pairs[own[open + 3]].map(|i| self.tokens[i].from);
                let place = at(open + 1);
                let whole = self.pairs[own[open]].map(|i| self.tokens[i].to);
                whens.push(When {
                    thing: if event { String::new() } else { on },
                    what: what.into(),
                    what_at: place.start + 1..place.end - 1,
                    body: from..end.unwrap_or(text.len()).max(from),
                    whole: at(k).start..whole.unwrap_or(text.len()),
                });
            }
        }
        (self.things, self.locals, self.whens, self.calls) = (things, locals, whens, calls);
    }

    fn divide(&mut self, text: &str) {
        let mut parts: Vec<Range<usize>> = vec![];
        let mut inside = 0;
        let mut before: Option<Token> = None;
        for (i, token) in self.tokens.iter().enumerate() {
            let line = self.line(token.from);
            let word = &text[token.range()];
            let first = before.is_none_or(|b| self.line(b.to - 1) < line);
            let goes_on = before.is_some_and(|b| {
                let last = &text[b.range()];
                let open = matches!(last, "and" | "or" | "not" | "return" | "local");
                let sign = b.kind == Kind::Sign && !matches!(last, ")" | "]" | "}" | ";" | "...");
                open || sign
            }) || token.kind == Kind::Sign && !matches!(word, "(" | ";")
                || matches!(word, "and" | "or");
            if inside == 0 && first && (!goes_on || parts.is_empty()) {
                parts.push(line..line + 1);
            }
            if let Some(last) = parts.last_mut() {
                last.end = self.line(token.to - 1) + 1;
            }
            match self.pairs[i] {
                Some(other) if other > i => inside += 1,
                Some(_) => inside -= 1,
                None => {}
            }
            before = Some(*token);
        }
        self.parts = parts;
    }

    pub fn about(&self, thing: &str, text: &str) -> Vec<Range<usize>> {
        let named = |range: &Range<usize>| {
            let bytes = self.starts[range.start]..self.range(range.end - 1, text).end;
            let inside = |at: usize| bytes.start <= at && at < bytes.end;
            self.things
                .iter()
                .any(|t| t.name == thing && inside(t.at.start))
                || self.tokens.iter().any(|t| {
                    t.kind == Kind::Name
                        && inside(t.from)
                        && self
                            .locals
                            .get(&text[t.range()])
                            .is_some_and(|n| n == thing)
                })
        };
        self.parts.iter().filter(|p| named(p)).cloned().collect()
    }

    pub fn map(&self, text: &str) -> Option<(String, Range<usize>)> {
        let mut calls = self.calls.iter();
        let call =
            calls.find(|c| c.on == "require" && c.first.as_deref() == Some(super::host::HELPER))?;
        let i = self.tokens.partition_point(|t| t.from < call.first_at.end);
        let word = |k: usize| self.tokens.get(k).map(|t| (&text[t.range()], t.range()));
        let (")", "(") = (word(i)?.0, word(i + 1)?.0) else {
            return None;
        };
        let (words, at) = word(i + 2)?;
        Some((inner(words)?.to_owned(), at))
    }

    pub fn thing_before(&self, colon: usize, text: &str) -> Option<&str> {
        let more = if text[..colon].ends_with(')') { 2 } else { 1 };
        self.thing_at(colon.checked_sub(more)?, text)
    }

    pub fn sets_off<'a>(&'a self, text: &'a str) -> Vec<(usize, &'a str, &'a str)> {
        let word = |i: usize| self.tokens.get(i).map_or("", |t| &text[t.range()]);
        let one = |i: usize| {
            let what = word(i);
            if !matches!(what, "open" | "start") || word(i - 1) != ":" || word(i + 1) != "(" {
                return None;
            }
            let name = self.thing_before(self.tokens[i - 1].from, text)?;
            Some((i, what, name))
        };
        (2..self.tokens.len()).filter_map(one).collect()
    }

    pub fn thing_at(&self, at: usize, text: &str) -> Option<&str> {
        if let Some(named) = self
            .things
            .iter()
            .find(|t| t.at.start <= at && at <= t.at.end)
        {
            return Some(&named.name);
        }
        let token = self.tokens.get(self.token_at(at)?)?;
        let name = self.locals.get(&text[token.range()]);
        name.filter(|_| token.kind == Kind::Name)
            .map(String::as_str)
    }

    pub fn local_of(&self, thing: &str) -> Option<&str> {
        let mut all: Vec<&String> = self
            .locals
            .iter()
            .filter(|l| l.1 == thing)
            .map(|l| l.0)
            .collect();
        all.sort();
        all.first().map(|n| n.as_str())
    }

    pub fn text_at(&self, at: usize, text: &str) -> Option<Range<usize>> {
        let i = self.tokens.partition_point(|t| t.to < at);
        let token = self.tokens.get(i).filter(|t| t.kind == Kind::Text)?;
        let words = &text[token.range()];
        let shut = words.len() > 1 && words.ends_with(&words[..1]) || words.ends_with("]]");
        (token.from < at && (at < token.to || !shut)).then(|| token.range())
    }

    pub fn call_at(&self, at: usize, text: &str) -> Option<(String, usize)> {
        let mut depth = 0;
        let mut commas = 0;
        let end = self.tokens.partition_point(|t| t.from < at);
        for i in (0..end).rev() {
            let word = &text[self.tokens[i].range()];
            if self.tokens[i].kind != Kind::Sign {
                if matches!(
                    word,
                    "function" | "end" | "then" | "do" | "local" | "return"
                ) {
                    return None;
                }
                continue;
            }
            match word {
                ")" | "]" | "}" => depth += 1,
                "(" | "[" | "{" if depth > 0 => depth -= 1,
                "{" | "[" => commas = 0,
                "(" => {
                    let head = self.tokens[..i].iter().rev();
                    let mut from = self.tokens[i].from;
                    let mut wants_name = true;
                    for token in head {
                        let word = &text[token.range()];
                        let fits = if wants_name {
                            token.kind == Kind::Name
                        } else {
                            matches!(word, "." | ":")
                        };
                        if !fits || token.to != from {
                            break;
                        }
                        from = token.from;
                        wants_name = !wants_name;
                    }
                    let name = &text[from..self.tokens[i].from];
                    return (!name.is_empty()).then(|| (name.into(), commas));
                }
                "," if depth == 0 => commas += 1,
                _ => {}
            }
        }
        None
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const HALL: &str = r#"local map = require("map")("ember_b")

local gate = map.thing("Gate to the climb")
local wheel = map.thing("Valve wheel")
local boss = map.thing("Minibloop")

gate:when("near", function()
    if not gate.moved then
        ui.message("Shut. The valve wheel is in the cage.")
    end
end, 500)

boss:when("dies", function()
    map.thing("bars"):open()
    ui.message("The cage opens.")
end)

wheel:when("used", function()
    ui.message("The water is back. Something heard you.")
    world.spawn("beast_sawbot", vector.create(300, 384, -5000))
end)
"#;

    #[test]
    fn the_lines_of_a_thing_are_found() {
        let sheet = Sheet::new(HALL);
        assert_eq!(sheet.about("Valve wheel", HALL), [3..4, 17..21]);
        assert_eq!(sheet.about("bars", HALL), std::slice::from_ref(&(12..16)));
        assert_eq!(sheet.parts.len(), 7);
        assert_eq!(sheet.local_of("Valve wheel"), Some("wheel"));
        let names: Vec<&str> = sheet.things.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(
            names,
            ["Gate to the climb", "Valve wheel", "Minibloop", "bars"]
        );
    }

    #[test]
    fn what_happens_when_is_read() {
        let sheet = Sheet::new(HALL);
        let whens: Vec<_> = sheet
            .whens
            .iter()
            .map(|w| (w.thing.as_str(), w.what.as_str()))
            .collect();
        let want = [
            ("Gate to the climb", "near"),
            ("Minibloop", "dies"),
            ("Valve wheel", "used"),
        ];
        assert_eq!(whens, want);
        let body = &HALL[sheet.whens[1].body.clone()];
        assert_eq!(
            body.trim(),
            "map.thing(\"bars\"):open()\n    ui.message(\"The cage opens.\")"
        );
        let open = sheet.calls.iter().find(|c| c.on == "bars").unwrap();
        assert_eq!((open.name.as_str(), &open.first), ("open", &None));
    }

    #[test]
    fn a_word_in_the_code_leads_to_its_thing() {
        let sheet = Sheet::new(HALL);
        let find = |words: &str| HALL.find(words).unwrap();
        assert_eq!(sheet.thing_at(find("Minibloop"), HALL), Some("Minibloop"));
        assert_eq!(
            sheet.thing_at(find("boss:when") + 2, HALL),
            Some("Minibloop")
        );
        assert_eq!(sheet.thing_at(find("ui.message"), HALL), None);
        let inside = find("300, 384");
        assert_eq!(
            sheet.call_at(inside + 5, HALL),
            Some(("vector.create".into(), 1))
        );
        assert_eq!(
            sheet.call_at(find(", vector"), HALL),
            Some(("world.spawn".into(), 0))
        );
        assert_eq!(sheet.call_at(find("map.thing(\"bars\")"), HALL), None);
    }

    #[test]
    fn half_written_code_does_no_harm() {
        for cut in 0..HALL.len() {
            let text = &HALL[..cut];
            let sheet = Sheet::new(text);
            for at in [0, cut / 2, cut] {
                sheet.thing_at(at, text);
                sheet.call_at(at, text);
            }
            sheet.about("Valve wheel", text);
        }
    }
}
