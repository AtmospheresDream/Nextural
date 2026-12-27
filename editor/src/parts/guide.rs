use crate::commands::Do;
use crate::desk::{Desk, Pane, Tool};
use crate::paint::{Area, area};
use crate::plan::kinds::{Group, KINDS};
use crate::plan::rows;
use crate::tools::thing;
use crate::ui::{Side, Ui};
use serde_json::Value;

struct Step {
    words: &'static str,
    how: &'static str,
    done: fn(&Value) -> bool,
}

fn some(plan: &Value, list: &str) -> bool {
    let rows = plan.get(list).and_then(Value::as_array);
    rows.is_some_and(|r| !r.is_empty())
}

fn foe(plan: &Value) -> bool {
    let rows = plan.get("actors").and_then(Value::as_array);
    let mut rows = rows.into_iter().flatten();
    rows.any(|r| rows::word(r, "kind").starts_with("beast_"))
}

const STEPS: [Step; 6] = [
    Step {
        words: "Draw a room",
        how: "Drag a box in the view Top. Enter keeps it.",
        done: |plan| some(plan, "rooms"),
    },
    Step {
        words: "Say where the player starts",
        how: "Click a place in the room. Drag to turn him.",
        done: |plan| plan.pointer("/start/at").is_some(),
    },
    Step {
        words: "Put in the exit",
        how: "Click close to a wall. The button hangs there.",
        done: |plan| plan.get("exit").is_some_and(Value::is_object),
    },
    Step {
        words: "Add a light",
        how: "Click in the room, where it should shine.",
        done: |plan| some(plan, "lights"),
    },
    Step {
        words: "Put in an enemy",
        how: "Pick one in the list, then click in the room.",
        done: foe,
    },
    Step {
        words: "Play it",
        how: "Starts the map in the game.",
        done: |_| false,
    },
];
const NEEDED: usize = 4;

#[derive(Default)]
pub struct Guide {
    map: Option<String>,
    shown: bool,
    next: usize,
    says: bool,
}

fn next(plan: &Value) -> usize {
    let open = STEPS.iter().position(|s| !(s.done)(plan));
    open.unwrap_or(STEPS.len() - 1)
}

fn in_hand(desk: &Desk, step: usize) -> bool {
    match step {
        0 => desk.tool == Tool::Room,
        1 | 2 => desk.tool == Tool::Thing && thing::kind(desk).list == ["start", "exit"][step - 1],
        3 => desk.tool == Tool::Light,
        _ => false,
    }
}

fn act(desk: &mut Desk, step: usize) {
    let take = |desk: &mut Desk, fits: &dyn Fn(&crate::plan::kinds::Kind) -> bool| {
        desk.tool = Tool::Thing;
        if let Some(at) = KINDS.iter().position(fits) {
            thing::take(desk, at);
        }
    };
    match step {
        0 => desk.tool = Tool::Room,
        1 => take(desk, &|k| k.list == "start"),
        2 => take(desk, &|k| k.list == "exit"),
        3 => desk.tool = Tool::Light,
        4 => {
            take(desk, &|k| k.group == Group::Enemies);
            desk.column.group = 2;
        }
        _ => desk.order(Do::Play),
    }
}

impl Guide {
    pub fn tick(&mut self, ui: &mut Ui, desk: &mut Desk) {
        if std::mem::take(&mut self.says) {
            let step = &STEPS[self.next];
            desk.say(&format!("Next: {}. {}", step.words, step.how));
        }
        let map = desk.doc.map().map(str::to_owned);
        let next = next(desk.doc.kept());
        if self.map != map {
            let plan = desk.doc.kept();
            self.shown = map.is_some() && STEPS[..NEEDED].iter().any(|s| !(s.done)(plan));
            self.map = map;
            desk.play.played = false;
            if self.shown && next == 0 && desk.tool == Tool::Select {
                act(desk, 0);
            }
        } else if self.shown && next > self.next && next <= NEEDED && in_hand(desk, self.next) {
            let group = desk.column.group;
            act(desk, next);
            desk.column.group = group;
            self.says = true;
            ui.again();
        }
        self.next = next;
    }

    pub fn is_shown(&self) -> bool {
        self.shown
    }

    pub fn show(&mut self, ui: &mut Ui, room: Area, y: &mut f32, desk: &mut Desk) {
        let lists = matches!(desk.tool, Tool::Thing | Tool::Texture);
        let short = lists || desk.pane == Some(Pane::Script);
        let look = ui.look();
        let plan = desk.doc.kept().clone();
        let mut done = STEPS.map(|s| (s.done)(&plan));
        done[STEPS.len() - 1] = desk.play.played;
        let next = next(&plan);
        *y += 4.0;
        let head = area(room.x, *y, room.w, 19.0);
        *y += 21.0;
        ui.paint.fill(head, look.ground2);
        ui.say([head.x + 8.0, head.y + 1.0], "A first room", look.ink);
        let close = area(head.x + head.w - 22.0, head.y, 20.0, 19.0);
        if ui.icon_button("guide.close", close, "x", false, true) {
            self.shown = false;
            ui.again();
        }
        ui.hint("guide.close", close, "Hides this guide", "", Side::Below);
        for (i, step) in STEPS.iter().enumerate() {
            if short && i != next {
                continue;
            }
            let line = area(room.x, *y, room.w, 19.0);
            *y += 19.0;
            let touch = ui.touch(&format!("guide.{i}"), line);
            if touch.over {
                ui.paint.fill(line, look.changed);
            }
            let at = [line.x + 9.0, line.y + 3.0];
            if done[i] {
                ui.tick(at, look.dim);
            } else {
                let number = format!("{}", i + 1);
                ui.say([at[0] + 3.0, line.y + 1.0], &number, look.dim);
            }
            let tint = if done[i] { look.dim } else { look.ink };
            if i == next {
                ui.bold([line.x + 27.0, line.y + 1.0], step.words, tint);
            } else {
                ui.say([line.x + 27.0, line.y + 1.0], step.words, tint);
            }
            if touch.click {
                act(desk, i);
                ui.again();
            }
            if i == next {
                for words in ui.wrap(step.how, room.w - 38.0) {
                    ui.say([line.x + 27.0, *y], &words, look.dim);
                    *y += 16.0;
                }
                *y += 3.0;
            }
        }
        *y += 4.0;
    }
}
