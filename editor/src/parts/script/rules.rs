mod choices;
use crate::code::names::Named;
use crate::code::rules::{self, Change, Clause, Entry, Rule, Value};
use crate::code::state;
use crate::commands::Do;
use crate::desk::{Desk, Page, Pane, Tool};
use crate::doc::disk;
use crate::paint::{Area, area};
use crate::ui::{Side, Ui};
use crate::window::Shape;
use std::sync::Arc;

pub fn open(desk: &mut Desk) {
    desk.page = Page::Map;
    desk.pane = Some(Pane::Script);
    desk.script.tab = 1;
    desk.script.rules = true;
    desk.tool = Tool::Select;
    desk.wide_script = false;
    desk.windows.start = false;
}

#[derive(Clone)]
struct Draft {
    file: String,
    before: Arc<str>,
    after: String,
    prepare: Option<Clause>,
    target: usize,
}

#[derive(Default)]
pub struct Rules {
    pending: Option<Draft>,
    choices: choices::Choices,
    high: f32,
    reveal: Option<usize>,
}

fn button(ui: &mut Ui, room: &mut Area, id: &str, label: &str, tip: &str) -> bool {
    let wide = ui.whole(label) + 16.0;
    let at = room.left(wide);
    room.left(4.0);
    ui.hint(id, at, tip, "", Side::Below);
    ui.button(id, at, label, true)
}

fn link(ui: &mut Ui, at: Area, id: &str, words: &str, tip: &str) -> bool {
    let look = ui.look();
    let touch = ui.touch(id, at);
    let words = ui.fit(words, at.w - 4.0);
    let w = ui.whole(&words);
    if touch.over {
        ui.paint.fill(at, look.changed);
        ui.cursor = Shape::Hand;
    }
    let y = at.y + ((at.h - 16.0) / 2.0).floor();
    ui.say([at.x + 2.0, y], &words, look.word);
    ui.paint.across(at.x + 2.0, y + 15.0, w, look.word);
    ui.hint(id, at, tip, "", Side::Below);
    touch.click
}

fn start() -> Vec<Clause> {
    vec![
        Clause::new("start", vec![]),
        Clause::new("always", vec![]),
        Clause::new("message", vec![Value::Words("Run!".into())]),
    ]
}

impl Rules {
    fn apply(&mut self, desk: &mut Desk, draft: Draft) -> Result<(), String> {
        if state::map_file(&desk.doc).as_ref() != Some(&draft.file)
            || desk.doc.text(&draft.file)?.unwrap_or_default() != draft.before
        {
            return Err("The script changed. Choose again.".into());
        }
        let words = "Edit rule";
        let named = draft
            .prepare
            .as_ref()
            .and_then(|c| c.args.first()?.name())
            .and_then(|n| desk.script.code.names.get(n))
            .cloned();
        let verb = draft.prepare.as_ref().map_or("", |c| c.verb.as_str());
        let used = named.as_ref().filter(|_| verb == "used");
        let opened = named
            .as_ref()
            .filter(|_| matches!(verb, "old_open" | "signal"));
        if let Some(n) = used
            && desk.script.code.names.sign(n).is_none()
            && crate::parts::pieces::rock(&desk.live.shape, n.at).is_none()
        {
            return Err("There is no solid ground for a switch signal here.".into());
        }
        let joined = crate::parts::pieces::make_ready(desk, words, used, opened)
            || draft
                .prepare
                .as_ref()
                .is_some_and(|c| choices::prepare_exit(desk, words, c));
        let result = state::write_rule(desk, words, &draft.file, &draft.after, joined);
        if joined && result.is_err() {
            desk.doc.undo();
        }
        result?;
        if opened.is_some_and(Named::is_door) {
            desk.say("This door now waits for a signal to open.");
        }
        self.reveal = Some(draft.target);
        Ok(())
    }

