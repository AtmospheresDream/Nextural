#[derive(Clone, Copy, PartialEq)]
enum Token<'a> {
    Word(&'a [u8]),
    Value,
    Mark(u8),
    Operator,
    Angle,
    Text { opens: bool, starts: bool },
}

#[derive(Clone, Copy, PartialEq)]
enum Open {
    Bracket(u8),
    Text,
    Function,
    Do,
    Repeat,
    If { then: bool },
    Else,
    Choice { then: bool },
}

impl Open {
    fn name(self) -> &'static str {
        match self {
            Self::Bracket(b'(') => "(",
            Self::Bracket(b'[') => "[",
            Self::Bracket(_) => "{",
            Self::Text => "{ in the text",
            Self::Function => "function",
            Self::Do => "do",
            Self::Repeat => "repeat",
            Self::If { .. } | Self::Else | Self::Choice { .. } => "if",
        }
    }
}

struct Source<'a> {
    rest: &'a [u8],
    line: usize,
}

fn space(c: u8) -> bool {
    matches!(c, b' ' | b'\t'..=b'\r')
}

fn letter(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

impl<'a> Source<'a> {
    fn at(&self, n: usize) -> u8 {
        self.rest.get(n).copied().unwrap_or_default()
    }

    fn skip(&mut self, n: usize) -> &'a [u8] {
        let n = n.min(self.rest.len());
        let (now, later) = self.rest.split_at(n);
        let lines = now.iter().filter(|&&c| c == b'\n').count();
        self.line = self.line.saturating_add(lines);
        self.rest = later;
        now
    }

    fn run(&mut self, of: impl Fn(u8) -> bool) -> &'a [u8] {
        let end = self.rest.iter().position(|&c| !of(c));
        self.skip(end.unwrap_or(self.rest.len()))
    }

    fn fence(&self) -> Option<usize> {
        let tail = self.rest.strip_prefix(b"[")?;
        let equals = tail.iter().take_while(|&&c| c == b'=').count();
        (tail.get(equals) == Some(&b'[')).then_some(equals)
    }

    fn long(&mut self, equals: usize) -> Option<()> {
        let close: Vec<u8> = [b"]".as_slice(), &vec![b'='; equals], b"]"].concat();
        self.skip(equals.saturating_add(2));
        let end = self.rest.windows(close.len()).position(|w| w == close)?;
        self.skip(end.saturating_add(close.len()));
        Some(())
    }

    fn escape(&mut self) {
        self.skip(1);
        match (self.at(0), self.at(1)) {
            (b'\r', b'\n') => {
                self.skip(2);
            }
            (b'z', _) => {
                self.skip(1);
                self.run(space);
            }
            _ => {
                self.skip(1);
            }
        }
    }

    fn quoted(&mut self, end: u8) -> Option<bool> {
        loop {
            match self.at(0) {
                b'\\' if end == b'`' && self.rest.starts_with(b"\\u{") => {
                    self.skip(3);
                }
                b'\\' => self.escape(),
                0 | b'\r' | b'\n' => return None,
                c if c == end => {
                    self.skip(1);
                    return Some(false);
                }
                b'{' if end == b'`' => {
                    self.skip(1);
                    return (self.at(0) != b'{').then_some(true);
                }
                _ => {
                    self.skip(1);
                }
            }
        }
    }

    fn token(&mut self, inside_text: bool) -> Result<Option<Token<'a>>, &'static str> {
        const TEXT: &str = "a text has no end";
        loop {
            self.run(space);
            if !self.rest.starts_with(b"--") {
                break;
            }
            self.skip(2);
            match self.fence() {
                Some(equals) => self.long(equals).ok_or("a comment has no end")?,
                None => {
                    self.run(|c| !matches!(c, b'\r' | b'\n'));
                }
            }
        }
        let Some(&c) = self.rest.first() else {
            return Ok(None);
        };
        if let Some(equals) = self.fence() {
            self.long(equals).ok_or(TEXT)?;
            return Ok(Some(Token::Value));
        }
        Ok(Some(match c {
            b'"' | b'\'' => {
                self.skip(1);
                self.quoted(c).ok_or(TEXT)?;
                Token::Value
            }
            b'`' => {
                self.skip(1);
                let opens = self.quoted(c).ok_or(TEXT)?;
                Token::Text {
                    opens,
                    starts: true,
                }
            }
            b'}' if inside_text => {
                self.skip(1);
                let opens = self.quoted(b'`').ok_or(TEXT)?;
                Token::Text {
                    opens,
                    starts: false,
                }
            }
            b'(' | b'[' | b'{' | b')' | b']' | b'}' | b';' => {
                self.skip(1);
                Token::Mark(c)
            }
            b'0'..=b'9' => self.number(),
            b'.' if self.at(1).is_ascii_digit() => self.number(),
            b'.' if self.rest.starts_with(b"...") => {
                self.skip(3);
                Token::Value
            }
            b'>' => {
                self.skip(1);
                Token::Angle
            }
            b'+' | b'-' | b'*' | b'/' | b'%' | b'^' | b'#' | b'=' | b'~' | b'<' | b',' | b'.' => {
                self.skip(1);
                Token::Operator
            }
            c if letter(c) => Token::Word(self.run(letter)),
            _ => {
                self.skip(1);
                Token::Value
            }
        }))
    }

    fn number(&mut self) -> Token<'a> {
        self.skip(1);
        self.run(|c| c.is_ascii_digit() || matches!(c, b'.' | b'_'));
        if matches!(self.at(0), b'e' | b'E') {
            self.skip(1);
            if matches!(self.at(0), b'+' | b'-') {
                self.skip(1);
            }
        }
        self.run(letter);
        Token::Value
    }
}

