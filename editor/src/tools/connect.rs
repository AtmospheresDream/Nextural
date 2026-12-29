use super::{Hand, Space, select};
use crate::desk::{Desk, Tool};
use crate::keys;
use crate::look::view as colour;
use crate::plan::links::{self, Link};
use crate::plan::{Place, kinds, rows};
use crate::ui::{Touch, Ui};
use crate::view::links::arrow;
use crate::view::{Flat, limits};
use crate::window::Button;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;

#[derive(Default)]
pub struct Connect {
    on: bool,
    from: Vec<Place>,
    to: Option<Place>,
    alternative: bool,
    over: Option<Place>,
    told: Option<Told>,
}

type Told = (usize, Option<Place>, Option<Place>);

fn scripts(folder: &Path, out: &mut Vec<String>, depth: usize) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() && depth > 0 {
            scripts(&path, out, depth - 1);
        } else if path.extension().is_some_and(|e| e == "luau") {
            out.extend(path.to_str().map(str::to_owned));
        }
    }
}

pub fn told(desk: &mut Desk) -> BTreeSet<i64> {
    let Some(folder) = desk.doc.folder().map(Path::to_owned) else {
        return BTreeSet::new();
    };
    let mut files = vec![];
    scripts(&folder.join("scripts"), &mut files, 2);
    let mut out = desk.script.code.sent().clone();
    for file in files {
        let name = Path::new(&file).strip_prefix(&folder).ok();
        let name = name.map(|n| n.to_string_lossy().replace('\\', "/"));
        let text = name.and_then(|n| desk.doc.text(&n).ok().flatten());
        out.extend(text.iter().flat_map(|t| nxmap::told(t)));
    }
    out
}

fn act(
    desk: &mut Desk,
    words: &str,
    f: impl FnOnce(&mut Value, &BTreeSet<i64>) -> Result<(), String>,
) -> bool {
    let told = told(desk);
    let mut next = Value::clone(desk.doc.kept());
    match f(&mut next, &told) {
        Ok(()) => {
            desk.doc.change(words, |plan| *plan = next);
            true
        }
        Err(why) => {
            desk.say(&why);
            false
        }
    }
}

fn names(desk: &Desk, all: &[Place]) -> String {
    match all {
        [one] => desk.title(one),
        all => format!("{} things", all.len()),
    }
}

fn does(verb: &str, count: usize) -> String {
    let (first, rest) = verb.split_at(verb.find(' ').unwrap_or(verb.len()));
    let many = match first {
        "goes" => "go",
        "switches" => "switch",
        _ => first.trim_end_matches('s'),
    };
    let first = if count > 1 { many } else { first };
    format!("{first}{rest}")
}

fn arrival(plan: &Value, from: &[Place], to: Place) -> Option<String> {
    let target = rows::row(plan, &to)?;
    if !links::waiting(target) {
        return None;
    }
    let first = from.first()?;
    let sender = rows::row(plan, first)?;
    let name =
        |p: &Place, r: &Value| kinds::kind_words(p.list, rows::word(r, "kind")).to_lowercase();
    let same = |l: &Link| {
        rows::row(plan, &l.at)
            .is_some_and(|r| r["kind"] == target["kind"] && r["wait"] == target["wait"])
    };
    let count = links::out(plan, first).iter().filter(|l| same(l)).count();
    let enemy = name(&to, target);
    let number = match count {
        0 | 1 => "One".into(),
        2 => "Two".into(),
        3 => "Three".into(),
        4 => "Four".into(),
        n => n.to_string(),
    };
    let plural = if count > 1 { "s" } else { "" };
    let verb = if target["wait"] == "asleep" {
        "wake"
    } else {
        "appear"
    };
    let end = if count > 1 { "" } else { "s" };
    let what = name(first, sender);
    let cause = match links::when(first, sender)? {
        links::When::Used => format!("the player uses the {what}"),
        links::When::Taken => format!("the player takes the {what}"),
        links::When::Enters | links::When::EachTime => "the player enters the box".into(),
        links::When::Dies
            if from.len() > 1
                || links::into(plan, &to)
                    .iter()
                    .any(|l| l.at == *first && l.all.is_some()) =>
        {
            "the last enemy in the group dies".into()
        }
        links::When::Dies => format!("the {what} dies"),
        links::When::Opens => "the door opens".into(),
        links::When::Breaks if first.list == "windows" || sender["kind"] == "glass" => {
            "the glass breaks".into()
        }
        links::When::Breaks => format!("the {what} breaks"),
        links::When::AllDone => "the count reaches zero".into(),
        links::When::TimeUp => "the timer runs out".into(),
        links::When::Goes => return None,
    };
    Some(format!(
        "{number} {enemy}{plural} {verb}{end} here when {cause}."
    ))
}

