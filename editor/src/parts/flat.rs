use super::Part;
use super::work::Work;
use crate::commands::{self, Do};
use crate::desk::{Desk, Kind, Tool};
use crate::files::Files;
use crate::look::{Theme, Tint, rgb, thin};
use crate::paint::Area;
use crate::paint::stage::{Grid, Line, Mesh, PEN, Pen, moved};
use crate::plan::corners::Spot;
use crate::tools;
use crate::ui::{Touch, Ui};
use crate::view::{self, pick};
use crate::window::{Button, Shape as Pointer};

#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub at: [f64; 3],
    pub zoom: f64,
}

pub struct Shared {
    pub places: [Place; 4],
    pub sizes: [[f32; 2]; 4],
    pub zoom_kind: Option<Kind>,
    pub mouse: Option<[f64; 3]>,
    pub goal: [f64; 3],
    pub spot: Option<([f64; 2], f64)>,
    pub behind: Vec<crate::plan::Place>,
    pub bare: bool,
}

impl Default for Shared {
    fn default() -> Self {
        Shared {
            places: [Place {
                at: [0.0; 3],
                zoom: 0.16,
            }; 4],
            sizes: [[800.0, 480.0]; 4],
            zoom_kind: None,
            mouse: None,
            goal: [0.0; 3],
            spot: None,
            behind: vec![],
            bare: false,
        }
    }
}

#[derive(Default)]
pub struct Flat {
    lines: Option<Mesh>,
    filled: Option<view::plan::Filled>,
    carries: Option<(Kind, Carry)>,
}

#[derive(Clone, Copy, PartialEq)]
enum Carry {
    Eye,
    Ahead,
}

impl Place {
    pub fn to_view(&self, kind: Kind, area: Area, p: [f64; 3]) -> [f32; 2] {
        let (a, b, down) = kind.axes();
        let [x, y] = area.middle();
        [
            x + ((p[a] - self.at[a]) * self.zoom) as f32,
            y + ((p[b] - self.at[b]) * self.zoom * down) as f32,
        ]
    }

    pub fn to_map(&self, kind: Kind, area: Area, p: [f32; 2]) -> [f64; 3] {
        let (a, b, down) = kind.axes();
        let [x, y] = area.middle();
        let mut out = self.at;
        out[a] += f64::from(p[0] - x) / self.zoom;
        out[b] += f64::from(p[1] - y) / self.zoom * down;
        out
    }

    pub fn grid(&self, kind: Kind, area: Area) -> Grid {
        let (a, b, down) = kind.axes();
        let across = 2.0 * self.zoom / f64::from(area.w);
        let up = -2.0 * self.zoom * down / f64::from(area.h);
        let mut out = [0.0; 16];
        out[a * 4] = across as f32;
        out[b * 4 + 1] = up as f32;
        out[12] = (-self.at[a] * across) as f32;
        out[13] = (-self.at[b] * up) as f32;
        out[15] = 1.0;
        out
    }

    pub fn zoom(&mut self, kind: Kind, area: Area, at: [f32; 2], by: f32) {
        let before = self.to_map(kind, area, at);
        self.zoom = (self.zoom * 1.2f64.powf(f64::from(by))).clamp(0.002, 32.0);
        let after = self.to_map(kind, area, at);
        for i in 0..3 {
            self.at[i] += before[i] - after[i];
        }
    }
}

