use std::ops::Range;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Word,
    Name,
    Number,
    Text,
    Note,
    Sign,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Token {
    pub kind: Kind,
    pub from: usize,
    pub to: usize,
}

impl Token {
    pub fn range(&self) -> Range<usize> {
        self.from..self.to
    }
}

const WORDS: [&str; 22] = [
    "and", "break", "continue", "do", "else", "elseif", "end", "false", "for", "function", "if",
    "in", "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while",
];

fn long(bytes: &[u8], at: usize) -> Option<usize> {
    let level = bytes[at + 1..].iter().take_while(|b| **b == b'=').count();
    if bytes.get(at + 1 + level) != Some(&b'[') {
        return None;
    }
    let mut close = vec![b']'];
    close.extend(std::iter::repeat_n(b'=', level));
    close.push(b']');
    let from = at + level + 2;
    let end = bytes[from..].windows(close.len()).position(|w| w == close);
    Some(end.map_or(bytes.len(), |i| from + i + close.len()))
}

fn quoted(bytes: &[u8], at: usize) -> usize {
    let mut i = at + 1;
    while let Some(b) = bytes.get(i) {
        match b {
            b'\\' if bytes.get(i + 1) == Some(&b'z') => {
                i += 1;
                while bytes
                    .get(i + 1)
                    .is_some_and(|b| b.is_ascii_whitespace() || *b == 11)
                {
                    i += 1;
                }
            }
            b'\\' if bytes.get(i + 1..i + 3) == Some(b"\r\n") => i += 2,
            b'\\' => i += 1,
            b'\n' if bytes[at] != b'`' => return i,
            b if *b == bytes[at] => return i + 1,
            _ => {}
        }
        i += 1;
    }
    bytes.len()
}

fn number(bytes: &[u8], at: usize) -> usize {
    let mut i = at;
    let mut hex = false;
    while let Some(b) = bytes.get(i) {
        let sign = matches!(b, b'+' | b'-') && matches!(bytes[i - 1], b'e' | b'E');
        hex |= matches!(b, b'x' | b'X');
        let dots = *b == b'.' && bytes.get(i + 1) == Some(&b'.');
        if dots || !(b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_') || sign && !hex) {
            break;
        }
        i += 1;
    }
    i
}

pub fn escaped(left: &str) -> bool {
    left.bytes().rev().take_while(|b| *b == b'\\').count() % 2 == 1
}

pub fn closed(word: &str) -> bool {
    word.len() > 1 && word.ends_with(&word[..1]) && !escaped(&word[..word.len() - 1])
}

pub fn read(text: &str) -> Vec<Token> {
    let bytes = text.as_bytes();
    let mut out = vec![];
    let mut at = 0;
    while let Some(b) = bytes.get(at) {
        let next = bytes.get(at + 1);
        let (kind, to) = match b {
            b if b.is_ascii_whitespace() => {
                at += 1;
                continue;
            }
            b'-' if next == Some(&b'-') => {
                let block = (bytes.get(at + 2) == Some(&b'[')).then(|| long(bytes, at + 2));
                let line = || {
                    let end = bytes[at..].iter().position(|b| *b == b'\n');
                    end.map_or(bytes.len(), |i| at + i)
                };
                (Kind::Note, block.flatten().unwrap_or_else(line))
            }
            b'"' | b'\'' | b'`' => (Kind::Text, quoted(bytes, at)),
            b'[' if long(bytes, at).is_some() => {
                (Kind::Text, long(bytes, at).unwrap_or(bytes.len()))
            }
            b if b.is_ascii_digit() || *b == b'.' && next.is_some_and(u8::is_ascii_digit) => {
                (Kind::Number, number(bytes, at))
            }
            b if b.is_ascii_alphabetic() || *b == b'_' => {
                let own = |b: &u8| b.is_ascii_alphanumeric() || *b == b'_';
                let to = at + bytes[at..].iter().take_while(|b| own(b)).count();
                let word = WORDS.contains(&&text[at..to]);
                (if word { Kind::Word } else { Kind::Name }, to)
            }
            _ => {
                const TWO: [&[u8]; 14] = [
                    b"==", b"~=", b"<=", b">=", b"..", b"::", b"->", b"+=", b"-=", b"*=", b"/=",
                    b"%=", b"^=", b"//",
                ];
                let two = bytes.get(at..at + 2).is_some_and(|s| TWO.contains(&s));
                let long = if two { 2 } else { letter(text, at) };
                (Kind::Sign, at + long)
            }
        };
        out.push(Token { kind, from: at, to });
        at = to;
    }
    out
}

fn letter(text: &str, at: usize) -> usize {
    (1..=4).find(|n| text.is_char_boundary(at + n)).unwrap_or(1)
}