pub fn join(desk: &mut Desk, from: &[Place], to: Place) -> bool {
    join_as(desk, from, to, false)
}

fn join_as(desk: &mut Desk, from: &[Place], to: Place, alternative: bool) -> bool {
    let kind = |desk: &Desk| {
        let row = desk.doc.row(&to);
        row.map(|r| rows::word(r, "kind").to_owned())
    };
    let was = kind(desk);
    let words = format!("Connect {} to {}", names(desk, from), desk.title(&to));
    if !act(desk, &words, |plan, told| {
        if alternative {
            links::connect_as(plan, from, to, told, true)
        } else {
            links::connect(plan, from, to, told)
        }
    }) {
        return false;
    }
    if let Some(words) = arrival(desk.doc.kept(), from, to) {
        desk.say(&words);
        return true;
    }
    let verb = desk.doc.row(&to).map_or("", |r| links::verb(&to, r));
    let verb = does(&verb.to_lowercase(), from.len());
    let mut said = format!(
        "Connected: {} {verb} {}.",
        names(desk, from),
        desk.title(&to)
    );
    if was != kind(desk) {
        said += " The door is a gate now: it stays shut until then.";
    }
    desk.say(&said);
    true
}

pub fn part(desk: &mut Desk, from: Place, link: Link) -> bool {
    let words = format!(
        "Disconnect {} from {}",
        desk.title(&from),
        desk.title(&link.at)
    );
    act(desk, &words, |plan, told| {
        links::cut(plan, from, link, told)
    })
}

pub fn count(desk: &mut Desk, to: Place, from: &[Place], all: bool) -> bool {
    let words = if all {
        "Wait for all of them"
    } else {
        "Let each one do it"
    };
    act(desk, words, |plan, told| {
        links::count_all(plan, to, from, all, told)
    })
}

fn sends(desk: &Desk, place: &Place) -> bool {
    let row = desk.doc.row(place);
    row.is_some_and(|r| links::when(place, r).is_some())
}

fn hears(desk: &Desk, place: &Place) -> bool {
    let row = desk.doc.row(place);
    row.is_some_and(|r| links::hears(place, r).is_ok() || rows::word(r, "kind") == "zone")
}

impl Connect {
    fn fits(&self, desk: &Desk, place: &Place) -> bool {
        match (self.from.as_slice(), self.to) {
            ([], None) => sends(desk, place) || hears(desk, place),
            ([], Some(to)) => links::fit(desk.doc.plan(), place, &to).is_ok(),
            (from, _) => {
                let ok = |f: &Place| links::fit(desk.doc.plan(), f, place).is_ok();
                from.iter().all(ok)
            }
        }
    }