    fn submit(&mut self, ui: &mut Ui, desk: &mut Desk, draft: Draft) {
        if state::has_own_helper(desk) {
            desk.say("This mod has its own map helper. Open Script to edit it.");
            return;
        }
        let about = desk
            .doc
            .text(disk::MANIFEST)
            .ok()
            .flatten()
            .unwrap_or_default();
        let upgrade = !state::modern(&about) && rules::needs_update(&draft.after);
        if upgrade || !state::host(&about) && rules::uses_rules(&draft.after) {
            self.pending = Some(draft);
            ui.ask(
                "rules.host",
                if upgrade {"Use Nextural 1.1.0-beta.11 or later?"} else {"Run rules on the host?"},
                if upgrade {"This step needs format 2. Older versions cannot open the mod. In co-op the host runs the rules for everyone. Undo also restores mod.txt."} else {"In co-op the host runs each rule once for everyone. This adds net = host_authority to mod.txt for the whole mod. Undo takes both changes back."},
                &["Add rule","Cancel"],
            );
        } else if let Err(why) = self.apply(desk, draft) {
            desk.fails(&why);
        }
        ui.again();
    }

    pub fn tick(&mut self, ui: &mut Ui, desk: &mut Desk) {
        if let Some(answer) = ui.answer("rules.host")
            && let Some(draft) = self.pending.take()
            && answer == 0
            && let Err(why) = self.apply(desk, draft)
        {
            desk.fails(&why);
        }
    }

