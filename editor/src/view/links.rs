use super::Flat;
use super::names::is_free;
use crate::desk::{Desk, Tool};
use crate::look::{Tint, rgb, thin, view};
use crate::paint::Area;
use crate::plan::{Place, links, rows};
use crate::tools::Space;
use crate::ui::Ui;
use std::collections::HashMap;

struct Line {
    from: Place,
    to: Place,
    words: String,
}

#[derive(Default)]
pub struct Links {
    made: Option<(u64, u64, u64)>,
    all: Vec<Line>,
    spots: HashMap<Place, ([f64; 3], crate::plan::Class)>,
}

const NAMES: usize = 40;

pub fn tick(desk: &mut Desk) {
    let made = (
        desk.doc.version(),
        desk.live.shape.version,
        desk.models.version,
    );
    if desk.column.links.made == Some(made) {
        return;
    }
    let plan = desk.doc.plan().clone();
    if !desk.doc.is_sketch() || desk.column.links.made.is_none() {
        let all = links::every(&plan).into_iter().filter_map(|(from, link)| {
            let row = rows::row(&plan, &link.at)?;
            let words = links::verb(&link.at, row).to_lowercase();
            Some(Line {
                from,
                to: link.at,
                words,
            })
        });
        desk.column.links.all = all.collect();
    }
    let bodies = desk.live.shape.bodies.iter();
    let spots = bodies.filter_map(|b| Some((desk.now(b.place)?, (b.middle(), b.class))));
    desk.column.links.spots = spots.collect();
    desk.column.links.made = Some(made);
}

fn positions(
    desk: &Desk,
    to_view: impl Fn([f64; 3]) -> Option<[f32; 2]>,
) -> impl Fn(&Place) -> Option<[f32; 2]> {
    let lag = desk.live.lag(&desk.doc);
    let shown = super::shown(desk);
    move |place: &Place| {
        let &(at, class) = desk.column.links.spots.get(place)?;
        if desk.doc.is_hidden(place) || !shown.has(class) {
            return None;
        }
        let by = if desk.doc.is_chosen(place) {
            lag
        } else {
            [0.0; 3]
        };
        to_view([0, 1, 2].map(|i| at[i] + by[i]))
    }
}

fn drawn(desk: &Desk, spot: &impl Fn(&Place) -> Option<[f32; 2]>) -> Vec<Shown> {
    let every = desk.shown.links || desk.tool == Tool::Connect;
    let mut out = vec![];
    for line in &desk.column.links.all {
        let near = desk.doc.is_chosen(&line.from) || desk.doc.is_chosen(&line.to);
        if !(near || every) {
            continue;
        }
        if let (Some(from), Some(to)) = (spot(&line.from), spot(&line.to)) {
            out.push(Shown {
                from,
                to,
                near,
                words: line.words.clone(),
            });
        }
    }
    out.sort_by_key(|s| s.near);
    out
}

pub struct Shown {
    from: [f32; 2],
    to: [f32; 2],
    near: bool,
    words: String,
}

pub fn arrow(ui: &mut Ui, from: [f32; 2], to: [f32; 2], wide: f32, tint: Tint) {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let long = dx.hypot(dy);
    if long < 2.0 {
        return;
    }
    let (c, s) = (dx / long, dy / long);
    let at = |x: f32, y: f32| [to[0] - x * c - y * s, to[1] - x * s + y * c];
    ui.paint.line(from, at(6.0, 0.0), wide, tint);
    ui.paint.shape(&[to, at(10.0, 5.0), at(10.0, -5.0)], tint);
}

fn lines(ui: &mut Ui, area: Area, all: &[Shown]) {
    ui.paint.clip(area);
    for line in all {
        let (wide, tint) = if line.near {
            (2.0, view::LINK)
        } else {
            (1.0, thin(view::LINK, 170))
        };
        ui.paint
            .line(line.from, line.to, wide + 2.0, thin(rgb(0), 120));
        arrow(ui, line.from, line.to, wide, tint);
    }
    ui.paint.unclip();
}

pub fn words(ui: &mut Ui, area: Area, all: &[Shown]) {
    ui.paint.clip(area);
    let mut count = 0;
    for line in all.iter().rev() {
        let long = (line.to[0] - line.from[0]).hypot(line.to[1] - line.from[1]);
        let wide = ui.whole(&line.words) + 6.0;
        if long <= wide + 24.0 || count >= NAMES {
            continue;
        }
        let spot = |part: f32| [0, 1].map(|i| line.from[i] + (line.to[i] - line.from[i]) * part);
        let free = |at: &[f32; 2]| {
            let tag = crate::paint::area(
                (at[0] - wide / 2.0).round(),
                (at[1] - 8.0).round(),
                wide,
                15.0,
            );
            area.has(*at) && wide <= area.w && is_free(&tag.kept_in(&area), &ui.tags)
        };
        let all = [0.5, 0.4, 0.6, 0.3, 0.7].map(spot);
        if let Some(at) = all.into_iter().find(free) {
            count += 1;
            ui.tag(at, &line.words, view::LINK);
        }
    }
    ui.paint.unclip();
}

fn marks(ui: &mut Ui, area: Area, desk: &Desk, spot: &impl Fn(&Place) -> Option<[f32; 2]>) {
    ui.paint.clip(area);
    for place in desk.column.links.spots.keys() {
        if place.list != "actors" {
            continue;
        }
        let Some(row) = desk.doc.row(place) else {
            continue;
        };
        let node = rows::word(row, "kind").starts_with("jumpnode");
        if !node && !links::waiting(row) {
            continue;
        }
        let Some([x, y]) = spot(place).filter(|p| area.has(*p)) else {
            continue;
        };
        let colour = if node { view::TRIGGER } else { view::LINK };
        ui.tags
            .push(crate::paint::area(x - 11.0, y - 11.0, 22.0, 22.0));
        let mut line = |a: [f32; 2], b: [f32; 2]| {
            let point = |[dx, dy]: [f32; 2]| [x + dx, y + dy];
            ui.paint.line(point(a), point(b), 4.0, thin(rgb(0), 200));
            ui.paint.line(point(a), point(b), 2.0, colour);
        };
        if node {
            line([-7.0, 4.0], [0.0, -4.0]);
            line([0.0, -4.0], [7.0, 4.0]);
        } else if row["wait"] == "asleep" {
            for x in [-3.0, 3.0] {
                line([x, -6.0], [x, 6.0]);
            }
        } else {
            for dx in [-1.0, 1.0] {
                for dy in [-1.0, 1.0] {
                    line([dx * 9.0, 0.0], [0.0, dy * 9.0]);
                }
            }
        }
    }
    ui.paint.unclip();
}

pub fn flat(ui: &mut Ui, view: &Flat, desk: &Desk) -> Vec<Shown> {
    let spot = positions(desk, |p| Some(view.to_view(p)));
    let all = drawn(desk, &spot);
    lines(ui, view.area, &all);
    marks(ui, view.area, desk, &spot);
    all
}

pub fn space(ui: &mut Ui, view: &Space, desk: &Desk) {
    let spot = positions(desk, |p| view.to_view(p));
    let all = drawn(desk, &spot);
    lines(ui, view.area, &all);
    marks(ui, view.area, desk, &spot);
    words(ui, view.area, &all);
}
