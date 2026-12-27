use super::lex::{self, Kind};
use crate::keys::{self, Mods};
use std::ops::Range;

const STEP: usize = 4;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pen {
    pub text: String,
    pub caret: usize,
    pub anchor: usize,
    pub column: Option<usize>,
}

fn own(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

impl Pen {
    pub fn chosen(&self) -> Range<usize> {
        self.caret.min(self.anchor)..self.caret.max(self.anchor)
    }

    pub fn words(&self) -> &str {
        &self.text[self.chosen()]
    }

    pub fn put(&mut self, words: &str) {
        let range = self.chosen();
        self.text.replace_range(range.clone(), words);
        self.go(range.start + words.len(), false);
    }

    pub fn go(&mut self, to: usize, keep: bool) {
        let mut to = to.min(self.text.len());
        while !self.text.is_char_boundary(to) {
            to -= 1;
        }
        self.caret = to;
        self.column = None;
        if !keep {
            self.anchor = to;
        }
    }

    pub fn choose(&mut self, range: Range<usize>) {
        self.go(range.start, false);
        self.go(range.end, true);
    }

    fn line_at(&self, at: usize) -> Range<usize> {
        let from = self.text[..at].rfind('\n').map_or(0, |i| i + 1);
        let to = self.text[at..].find('\n');
        from..to.map_or(self.text.len(), |i| at + i)
    }

    pub fn line(&self) -> Range<usize> {
        self.line_at(self.caret)
    }

    fn indent_of(&self, line: &Range<usize>) -> usize {
        let words = &self.text[line.clone()];
        words.len() - words.trim_start_matches([' ', '\t']).len()
    }

    pub fn word_at(&self, at: usize) -> Range<usize> {
        let left = self.text[..at].trim_end_matches(own).len();
        let right = &self.text[at..];
        let to = at + right.len() - right.trim_start_matches(own).len();
        left..to
    }

    fn before(&self, word: bool) -> usize {
        let left = &self.text[..self.caret];
        let Some(last) = left.chars().next_back() else {
            return 0;
        };
        if left.ends_with("\r\n") {
            return left.len() - 2;
        }
        if !word {
            return left.len() - last.len_utf8();
        }
        let bare = left.trim_end_matches([' ', '\t']);
        match bare.chars().next_back() {
            None | Some('\n') if bare.len() < left.len() => bare.len(),
            Some(c) if own(c) => bare.trim_end_matches(own).len(),
            Some(c) => bare.len() - c.len_utf8(),
            None => 0,
        }
    }

    fn after(&self, word: bool) -> usize {
        let right = &self.text[self.caret..];
        let Some(first) = right.chars().next() else {
            return self.text.len();
        };
        if right.starts_with("\r\n") {
            return self.caret + 2;
        }
        if !word {
            return self.caret + first.len_utf8();
        }
        let bare = if own(first) {
            right.trim_start_matches(own)
        } else {
            &right[first.len_utf8()..]
        };
        self.text.len() - bare.trim_start_matches([' ', '\t']).len()
    }

    pub fn columns(line: &str) -> usize {
        line.chars().fold(0, |n, c| match c {
            '\t' => (n / STEP + 1) * STEP,
            _ => n + 1,
        })
    }

    pub fn at_column(&self, line: Range<usize>, column: usize) -> usize {
        let mut n = 0;
        for (i, c) in self.text[line.clone()]
            .trim_end_matches('\r')
            .char_indices()
        {
            if n >= column {
                return line.start + i;
            }
            n = if c == '\t' {
                (n / STEP + 1) * STEP
            } else {
                n + 1
            };
        }
        line.end - usize::from(self.text[line].ends_with('\r'))
    }

    fn up_down(&mut self, by: isize, keep: bool) {
        let line = self.line();
        let column = self
            .column
            .unwrap_or_else(|| Pen::columns(&self.text[line.start..self.caret]));
        let mut to = line.clone();
        for _ in 0..by.unsigned_abs() {
            if by < 0 && to.start > 0 {
                to = self.line_at(to.start - 1);
            } else if by > 0 && to.end < self.text.len() {
                to = self.line_at(to.end + 1);
            } else if by < 0 {
                self.go(0, keep);
                return;
            } else {
                self.go(self.text.len(), keep);
                return;
            }
        }
        let at = self.at_column(to, column);
        self.go(at, keep);
        self.column = Some(column);
    }

    pub fn type_(&mut self, words: &str) {
        let mut letters = words.chars();
        let (Some(c), None) = (letters.next(), letters.next()) else {
            self.put(words);
            return;
        };
        let next = self.text[self.caret..].chars().next();
        let bare = self.caret == self.anchor;
        if bare && matches!(c, ')' | ']' | '}' | '"') && next == Some(c) {
            let quote = c == '"';
            let inside = self.kind_at() == Some(Kind::Text);
            if !quote || inside && !lex::escaped(&self.text[..self.caret]) {
                self.go(self.caret + 1, false);
                return;
            }
        }
        let close = match c {
            '(' => ")",
            '[' => "]",
            '{' => "}",
            '"' => "\"",
            _ => "",
        };
        let free =
            next.is_none_or(|n| n.is_whitespace() || matches!(n, ')' | ']' | '}' | ',' | ';'));
        let kind = self.kind_at();
        let plain = !matches!(kind, Some(Kind::Text | Kind::Note));
        if !close.is_empty() && plain && !bare && !self.words().contains('\n') {
            let words = format!("{c}{}{close}", self.words());
            let from = self.chosen().start;
            self.put(&words);
            self.choose(from + 1..from + words.len() - 1);
            return;
        }
        if !close.is_empty() && bare && plain && free {
            self.put(&format!("{c}{close}"));
            self.go(self.caret - 1, false);
            return;
        }
        self.put(words);
        self.settle();
    }

    fn kind_at(&self) -> Option<Kind> {
        let line = self.line();
        let tokens = lex::read(&self.text);
        let i = tokens.partition_point(|t| t.to < self.caret);
        let token = tokens.get(i)?;
        let inside = token.from < self.caret && self.caret < token.to
            || token.from < self.caret
                && self.caret == token.to
                && match token.kind {
                    Kind::Note => !self.text[token.range()].ends_with(']') || token.to == line.end,
                    Kind::Text => {
                        let words = &self.text[token.range()];
                        !lex::closed(words) && !(words.starts_with('[') && words.ends_with(']'))
                    }
                    _ => true,
                };
        inside.then_some(token.kind)
    }

    pub fn in_text(&self) -> bool {
        self.kind_at() == Some(Kind::Text)
    }

    pub fn in_note(&self) -> bool {
        self.kind_at() == Some(Kind::Note)
    }

    fn settle(&mut self) {
        let line = self.line();
        let word = self.text[line.start..self.caret].trim_start();
        if !matches!(word, "end" | "else" | "elseif" | "until" | "}" | ")") {
            return;
        }
        let tokens = lex::read(&self.text);
        let pairs = lex::pairs(&self.text, &tokens);
        let from = self.caret - word.len();
        let Some(i) = tokens.iter().position(|t| t.from == from) else {
            return;
        };
        let opener = if word.starts_with("else") {
            let open = |k: &usize| {
                let word = &self.text[tokens[*k].range()];
                word == "if" && pairs[*k].is_none_or(|e| e > i)
            };
            (0..i).rev().find(open)
        } else {
            pairs[i]
        };
        let Some(opener) = opener else {
            return;
        };
        let home = self.line_at(tokens[opener].from);
        let want = self.text[home.start..home.start + self.indent_of(&home)].to_owned();
        let now = line.start..from;
        if now.len() > want.len() {
            let gone = now.len() - want.len();
            self.text.replace_range(now, &want);
            self.go(self.caret - gone, false);
        }
    }

    pub fn enter(&mut self) {
        self.put("");
        let line = self.line();
        let indent = self.indent_of(&line).min(self.caret - line.start);
        let gap = self.text[line.start..line.start + indent].to_owned();
        let tokens = lex::read(&self.text);
        let pairs = lex::pairs(&self.text, &tokens);
        let inside =
            |t: &&lex::Token| t.kind == Kind::Text && t.from < self.caret && self.caret < t.to;
        if tokens.iter().any(|t| inside(&t)) {
            self.put("\n");
            return;
        }
        let word = |i: usize| &self.text[tokens[i].range()];
        let last = tokens.partition_point(|t| t.to <= self.caret);
        let first = tokens.partition_point(|t| t.from < line.start);
        let mut open: Vec<usize> = vec![];
        for i in first..last {
            if let Some(k) = pairs[i].filter(|k| *k < i) {
                open.retain(|o| *o < k);
            }
            let opens = matches!(
                word(i),
                "function" | "then" | "do" | "repeat" | "else" | "(" | "{" | "["
            );
            if opens && tokens[i].kind != Kind::Note && pairs[i].is_none_or(|e| e >= last) {
                open.push(i);
            }
        }
        let Some(opener) = open.last().copied() else {
            self.put(&format!("\n{gap}"));
            return;
        };
        let block = open
            .iter()
            .rev()
            .copied()
            .find(|i| !matches!(word(*i), "(" | "{" | "["));
        let sign = matches!(word(opener), "(" | "{" | "[")
            && !(word(opener) == "(" && block.is_some_and(|b| b > opener));
        let next = tokens.get(last).map_or("", |t| {
            if t.to <= line.end {
                &self.text[t.range()]
            } else {
                ""
            }
        });
        if sign {
            let close = matches!(next, ")" | "}" | "]");
            let tail = if close {
                format!("\n{gap}")
            } else {
                String::new()
            };
            self.put(&format!("\n{gap}    {tail}"));
            self.go(self.caret - tail.len(), false);
            return;
        }
        let Some(block) = block else {
            self.put(&format!("\n{gap}"));
            return;
        };
        let head = match word(block) {
            "then" | "else" => {
                let ifs = (0..block)
                    .rev()
                    .find(|i| word(*i) == "if" && pairs[*i].is_none_or(|e| e > block));
                ifs.unwrap_or(block)
            }
            _ => block,
        };
        let short = |i: usize| {
            let line = self.line_at(tokens[i].from);
            self.indent_of(&line)
        };
        let closed = pairs[head].is_some_and(|e| {
            let own = self.line_at(tokens[e].from);
            own.start == line.start || short(e) >= short(head)
        });
        let end = match word(block) {
            "repeat" => "until ",
            _ => "end",
        };
        let tail = if closed {
            let near =
                pairs[head].is_some_and(|e| self.line_at(tokens[e].from).start == line.start);
            if near {
                format!("\n{gap}")
            } else {
                String::new()
            }
        } else {
            format!("\n{gap}{end}")
        };
        self.put(&format!("\n{gap}    {tail}"));
        self.go(self.caret - tail.len(), false);
    }

    fn lines(&self) -> Vec<Range<usize>> {
        let range = self.chosen();
        let mut out = vec![self.line_at(range.start)];
        while let Some(last) = out.last().filter(|l| l.end < range.end) {
            let next = self.line_at(last.end + 1);
            if next.start == range.end && range.start < range.end {
                break;
            }
            out.push(next);
        }
        out
    }

    fn each(&mut self, change: impl Fn(&str) -> String) {
        let lines = self.lines();
        let (Some(first), Some(last)) = (lines.first(), lines.last()) else {
            return;
        };
        let whole = first.start..last.end;
        let old = self.text[whole.clone()].to_owned();
        let new: Vec<String> = old.split('\n').map(&change).collect();
        let new = new.join("\n");
        let one = self.caret == self.anchor;
        let caret = self.caret;
        self.text.replace_range(whole.clone(), &new);
        if one {
            let by = new.len() as isize - old.len() as isize;
            let to = caret as isize + by;
            self.go(to.max(whole.start as isize) as usize, false);
        } else {
            self.choose(whole.start..whole.start + new.len());
        }
    }

    pub fn shift(&mut self, back: bool) {
        if back {
            self.each(|line| {
                let gap = line.len() - line.trim_start_matches(' ').len();
                match line.strip_prefix('\t') {
                    Some(rest) => rest.into(),
                    None => line[gap.min(STEP)..].into(),
                }
            });
        } else if self.words().contains('\n') {
            self.each(|line| {
                if line.is_empty() {
                    String::new()
                } else {
                    format!("    {line}")
                }
            });
        } else {
            let line = self.line();
            let from = self.chosen().start;
            let column = Pen::columns(&self.text[line.start..from]);
            self.put(&" ".repeat(STEP - column % STEP));
        }
    }

    pub fn note(&mut self) {
        let lines = self.lines();
        let full = |l: &&Range<usize>| !self.text[(*l).clone()].trim().is_empty();
        let all = lines
            .iter()
            .filter(full)
            .all(|l| self.text[l.clone()].trim_start().starts_with("--"));
        let least = lines.iter().filter(full).map(|l| self.indent_of(l)).min();
        let least = least.unwrap_or(0);
        self.each(|line| {
            if line.trim().is_empty() {
                return line.into();
            }
            if all {
                let gap = line.len() - line.trim_start().len();
                let rest = &line[gap + 2..];
                format!("{}{}", &line[..gap], rest.strip_prefix(' ').unwrap_or(rest))
            } else {
                format!("{}-- {}", &line[..least], &line[least..])
            }
        });
    }

    fn back(&mut self, word: bool) {
        if self.caret == self.anchor {
            let line = self.line();
            let left = &self.text[line.start..self.caret];
            let around = (
                self.text[..self.caret].chars().next_back(),
                self.text[self.caret..].chars().next(),
            );
            let pair = [('(', ')'), ('[', ']'), ('{', '}'), ('"', '"')];
            let pair = pair.iter().any(|p| (Some(p.0), Some(p.1)) == around);
            if !word && pair {
                self.choose(self.caret - 1..self.caret + 1);
            } else if !word && !left.is_empty() && left.bytes().all(|b| b == b' ') {
                self.anchor = self.caret - ((left.len() - 1) % STEP + 1);
            } else {
                self.anchor = self.before(word);
            }
        }
        self.put("");
    }

    pub fn key(&mut self, code: u32, mods: Mods, page: usize) -> bool {
        let (keep, word) = (keys::shift(mods), keys::ctrl(mods));
        let range = self.chosen();
        let page = page.max(1) as isize;
        match (code, word) {
            (97, true) => {
                self.anchor = 0;
                self.go(self.text.len(), true);
            }
            (keys::BACK, _) => self.back(word),
            (keys::DELETE, _) => {
                if range.is_empty() {
                    self.anchor = self.after(word);
                }
                self.put("");
            }
            (keys::LEFT, _) if !range.is_empty() && !keep => self.go(range.start, false),
            (keys::RIGHT, _) if !range.is_empty() && !keep => self.go(range.end, false),
            (keys::LEFT, _) => self.go(self.before(word), keep),
            (keys::RIGHT, _) => self.go(self.after(word), keep),
            (keys::UP, false) => self.up_down(-1, keep),
            (keys::DOWN, false) => self.up_down(1, keep),
            (keys::PAGE_UP, false) => self.up_down(-page, keep),
            (keys::PAGE_DOWN, false) => self.up_down(page, keep),
            (keys::HOME, _) => {
                let line = self.line();
                let first = line.start + self.indent_of(&line);
                let to = if word {
                    0
                } else if self.caret == first {
                    line.start
                } else {
                    first
                };
                self.go(to, keep);
            }
            (keys::END, _) => {
                let to = if word {
                    self.text.len()
                } else {
                    let end = self.line().end;
                    end - usize::from(self.text[..end].ends_with('\r'))
                };
                self.go(to, keep);
            }
            (keys::ENTER | keys::PAD_ENTER, _) => self.enter(),
            (keys::TAB, false) => self.shift(keep),
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pen(marked: &str) -> Pen {
        let caret = marked.find('|').unwrap_or(marked.len());
        let mut out = Pen {
            text: marked.replacen('|', "", 1),
            ..Pen::default()
        };
        out.go(caret, false);
        if let Some(to) = out.text.find('^') {
            out.text.remove(to);
            out.go(to, true);
        }
        out
    }

    fn show(pen: &Pen) -> String {
        let mut out = pen.text.clone();
        out.insert(pen.caret, '|');
        out
    }

    fn keys_(marked: &str, codes: &[u32]) -> String {
        let mut pen = pen(marked);
        for code in codes {
            pen.key(*code, 0, 10);
        }
        show(&pen)
    }

    fn typed(marked: &str, words: &str) -> String {
        let mut pen = pen(marked);
        for c in words.chars() {
            if c == '\n' {
                pen.key(keys::ENTER, 0, 10);
            } else {
                pen.type_(c.encode_utf8(&mut [0; 4]));
            }
        }
        show(&pen)
    }

    #[test]
    fn enter_closes_what_was_opened() {
        assert_eq!(
            typed("|", "on(\"tick\", function()\nif a then\nb()"),
            "on(\"tick\", function()\n    if a then\n        b()|\n    end\nend)"
        );
        assert_eq!(
            typed("for i = 1, 2 do|", "\n"),
            "for i = 1, 2 do\n    |\nend"
        );
        assert_eq!(typed("|", "local a = {\n1,"), "local a = {\n    1,|\n}");
        assert_eq!(typed("repeat|", "\n"), "repeat\n    |\nuntil ");
        let done = "if a then|\n    b()\nend";
        assert_eq!(typed(done, "\n"), "if a then\n    |\n    b()\nend");
        assert_eq!(typed("    a()|", "\n"), "    a()\n    |");
        assert_eq!(typed("if a then b() end|", "\n"), "if a then b() end\n|");
        assert_eq!(
            typed("if a then\n    b()\nelse|\nend", "\n"),
            "if a then\n    b()\nelse\n    |\nend"
        );
        assert_eq!(
            typed("function a()\n    if b then|\nend", "\n"),
            "function a()\n    if b then\n        |\n    end\nend"
        );
    }

    #[test]
    fn brackets_come_in_pairs_and_are_stepped_over() {
        assert_eq!(typed("|", "ui.message(\"a\")"), "ui.message(\"a\")|");
        assert_eq!(typed("|a", "("), "(|a");
        assert_eq!(typed("|", "\"it's (a"), "\"it's (a|\"");
        assert_eq!(keys_("a(|)", &[keys::BACK]), "a|");
        assert_eq!(typed("a = |b^", "("), "a = (b|)");
        assert_eq!(typed("|", "-- (a"), "-- (a|");
        assert_eq!(
            typed("if a then\n    b()\n    |", "end"),
            "if a then\n    b()\nend|"
        );
    }

    #[test]
    fn the_caret_goes_where_one_expects() {
        assert_eq!(keys_("    ab|c", &[keys::HOME]), "    |abc");
        assert_eq!(keys_("    |abc", &[keys::HOME]), "|    abc");
        assert_eq!(
            keys_("abcdef|\nab\nabcdef", &[keys::DOWN, keys::DOWN]),
            "abcdef\nab\nabcdef|"
        );
        assert_eq!(keys_("a\n|b", &[keys::UP, keys::UP]), "|a\nb");
        assert_eq!(keys_("        |a", &[keys::BACK]), "    |a");
        assert_eq!(keys_("ab|", &[keys::TAB]), "ab  |");
        let mut pen = pen("local gate_one = 5|");
        pen.key(keys::LEFT, keys::CTRL, 1);
        pen.key(keys::LEFT, keys::CTRL, 1);
        pen.key(keys::LEFT, keys::CTRL, 1);
        assert_eq!(show(&pen), "local |gate_one = 5");
        assert_eq!(pen.word_at(8), 6..14);
    }

    #[test]
    fn lines_are_shifted_and_noted_together() {
        let mut a = pen("|a\n\n  b^\nc");
        a.shift(false);
        assert_eq!(a.text, "    a\n\n      b\nc");
        a.shift(true);
        assert_eq!(a.text, "a\n\n  b\nc");
        a.note();
        assert_eq!(a.text, "-- a\n\n--   b\nc");
        a.note();
        assert_eq!(a.text, "a\n\n  b\nc");
        let mut b = pen("  a|b");
        b.note();
        assert_eq!(show(&b), "  -- a|b");
        b.note();
        assert_eq!(show(&b), "  a|b");
    }

    #[test]
    fn windows_line_ends_are_one_step() {
        let mut pen = pen("a|\r\n\tö");
        pen.key(keys::RIGHT, 0, 1);
        assert_eq!(show(&pen), "a\r\n|\tö");
        pen.key(keys::BACK, 0, 1);
        assert_eq!(show(&pen), "a|\tö");
    }

    #[test]
    fn nothing_breaks_it() {
        let text = "on(\"tä\", function()\n\tif a then [[ \"\n end } ü";
        let codes = [
            keys::BACK,
            keys::DELETE,
            keys::ENTER,
            keys::TAB,
            keys::UP,
            keys::DOWN,
            keys::HOME,
            keys::END,
            keys::LEFT,
            keys::RIGHT,
            keys::PAGE_DOWN,
        ];
        for at in 0..text.len() {
            for code in codes {
                for mods in [0, 1, 0x40, 0x41] {
                    let mut pen = Pen {
                        text: text.into(),
                        ..Pen::default()
                    };
                    pen.go(at, false);
                    pen.go(at + 7, mods == 0x41);
                    pen.key(code, mods, 3);
                    pen.type_("(");
                    pen.type_("\"");
                    pen.note();
                }
            }
        }
    }
}