    pub fn show(&mut self, ui: &mut Ui, mut room: Area, desk: &mut Desk) {
        let look = ui.look();
        let Some(file) = state::map_file(&desk.doc) else {
            ui.say_in(room.top(24.0), state::no_map_file(&desk.doc), look.ink);
            return;
        };
        let paper = desk
            .script
            .code
            .paper(&file)
            .cloned()
            .unwrap_or_else(|| state::Paper::empty(&file));
        let text = &paper.text;
        let entries = &paper.rules;
        if let Some(at) = desk.script.rule_at.take() {
            self.reveal = Some(at);
        }
        let header = room.top(30.0);
        ui.paint.fill(header, look.ground);
        let mut bar = header.shrink(4.0);
        if bar.w > 302.0 {
            ui.bold_in(bar.left(51.0), "Rules", look.ink);
        }
        let mut draft = None;
        let mut answer = self.choices.answer(ui, desk, &paper);
        let new = button(
            ui,
            &mut bar,
            "rules.new",
            "New rule",
            "Start with a message at the start of the map",
        );
        if button(
            ui,
            &mut bar,
            "rules.examples",
            "Examples",
            "Insert a working rule that you can change",
        ) {
            self.choices.bind(desk, &paper, 0, 0);
            self.choices.examples(ui, header);
        }
        let chosen = desk.script.new_rule.take();
        if (new || matches!(answer, Some(choices::Answer::Example(_))) || chosen.is_some())
            && let Some(row) = desk.doc.map_row()
        {
            let mut clauses = start();
            if let Some(event) = chosen {
                clauses[0] = event;
            }
            match answer.take() {
                Some(choices::Answer::Example(0)) => {
                    clauses[2] = Clause::new("message", vec![Value::Words("Welcome!".into())])
                }
                Some(choices::Answer::Example(1)) => {
                    clauses[2] = Clause::new("wait", vec![Value::Number(5.0)]);
                    clauses.push(Clause::new(
                        "give",
                        vec![Value::Words("gun_shotgun".into())],
                    ));
                }
                Some(choices::Answer::Example(2)) => {
                    let end = clauses.pop();
                    for n in (1..=3).rev() {
                        clauses.push(Clause::new("message", vec![Value::Words(n.to_string())]));
                        clauses.push(Clause::new("wait", vec![Value::Number(1.0)]));
                    }
                    clauses.extend(end);
                }
                _ => {}
            }
            draft = Some(Draft {
                file: file.clone(),
                before: text.clone(),
                after: rules::append(text, &row.id, &clauses),
                prepare: Some(clauses[0].clone()),
                target: entries.len(),
            });
        }
        if button(
            ui,
            &mut bar,
            "rules.code",
            "Script",
            "Read or write the map script",
        ) {
            desk.order(Do::Script);
        }
        if entries.is_empty() {
            let mut top = room.shrink(10.0);
            ui.bold([top.x, top.y], "Rules", look.ink);
            top.top(24.0);
            for s in ui.wrap(
                "Click New rule. Choose when it happens and what to do.",
                top.w,
            ) {
                ui.say([top.x, top.y], &s, look.ink);
                top.top(17.0);
            }
        }
        let mut high = 0.0;
        let old_high = self.high;
        let mut draw = |ui: &mut Ui, inner: Area, off: f32| {
            let mut list = area(
                inner.x + 6.0,
                inner.y - off + 4.0,
                inner.w - 12.0,
                1000000.0,
            );
            let mut count = 0;
            for (i, e) in entries.iter().enumerate() {
                let y = list.y;
                let key = format!("rule.{i}");
                match e {
                    Entry::Own(lines) => {
                        let title = if lines.len() == 1 {
                            format!("Own code   Line {}", lines.end)
                        } else {
                            format!("Own code   Lines {} to {}", lines.start + 1, lines.end)
                        };
                        if link(
                            ui,
                            list.top(25.0),
                            &key,
                            &title,
                            "Go to these lines in Script",
                        ) {
                            super::open(desk, &file, lines.start + 1);
                        }
                    }
                    Entry::Sentence(r) => {
                        count += 1;
                        let mut change = if matches!(
                            answer, Some(choices::Answer::Change(k, _)) if k == i
                        ) {
                            match answer.take() {
                                Some(choices::Answer::Change(_, c)) => Some(c),
                                _ => None,
                            }
                        } else {
                            None
                        };
                        let row = RowEdit {
                            paper: &paper,
                            index: i,
                            r,
                        };
                        let target = row.header(ui, desk, &mut list, count, &mut change);
                        self.sentence(ui, &mut list, desk, row, &mut change);
                        if let Some(change) = change {
                            let prepare = match &change {
                                Change::Set(_, c) => Some(c.clone()),
                                _ => None,
                            };
                            draft = Some(Draft {
                                file: file.clone(),
                                before: text.clone(),
                                after: r.edit(text, change),
                                prepare,
                                target,
                            });
                        }
                    }
                }
                list.top(5.0);
                ui.paint.across(list.x, list.y, list.w, look.line2);
                list.top(6.0);
                if self.reveal == Some(i) {
                    ui.reveal(
                        "rules.list",
                        y - inner.y + off,
                        (list.y - y).min(inner.h),
                        inner.h,
                    );
                    self.reveal = None;
                    ui.again();
                }
            }
            high = list.y - inner.y + off;
        };
        ui.scroll("rules.list", room, old_high, &mut draw);
        if std::mem::replace(&mut self.high, high) != high {
            ui.again();
        }
        if let Some(draft) = draft {
            self.submit(ui, desk, draft);
        }
    }
    fn sentence(
        &mut self,
        ui: &mut Ui,
        list: &mut Area,
        desk: &mut Desk,
        row: RowEdit<'_>,
        change: &mut Option<Change>,
    ) {
        let RowEdit { paper, index, r } = row;
        let look = ui.look();
        let key = format!("rule.{index}");
        for (i, c) in r.clauses.iter().enumerate() {
            let label = match i {
                0 => "When",
                1 => "If",
                2 => "Do",
                _ => "Then",
            };
            let mut first = list.top(25.0);
            let id = format!("{key}.{i}");
            let width = first.w;
            let controls = if i >= 2 { 64.0 } else { 0.0 };
            if i >= 2 {
                let mut tools = first.right(controls);
                for (suffix, text, tip, to) in [
                    ("up", "^", "Move this step up", i - 1),
                    ("down", "v", "Move this step down", i + 1),
                    ("remove", "x", "Remove this step", 0),
                ] {
                    let a = tools.left(21.0).shrink(1.0);
                    let own = format!("{id}.{suffix}");
                    ui.hint(&own, a, tip, "", Side::Below);
                    if ui.button(&own, a, text, to == 0 || (to >= 2 && to < r.clauses.len())) {
                        *change = Some(if to == 0 {
                            Change::Remove(i)
                        } else {
                            Change::Move(i, to)
                        });
                    }
                }
            }
            ui.bold_in(
                first.left(44.0),
                label,
                if r.enabled { look.ink } else { look.dim },
            );
            let mut line = first;
            let mut next = |w: f32| {
                if w > line.w && (line.x > list.x + 44.0 || line.w < width - 44.0) {
                    line = list.top(24.0);
                    line.left(44.0);
                }
                let box_ = line.left(w.min(line.w)).shrink(1.0);
                line.left(2.0);
                box_
            };
            let mut parts = vec![Part::Verb];
            use Part::{Arg, Text};
            match c.verb.as_str() {
                "dies" | "moves" | "returns" => parts.insert(0, Arg(0)),
                "all_dead" => {
                    parts.clear();
                    for j in 0..c.args.len() {
                        if j > 0 {
                            parts.push(Text("and"));
                        }
                        parts.push(Arg(j));
                    }
                    parts.extend([Part::More, Part::Verb]);
                }
                "near" => parts.extend([
                    Arg(0),
                    Text("within"),
                    Arg(1),
                    Text(unit(&c.args[1], "unit", "units")),
                ]),
                "after" | "wait" => {
                    parts.extend([Arg(0), Text(unit(&c.args[0], "second", "seconds"))])
                }
                "players" => parts.extend([Arg(0), Text(unit(&c.args[0], "player", "players"))]),
                "reaches" => parts = vec![Text("counter"), Arg(0), Part::Verb, Arg(1)],
                "at_least" => parts = vec![Text("counter"), Arg(0), Part::Verb, Arg(1)],
                "appear" => parts.extend([Arg(1), Arg(0), Text("appear at"), Arg(2)]),
                "pickup" => parts.extend([Arg(0), Text("at"), Arg(1)]),
                "set_inventory" => parts.extend([Arg(0), Text("to"), Arg(1)]),
                "take" if matches!(&c.args[0],Value::Words(s) if s=="everything") => {
                    parts.push(Arg(0))
                }
                "take" | "carrying" => parts.extend([Arg(1), Arg(0)]),
                "move" => parts.extend([Arg(0), Text("to"), Arg(1)]),
                "count" => parts.extend([Arg(0), Text("by"), Arg(1)]),
                "finish" => {}
                _ => parts.extend((0..c.args.len()).map(Arg)),
            }
            for part in parts {
                match part {
                    Part::Verb => {
                        let words = match c.verb.as_str() {
                            "reaches" => "reaches",
                            "at_least" => "is at least",
                            "always" => "+ Add condition",
                            "appear" => "let",
                            "move" => "move",
                            "set_inventory" => "set",
                            "pickup" => "put",
                            "old_open" => "open",
                            "show" => "reveal",
                            "count" => "increase",
                            "teleport" => "teleport the player to",
                            "signal" => match c.args[0]
                                .name()
                                .and_then(|n| desk.script.code.names.get(n))
                                .map(|n| n.kind.as_str())
                            {
                                Some("trigsound") => "play",
                                Some("energydoor") => "switch",
                                Some("setbgm") => "play",
                                _ => "start",
                            },
                            verb => choices::words(verb),
                        };
                        let at = next(ui.whole(words) + 8.0);
                        if link(
                            ui,
                            at,
                            &format!("{id}.verb"),
                            words,
                            match i {
                                0 => "Choose when this happens",
                                1 => "Choose a condition, or leave it out",
                                _ => "Choose a different step",
                            },
                        ) {
                            self.choices.bind(desk, paper, index, i);
                            self.choices.verbs(ui, at, desk, i);
                        }
                    }
                    Text(words) => {
                        let at = next(ui.whole(words) + 2.0);
                        ui.say_in(at, words, look.ink);
                    }
                    Part::More => {
                        let at = next(23.0);
                        if link(
                            ui,
                            at,
                            &format!("{id}.more"),
                            "+",
                            "Add another enemy to the group",
                        ) {
                            self.choices.bind(desk, paper, index, i);
                            self.choices.field(ui, at, desk, c, c.args.len());
                        }
                    }
                    Arg(j) => {
                        let name = format!("{id}.{j}");
                        let value = &c.args[j];
                        let edit = match value {
                            Value::Words(_) => matches!(
                                c.verb.as_str(),
                                "message" | "count" | "reaches" | "at_least"
                            ),
                            Value::Number(_) => c.verb != "skill",
                            _ => false,
                        };
                        let words = display(c, j);
                        let w = ui.whole(&words) + if edit { 17.0 } else { 8.0 };
                        let at = next(if edit {
                            w.max(if c.verb == "message" { 104.0 } else { 46.0 })
                        } else {
                            w
                        });
                        if edit {
                            if c.verb == "message" {
                                ui.name("rules.last-message", at);
                            }
                            let tip = if c.verb == "message" {
                                "Type the words to show. Press Enter to keep them."
                            } else if matches!(value, Value::Number(_)) {
                                "Type a number and press Enter."
                            } else {
                                "Use the same counter name in both rules."
                            };
                            ui.hint(&name, at, tip, "", Side::Below);
                            if let Some(s) =
                                ui.field(&name, at, &words, &crate::ui::Field::default())
                            {
                                self.choices.bind(desk, paper, index, i);
                                let mut new = c.clone();
                                if matches!(value, Value::Number(_)) {
                                    let Ok(n) = s.trim().replace(',', ".").parse::<f64>() else {
                                        self.choices.explain(desk, "Type a number.");
                                        continue;
                                    };
                                    let (min, max) = if matches!(
                                        c.verb.as_str(),
                                        "take" | "set_inventory" | "carrying"
                                    ) && let Value::Words(kind) = &c.args[0]
                                    {
                                        choices::bounds(&c.verb, kind)
                                    } else {
                                        (
                                            if matches!(c.verb.as_str(), "wait" | "after") {
                                                0.001
                                            } else {
                                                1.0
                                            },
                                            match c.verb.as_str() {
                                                "players" => 8.0,
                                                "appear" => 12.0,
                                                _ => 1000000.0,
                                            },
                                        )
                                    };
                                    if !n.is_finite()
                                        || n < min
                                        || n > max
                                        || n.fract() != 0.0
                                            && !matches!(c.verb.as_str(), "wait" | "after")
                                    {
                                        self.choices.explain(
                                            desk,
                                            &format!("Choose a number from {min} to {max}."),
                                        );
                                        continue;
                                    }
                                    new.args[j] = Value::Number(n);
                                } else {
                                    if s.trim().is_empty() || s.len() > 128 {
                                        self.choices
                                            .explain(desk, "Type between 1 and 128 letters.");
                                        continue;
                                    }
                                    new.args[j] = Value::Words(s);
                                }
                                *change = Some(Change::Set(i, new));
                            }
                        } else {
                            let tip = if value.name().is_some() {
                                "Pick a thing here or click it in a view"
                            } else {
                                "Click to choose"
                            };
                            if link(ui, at, &name, &words, tip) {
                                self.choices.bind(desk, paper, index, i);
                                self.choices.field(ui, at, desk, c, j);
                                if let Some(name) = value.name() {
                                    super::show(desk, name);
                                }
                            }
                        }
                    }
                }
            }
            if let Some(words) = self.choices.warning(desk, paper, index, i) {
                warning(ui, list, words);
            } else if let Some(issue) = choices::issue(desk, c) {
                warning(ui, list, &issue);
            }
        }
        if r.clauses.len() == 2 {
            warning(ui, list, "Nothing happens yet. Add a step.");
        }
        for fault in &paper.faults {
            if r.at.contains(&fault.at.start) && !fault.words.starts_with("This map has no") {
                warning(ui, list, &fault.words);
            }
        }
        if let Some(words) = self.choices.warning(desk, paper, index, r.clauses.len()) {
            warning(ui, list, words);
        }
        let mut add = list.top(24.0);
        add.left(44.0);
        if link(
            ui,
            add.left(95.0),
            &format!("{key}.add"),
            "+ Add step",
            "Choose what happens next",
        ) {
            self.choices.bind(desk, paper, index, r.clauses.len());
            self.choices.verbs(ui, add, desk, r.clauses.len());
        }
    }
}

