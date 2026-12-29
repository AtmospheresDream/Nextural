use super::{draft, magnet, select};
use crate::desk::{Desk, Kind};
use crate::plan::near;
use crate::plan::size::Limits;
use crate::ui::{Touch, Ui};
use crate::view::Flat;
use crate::window::{Button, Shape};

const STARTS: f32 = 3.0;

#[derive(Default)]
pub struct Draw {
    from: Option<([f64; 3], Kind)>,
    drawn: Option<Limits>,
    waits: bool,
    last: Option<(Option<String>, &'static str, Limits)>,
}

pub struct Drawn {
    pub limits: Limits,
    pub along: [f64; 2],
}

pub fn room_at(desk: &Desk, p: [f64; 3], axes: &[usize]) -> Option<near::Room> {
    let mut rooms = near::rooms(desk.doc.plan());
    rooms.retain(|r| {
        !desk.doc.is_hidden(&r.place)
            && axes
                .iter()
                .all(|i| p[*i] >= r.limits.0[*i] && p[*i] <= r.limits.1[*i])
    });
    let eye = desk.space.at;
    let rank = |r: &near::Room| {
        let (min, max) = r.limits;
        let far = (0..3).filter(|i| !axes.contains(i));
        let far = far.map(|i| (min[i] - eye[i]).max(eye[i] - max[i]).max(0.0));
        let size: f64 = axes.iter().map(|i| max[*i] - min[*i]).product();
        (far.sum::<f64>(), size)
    };
    rooms.into_iter().min_by(|a, b| {
        let (a, b) = (rank(a), rank(b));
        a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))
    })
}

fn nearest(desk: &Desk, own: Limits, axes: [usize; 2]) -> Option<Limits> {
    let far = |r: &near::Room| {
        let gap = |i: usize| {
            let (min, max) = r.limits;
            (min[i] - own.1[i]).max(own.0[i] - max[i]).max(0.0)
        };
        gap(axes[0]) + gap(axes[1])
    };
    let rooms = near::rooms(desk.doc.kept()).into_iter();
    let rooms = rooms.filter(|r| !desk.doc.is_hidden(&r.place));
    rooms
        .min_by(|a, b| far(a).total_cmp(&far(b)))
        .map(|r| r.limits)
}

fn turns_to(desk: &mut Desk, own: Kind, (min, max): Limits) {
    for kind in [Kind::Top, Kind::Front, Kind::Side] {
        let (a, b, _) = kind.axes();
        let place = &mut desk.flat.places[kind as usize];
        let size = desk.flat.sizes[kind as usize];
        for (axis, room) in [(a, size[0]), (b, size[1])] {
            let half = f64::from(room) / 2.0 / place.zoom;
            let (low, high) = (place.at[axis] - half, place.at[axis] + half);
            let seen = max[axis].min(high) - min[axis].max(low);
            let whole = (max[axis] - min[axis]).min(half * 2.0);
            if kind != own && seen < whole * 0.6 {
                place.at[axis] = f64::midpoint(min[axis], max[axis]);
            }
        }
    }
}

impl Draw {
    pub fn is_on(&self) -> bool {
        self.from.is_some()
    }

    pub fn stop(&mut self) {
        self.from = None;
    }

    pub fn remember(&mut self, desk: &Desk) {
        if let (Some(list), Some(limits)) = (draft::list(desk), draft::limits(desk)) {
            self.last = Some((desk.doc.map().map(str::to_owned), list, limits));
        }
    }

    fn last(&self, desk: &Desk, list: &str) -> Option<Limits> {
        let (map, was, limits) = self.last.as_ref()?;
        (map.as_deref() == desk.doc.map() && *was == list).then_some(*limits)
    }