pub fn grid_lines(
    place: &Place,
    kind: Kind,
    area: Area,
    size: u32,
    tints: [Tint; 2],
    zero: Option<Tint>,
) -> Vec<Line> {
    let (a, b, _) = kind.axes();
    let corners = [[area.x, area.y], [area.x + area.w, area.y + area.h]];
    let [p, q] = corners.map(|c| place.to_map(kind, area, c));
    let mut step = i64::from(size);
    let least = if zero.is_some() { 4.0 } else { 8.0 };
    while step as f64 * place.zoom < least {
        step *= 2;
    }
    let big = (step * 8).max(512);
    let mut out = vec![];
    for (along, over) in [(a, b), (b, a)] {
        let (low, high) = (p[along].min(q[along]), p[along].max(q[along]));
        let mut at = (low / step as f64).ceil() as i64 * step;
        while (at as f64) < high {
            let tint = match zero {
                Some(zero) if at == 0 => zero,
                _ => tints[usize::from(at % big == 0)],
            };
            let (mut from, mut to) = ([0.0; 3], [0.0; 3]);
            from[along] = at as f32;
            to[along] = at as f32;
            from[over] = p[over] as f32;
            to[over] = q[over] as f32;
            out.push(Line { from, to, tint });
            at += step;
        }
    }
    out.sort_by_key(|l| l.tint[3]);
    out
}

pub fn popup(ui: &mut Ui, desk: &mut Desk) {
    Work::facts(desk);
    let mut rows = commands::some(
        &[
            Do::Copy,
            Do::Delete,
            Do::Go,
            Do::Hide,
            Do::HideRest,
            Do::SameKind,
            Do::FlipAcross,
            Do::FlipDeep,
            Do::MoreConnect,
            Do::OpenScript,
            Do::Freeze,
            Do::FreezeKind,
            Do::DropThings,
            Do::Repeat,
            Do::PaintFacing,
        ],
        desk,
    );
    rows.insert(8, commands::aligns(desk));
    if desk.theme != Theme::Classic {
        rows.splice(0..0, commands::some(&[Do::Behind], desk));
    }
    if let Some((_, spot)) = tools::turning::corner_near(desk) {
        let id = match spot {
            Spot::Corner(_) => Do::CornerTake,
            Spot::Wall(..) => Do::CornerAdd,
        };
        rows.splice(0..0, commands::some(&[id], desk));
    }
    let spot = crate::paint::area(ui.mouse[0], ui.mouse[1], 0.0, 0.0);
    ui.open_popup("commands", spot, rows, 0);
}

fn takes(ui: &Ui, view: &view::Flat, desk: &mut Desk) {
    let hits: Vec<_> = tools::select::hits(ui, view, desk)
        .into_iter()
        .map(|h| h.place)
        .collect();
    if let Some(first) = hits
        .first()
        .filter(|_| !hits.iter().any(|p| desk.doc.is_chosen(p)))
    {
        tools::select::choose(desk, *first, false);
    }
    desk.flat.behind = hits;
}