enum Part {
    Verb,
    Arg(usize),
    Text(&'static str),
    More,
}

struct RowEdit<'a> {
    paper: &'a state::Paper,
    index: usize,
    r: &'a Rule,
}

impl RowEdit<'_> {
    fn header(
        &self,
        ui: &mut Ui,
        desk: &mut Desk,
        list: &mut Area,
        count: usize,
        change: &mut Option<Change>,
    ) -> usize {
        let i = self.index;
        let key = format!("rule.{i}");
        let r = self.r;
        let mut head = list.top(22.0);
        ui.bold_in(head.left(32.0), &format!("{count}."), ui.look().ink);
        if button(
            ui,
            &mut head,
            &format!("{key}.on"),
            if r.enabled { "On" } else { "Off" },
            "Switch this rule on or off",
        ) {
            *change = Some(Change::Toggle);
        }
        if desk.play.can_try(&desk.doc)
            && button(
                ui,
                &mut head,
                &format!("{key}.try"),
                "Try it",
                "Run these steps once in the game, without waiting for the event or checking the condition",
            )
            && let Some(map) = desk.doc.map_row()
        {
            match rules::trial(r, &map.id) {
                Ok(source) => desk.play.trial = Some(source),
                Err(why) => desk.fails(&why),
            }
        }
        if button(
            ui,
            &mut head,
            &format!("{key}.copy"),
            "Copy",
            "Put a copy after this rule",
        ) {
            *change = Some(Change::Copy);
        }
        if button(
            ui,
            &mut head,
            &format!("{key}.delete"),
            "Delete",
            "Remove this rule. Undo puts it back",
        ) {
            *change = Some(Change::Delete);
        }
        if button(
            ui,
            &mut head,
            &format!("{key}.code"),
            "Code",
            "Go to this rule in Script",
        ) {
            super::open(
                desk,
                &self.paper.file,
                self.paper.sheet.line(r.at.start) + 1,
            );
        }
        let mut target = i;
        for (suffix, label, tip, next) in [
            (
                "up",
                "Up",
                "Move this rule before the one above",
                i.checked_sub(1),
            ),
            (
                "down",
                "Down",
                "Move this rule after the one below",
                Some(i + 1),
            ),
        ] {
            let Some(k) = next else { continue };
            let Some(Entry::Sentence(other)) = self.paper.rules.get(k) else {
                continue;
            };
            if head.w < ui.whole(label) + 20.0 {
                head = list.top(22.0);
            }
            if button(ui, &mut head, &format!("{key}.{suffix}"), label, tip) {
                *change = Some(Change::Swap(other.at.clone()));
                target = k;
            }
        }

        target
    }
}

