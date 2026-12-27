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
    spots: HashMap<Place, [f64; 3]>,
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
    let spots = bodies.filter_map(|b| Some((desk.now(b.place)?, b.middle())));
    desk.column.links.spots = spots.collect();
    desk.column.links.made = Some(made);
}

fn drawn(desk: &Desk, to_view: impl Fn([f64; 3]) -> Option<[f32; 2]>) -> Vec<Shown> {
    let known = &desk.column.links;
    let every = desk.shown.links || desk.tool == Tool::Connect;
    let lag = desk.live.lag(&desk.doc);
    let spot = |place: &Place| {
        let at = *known.spots.get(place)?;
        let by = if desk.doc.is_chosen(place) {
            lag
        } else {
            [0.0; 3]
        };
        to_view([0, 1, 2].map(|i| at[i] + by[i]))
    };
    let mut out = vec![];
    for line in &known.all {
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
            let tag = crate::paint::area(at[0] - wide / 2.0, at[1] - 9.0, wide, 18.0);
            area.has(*at) && is_free(&tag, &ui.tags)
        };
        let all = [0.5, 0.4, 0.6, 0.3, 0.7].map(spot);
        if let Some(at) = all.into_iter().find(free) {
            count += 1;
            ui.tag(at, &line.words, view::LINK);
        }
    }
    ui.paint.unclip();
}

pub fn flat(ui: &mut Ui, view: &Flat, desk: &Desk) -> Vec<Shown> {
    let all = drawn(desk, |p| Some(view.to_view(p)));
    lines(ui, view.area, &all);
    all
}

pub fn space(ui: &mut Ui, view: &Space, desk: &Desk) {
    let all = drawn(desk, |p| view.to_view(p));
    lines(ui, view.area, &all);
    words(ui, view.area, &all);
}
