use serde_json::{Map, Value};

const FIRST: [&str; 13] = [
    "name", "kind", "room", "from", "to", "min", "max", "corners", "bottom", "top", "points", "at",
    "angle",
];

enum Node {
    Leaf,
    List(Vec<Item>),
    Map(Vec<(String, Item)>),
}

struct Item {
    from: usize,
    start: usize,
    end: usize,
    node: Node,
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
}

impl<'a> Reader<'a> {
    fn next(&mut self) -> u8 {
        let rest = &self.text.as_bytes()[self.at..];
        let gap = rest.iter().take_while(|c| c.is_ascii_whitespace()).count();
        self.at += gap;
        rest.get(gap).copied().unwrap_or_default()
    }

    fn word(&mut self) -> &'a str {
        let start = self.at;
        let rest = &self.text.as_bytes()[start..];
        let mut long = 1;
        if rest.first() == Some(&b'"') {
            while let Some(c) = rest.get(long).filter(|c| **c != b'"') {
                long += if *c == b'\\' { 2 } else { 1 };
            }
            long += 1;
        } else {
            let ends = |c: &u8| b",]} \t\r\n".contains(c);
            long = rest.iter().position(ends).unwrap_or(rest.len());
        }
        self.at += long;
        &self.text[start..self.at]
    }

    fn item(&mut self) -> Item {
        let open = self.next();
        let start = self.at;
        let node = if matches!(open, b'{' | b'[') {
            self.at += 1;
            let (mut list, mut map) = (Vec::new(), Vec::new());
            while !matches!(self.next(), b'}' | b']') {
                if open == b'[' {
                    list.push(self.item());
                } else {
                    let from = self.at;
                    let key = serde_json::from_str(self.word()).unwrap_or_default();
                    self.next();
                    self.at += 1;
                    let value = self.item();
                    map.push((key, Item { from, ..value }));
                }
                if self.next() == b',' {
                    self.at += 1;
                }
            }
            self.at += 1;
            if open == b'[' {
                Node::List(list)
            } else {
                Node::Map(map)
            }
        } else {
            self.word();
            Node::Leaf
        };
        Item {
            from: start,
            start,
            end: self.at,
            node,
        }
    }
}

fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) if a.is_f64() != b.is_f64() => {
            let (float, whole) = if a.is_f64() { (a, b) } else { (b, a) };
            float
                .as_f64()
                .is_some_and(|v| v.fract() == 0.0 && Some(v as i128) == whole.as_i128())
        }
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            let known = |(key, a): (&String, &Value)| b.get(key).is_some_and(|b| same(a, b));
            a.len() == b.len() && a.iter().all(known)
        }
        _ => a == b,
    }
}

fn ordered(fields: &Map<String, Value>) -> Vec<(&String, &Value)> {
    let mut out: Vec<_> = fields.iter().collect();
    let rank = |key: &str| FIRST.iter().position(|k| *k == key).unwrap_or(FIRST.len());
    out.sort_by_key(|(key, _)| rank(key));
    out
}

fn member(key: &str, value: &Value, depth: usize) -> String {
    format!("{}: {}", Value::from(key), fresh(value, depth))
}

fn fresh(value: &Value, depth: usize) -> String {
    let rows = |open: char, rows: Vec<String>, close: char| {
        let (gap, end) = ("  ".repeat(depth + 1), "  ".repeat(depth));
        let rows = rows.join(&format!(",\n{gap}"));
        format!("{open}\n{gap}{rows}\n{end}{close}")
    };
    let inner = depth + 1;
    match value {
        Value::Number(n) => match n.as_f64() {
            Some(v) if n.is_f64() && v.fract() == 0.0 && v.abs() < 1e15 => (v as i64).to_string(),
            _ => n.to_string(),
        },
        Value::Array(list) => {
            let own: Vec<String> = list.iter().map(|v| fresh(v, inner)).collect();
            if depth == 1 && list.iter().any(Value::is_object) {
                rows('[', own, ']')
            } else {
                format!("[{}]", own.join(", "))
            }
        }
        Value::Object(fields) => {
            let own = ordered(fields).into_iter();
            let own: Vec<String> = own.map(|(k, v)| member(k, v, inner)).collect();
            if depth == 0 && !own.is_empty() {
                rows('{', own, '}')
            } else {
                format!("{{{}}}", own.join(", "))
            }
        }
        _ => value.to_string(),
    }
}

struct Piece {
    was: Option<usize>,
    body: String,
}