impl Part for Flat {
    fn show(&mut self, ui: &mut Ui, area: Area, slot: usize, desk: &mut Desk) {
        let kind = desk.views[slot];
        let name = format!("view.{}", slot + 1);
        let touch = ui.touch(&name, area);
        let map = desk.facts.map && !desk.sample;
        desk.flat.sizes[kind as usize] = [area.w, area.h];
        if kind == Kind::Top && std::mem::take(&mut desk.flat.bare) {
            let zoom = [area.w / 1024.0, area.h / 768.0].map(|v| f64::from(v) * 0.5);
            desk.flat.places[kind as usize].zoom = zoom[0].min(zoom[1]).clamp(0.1, 0.6);
        }
        let place = &mut desk.flat.places[kind as usize];
        let pans = touch.held == Some(Button::Middle)
            || touch.held == Some(Button::Left) && ui.is_down(crate::keys::SPACE);
        if touch.press.is_some() {
            desk.active = slot;
        }
        if pans {
            let (a, b, down) = kind.axes();
            place.at[a] -= f64::from(touch.by[0]) / place.zoom;
            place.at[b] -= f64::from(touch.by[1]) / place.zoom * down;
            ui.cursor = Pointer::Move;
        }
        let wheel = ui.wheel(area);
        if wheel != 0.0 {
            place.zoom(kind, area, ui.mouse, wheel);
        }
        let mut flat = view::Flat {
            kind,
            area,
            place: *place,
            port: None,
        };
        desk.ready |= touch.over && touch.held != Some(Button::Right);
        if touch.over {
            if !pans {
                ui.cursor = Pointer::Cross;
            }
            let at = flat.to_map(ui.mouse);
            let (a, b, _) = kind.axes();
            desk.flat.mouse = Some(at);
            desk.status.place = format!("{:.0}  {:.0}", at[a], at[b]);
            desk.flat.zoom_kind = Some(kind);
            desk.status.zoom = format!("Zoom {:.2}", flat.place.zoom);
        }
        let carried = self.carry(ui, &flat, &touch, desk);
        if map && !pans && !carried {
            tools::flat(ui, &flat, &touch, desk);
        }
        let grid = flat.place.grid(kind, area);
        let look = ui.look();
        let port = ui.port(area, look.plan.rock);
        flat.port = Some(port);
        let filled = look.plan.filled && map;
        if desk.grid.on && !filled {
            if self.lines.is_none() {
                self.lines = Mesh::lines(&ui.gl).ok();
            }
            if let Some(mesh) = &mut self.lines {
                let zero = (!look.plan.filled).then_some(rgb(0x17_59_5f));
                let (size, tints) = (desk.grid.size, look.plan.grid);
                mesh.set_lines(&grid_lines(&flat.place, kind, area, size, tints, zero));
                ui.stage.lines(&port, &grid, mesh, &PEN);
            }
        }
        ui.tags.clear();
        if map {
            let shape = desk.live.shape.clone();
            desk.live.draft(&desk.doc, &desk.models);
            let lag = desk.live.lag(&desk.doc);
            let shown = view::shown(desk);
            if let Some(wire) = &mut desk.wire {
                let eye = desk.space.at;
                wire.update(&desk.live, &desk.doc, &shown, &desk.models, eye);
            }
            let filled = filled && view::plan::show(ui, &flat, desk, &shown, &mut self.filled);
            if let Some(wire) = desk.wire.as_ref().filter(|_| !filled) {
                let layer = wire.layer(kind);
                let pale = Pen {
                    tint: thin([255; 4], PALE),
                    ..PEN
                };
                ui.stage.lines(&port, &grid, &layer.far, &pale);
                let count = layer.fill.count;
                let sheets = layer.sheets(kind, &grid);
                ui.stage.one_side(true);
                ui.stage.once(true);
                ui.stage
                    .faces(&sheets, &layer.fill, 0..count, None, [255; 4]);
                ui.stage.once(false);
                ui.stage.one_side(false);
                ui.stage.lines(&port, &grid, &layer.near, &PEN);
                let thick = Pen { wide: 2.0, ..PEN };
                ui.stage
                    .lines(&port, &moved(&grid, lag), &wire.chosen, &thick);
            }
            let links = view::links::flat(ui, &flat, desk);
            tools::flat_over(ui, &flat, desk);
            super::script::marks(ui, desk, area, |p| Some(flat.to_view(p)));
            self.camera(ui, area, &flat.place, kind, desk);
            let ground = self.filled.as_ref().filter(|_| filled);
            view::names::flat(ui, &flat, &shape, lag, desk, ground);
            view::links::words(ui, area, &links);
        } else {
            self.camera(ui, area, &flat.place, kind, desk);
        }
        if touch.press == Some(Button::Right) {
            if map {
                takes(ui, &flat, desk);
            }
            let at = flat.to_map(ui.mouse);
            let reach = tools::select::REACH / flat.place.zoom;
            desk.flat.spot = (kind == Kind::Top).then_some(([at[0], at[2]], reach));
            popup(ui, desk);
        }
    }

    fn order(&mut self, id: Do, _: &mut Ui, desk: &mut Desk, _: &mut Files) -> bool {
        if id == Do::FitMap {
            if let Some(bounds) = view::around(desk.live.shape.bodies.iter()) {
                view::fit(desk, bounds, false);
            }
            return true;
        }
        if id == Do::Behind {
            let all = std::mem::take(&mut desk.flat.behind);
            let on = all.iter().position(|p| desk.doc.is_chosen(p));
            if let Some(next) = all.get(on.map_or(0, |i| (i + 1) % all.len())) {
                tools::select::choose(desk, *next, false);
            }
            return true;
        }
        if id == Do::Reset {
            desk.flat = Shared::default();
        }
        false
    }
}

