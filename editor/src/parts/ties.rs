use crate::code::state;
use crate::commands::Do;
use crate::desk::{Aimed, Desk, Pane, Want};
use crate::paint::{Area, area};
use crate::plan::links::{self, Link, When};
use crate::plan::{Place, rows};
use crate::tools::connect;
use crate::ui::{Sheet, Side, Ui};
use crate::view;
use serde_json::Value;

const AIM: &str = "values.tie";

#[derive(Clone, Copy, Debug)]
enum Wait {
    Goal(Place, Option<Link>),
    Cause(Place, Option<(Place, Link)>),
}

#[derive(Default)]
pub struct Ties {
    wait: Option<Wait>,
}

#[derive(Clone, Copy, PartialEq)]
enum Act {
    Go,
    Pick,
    Cut,
}

fn way(plan: &Value, place: &Place) -> Option<When> {
    links::when(place, rows::row(plan, place)?)
}

fn is_counter(row: &Value) -> bool {
    rows::word(row, "kind").ends_with("counter")
}

fn cause(when: Option<When>, verb: &str) -> &'static str {
    match when {
        Some(When::Dies) => "Death of",
        Some(When::Used) => "Use of",
        Some(When::Taken) => "Taking",
        Some(When::Enters | When::EachTime) => "Entering",
        Some(When::Breaks) => "Breaking",
        Some(When::Opens) => "Opening",
        Some(When::TimeUp) => "End of",
        Some(When::AllDone) if verb == "Opens" => "Opened by",
        Some(When::AllDone) if verb == "Unlocks" => "Unlocked by",
        Some(When::AllDone) => "When",
        _ => "From",
    }
}

fn tie(
    sheet: &mut Sheet,
    room: Area,
    key: &str,
    label: &str,
    words: &str,
    bad: bool,
    cuts: bool,
) -> Option<Act> {
    let look = sheet.ui.look();
    let line = sheet.row(label, 1, false);
    let over = sheet.ui.over(area(room.x, line.y, room.w, line.h));
    let icon = |i: f32| area(line.x + line.w - 21.0 * i - 1.0, line.y, 20.0, 19.0);
    let left = if over && cuts { 2.0 } else { 1.0 };
    let text = area(line.x, line.y, line.w - 21.0 * left - 1.0, line.h);
    let mut act = None;
    if cuts {
        let touch = sheet.ui.touch(key, text);
        if touch.over {
            sheet.ui.paint.fill(text, look.changed);
        }
        if touch.click {
            act = Some(Act::Go);
        }
        sheet
            .ui
            .hint(key, text, "Goes to this thing", "", Side::Below);
    }
    let tint = if bad {
        look.fault
    } else if cuts {
        look.ink
    } else {
        look.dim
    };
    let at = area(text.x + 4.0, text.y + 1.0, text.w - 5.0, 16.0);
    sheet.ui.say_in(at, words, tint);
    let pick = format!("{key}.pick");
    if sheet.ui.icon_button(&pick, icon(1.0), "ptr", false, true) {
        act = Some(Act::Pick);
    }
    let hint = if cuts {
        "Pick another one in a view"
    } else {
        "Pick one in a view"
    };
    sheet.ui.hint(&pick, icon(1.0), hint, "", Side::Below);
    if cuts && over {
        let cut = format!("{key}.cut");
        if sheet.ui.icon_button(&cut, icon(2.0), "x", false, true) {
            act = Some(Act::Cut);
        }
        let words = "Take the connection away";
        sheet.ui.hint(&cut, icon(2.0), words, "", Side::Below);
    }
    act
}

impl Ties {
    fn aims(&mut self, desk: &mut Desk, wait: Wait) {
        self.wait = Some(wait);
        desk.aim_at(AIM, Want::Thing);
    }