struct Writer<'a>(&'a str);

impl Writer<'_> {
    fn value(&self, item: &Item, old: &Value, new: &Value, depth: usize) -> String {
        if same(old, new) {
            return self.0[item.start..item.end].to_owned();
        }
        match (&item.node, old, new) {
            (Node::Map(members), Value::Object(old), Value::Object(new)) => {
                let items: Vec<&Item> = members.iter().map(|m| &m.1).collect();
                let mut pieces = Vec::new();
                for (i, (key, item)) in members.iter().enumerate() {
                    let (Some(old), Some(new)) = (old.get(key), new.get(key)) else {
                        continue;
                    };
                    let body = if members[i + 1..].iter().any(|m| m.0 == *key) {
                        self.0[item.from..item.end].to_owned()
                    } else {
                        let value = self.value(item, old, new, depth + 1);
                        self.0[item.from..item.start].to_owned() + &value
                    };
                    pieces.push(Piece { was: Some(i), body });
                }
                let added = ordered(new).into_iter();
                pieces.extend(added.filter(|(key, _)| !old.contains_key(*key)).map(
                    |(key, value)| Piece {
                        was: None,
                        body: member(key, value, depth + 1),
                    },
                ));
                self.joined(item, &items, &pieces, depth)
            }
            (Node::List(items), Value::Array(old), Value::Array(new)) => {
                let items: Vec<&Item> = items.iter().collect();
                self.joined(item, &items, &self.rows(&items, old, new, depth), depth)
            }
            _ => fresh(new, depth),
        }
    }

    fn rows(&self, items: &[&Item], old: &[Value], new: &[Value], depth: usize) -> Vec<Piece> {
        let mut out = Vec::new();
        let mut next = 0;
        for (j, want) in new.iter().enumerate() {
            let later =
                |i: usize| old.len() != new.len() && new[j + 1..].iter().any(|v| same(v, &old[i]));
            let far = if old.len() == new.len() {
                next + 1
            } else {
                old.len()
            };
            let was = match (next..far).find(|&k| same(&old[k], want)) {
                Some(k) if k == next || !later(next) => Some(k),
                None if next < old.len() && !later(next) => Some(next),
                _ => None,
            };
            let body = match was {
                Some(k) => self.value(items[k], &old[k], want, depth + 1),
                None => fresh(want, depth + 1),
            };
            next = was.map_or(next, |k| k + 1);
            out.push(Piece { was, body });
        }
        out
    }

    fn joined(&self, item: &Item, items: &[&Item], pieces: &[Piece], depth: usize) -> String {
        let text = self.0;
        let (open, close) = (
            &text[item.start..=item.start],
            &text[item.end - 1..item.end],
        );
        if pieces.is_empty() {
            return format!("{open}{close}");
        }
        let broken = depth < 2;
        let (head, tail, usual) = match items {
            [] if broken => {
                let (gap, end) = ("  ".repeat(depth + 1), "  ".repeat(depth));
                let head = format!("{open}\n{gap}");
                (head, format!("\n{end}{close}"), format!(",\n{gap}"))
            }
            [] => (open.to_owned(), close.to_owned(), ", ".to_owned()),
            [first, .., last] => {
                let before = items[items.len() - 2];
                (
                    text[item.start..first.from].to_owned(),
                    text[last.end..item.end].to_owned(),
                    text[before.end..last.from].to_owned(),
                )
            }
            [only] => {
                let head = &text[item.start..only.from];
                let gap = if head.contains('\n') { &head[1..] } else { " " };
                (
                    head.to_owned(),
                    text[only.end..item.end].to_owned(),
                    format!(",{gap}"),
                )
            }
        };
        let mut out = head;
        for (n, piece) in pieces.iter().enumerate() {
            if n > 0 {
                out.push_str(match piece.was {
                    Some(i) if i > 0 => &text[items[i - 1].end..items[i].from],
                    _ => &usual,
                });
            }
            out.push_str(&piece.body);
        }
        out + &tail
    }
}