const LOOKS: f32 = 38.0;
const PALE: u8 = 36;

impl Flat {
    fn carry(&mut self, ui: &mut Ui, flat: &view::Flat, touch: &Touch, desk: &mut Desk) -> bool {
        if !desk.views.contains(&Kind::Space) || desk.aims().is_some() {
            return false;
        }
        let (eye, (a, b, down)) = (desk.space, flat.kind.axes());
        let at = flat.to_view(eye.at);
        let near = |p: [f32; 2]| (p[0] - ui.mouse[0]).hypot(p[1] - ui.mouse[1]) < 9.0;
        let ahead = eye.ahead();
        let (x, y) = (ahead[a] as f32, (ahead[b] * down) as f32);
        let long = x.hypot(y).max(1e-6);
        let tip = [at[0] + x / long * LOOKS, at[1] + y / long * LOOKS];
        let thing = |h: &pick::Hit| h.place.list != "rooms";
        let chosen = |h: &pick::Hit| thing(h) && desk.doc.is_chosen(&h.place);
        let hits = || tools::select::hits(ui, flat, desk);
        let on = if near(at) && !hits().iter().any(chosen) {
            Some(Carry::Eye)
        } else if near(tip) && desk.tool == Tool::Select && !hits().iter().any(thing) {
            Some(Carry::Ahead)
        } else {
            None
        };
        let press = touch.press == Some(Button::Left);
        if touch.held.is_none() && touch.over || press {
            let on = on.filter(|_| !tools::grips::flat_hot(ui, flat, desk));
            self.carries = on.filter(|_| press).map(|on| (flat.kind, on));
            if on.is_some() {
                ui.cursor = Pointer::Hand;
            }
        }
        let mine = self.carries.filter(|c| c.0 == flat.kind);
        let Some((_, carry)) = mine.filter(|_| touch.held == Some(Button::Left)) else {
            return false;
        };
        let to = flat.to_map(ui.mouse);
        if carry == Carry::Eye {
            (desk.space.at[a], desk.space.at[b]) = (to[a], to[b]);
        } else {
            let far = [a, b].map(|i| to[i] - eye.at[i]);
            if far[0].hypot(far[1]) * flat.place.zoom > 4.0 {
                if flat.kind == Kind::Top {
                    desk.space.yaw = far[0].atan2(-far[1]).to_degrees().rem_euclid(360.0);
                } else {
                    let flat_way = if ahead[a] < 0.0 { -far[0] } else { far[0] };
                    let pitch = far[1].atan2(flat_way).to_degrees();
                    if pitch.abs() <= 89.0 {
                        desk.space.pitch = pitch;
                    } else {
                        let half = if flat.kind == Kind::Side { 180.0 } else { 0.0 };
                        desk.space.yaw = (half - desk.space.yaw).rem_euclid(360.0);
                    }
                }
            }
        }
        if touch.drop.is_some() {
            self.carries = None;
        }
        ui.cursor = Pointer::Hand;
        true
    }

