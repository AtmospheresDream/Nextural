use super::{Hand, Space, grips, select, space_line};
use crate::desk::{Desk, Kind};
use crate::keys;
use crate::look::{Tint, rgb, thin, view as colour};
use crate::plan::{Place, rows, size};
use crate::ui::{Touch, Ui};
use crate::view::Flat;
use crate::window::{Button, Shape};
use nxmap::Geometry;
use serde_json::{Value, json};

const GONE: Tint = rgb(0xff_3a_2a);
const STAYS: Tint = rgb(0xff_ff_ff);
type Piece = (&'static str, Value);

struct Half {
    limits: size::Limits,
    lines: Vec<[[f64; 3]; 2]>,
}

#[derive(Default)]
pub struct Cut {
    line: Option<([f64; 3], [f64; 3], Kind)>,
    drawing: bool,
    seen: Option<([f64; 3], [f64; 3], u64)>,
    done: Vec<(Place, [Piece; 2])>,
    halves: Option<[Half; 2]>,
    gone: usize,
}

fn half(rows: &[Piece]) -> Option<Half> {
    let mut plan = json!({});
    for (list, row) in rows {
        rows::add(&mut plan, list, row.clone());
    }
    let made: Geometry = nxmap::geometry(&plan);
    let limits = size::around(made.solids.iter().flat_map(|s| [s.min, s.max]))?;
    let mut lines = vec![];
    for solid in &made.solids {
        for ring in &solid.faces {
            for (i, p) in ring.iter().enumerate() {
                let q = ring[(i + 1) % ring.len()];
                if !lines.contains(&[q, *p]) {
                    lines.push([*p, q]);
                }
            }
        }
    }
    Some(Half { limits, lines })
}

impl Cut {
    fn normal(from: [f64; 3], to: [f64; 3], kind: Kind) -> [f64; 3] {
        let (a, b, _) = kind.axes();
        let mut out = [0.0; 3];
        (out[a], out[b]) = (to[b] - from[b], from[a] - to[a]);
        out
    }

    fn tries(&mut self, desk: &mut Desk) {
        let Some((from, to, kind)) = self.line else {
            return;
        };
        let key = (from, to, desk.doc.version());
        if self.seen == Some(key) {
            return;
        }
        self.seen = Some(key);
        self.done.clear();
        self.halves = None;
        let normal = Cut::normal(from, to, kind);
        if normal == [0.0; 3] {
            return;
        }
        let plan = desk.doc.kept().clone();
        let grid = if desk.grid.snap {
            f64::from(desk.grid.size)
        } else {
            1.0
        };
        let mut why = "Choose a block or a ramp first, then draw the line.".to_owned();
        for place in desk.doc.chosen() {
            match nxmap::cut(&plan, *place, from, normal, grid) {
                Ok(two) => self.done.push((*place, two)),
                Err(what) => {
                    let words = what.split_once(": ").map_or(what.as_str(), |w| w.1);
                    why = if place.list == "rooms" {
                        "A room cannot be cut. Draw a second room and join them with a door.".into()
                    } else {
                        format!("{}: {words}", desk.title(place))
                    };
                }
            }
        }
        if self.done.is_empty() {
            desk.say(&why);
            return;
        }
        let part = |i: usize| {
            let own: Vec<Piece> = self.done.iter().map(|d| d.1[i].clone()).collect();
            half(&own)
        };
        self.halves = part(0).zip(part(1)).map(|(a, b)| [a, b]);
        desk.say(if desk.strip.keep_one {
            "Enter cuts and the red part goes. Click a part to keep it. Esc drops the line."
        } else {
            "Enter cuts. Esc drops the line."
        });
    }

    fn cuts(&mut self, desk: &mut Desk) {
        if self.done.is_empty() {
            return;
        }
        let words = if desk.strip.keep_one {
            "Cut off"
        } else {
            "Cut in two"
        };
        let keeps = |i: usize| !desk.strip.keep_one || i != self.gone;
        let mut done = std::mem::take(&mut self.done);
        done.sort_by_key(|d| std::cmp::Reverse(d.0));
        let new: Vec<Piece> = done
            .iter()
            .flat_map(|(_, two)| two.iter().enumerate())
            .filter(|(i, _)| keeps(*i))
            .map(|(_, piece)| piece.clone())
            .collect();
        let old: Vec<Place> = done.iter().map(|d| d.0).collect();
        let made = desk.doc.change(words, |plan| {
            rows::remove_with(plan, &old, desk.script.code.sent());
            let put = |(list, row): Piece| rows::add(plan, list, row);
            new.into_iter().filter_map(put).collect::<Vec<Place>>()
        });
        desk.doc.choose(&made);
        desk.say(&format!("{words}. Undo puts it together again."));
        self.clears();
    }

    fn clears(&mut self) {
        *self = Cut {
            gone: self.gone,
            ..Cut::default()
        };
    }

    fn tint(&self, i: usize, desk: &Desk) -> Tint {
        if desk.strip.keep_one && i == self.gone {
            GONE
        } else {
            STAYS
        }
    }
}

impl Hand for Cut {
    fn tick(&mut self, ui: &mut Ui, desk: &mut Desk) {
        if self.line.is_none() {
            return;
        }
        if ui.key(keys::ESC).is_some() {
            self.clears();
            desk.say("");
            return;
        }
        self.tries(desk);
        if !self.drawing && (ui.key(keys::ENTER).is_some() || ui.key(keys::PAD_ENTER).is_some()) {
            self.cuts(desk);
        }
    }

    fn flat(&mut self, ui: &mut Ui, view: &Flat, touch: &Touch, desk: &mut Desk) {
        ui.cursor = Shape::Cross;
        if touch.held != Some(Button::Left) {
            return;
        }
        let far = (0..2).any(|i| (ui.mouse[i] - touch.from[i]).abs() > 3.0);
        let (a, b, _) = view.kind.axes();
        let snapped = |mut p: [f64; 3]| {
            (p[a], p[b]) = (desk.snapped(p[a]), desk.snapped(p[b]));
            p
        };
        if far {
            self.drawing = true;
            let mut to = snapped(view.to_map(ui.mouse));
            let from = snapped(view.to_map(touch.from));
            if keys::shift(ui.mods) {
                let flat = (to[a] - from[a]).abs() >= (to[b] - from[b]).abs();
                let still = if flat { b } else { a };
                to[still] = from[still];
            }
            let line = Some((from, to, view.kind));
            if self.line != line {
                self.line = line;
                ui.again();
            }
        }
        if touch.drop == Some(Button::Left) {
            self.drawing = false;
            if !far {
                let at = view.to_map(ui.mouse);
                let own = self.line.filter(|l| l.2 == view.kind);
                if let Some((from, _, _)) = own.filter(|_| !self.done.is_empty()) {
                    let (from, to, kind) = self.line.unwrap_or((from, from, view.kind));
                    let normal = Cut::normal(from, to, kind);
                    let side: f64 = [a, b]
                        .iter()
                        .map(|i| (at[*i] - from[*i]) * normal[*i])
                        .sum();
                    self.gone = usize::from(side < 0.0);
                    desk.strip.keep_one = true;
                } else {
                    select::click(ui, view, desk);
                }
            }
            ui.again();
        }
    }

    fn flat_over(&mut self, ui: &mut Ui, view: &Flat, desk: &mut Desk) {
        let Some((from, to, kind)) = self.line else {
            return;
        };
        ui.paint.clip(view.area);
        if let Some(halves) = &self.halves {
            for (i, half) in halves.iter().enumerate() {
                let tint = self.tint(i, desk);
                for [p, q] in &half.lines {
                    ui.paint
                        .line(view.to_view(*p), view.to_view(*q), 1.0, thin(tint, 230));
                }
            }
            for (i, half) in halves.iter().enumerate() {
                let (a, b, _) = view.kind.axes();
                let (min, max) = half.limits;
                let size = [a, b].map(|k| grips::number(max[k] - min[k]));
                let box_ = view.box_of(min, max);
                let words = format!("{} x {}", size[0], size[1]);
                let [x, y] = box_.middle();
                let y = y + if i == 0 { -10.0 } else { 10.0 };
                ui.tag([x, y], &words, self.tint(i, desk));
            }
        }
        if kind == view.kind {
            let (p, q) = (view.to_view(from), view.to_view(to));
            let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
            let long = dx.hypot(dy).max(1.0);
            let more = 4000.0 / long;
            let far = |s: f32| [p[0] + dx * s, p[1] + dy * s];
            ui.paint
                .line(far(-more), far(more), 1.0, thin(colour::ACTIVE, 110));
            ui.paint.line(p, q, 2.0, colour::ACTIVE);
            for end in [p, q] {
                ui.grip(end, false);
            }
        }
        ui.paint.unclip();
    }

    fn space(&mut self, ui: &mut Ui, view: &Space, touch: &Touch, desk: &mut Desk) {
        if touch.click {
            select::click_space(ui, view, desk);
            ui.again();
        }
    }

    fn space_over(&mut self, ui: &mut Ui, view: &Space, desk: &mut Desk) {
        if let Some(halves) = &self.halves {
            ui.paint.clip(view.area);
            for (i, half) in halves.iter().enumerate() {
                for [p, q] in &half.lines {
                    space_line(ui, view, *p, *q, self.tint(i, desk));
                }
            }
            ui.paint.unclip();
        }
    }

    fn drop(&mut self, _: &mut Desk) {
        self.clears();
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_line_across_a_block_makes_two() {
        let mut desk = Desk::default();
        let mut cut = Cut {
            line: Some(([64.0, 0.0, 0.0], [64.0, 0.0, 100.0], Kind::Top)),
            ..Cut::default()
        };
        cut.tries(&mut desk);
        assert!(cut.halves.is_none() && desk.status.said.starts_with("Choose a block"));
        let plan = json!({"blocks": [{"min": [0, 0, 0], "max": [256, 64, 64]}]});
        let normal = Cut::normal([64.0, 0.0, 0.0], [64.0, 0.0, 100.0], Kind::Top);
        let two = nxmap::cut(
            &plan,
            Place::row("blocks", 0),
            [64.0, 0.0, 0.0],
            normal,
            1.0,
        );
        let two = two.unwrap();
        let sizes = two.map(|p| half(&[p]).unwrap().limits);
        assert_eq!((sizes[0].1[0], sizes[1].0[0]), (64.0, 64.0));
        assert_eq!(sizes[1].1[0], 256.0);
    }
}