pub fn rewrite(text: &str, value: &Value) -> Result<String, String> {
    let old: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let item = Reader { text, at: 0 }.item();
    let new = Writer(text).value(&item, &old, value, 0);
    Ok(format!("{}{new}{}", &text[..item.start], &text[item.end..]))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use serde_json::json;

    const HAND: &str = r#"{
    "scale" : 512.0,   "ambient": [ .1 ],
    "start": {"at": [0, 0, 1e2], "angle": 90},
    "lights": [
        {"radius": 900.50, "at": [ 0,64, 0 ]},
        {"at": [1, 2, 3]},

        {"at": [4, 5, 6], "lamp": "a \"}] b"}
    ],
    "rooms": []
}
"#;

    fn hand() -> String {
        HAND.replace("[ .1 ]", "[ 0.10 ]")
    }

    #[test]
    fn only_what_changed_is_written_anew() {
        let text = hand();
        let mut plan: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(rewrite(&text, &plan).unwrap(), text);
        plan["lights"][0]["at"][1] = json!(96.0);
        plan["start"]["at"][2] = json!(100);
        let one = rewrite(&text, &plan).unwrap();
        assert_eq!(one, text.replace("[ 0,64, 0 ]", "[ 0,96, 0 ]"));
        plan["lights"].as_array_mut().unwrap().remove(1);
        let two = rewrite(&one, &plan).unwrap();
        assert_eq!(two, one.replace("\n        {\"at\": [1, 2, 3]},", ""));
    }

    #[test]
    fn a_change_to_a_large_number_in_editor_notes_is_saved() {
        let text = r#"{"editor": {"id": 9007199254740992, "scale": 512.0}}"#;
        let plan = json!({"editor": {"id": 9007199254740993u64, "scale": 512}});
        let saved = rewrite(text, &plan).unwrap();
        assert_eq!(saved, text.replace("0992", "0993"));
        let rounded = json!({"editor": {"id": 9007199254740992.0, "scale": 512}});
        let saved = rewrite(&saved, &rounded).unwrap();
        let read: Value = serde_json::from_str(&saved).unwrap();
        assert_eq!(read["editor"]["id"], rounded["editor"]["id"]);
    }

    #[test]
    fn what_is_added_follows_the_form_that_is_there() {
        let text = hand();
        let mut plan: Value = serde_json::from_str(&text).unwrap();
        let light = json!({"color": [1, 0.5, 0], "at": [7.0, 8.25, 9]});
        plan["lights"].as_array_mut().unwrap().push(light);
        plan["rooms"] = json!([{"name": "hall", "max": [1, 1, 1], "min": [0, 0, 0]}]);
        plan["start"].as_object_mut().unwrap().remove("angle");
        plan["editor"] = json!({"hidden": ["lights[0]"]});
        let new = rewrite(&text, &plan).unwrap();
        let wanted = text
            .replace(
                "\\\"}] b\"}\n",
                "\\\"}] b\"},\n\n        {\"at\": [7, 8.25, 9], \"color\": [1, 0.5, 0]}\n",
            )
            .replace(
                "[]\n}",
                "[\n    {\"name\": \"hall\", \"min\": [0, 0, 0], \"max\": [1, 1, 1]}\n  ],\n    \"editor\": {\"hidden\": [\"lights[0]\"]}\n}",
            )
            .replace(", \"angle\": 90", "");
        assert_eq!(new, wanted);
    }

    #[test]
    fn any_change_reads_back_as_it_was_meant() {
        let mut text = hand();
        let mut plan: Value = serde_json::from_str(&text).unwrap();
        let mut seed = 7u32;
        let mut roll = |most: usize| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) as usize % most
        };
        for turn in 0..3_000 {
            let lights = plan["lights"].as_array_mut().unwrap();
            let count = lights.len();
            match roll(6) {
                0 => lights.insert(roll(count + 1), json!({"at": [turn, 0.5, -1e-3]})),
                1 if count > 0 => {
                    lights.remove(roll(count));
                }
                2 if count > 1 => lights.swap(roll(count), roll(count)),
                3 if count > 0 => lights[roll(count)]["lamp"] = json!("\u{e9}\\\"\n"),
                4 if count > 0 => {
                    let row = lights[roll(count)].as_object_mut().unwrap();
                    row.remove(["at", "lamp", "radius"][roll(3)]);
                }
                _ => {
                    plan["start"]["at"] = json!([roll(9), turn, {"odd": []}]);
                }
            }
            text = rewrite(&text, &plan).unwrap();
            let read: Value = serde_json::from_str(&text).unwrap();
            assert!(same(&read, &plan), "{turn}: {text}");
        }
        assert_eq!(
            rewrite("{}", &json!({"a": 1.0})).unwrap(),
            "{\n  \"a\": 1\n}"
        );
        assert!(rewrite("{", &json!({})).is_err());
    }
}