fn warning(ui: &mut Ui, list: &mut Area, words: &str) {
    let look = ui.look();
    for s in ui.wrap(words, list.w - 12.0) {
        let row = list.top(18.0);
        ui.say([row.x + 6.0, row.y], &s, look.fault);
    }
}

fn unit(value: &Value, one: &'static str, many: &'static str) -> &'static str {
    if *value == Value::Number(1.0) {
        one
    } else {
        many
    }
}

fn display(c: &Clause, j: usize) -> String {
    match &c.args[j] {
        Value::Name(n) | Value::At(n) => n.clone(),
        Value::Words(n) if c.verb == "appear" && c.args[1] != Value::Number(1.0) => {
            format!("{}s", crate::plan::kinds::kind_words("actors", n))
        }
        Value::Words(n)
            if matches!(c.verb.as_str(), "take" | "set_inventory" | "carrying")
                && matches!(n.as_str(), "everything" | "health" | "armour") =>
        {
            n.clone()
        }
        Value::Words(n)
            if matches!(
                c.verb.as_str(),
                "give" | "key" | "appear" | "pickup" | "take" | "set_inventory" | "carrying"
            ) =>
        {
            crate::plan::kinds::kind_words("actors", n)
        }
        Value::Number(n) if c.verb == "skill" => crate::plan::kinds::LEVELS
            .iter()
            .find(|(_, bit)| bit.trailing_zeros() as f64 == *n)
            .map_or("Choose difficulty", |v| v.0)
            .into(),
        Value::Point([x, y, z]) => format!("({x}, {y}, {z})"),
        Value::Words(s) => s.clone(),
        Value::Number(n) => n.to_string(),
    }
}

