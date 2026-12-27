use super::{Part, sample};
use crate::desk::{Desk, Pane, Tool};
use crate::files::Files;
use crate::paint::{Area, area};
use crate::plan::Place;
use crate::plan::kinds::KINDS;
use crate::plan::mend::{self, Mend};
use crate::tools::{connect, thing};
use crate::ui::{List, Side, Ui};
use crate::view;
use nxmap::{Problem, Weight};
use std::cell::Cell;

#[derive(Default)]
pub struct Shared {
    pub about: String,
    pub at: Option<Place>,
    pub silent: usize,
}

struct Row {
    bad: bool,
    room: String,
    title: String,
    words: String,
    mend: Option<Mend>,
    goal: Goal,
}

#[derive(Clone)]
enum Goal {
    Fault(usize),
    Script(String, usize),
    Thing(Place),
}

#[derive(Default)]
pub struct Checks {
    rows: Vec<Row>,
    made: (u64, usize),
    scripts: Vec<(String, usize, String, bool)>,
    row: usize,
}

fn room_of(desk: &Desk, problem: &Problem) -> String {
    let own = || Some(desk.live.shape.body(&problem.place?)?.middle());
    let at = problem.at.map(|p| p.map(f64::from)).or_else(own);
    at.map_or(String::new(), |at| room_name(desk, at))
}

pub fn room_name(desk: &Desk, at: [f64; 3]) -> String {
    let room = view::room_at(&desk.live.shape, at);
    room.map(|b| desk.title(&b.place)).unwrap_or_default()
}

fn fault(desk: &Desk, at: usize) -> Option<Problem> {
    let mut problem = desk.live.faults.get(at)?.clone();
    if let Some(place) = problem.place.filter(|p| *p != Place::PLAN) {
        let whole = Place {
            part: None,
            ..place
        };
        let now = desk.doc.now(whole, desk.live.checked())?;
        problem.place = Some(Place {
            part: place.part,
            ..now
        });
    }
    Some(problem)
}

fn row_of(desk: &Desk, at: usize, problem: &Problem) -> Row {
    let place = problem.place.filter(|p| *p != Place::PLAN);
    Row {
        bad: problem.weight == Weight::Error,
        room: room_of(desk, problem),
        title: place.map_or("Map".into(), |p| desk.title(&p)),
        words: mend::words(problem),
        mend: mend::of(desk.doc.kept(), problem),
        goal: Goal::Fault(at),
    }
}

fn mends(desk: &mut Desk, at: usize, mend: Mend) {
    let Some(problem) = fault(desk, at) else {
        return;
    };
    match mend {
        Mend::Repair(what) => {
            let told = connect::told(desk);
            let title = problem.place.map(|p| desk.title(&p));
            let words = format!("Repair {}", title.as_deref().unwrap_or("map"));
            desk.doc
                .change(&words, |plan| mend::repair(plan, &problem, &told));
            desk.say(&format!("Repaired. {what}."));
        }
        Mend::Put(list, kind) => {
            let at = KINDS.iter().position(|k| k.list == list && k.kind == kind);
            if let Some(at) = at {
                desk.tool = Tool::Thing;
                thing::take(desk, at);
            }
        }
        Mend::Connect => {
            go_there(desk, at);
            desk.tool = Tool::Connect;
        }
    }
}

fn in_script((file, line, words, bad): &(String, usize, String, bool)) -> Row {
    let name = file.rsplit('/').next().unwrap_or(file);
    Row {
        bad: *bad,
        room: "Script".into(),
        title: format!("{name}, {line}"),
        words: words.clone(),
        mend: None,
        goal: Goal::Script(file.clone(), *line),
    }
}

fn silent(desk: &Desk, (place, words): (Place, String)) -> Row {
    let body = desk.live.shape.body(&place);
    Row {
        bad: false,
        room: body.map_or(String::new(), |b| room_name(desk, b.middle())),
        title: desk.title(&place),
        words,
        mend: None,
        goal: Goal::Thing(place),
    }
}

fn named(desk: &Desk, goal: &Goal) -> Option<Place> {
    let place = match goal {
        Goal::Fault(at) => fault(desk, *at)?.place?,
        Goal::Thing(place) => desk.doc.now(*place, desk.live.checked())?,
        Goal::Script(..) => return None,
    };
    let whole = Place {
        part: None,
        ..place
    };
    (whole != Place::PLAN && desk.doc.row(&whole).is_some()).then_some(whole)
}

fn goes(desk: &mut Desk, goal: &Goal) {
    match goal {
        Goal::Fault(at) => go_there(desk, *at),
        Goal::Script(file, line) => desk.script.go = Some((file.clone(), *line)),
        Goal::Thing(_) => {
            if let Some(place) = named(desk, goal) {
                desk.doc.choose(&[place]);
                view::go(desk, &[place]);
            }
        }
    }
}