fn chooses(before: Token<'_>, top: Option<Open>, after_choice: bool) -> Option<bool> {
    if matches!(top, Some(Open::Bracket(_) | Open::Text)) {
        return Some(true);
    }
    Some(match before {
        Token::Angle => return None,
        Token::Operator => true,
        Token::Word(b"then") => matches!(top, Some(Open::Choice { .. })),
        Token::Word(b"else") => after_choice,
        Token::Word(word) => matches!(
            word,
            b"and" | b"or" | b"not" | b"return" | b"in" | b"until" | b"while" | b"if" | b"elseif"
        ),
        _ => false,
    })
}

pub(super) fn check(data: &[u8]) -> Result<(), String> {
    let mut source = Source {
        rest: data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data),
        line: 1,
    };
    let mut open: Vec<(Open, usize)> = Vec::new();
    let mut before = Token::Mark(b';');
    let mut after_choice = false;
    loop {
        let top = open.last().map(|(open, _)| *open);
        let line = source.line;
        let next = source
            .token(top == Some(Open::Text))
            .map_err(|why| format!("line {line}: {why}"))?;
        let Some(token) = next else {
            break;
        };
        let line = source.line;
        let wrong = |word: &str| {
            let told = open.last().map(|(open, line)| {
                let name = open.name();
                format!(", but the {name} of line {line} is still open")
            });
            let told = told.unwrap_or_else(|| ", but nothing is open".into());
            Err(format!("line {line}: here is {word}{told}"))
        };
        let mut chosen = false;
        let step = |open: &mut Vec<(Open, usize)>, new: Open| {
            if let Some((held, _)) = open.last_mut() {
                *held = new;
            }
        };
        match token {
            Token::Mark(c @ (b'(' | b'[' | b'{')) => open.push((Open::Bracket(c), line)),
            Token::Mark(c @ (b')' | b']' | b'}')) => {
                let pair = match c {
                    b')' => b'(',
                    b']' => b'[',
                    _ => b'{',
                };
                if top != Some(Open::Bracket(pair)) {
                    return wrong(&char::from(c).to_string());
                }
                open.pop();
            }
            Token::Text { opens, starts } => {
                if !starts {
                    open.pop();
                }
                if opens {
                    open.push((Open::Text, line));
                }
            }
            Token::Word(b"function") => open.push((Open::Function, line)),
            Token::Word(b"do") => open.push((Open::Do, line)),
            Token::Word(b"repeat") => open.push((Open::Repeat, line)),
            Token::Word(b"if") => match chooses(before, top, after_choice) {
                None => return Ok(()),
                Some(true) => open.push((Open::Choice { then: false }, line)),
                Some(false) => open.push((Open::If { then: false }, line)),
            },
            Token::Word(b"then") => match top {
                Some(Open::If { then: false }) => step(&mut open, Open::If { then: true }),
                Some(Open::Choice { then: false }) => {
                    step(&mut open, Open::Choice { then: true });
                }
                _ => return wrong("then"),
            },
            Token::Word(b"elseif") => match top {
                Some(Open::If { then: true }) => step(&mut open, Open::If { then: false }),
                Some(Open::Choice { then: true }) => {
                    step(&mut open, Open::Choice { then: false });
                }
                _ => return wrong("elseif"),
            },
            Token::Word(b"else") => match top {
                Some(Open::If { then: true }) => step(&mut open, Open::Else),
                Some(Open::Choice { then: true }) => {
                    chosen = true;
                    open.pop();
                }
                _ => return wrong("else"),
            },
            Token::Word(b"end") => match top {
                Some(Open::Function | Open::Do | Open::Else | Open::If { then: true }) => {
                    open.pop();
                }
                _ => return wrong("end"),
            },
            Token::Word(b"until") => match top {
                Some(Open::Repeat) => {
                    open.pop();
                }
                _ => return wrong("until"),
            },
            _ => {}
        }
        before = token;
        after_choice = chosen;
    }
    match open.last() {
        Some((open, line)) => Err(format!("line {line}: this {} is never closed", open.name())),
        None => Ok(()),
    }
}