pub fn jump(desk: &mut Desk, file: &str, line: usize) -> bool {
    if state::map_file(&desk.doc).as_deref() != Some(file) {
        return false;
    }
    let Some(paper) = desk.script.code.paper(file) else {
        return false;
    };
    let at = paper.rules.iter().position(|e| match e {
        Entry::Sentence(r) => {
            (paper.sheet.line(r.at.start) + 1..=paper.sheet.line(r.at.end) + 1).contains(&line)
        }
        _ => false,
    });
    if let Some(i) = at {
        open(desk);
        desk.script.rule_at = Some(i);
        return true;
    }
    false
}

pub fn properties(
    sheet: &mut crate::ui::Sheet,
    room: Area,
    desk: &mut Desk,
    place: crate::plan::Place,
) {
    let Some(named) = desk.script.code.names.at(&place) else {
        return;
    };
    let Some(what) = choices::event(named) else {
        return;
    };
    let name = named.name.clone();
    let words = match what {
        "entered" => "When the player enters this",
        "used" => "When this is used",
        "dies" => "When this dies",
        "taken" => "When this is picked up",
        "moves" => "When this opens",
        _ => "When the player comes near",
    };
    let mut at = area(room.x + 5.0, sheet.y, room.w - 10.0, 22.0);
    if link(
        sheet.ui,
        at,
        "values.rule",
        words,
        "Make a rule for this thing",
    ) {
        let mut args = vec![Value::Name(name.clone())];
        if what == "near" {
            args.push(Value::Number(300.0));
        }
        desk.script.new_rule = Some(Clause::new(what, args));
        open(desk);
        sheet.ui.again();
    }
    sheet.y += at.h;
    let Some(file) = state::map_file(&desk.doc) else {
        return;
    };
    let Some(paper) = desk.script.code.paper(&file) else {
        return;
    };
    let mut count = 0;
    let mut to = None;
    for (i, entry) in paper.rules.iter().enumerate() {
        if let Entry::Sentence(rule) = entry {
            count += 1;
            if rule.names().any(|n| n == name) {
                at.y = sheet.y;
                let event = &rule.clauses[0];
                let verb = choices::words(&event.verb);
                let title = match event.verb.as_str() {
                    "dies" | "moves" | "returns" => format!("{} {verb}", display(event, 0)),
                    "entered" | "used" | "taken" | "near" => {
                        format!("{verb} {}", display(event, 0))
                    }
                    "after" => format!(
                        "after {} {}",
                        display(event, 0),
                        unit(&event.args[0], "second", "seconds")
                    ),
                    "reaches" => format!("{} reaches {}", display(event, 0), display(event, 1)),
                    "all_dead" => "all enemies in the group die".into(),
                    _ => verb.to_string(),
                };
                let label = format!("Rule {count} · {title}");
                if link(
                    sheet.ui,
                    at,
                    &format!("values.rule.{i}"),
                    &label,
                    "Show this rule",
                ) {
                    to = Some(i);
                }
                sheet.y += at.h;
            }
        }
    }
    if let Some(i) = to {
        open(desk);
        desk.script.rule_at = Some(i);
        sheet.ui.again();
    }
}