pub fn pairs(text: &str, tokens: &[Token]) -> Vec<Option<usize>> {
    let mut out = vec![None; tokens.len()];
    let mut open: Vec<(usize, &str)> = vec![];
    let mut before = "";
    for (i, token) in tokens.iter().enumerate() {
        if token.kind == Kind::Note {
            continue;
        }
        let word = &text[token.range()];
        let plain = matches!(token.kind, Kind::Word | Kind::Sign);
        let ends = match word {
            "end" => "e",
            "until" => "u",
            ")" => ")",
            "]" => "]",
            "}" => "}",
            _ => "",
        };
        if plain && !ends.is_empty() {
            if let Some(k) = open.iter().rposition(|o| o.1 == ends)
                && (ends == "e"
                    || ends == "u"
                    || open[k + 1..]
                        .iter()
                        .all(|o| o.1.len() != 1 || !"eu".contains(o.1)))
            {
                out[open[k].0] = Some(i);
                out[i] = Some(open[k].0);
                open.truncate(k);
            }
        } else if plain {
            let inside = open.last().map(|o| o.1);
            match word {
                "function" | "do" => open.push((i, "e")),
                "repeat" => open.push((i, "u")),
                "(" => open.push((i, ")")),
                "[" => open.push((i, "]")),
                "{" => open.push((i, "}")),
                "if" => {
                    let value = matches!(
                        before,
                        "=" | "("
                            | ","
                            | "{"
                            | "["
                            | "return"
                            | "and"
                            | "or"
                            | "not"
                            | ".."
                            | "+"
                            | "-"
                            | "*"
                            | "/"
                            | "//"
                            | "%"
                            | "^"
                            | "=="
                            | "~="
                            | "<"
                            | ">"
                            | "<="
                            | ">="
                            | "+="
                            | "-="
                            | "*="
                            | "/="
                            | "in"
                    ) || matches!(before, "then" | "else") && inside == Some("value");
                    open.push((i, if value { "value" } else { "e" }));
                }
                _ => {}
            }
            if word == "else" && inside == Some("value") {
                open.pop();
                before = "=";
                continue;
            }
        }
        before = if token.kind == Kind::Word || token.kind == Kind::Sign {
            word
        } else {
            ""
        };
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(text: &str) -> Vec<(Kind, &str)> {
        let all = read(text);
        all.iter().map(|t| (t.kind, &text[t.range()])).collect()
    }

    #[test]
    fn words_texts_numbers_and_notes_are_told_apart() {
        use Kind::{Name, Note, Number, Sign, Text, Word};
        assert_eq!(
            kinds("local a = 0xFFe-1 .. \"b\\\"\" -- c\n1..2"),
            [
                (Word, "local"),
                (Name, "a"),
                (Sign, "="),
                (Number, "0xFFe"),
                (Sign, "-"),
                (Number, "1"),
                (Sign, ".."),
                (Text, "\"b\\\"\""),
                (Note, "-- c"),
                (Number, "1"),
                (Sign, ".."),
                (Number, "2"),
            ]
        );
        assert_eq!(kinds("[==[ ]] ]==]x")[0], (Text, "[==[ ]] ]==]"));
        assert_eq!(kinds("--[[ a\nb ]] c")[0], (Note, "--[[ a\nb ]]"));
        assert_eq!(kinds("\"open\nlocal")[1], (Word, "local"));
        assert_eq!(kinds("1.5e-3")[0], (Number, "1.5e-3"));
        assert_eq!(kinds("ä")[0], (Sign, "ä"));
    }

    #[test]
    fn nothing_makes_it_stumble() {
        for text in [
            "[", "--[", "--[[", "\"", "\\", "`{", "[=", "0x", "e", "ü\"ü", "--",
        ] {
            for cut in 0..text.len() {
                if text.is_char_boundary(cut) {
                    pairs(&text[cut..], &read(&text[cut..]));
                }
            }
        }
    }

    #[test]
    fn every_block_finds_its_end() {
        let ends = |text: &str| {
            let tokens = read(text);
            let pairs = pairs(text, &tokens);
            pairs[0].map(|i| tokens[i].to)
        };
        for text in [
            "function() if a then b() elseif c then d() else e() end end",
            "function() local x = if a then b else c return x end",
            "function() for i = 1, 2 do repeat x() until y end end",
            "function() x = { if a then 1 else if b then 2 else 3 } end",
            "( function() end )",
            "if a then while b do c() end end",
        ] {
            assert_eq!(ends(text), Some(text.len()), "{text}");
            assert_eq!(ends(&format!("{text} end)")), Some(text.len()), "{text}");
        }
        assert_eq!(ends("function() if a then end"), None);
    }
}