    fn says(&self, desk: &Desk) -> String {
        let why = |from: &Place, to: &Place| links::can(desk.doc.plan(), from, to).err();
        let over = self.over.map(|p| desk.title(&p));
        match (self.from.as_slice(), self.to, self.over) {
            ([], None, None) => "Click a thing, then what it sets off. Esc ends.".into(),
            ([], None, Some(place)) => {
                let title = over.unwrap_or_default();
                match (sends(desk, &place), hears(desk, &place)) {
                    (true, _) => format!("{title}: click, then click what it sets off"),
                    (_, true) => format!("{title}: click, then click what sets it off"),
                    _ => format!("{title} cannot be connected"),
                }
            }
            ([], Some(to), _) if self.alternative => {
                format!(
                    "Click another caller for {}. Either caller can start the fight.",
                    desk.title(&to)
                )
            }
            ([], Some(to), None) => {
                format!("Now click what sets off {}. Esc drops it.", desk.title(&to))
            }
            ([], Some(to), Some(place)) if place == to => {
                format!("Now click what sets off {}. Esc drops it.", desk.title(&to))
            }
            ([one], _, Some(place)) if *one == place => {
                format!("Now click what {} sets off. Esc drops it.", desk.title(one))
            }
            ([], Some(to), Some(place)) => why(&place, &to).unwrap_or_else(|| {
                format!("{} to {}: click", over.unwrap_or_default(), desk.title(&to))
            }),
            (from, _, None) => {
                format!(
                    "Now click what {} {}. Esc drops it.",
                    names(desk, from),
                    does("sets off", from.len())
                )
            }
            (from, _, Some(place)) => {
                let no = from.iter().find_map(|f| why(f, &place));
                no.unwrap_or_else(|| {
                    let verb = desk.doc.row(&place).map_or("", |r| links::verb(&place, r));
                    let title = over.unwrap_or_default();
                    format!(
                        "{} {} {title}: click",
                        names(desk, from),
                        verb.to_lowercase()
                    )
                })
            }
        }
    }

    fn tells(&mut self, desk: &mut Desk) {
        let now = Some((self.from.len(), self.to, self.over));
        if self.told != now {
            self.told = now;
            let words = self.says(desk);
            desk.say(&words);
        }
    }

    fn clicks(&mut self, ui: &mut Ui, desk: &mut Desk) {
        self.acts(ui, desk);
        self.told = Some((self.from.len(), self.to, self.over));
        ui.again();
    }

    fn acts(&mut self, ui: &mut Ui, desk: &mut Desk) {
        let Some(place) = self.over else {
            return;
        };
        if let Some(to) = self.to {
            if join_as(desk, &[place], to, self.alternative) {
                self.to = None;
                desk.doc.choose(&[place]);
            }
            return;
        }
        if !self.from.is_empty() {
            let from = std::mem::take(&mut self.from);
            if !join(desk, &from, place) || keys::shift(ui.mods) {
                self.from = from;
            }
            return;
        }
        if sends(desk, &place) {
            self.from = vec![place];
        } else if hears(desk, &place) {
            self.alternative = false;
            self.to = Some(place);
        } else {
            return;
        }
        select::choose(desk, place, false);
        let words = self.says(&*desk);
        desk.say(&words);
    }

    fn rubber(&self, ui: &mut Ui, desk: &Desk, to_view: impl Fn([f64; 3]) -> Option<[f32; 2]>) {
        let shape = &desk.live.shape;
        let spot = |p: &Place| shape.body(p).and_then(|b| to_view(b.middle()));
        let ok = self.over.is_none_or(|p| self.fits(desk, &p));
        let tint = if ok { colour::LINK } else { colour::FAULT };
        let end = self.over.and_then(|p| spot(&p)).unwrap_or(ui.mouse);
        for from in &self.from {
            if let Some(from) = spot(from) {
                arrow(ui, from, end, 2.0, tint);
            }
        }
        if let Some(to) = self.to.and_then(|p| spot(&p)) {
            arrow(ui, end, to, 2.0, tint);
        }
    }
}

impl Hand for Connect {
    fn tick(&mut self, ui: &mut Ui, desk: &mut Desk) {
        if !std::mem::replace(&mut self.on, true) && desk.put != desk.doc.picks() {
            let chosen = desk.doc.chosen().iter().copied();
            self.from = chosen.filter(|p| sends(desk, p)).collect();
        }
        if let Some((to, alternative)) = desk.checks.cause.take() {
            self.alternative = alternative;
            self.from.clear();
            self.to = Some(to);
            self.told = None;
        }
        if std::mem::take(&mut desk.tour.drops_pair) {
            (self.from, self.to, self.told) = (vec![], None, None);
        }
        let gone = |p: &Place| desk.doc.row(p).is_none() || !desk.doc.pickable(*p);
        if self.from.iter().any(gone) || self.to.as_ref().is_some_and(gone) {
            (self.from, self.to) = (vec![], None);
        }
        if desk.aims().is_none() && ui.key(keys::ESC).is_some() {
            if self.from.is_empty() && self.to.is_none() {
                desk.tool = Tool::Select;
            }
            (self.from, self.to) = (vec![], None);
            ui.again();
        }
    }