pub fn marks(
    ui: &mut Ui,
    desk: &Desk,
    paper: &state::Paper,
    room: Area,
    project: impl Fn([f64; 3]) -> Option<[f32; 2]>,
) {
    let mut named = std::collections::BTreeMap::<&str, Vec<usize>>::new();
    let mut count = 0;
    for entry in paper.rules.iter() {
        if let Entry::Sentence(r) = entry {
            count += 1;
            for n in r.names() {
                let group = named.entry(n).or_default();
                if group.last() != Some(&count) {
                    group.push(count);
                }
            }
        }
    }
    for (name, ids) in named.iter().take(100) {
        let Some(n) = desk.script.code.names.get(name) else {
            continue;
        };
        let Some([x, y]) = project(n.at).filter(|p| room.has(*p)) else {
            continue;
        };
        let tint = if desk.doc.is_chosen(&n.place) {
            crate::look::view::CHOSEN
        } else {
            crate::look::view::LINK
        };
        let list = ids
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        let label = if ids.len() == 1 {
            format!("Rule {list}")
        } else {
            format!("Rules {list}")
        };
        let label = format!("{name}   {label}");
        let w = ui.whole(&label) + 6.0;
        let tag = [y + 10.0, y - 25.0, y + 27.0]
            .into_iter()
            .map(|top| area(x + 7.0, top, w, 15.0).kept_in(&room))
            .find(|a| crate::view::names::is_free(a, &ui.tags));
        if let Some(tag) = tag {
            ui.tag(tag.middle(), &label, tint);
        }
    }
}
