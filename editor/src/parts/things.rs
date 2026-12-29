use super::Part;
use super::column::{GROUPS, shown_name};
use crate::commands::Do;
use crate::desk::Desk;
use crate::look::Tint;
use crate::paint::{Area, area};
use crate::plan::{Class, Place};
use crate::ui::{Side, Style, Ui};
use crate::view;

const EDGE: f32 = 16.0;
const TOP: f32 = 40.0;
const ROW: f32 = 24.0;
const SHUT: &str = "no way in yet";

struct One {
    place: Place,
    words: String,
    room: String,
}

#[derive(Default)]
pub struct Things {
    made: (u64, u64),
    counts: [usize; GROUPS.len()],
    all: Vec<One>,
    of: Option<usize>,
    chosen: Option<Place>,
}

fn on(desk: &mut Desk, class: Class) -> &mut bool {
    let shown = &mut desk.shown;
    match class {
        Class::Room => &mut shown.rooms,
        Class::Block => &mut shown.blocks,
        Class::Door => &mut shown.doors,
        Class::Enemy => &mut shown.enemies,
        Class::Item => &mut shown.items,
        Class::Trigger => &mut shown.triggers,
        Class::Light => &mut shown.lights,
    }
}

pub fn square(ui: &mut Ui, at: [f32; 2], tint: Tint, on: bool) {
    let box_ = area(at[0], at[1], 10.0, 10.0);
    if on {
        ui.paint.fill(box_, tint);
    } else {
        ui.paint.ring(box_, 2.0, tint);
    }
}

pub fn room_of(desk: &Desk, place: &Place) -> Option<String> {
    let shape = &desk.live.shape;
    let body = shape.body(place)?;
    let room = view::room_at(shape, body.middle())?;
    (room.place != *place).then(|| desk.title(&room.place))
}

impl Things {
    fn reads(&mut self, desk: &Desk) {
        let made = (desk.doc.version(), desk.live.shape.version);
        let open = desk.column.open;
        if self.made == made && self.of == open {
            return;
        }
        (self.made, self.of) = (made, open);
        let bodies = &desk.live.shape.bodies;
        let ends = |p: &Place| matches!(p.list, "start" | "exit");
        let of = |class| move |b: &&crate::live::Body| b.class == class && !ends(&b.place);
        self.counts = GROUPS.map(|g| bodies.iter().filter(of(g.1)).count());
        let shut = view::plan::shut(desk);
        self.all.clear();
        let Some(class) = open.map(|i| GROUPS[i].1) else {
            return;
        };
        for body in bodies.iter().filter(of(class)) {
            let room = if shut.contains(&body.place) {
                SHUT.into()
            } else if class == Class::Room {
                String::new()
            } else {
                room_of(desk, &body.place).unwrap_or_default()
            };
            if let Some(place) = desk.now(body.place) {
                self.all.push(One {
                    place,
                    words: desk.title(&place),
                    room,
                });
            }
        }
    }

    pub fn high(&mut self, desk: &Desk) -> f32 {
        self.reads(desk);
        TOP + (GROUPS.len() + self.all.len()) as f32 * ROW + 20.0
    }

    fn members(&self, ui: &mut Ui, room: Area, y: &mut f32, desk: &mut Desk) {
        let look = ui.look();
        for one in &self.all {
            let row = area(room.x + 1.0, *y, room.w - 1.0, ROW);
            *y += ROW;
            if ui.paint.clipped().is_some_and(|c| c.cross(&row).h <= 0.0) {
                continue;
            }
            let on = desk.doc.is_chosen(&one.place);
            let name = format!("things.{}", crate::ui::slug(&one.words));
            let touch = ui.touch(&name, row);
            if touch.over || on {
                ui.paint.fill(row, look.changed);
            }
            let end = room.x + room.w - EDGE;
            let far = ui.fit(&one.room, room.w * 0.45);
            let from = ui.put_end(Style::Text, [end, row.y + 2.0], &far, look.dim);
            let style = if on { Style::Bold } else { Style::Text };
            let at = [room.x + EDGE + 22.0, row.y + 2.0];
            let words = ui.fit_in(style, &one.words, from - 8.0 - at[0]);
            ui.put(style, at, &words, look.ink);
            if touch.click {
                desk.doc.choose(&[one.place]);
                desk.column.tab = 0;
                if touch.twice {
                    view::go(desk, &[one.place]);
                }
                ui.again();
            }
        }
    }

    fn follows(&mut self, ui: &mut Ui, page: f32, desk: &Desk) {
        let chosen = desk.doc.chosen().first().copied();
        if self.chosen == chosen {
            return;
        }
        self.chosen = chosen;
        let at = self.all.iter().position(|o| Some(o.place) == chosen);
        if let (Some(at), Some(open)) = (at, self.of) {
            let from = (open + 1 + at) as f32 * ROW;
            ui.reveal("things", from, ROW, page);
            ui.again();
        }
    }
}

impl Part for Things {
    fn show(&mut self, ui: &mut Ui, area_: Area, _: usize, desk: &mut Desk) {
        let look = ui.look();
        self.reads(desk);
        let mut rest = area_;
        let top = rest.top(TOP);
        let left = top.x + EDGE;
        let end = top.x + top.w - EDGE;
        ui.put(Style::Head, [left, top.y + 7.0], "In this map", look.ink);
        let find = [end - ui.whole("Find"), top.y + 10.0];
        if ui.link("things.find", find, "Find", desk.facts.map) {
            desk.order(Do::Find);
        }
        let show = [find[0] - 14.0 - ui.whole("Show"), find[1]];
        if ui.link("sight.show", show, "Show", true) {
            ui.open_panel("sight.shown", area(show[0], show[1], 40.0, 20.0));
        }
        let foot = rest.bottom(12.0);
        ui.paint.across(foot.x, foot.y, foot.w, look.line);
        rest.bottom(8.0);
        self.follows(ui, rest.h, desk);
        let whole = (GROUPS.len() + self.all.len()) as f32 * ROW;
        ui.scroll("things", rest, whole, |ui, _, off| {
            let mut y = rest.y - off;
            for (i, (words, class, tint)) in GROUPS.into_iter().enumerate() {
                let row = area(rest.x, y, rest.w, ROW);
                y += ROW;
                let shows = *on(desk, class);
                let sign = area(left - 8.0, row.y, 26.0, ROW);
                if ui.press(&shown_name(words), sign, true) {
                    *on(desk, class) = !shows;
                }
                let says = if shows { "Hide them" } else { "Show them" };
                ui.hint(&shown_name(words), sign, says, "", Side::Below);
                square(ui, [left + 1.0, row.y + 7.0], tint, shows);
                let mut wide = row;
                wide.left(sign.x + sign.w - row.x);
                if ui.press(&format!("things.{i}"), wide, true) {
                    let open = &mut desk.column.open;
                    *open = if *open == Some(i) { None } else { Some(i) };
                    ui.again();
                }
                let ink = if shows { look.ink } else { look.dim };
                ui.put(Style::Text, [left + 22.0, row.y + 2.0], words, ink);
                let far = if shows {
                    self.counts[i].to_string()
                } else {
                    "hidden".into()
                };
                ui.put_end(Style::Text, [end, row.y + 2.0], &far, look.dim);
                if self.of == Some(i) {
                    self.members(ui, rest, &mut y, desk);
                }
            }
        });
    }
}