    pub fn tick(&mut self, desk: &mut Desk) {
        let Some(Aimed::Thing(hit)) = desk.aimed(AIM) else {
            return;
        };
        let was = desk.doc.chosen().to_vec();
        match self.wait.take() {
            Some(Wait::Goal(from, old)) => {
                if connect::join(desk, &[from], hit)
                    && let Some(old) = old.filter(|o| o.at != hit)
                {
                    again(desk, from, old);
                }
            }
            Some(Wait::Cause(to, old)) => {
                if connect::join(desk, &[hit], to)
                    && let Some((from, link)) = old.filter(|o| o.0 != hit)
                {
                    again(desk, from, link);
                }
            }
            None => {}
        }
        desk.doc.choose(&was);
    }

    fn group(sheet: &mut Sheet, plan: &Value, key: &str, link: Link, me: Place, desk: &mut Desk) {
        let look = sheet.ui.look();
        let dies = |p: &Place| way(plan, p) == Some(When::Dies);
        let mates: Vec<Place> = links::into(plan, &link.at)
            .into_iter()
            .filter(|l| l.all == link.all && dies(&l.at) == dies(&me))
            .map(|l| l.at)
            .collect();
        let counts = rows::row(plan, &link.at).is_some_and(is_counter);
        if mates.len() < 2 || way(plan, &me) == Some(When::Goes) || counts {
            return;
        }
        let items = if dies(&me) {
            [
                format!("all {} are dead", mates.len()),
                "each one dies".into(),
            ]
        } else {
            [
                format!("all {} are done", mates.len()),
                "each one alone".into(),
            ]
        };
        let items = items.each_ref().map(String::as_str);
        let now = usize::from(link.all.is_none());
        let label = format!("{key}.when");
        let shown = sheet.radios_as("when", &label, &items, now, false);
        if let Some(pick) = shown {
            connect::count(desk, link.at, &mates, pick == 0);
        }
        let titles: Vec<String> = mates
            .iter()
            .filter(|p| **p != me)
            .map(|p| desk.title(p))
            .collect();
        let lines: Vec<_> = titles.iter().map(|t| (t.as_str(), look.dim)).collect();
        sheet.says("with", &lines, "", "", false);
    }