    fn camera(&self, ui: &mut Ui, area: Area, place: &Place, kind: Kind, desk: &Desk) {
        if !desk.views.contains(&Kind::Space) {
            return;
        }
        let eye = &desk.space;
        let at = place.to_view(kind, area, eye.at);
        let ahead = eye.ahead();
        let tip = [0, 1, 2].map(|i| eye.at[i] + ahead[i]);
        let to = place.to_view(kind, area, tip);
        let (dx, dy) = (to[0] - at[0], to[1] - at[1]);
        let long = dx.hypot(dy).max(1e-6);
        let (c, s) = (dx / long, dy / long);
        let turn = |x: f32, y: f32| [at[0] + x * c - y * s, at[1] + x * s + y * c];
        if ui.look().plan.filled {
            let around = crate::paint::area(at[0] - 8.0, at[1] - 8.0, 16.0, 16.0);
            ui.tags.push(around);
            ui.paint.clip(area);
            let [x, y] = [LOOKS * 0.83, LOOKS * 0.56];
            for (wide, tint) in [(4.0, rgb(0)), (1.5, [255; 4])] {
                for y in [-y, y] {
                    ui.paint.line(turn(3.0, 0.0), turn(x, y), wide, tint);
                }
            }
            for part in 1..=4 {
                let part = part as f32 / 4.0;
                for y in [-y, y] {
                    let [u, v] = turn(x * part, y * part);
                    ui.tags.push(crate::paint::area(u - 4.0, v - 4.0, 8.0, 8.0));
                }
            }
            view::plan::disc(ui, at, 6.0, rgb(0));
            view::plan::disc(ui, at, 4.5, [255; 4]);
            ui.paint.unclip();
            return;
        }
        ui.tags
            .push(crate::paint::area(at[0] - 13.0, at[1] - 13.0, 26.0, 26.0));
        ui.paint.clip(area);
        let white = rgb(0xff_ff_ff);
        for (grow, tint) in [(1.0, rgb(0)), (0.0, white)] {
            let (g, h) = (grow, grow * 0.5);
            ui.paint.shape(
                &[
                    turn(-9.0 - g, -5.0 - g),
                    turn(3.0 + g, -5.0 - g),
                    turn(3.0 + g, 5.0 + g),
                    turn(-9.0 - g, 5.0 + g),
                ],
                tint,
            );
            ui.paint.shape(
                &[
                    turn(3.0, -2.0 - h),
                    turn(10.0 + g, -6.0 - g),
                    turn(10.0 + g, 6.0 + g),
                    turn(3.0, 2.0 + h),
                ],
                tint,
            );
        }
        for i in 0..5 {
            let x = 13.0 + i as f32 * 5.0;
            let [u, v] = turn(x + 1.0, 0.0);
            ui.tags.push(crate::paint::area(u - 2.0, v - 2.0, 4.0, 4.0));
            ui.paint.line(turn(x, 0.0), turn(x + 2.0, 0.0), 1.0, white);
        }
        ui.paint.unclip();
    }
}

pub const DASHED: Pen = Pen { dash: 4.0, ..PEN };

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::area;

    #[test]
    fn places_go_to_the_view_and_back() {
        let place = Place {
            at: [540.0, 384.0, -5190.0],
            zoom: 0.163,
        };
        let room = area(876.0, 90.0, 832.0, 483.0);
        for kind in [Kind::Top, Kind::Front, Kind::Side] {
            let spot = [1000.0, 200.0];
            let back = place.to_view(kind, room, place.to_map(kind, room, spot));
            assert!((back[0] - spot[0]).abs() < 0.01 && (back[1] - spot[1]).abs() < 0.01);
        }
    }

    #[test]
    fn zooming_keeps_the_spot_below_the_mouse() {
        let mut place = Shared::default().places[0];
        let room = area(0.0, 0.0, 800.0, 600.0);
        let before = place.to_map(Kind::Side, room, [100.0, 50.0]);
        place.zoom(Kind::Side, room, [100.0, 50.0], 5.0);
        let after = place.to_map(Kind::Side, room, [100.0, 50.0]);
        assert!((0..3).all(|i| (before[i] - after[i]).abs() < 1e-6));
    }

    #[test]
    fn a_far_view_has_no_wall_of_lines() {
        let mut place = Shared::default().places[0];
        place.zoom = 0.002;
        let room = area(0.0, 0.0, 3000.0, 2000.0);
        let lines = grid_lines(&place, Kind::Top, room, 1, [[255; 4]; 2], None);
        assert!(lines.len() < 1400, "{}", lines.len());
    }
}