    fn flat(&mut self, ui: &mut Ui, view: &Flat, touch: &Touch, desk: &mut Desk) {
        if touch.over {
            let hits: Vec<Place> = select::hits(ui, view, desk)
                .into_iter()
                .map(|h| h.place)
                .collect();
            let best = hits.iter().find(|p| self.fits(desk, p));
            let first = hits.iter().find(|p| p.list != "rooms");
            self.over = best.or(first).copied();
            self.tells(desk);
        }
        if touch.press == Some(Button::Left) {
            self.clicks(ui, desk);
        }
    }

    fn flat_over(&mut self, ui: &mut Ui, view: &Flat, desk: &mut Desk) {
        ui.paint.clip(view.area);
        if let Some(over) = self.over
            && let Some((min, max)) = limits(&desk.live.shape, &[over])
        {
            let tint = if self.fits(desk, &over) {
                colour::LINK
            } else {
                colour::FAULT
            };
            let box_ = view.box_of(min, max).shrink(-4.0);
            ui.paint.ring(box_, 2.0, tint);
        }
        if ui.over(view.area) {
            self.rubber(ui, desk, |p| Some(view.to_view(p)));
        }
        ui.paint.unclip();
    }

    fn space(&mut self, ui: &mut Ui, view: &Space, touch: &Touch, desk: &mut Desk) {
        if touch.over {
            let ray = view.ray(ui.mouse);
            let hit = desk.strikes(view.eye.at, ray);
            let place = hit.and_then(|h| desk.now(h.place));
            self.over = place.filter(|p| p.list != "rooms");
            self.tells(desk);
        }
        if touch.press == Some(Button::Left) {
            self.clicks(ui, desk);
        }
    }

    fn space_over(&mut self, ui: &mut Ui, view: &Space, desk: &mut Desk) {
        ui.paint.clip(view.area);
        if ui.over(view.area) {
            self.rubber(ui, desk, |p| view.to_view(p));
        }
        ui.paint.unclip();
    }

    fn drop(&mut self, desk: &mut Desk) {
        *self = Connect::default();
        desk.say("");
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn two_things_open_and_one_thing_opens() {
        assert_eq!(does("opens", 1), "opens");
        assert_eq!(does("opens", 2), "open");
        assert_eq!(does("counts for", 2), "count for");
        assert_eq!(does("goes to", 3), "go to");
        assert_eq!(does("switches", 2), "switch");
        assert_eq!(does("sets off", 3), "set off");
    }

    #[test]
    fn a_caller_names_the_arrivals() {
        let sources = [
            ("actors", "switch_8", "the player uses the push button"),
            ("actors", "gun_shotgun", "the player takes the shotgun"),
            ("actors", "item_redkey", "the player takes the red key"),
            ("actors", "trigcounter", "the count reaches zero"),
            ("triggers", "trig", "the player enters the box"),
            ("windows", "", "the glass breaks"),
            ("movers", "glass", "the glass breaks"),
            ("doors", "keydoor_red", "the door opens"),
        ];
        for (list, kind, words) in sources {
            let mut plan = json!({"actors":[{"kind":"beast_brute"},{"kind":"beast_brute"}]});
            let from = rows::add(&mut plan, list, json!({"kind":kind})).unwrap();
            for i in 0..2 {
                links::connect(
                    &mut plan,
                    &[from],
                    Place::row("actors", i),
                    &BTreeSet::new(),
                )
                .unwrap();
            }
            let text = arrival(&plan, &[from], Place::row("actors", 1)).unwrap();
            assert_eq!(text, format!("Two brutes appear here when {words}."));
        }
    }
}