    pub fn show(&mut self, ui: &mut Ui, room: Area, y: &mut f32, place: Place, desk: &mut Desk) {
        let plan = desk.doc.plan().clone();
        let Some(row) = rows::row(&plan, &place) else {
            return;
        };
        let mut sheet = Sheet::new(ui, "values", area(room.x, *y, room.w, room.h));
        let script = desk.pane == Some(Pane::Script);
        if script {
            Self::script(&mut sheet, room, place, desk);
        }
        if let Some(when) = links::when(&place, row) {
            let all = links::out(&plan, &place);
            let more = !(when == When::Goes && !all.is_empty());
            if sheet.section(when.title(), more && !all.is_empty()) {
                self.aims(desk, Wait::Goal(place, None));
            }
            if all.is_empty() {
                let bad = when == When::Goes;
                let words = if bad { "nowhere yet" } else { "nothing" };
                let label = if bad { "Goes to" } else { "Sets off" };
                let act = tie(&mut sheet, room, "values.sets", label, words, bad, false);
                if act == Some(Act::Pick) {
                    self.aims(desk, Wait::Goal(place, None));
                }
            }
            for (i, link) in all.iter().enumerate() {
                let verb = rows::row(&plan, &link.at).map_or("", |r| links::verb(&link.at, r));
                let title = desk.title(&link.at);
                let key = format!("values.sets.{i}");
                match tie(&mut sheet, room, &key, verb, &title, false, true) {
                    Some(Act::Go) => goes(desk, link.at),
                    Some(Act::Pick) => self.aims(desk, Wait::Goal(place, Some(*link))),
                    Some(Act::Cut) => {
                        connect::part(desk, place, *link);
                    }
                    None => {}
                }
                Self::group(&mut sheet, &plan, &key, *link, place, desk);
            }
        }
        if links::hears(&place, row).is_ok() || rows::word(row, "kind") == "zone" {
            let all = links::into(&plan, &place);
            let verb = links::verb(&place, row);
            let locks = verb == "Unlocks";
            let [title, label, words] = if locks {
                ["Unlocked by", "Locked", "no"]
            } else {
                ["Set off by", "Waits for", "nothing"]
            };
            if sheet.section(title, !all.is_empty()) {
                self.aims(desk, Wait::Cause(place, None));
            }
            if all.is_empty() {
                let told = links::is_told(row, desk.script.code.sent());
                let bad = links::waits(row) && !told && !links::is_for_show(&plan, &place);
                let words = if told { "a script" } else { words };
                let act = tie(&mut sheet, room, "values.by", label, words, bad, false);
                if act == Some(Act::Pick) {
                    self.aims(desk, Wait::Cause(place, None));
                }
            }
            if place.list == "doors"
                && all.iter().any(|link| {
                    let source = link.all.unwrap_or(link.at);
                    rows::row(&plan, &source)
                        .is_some_and(|r| rows::word(r, "kind") == "toastcounter")
                })
            {
                let tint = sheet.ui.look().dim;
                let line = sheet.row("Message", 1, false);
                sheet
                    .ui
                    .say([line.x + 4.0, line.y + 1.0], "Sector secure!", tint);
            }
            let mut told: Vec<Option<Place>> = vec![];
            for (i, link) in all.iter().enumerate() {
                let label = cause(way(&plan, &link.at), verb);
                let title = desk.title(&link.at);
                let key = format!("values.by.{i}");
                let to_me = Link {
                    at: place,
                    all: link.all,
                };
                match tie(&mut sheet, room, &key, label, &title, false, true) {
                    Some(Act::Go) => goes(desk, link.at),
                    Some(Act::Pick) => {
                        self.aims(desk, Wait::Cause(place, Some((link.at, to_me))));
                    }
                    Some(Act::Cut) => {
                        connect::part(desk, link.at, to_me);
                    }
                    None => {}
                }
                let last = all[i + 1..].iter().all(|l| l.all != link.all);
                if last && !told.contains(&link.all) && !is_counter(row) {
                    told.push(link.all);
                    let mates: Vec<Place> = all
                        .iter()
                        .filter(|l| l.all == link.all)
                        .map(|l| l.at)
                        .collect();
                    let dies = |p: &Place| way(&plan, p) == Some(When::Dies);
                    let same = mates.iter().all(|p| dies(p) == dies(&mates[0]));
                    if mates.len() > 1 && same && way(&plan, &mates[0]) != Some(When::Goes) {
                        let items = if dies(&mates[0]) {
                            ["all are dead", "each one dies"]
                        } else {
                            ["all are done", "each one alone"]
                        };
                        let now = usize::from(link.all.is_none());
                        let label = format!("{key}.when");
                        if let Some(pick) = sheet.radios_as("when", &label, &items, now, false) {
                            connect::count(desk, place, &mates, pick == 0);
                        }
                    }
                }
            }
        }
        if !script {
            Self::script(&mut sheet, room, place, desk);
        }
        *y = sheet.ends();
    }

    fn script(sheet: &mut Sheet, room: Area, place: Place, desk: &mut Desk) {
        let said = state::about(desk, &place);
        if !said.is_empty() {
            sheet.section("In the script", false);
        }
        if sheet.is_shut() {
            return;
        }
        let ui = &mut sheet.ui;
        for (i, words) in said.iter().enumerate() {
            let rows = ui.wrap(words, room.w - 18.0);
            let line = area(room.x, sheet.y, room.w, rows.len() as f32 * 16.0 + 4.0);
            let look = ui.look();
            let touch = ui.touch(&format!("values.script.{i}"), line);
            if touch.over {
                ui.paint.fill(line, look.changed);
            }
            for (n, row) in rows.iter().enumerate() {
                let y = line.y + 2.0 + n as f32 * 16.0;
                ui.say([line.x + 8.0, y], row, look.ink);
            }
            if touch.click {
                desk.order(Do::OpenScript);
            }
            sheet.y += line.h;
        }
    }
}

fn again(desk: &mut Desk, from: Place, old: Link) {
    let now = links::out(desk.doc.plan(), &from);
    if let Some(link) = now.into_iter().find(|l| l.at == old.at) {
        connect::part(desk, from, link);
    }
}

fn goes(desk: &mut Desk, place: Place) {
    desk.doc.choose(&[place]);
    view::go(desk, &[place]);
}