    fn deep(&self, desk: &Desk, list: &str, axis: usize, own: Limits) -> (f64, f64) {
        let axes = [0, 1, 2].into_iter().filter(|i| *i != axis);
        let axes: Vec<usize> = axes.collect();
        let last = self.last(desk, list);
        let plane = desk.doc.plane.filter(|_| axis == 1).map(|p| p[1]);
        if list == "rooms" {
            let from = last.or_else(|| nearest(desk, own, [axes[0], axes[1]]));
            let usual = if axis == 1 {
                (0.0, 384.0)
            } else {
                (-256.0, 256.0)
            };
            let (low, high) = from.map_or(usual, |l| (l.0[axis], l.1[axis]));
            return plane.map_or((low, high), |y| (y, y + (high - low)));
        }
        let mid = [0, 1, 2].map(|i| f64::midpoint(own.0[i], own.1[i]));
        let room = room_at(desk, mid, &axes).map(|r| r.limits);
        let high = last.map(|l| l.1[1] - l.0[1]);
        if axis == 1 {
            let floor = plane.unwrap_or_else(|| room.map_or(0.0, |r| r.0[1]));
            let room = room.filter(|r| r.1[1] > floor);
            let roof = room.map_or(f64::MAX, |r| r.1[1]);
            return match list {
                "pits" => (floor - high.unwrap_or(128.0), floor),
                "movers" => (floor, floor + high.unwrap_or(16.0)),
                "pillars" if high.is_none() && room.is_some() => (floor, roof),
                _ => (floor, (floor + high.unwrap_or(128.0)).min(roof)),
            };
        }
        let inside =
            |l: &Limits| room.is_none_or(|r| l.0[axis] >= r.0[axis] && l.1[axis] <= r.1[axis]);
        if let Some(last) = last.filter(inside) {
            return (last.0[axis], last.1[axis]);
        }
        let mid = room.map_or(0.0, |r| f64::midpoint(r.0[axis], r.1[axis]));
        let half = f64::from(desk.grid.size).max(64.0);
        let mid = desk.snapped(mid);
        (mid - half, mid + half)
    }

    pub fn flat(
        &mut self,
        ui: &mut Ui,
        view: &Flat,
        touch: &Touch,
        desk: &mut Desk,
        list: &str,
    ) -> Option<Drawn> {
        ui.cursor = Shape::Cross;
        let (a, b, _) = view.kind.axes();
        if touch.press == Some(Button::Left) {
            self.from = Some((view.to_map(touch.from), view.kind));
            self.drawn = None;
            self.waits = draft::is_on(desk);
        }
        let (start, kind) = self.from?;
        if kind != view.kind || touch.held != Some(Button::Left) {
            return None;
        }
        let (from, to) = (start, view.to_map(ui.mouse));
        let far = (0..2).any(|i| (ui.mouse[i] - touch.from[i]).abs() > STARTS);
        if far && std::mem::take(&mut self.waits) {
            draft::keep(desk);
        }
        if touch.drop == Some(Button::Left) {
            self.from = None;
            if let Some(drawn) = self.drawn.filter(|_| far) {
                turns_to(desk, view.kind, drawn);
                desk.draft.rests = true;
                let door = desk.status.said.strip_prefix("Let go: it stays, ");
                let said = door.map_or(String::new(), |door| format!("It stays, {door}"));
                desk.say(&said);
            }
            if !far {
                if draft::is_on(desk) {
                    desk.say("");
                } else {
                    select::click(ui, view, desk);
                }
                return None;
            }
        }
        if !far {
            return None;
        }
        let axis = 3 - a - b;
        let mut limits = (
            [0, 1, 2].map(|i| from[i].min(to[i])),
            [0, 1, 2].map(|i| from[i].max(to[i])),
        );
        (limits.0[axis], limits.1[axis]) = self.deep(desk, list, axis, limits);
        limits = magnet::drawn(desk, list, limits, &[a, b]);
        if limits.0[a] >= limits.1[a] || limits.0[b] >= limits.1[b] {
            return None;
        }
        (limits.0[axis], limits.1[axis]) = self.deep(desk, list, axis, limits);
        if list == "rooms"
            && let Some(rock) = magnet::rock(desk)
        {
            let mut ways = [0; 3];
            for i in [a, b] {
                ways[i] = if to[i] > from[i] { 1 } else { -1 };
            }
            let rooms = near::rooms(desk.doc.kept());
            limits = near::keeps(&rooms, limits, ways.map(|w: i8| -w), rock);
            limits = near::keeps(&rooms, limits, ways, rock);
        }
        magnet::checks(desk, limits);
        let far = |i: usize| (limits.1[i] - limits.0[i]).copysign(to[i] - from[i]);
        let along = match view.kind {
            Kind::Side => [0.0, far(2)],
            Kind::Front => [far(0), 0.0],
            _ => [far(0), far(2)],
        };
        if self.drawn.replace(limits) == Some(limits) {
            return None;
        }
        ui.again();
        Some(Drawn { limits, along })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taking_a_height_overrides_the_last_base_but_keeps_the_size() {
        let mut desk = Desk::default();
        desk.doc.plane = Some([0.0, 273.5, 0.0]);
        let limits = ([0.0; 3], [64.0, 80.0, 64.0]);
        for list in ["rooms", "blocks", "movers", "stairs", "pits"] {
            let draw = Draw {
                last: Some((None, list, limits)),
                ..Draw::default()
            };
            let expected = if list == "pits" {
                (193.5, 273.5)
            } else {
                (273.5, 353.5)
            };
            assert_eq!(draw.deep(&desk, list, 1, limits), expected);
        }
    }
}