fn go_there(desk: &mut Desk, at: usize) {
    if let Some(place) = named(desk, &Goal::Fault(at)) {
        desk.doc.choose(&[place]);
        if view::go(desk, &[place]) {
            return;
        }
    }
    let spot = fault(desk, at).and_then(|p| p.at);
    if let Some(spot) = spot {
        view::go_to(desk, spot.map(f64::from));
    }
}

impl Part for Checks {
    fn tick(&mut self, _: &mut Ui, desk: &mut Desk, _: &mut Files) {
        if desk.sample {
            return;
        }
        let made = (desk.live.checked(), desk.live.faults.len());
        let ready = made.1 == 0 || desk.live.is_fresh(&desk.doc);
        if ready && (self.made != made || self.scripts != desk.script.faults) {
            self.made = made;
            self.scripts.clone_from(&desk.script.faults);
            let told = connect::told(desk);
            let silent = mend::silent(desk.doc.kept(), &told);
            desk.checks.silent = silent.len();
            let own = desk.live.faults.iter().enumerate();
            let own = own.map(|(i, p)| row_of(desk, i, p));
            let more = silent.into_iter().map(|s| self::silent(desk, s));
            let scripts = self.scripts.iter().map(in_script);
            self.rows = own.chain(more).chain(scripts).collect();
            self.row = self.row.min(self.rows.len().saturating_sub(1));
        }
        desk.checks.about = match (desk.facts.map, desk.live.is_checked(&desk.doc)) {
            (false, _) => String::new(),
            (true, true) => format!("{}, checked", desk.facts.map_title),
            (true, false) => format!("{}, checking", desk.facts.map_title),
        };
        let open = desk.pane == Some(Pane::Problems);
        let row = self.rows.get(self.row).filter(|_| open);
        desk.checks.at = row.and_then(|row| named(desk, &row.goal));
    }

    fn show(&mut self, ui: &mut Ui, area_: Area, _: usize, desk: &mut Desk) {
        let look = ui.look();
        ui.paint.fill(area_, look.field);
        if desk.sample {
            sample::checks(ui, area_, 0, desk);
            return;
        }
        if self.rows.is_empty() {
            let words = if !desk.facts.map {
                "No map is open."
            } else if !desk.live.is_checked(&desk.doc) {
                "Checking"
            } else {
                "Nothing is wrong with this map."
            };
            ui.say([area_.x + 10.0, area_.y + 5.0], words, look.dim);
            return;
        }
        let place = named(desk, &self.rows[self.row].goal);
        let chosen = place.map_or(desk.doc.chosen().is_empty(), |p| desk.doc.is_chosen(&p));
        let list = List {
            high: 25.0,
            count: self.rows.len(),
            chosen: chosen.then_some(self.row),
            lined: true,
        };
        let mut go = None;
        let (rows, here) = (&self.rows, self.row);
        let edges = Cell::new([f32::MAX; 2]);
        let pick = ui.list("checks", area_, &list, |ui, i, line, _| {
            let (row, on) = (&rows[i], i == here);
            let y = line.y + 4.0;
            let icon = if row.bad { "err" } else { "warn" };
            ui.paint.icon(icon, line.x + 10.0, y, 255);
            ui.say_in(area(line.x + 36.0, y, 98.0, 16.0), &row.room, look.ink);
            ui.say_in(area(line.x + 140.0, y, 124.0, 16.0), &row.title, look.ink);
            let more = if row.mend.is_some() { 82.0 } else { 0.0 };
            let wide = line.w - 270.0 - if on { 92.0 + more } else { 6.0 };
            let text = area(line.x + 270.0, y, wide, 16.0);
            ui.say_in(text, &row.words, look.ink);
            if ui.whole(&row.words) > wide {
                ui.hint(
                    &format!("checks.words.{i}"),
                    text,
                    &row.words,
                    "",
                    Side::Below,
                );
            }
            if !on {
                return;
            }
            let button = area(line.x + line.w - 86.0, line.y + 2.0, 76.0, 20.0);
            ui.button("checks.go", button, "Go there", true);
            edges.set([button.x - area_.x; 2]);
            if let Some(mend) = row.mend {
                let button = area(button.x - 82.0, button.y, 76.0, 20.0);
                edges.set([button.x - area_.x, edges.get()[1]]);
                ui.button("checks.mend", button, mend.button(), true);
                ui.hint("checks.mend", button, mend.hint(), "", Side::Below);
            }
        });
        if let Some(pick) = pick {
            let x = pick.x.filter(|_| pick.row == self.row).unwrap_or(-1.0);
            let [first, last] = edges.get();
            let button = x >= last;
            let mend = self.rows[pick.row].mend;
            let second = x >= first && !button;
            self.row = pick.row;
            let place = named(desk, &self.rows[pick.row].goal);
            desk.doc.choose(place.as_slice());
            if let Some(mend) = mend.filter(|_| second) {
                mends(desk, pick.row, mend);
            } else if pick.twice || button {
                go = Some(pick.row);
            }
            ui.again();
        }
        if let Some(at) = go {
            let goal = self.rows[at].goal.clone();
            goes(desk, &goal);
            ui.again();
        }
    }
}
