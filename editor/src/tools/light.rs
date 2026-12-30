use super::draw::room_at;
use super::{Hand, Space, grips, magnet, select};
use crate::desk::Desk;
use crate::look::thin;
use crate::plan::{rows, size};
use crate::ui::{Touch, Ui};
use crate::view::{Flat, pick};
use crate::window::Shape;
use serde_json::{Value, json};

pub const BELOW: f64 = 64.0;
const BULB: size::Limits = ([-16.0; 3], [16.0; 3]);

#[derive(Default)]
pub struct Light {
    at: Option<[f64; 3]>,
}

impl Light {
    pub fn row(desk: &Desk, at: [f64; 3], reach: f64) -> Value {
        let tint = desk.strip.tint.map(|v| {
            let part = f64::from(v) / 255.0;
            (part * 100.0).round() / 100.0
        });
        json!({
            "at": size::list(&at),
            "color": size::list(&tint),
            "radius": rows::number(reach.max(16.0)),
            "power": rows::number(desk.strip.bright / 100.0),
        })
    }

    fn puts(&mut self, desk: &mut Desk) {
        if let Some(at) = self.at {
            let row = Light::row(desk, at, desk.strip.reach);
            let made = desk
                .doc
                .change("New light", |plan| rows::add(plan, "lights", row));
            if let Some(place) = made {
                desk.doc.choose(&[place]);
                desk.put = desk.doc.picks();
            }
            desk.say("New light. The square on the ring changes its reach.");
        }
    }

    fn spot(view: &Flat, mouse: [f32; 2], desk: &Desk) -> [f64; 3] {
        let (a, b, _) = view.kind.axes();
        let mut at = view.to_map(mouse);
        let deep = 3 - a - b;
        let room = room_at(desk, at, &[a, b]).map(|r| r.limits);
        at[deep] = match room {
            Some((_, max)) if deep == 1 => max[1] - BELOW,
            Some((min, max)) => desk.snapped(f64::midpoint(min[deep], max[deep])),
            None if deep == 1 => 320.0,
            None => desk.snapped(at[deep]),
        };
        if deep == 1
            && let Some(plane) = desk.doc.plane
        {
            at[1] = plane[1];
        }
        magnet::put(desk, "lights", at, BULB, &[a, b], &[], &[])
    }
}

impl Hand for Light {
    fn flat(&mut self, ui: &mut Ui, view: &Flat, touch: &Touch, desk: &mut Desk) {
        if !touch.over {
            return;
        }
        if grips::flat_hot(ui, view, desk) {
            self.at = None;
            return;
        }
        ui.cursor = Shape::Cross;
        self.at = Some(Light::spot(view, ui.mouse, desk));
        if touch.click {
            let hits = select::hits(ui, view, desk);
            if hits.first().is_some_and(|h| h.place.list == "lights") {
                select::click(ui, view, desk);
            } else {
                self.puts(desk);
            }
            ui.again();
        }
    }

    fn flat_over(&mut self, ui: &mut Ui, view: &Flat, desk: &mut Desk) {
        let Some(at) = self.at else {
            return;
        };
        if grips::flat_hot(ui, view, desk) {
            return;
        }
        ui.paint.clip(view.area);
        let [r, g, b] = desk.strip.tint;
        let tint = [r, g, b, 255];
        grips::ring(ui, view, at, desk.strip.reach, thin(tint, 90));
        let [x, y] = view.to_view(at);
        let tip = |r: f32| [[x, y - r], [x + r, y], [x, y + r], [x - r, y]];
        ui.paint.shape(&tip(5.0), thin(tint, 200));
        ui.paint.unclip();
    }

    fn space(&mut self, ui: &mut Ui, view: &Space, touch: &Touch, desk: &mut Desk) {
        if !touch.over {
            return;
        }
        let ray = view.ray(ui.mouse);
        let hit = pick::space(
            &desk.live.shape,
            &crate::view::shown(desk),
            view.eye.at,
            ray,
        );
        self.at = hit.as_ref().map(|h| {
            let far = if h.normal[1] < -0.5 { BELOW } else { 32.0 };
            let at = [0, 1, 2].map(|i| h.at[i] + h.normal[i] * far);
            let free = [0, 1, 2].into_iter().filter(|i| h.normal[*i].abs() <= 0.99);
            let free: Vec<usize> = free.collect();
            magnet::put(desk, "lights", at, BULB, &free, &[], &[]).map(f64::round)
        });
        if touch.click {
            if hit.is_some_and(|h| h.place.list == "lights") {
                select::click_space(ui, view, desk);
            } else {
                self.puts(desk);
            }
            ui.again();
        }
    }

    fn space_over(&mut self, ui: &mut Ui, view: &Space, desk: &mut Desk) {
        if let Some([x, y]) = self.at.and_then(|at| view.to_view(at))
            && ui.over(view.area)
        {
            let [r, g, b] = desk.strip.tint;
            let tip = |r: f32| [[x, y - r], [x + r, y], [x, y + r], [x - r, y]];
            ui.paint.clip(view.area);
            ui.paint.shape(&tip(7.0), [0, 0, 0, 255]);
            ui.paint.shape(&tip(5.0), [r, g, b, 255]);
            ui.paint.unclip();
        }
    }

    fn drop(&mut self, _: &mut Desk) {
        self.at = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_light_is_written_as_the_strip_says() {
        let mut desk = Desk::default();
        desk.strip.tint = [255, 128, 0];
        desk.strip.bright = 150.0;
        assert_eq!(
            Light::row(&desk, [1.0, 2.0, 3.0], desk.strip.reach),
            json!({"at": [1, 2, 3], "color": [1, 0.5, 0], "radius": 1024, "power": 1.5})
        );
    }
}
