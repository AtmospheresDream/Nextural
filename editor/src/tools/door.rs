use super::{Hand, Space, grips, select, space_box};
use crate::desk::Desk;
use crate::look::{thin, view as colour};
use crate::parts::strip::DOORS;
use crate::plan::near::{self, Gap, Link, WAYS, Way};
use crate::plan::{Place, rows};
use crate::ui::{Touch, Ui};
use crate::view::{Flat, pick};
use crate::window::Shape;

#[derive(Default)]
pub struct Door {
    link: Option<Link>,
    taken: bool,
}

fn title(kind: Way) -> &'static str {
    let at = WAYS.iter().position(|w| *w == kind);
    DOORS[at.unwrap_or_default()]
}

impl Door {
    fn kind(desk: &Desk) -> Way {
        WAYS[desk.strip.door.min(WAYS.len() - 1)]
    }

    fn flat_link(view: &Flat, at: [f64; 3], desk: &Desk) -> Option<Link> {
        let (a, b, _) = view.kind.axes();
        let mut rooms = near::rooms(desk.doc.kept());
        rooms.retain(|r| !desk.doc.is_hidden(&r.place));
        let more = 10.0 / view.place.zoom;
        let (i, j) = near::between(&rooms, at, [a, b], more)?;
        let (plan, kind) = (desk.doc.kept(), Door::kind(desk));
        let whole = near::link(plan, &rooms[i], &rooms[j], None, kind)?;
        let side = if gap_of(&rooms[i], &rooms[j], 0) > 0.0 {
            2
        } else {
            0
        };
        if side == 3 - a - b {
            return Some(whole);
        }
        let at = at.map(|v| desk.snapped(v));
        near::link(plan, &rooms[i], &rooms[j], Some(at), kind)
    }

    fn space_link(view: &Space, mouse: [f32; 2], desk: &Desk) -> Option<Link> {
        let ray = view.ray(mouse);
        let hit = pick::wall(&desk.live.shape, view.eye.at, ray)?;
        let place = desk.now(hit.place).filter(|p| p.list == "rooms")?;
        let axis = [0, 2].into_iter().find(|i| hit.normal[*i].abs() > 0.99)?;
        let up = hit.normal[axis] < 0.0;
        let rooms = near::rooms(desk.doc.kept());
        let own = rooms.iter().find(|r| r.place == place)?;
        let side = 2 - axis;
        let mut gaps = near::gaps(&rooms, own.limits);
        gaps.retain(|g| {
            let (min, max) = g.room.limits;
            g.axis == axis
                && g.up == up
                && g.far > 0.0
                && hit.at[side] >= min[side]
                && hit.at[side] <= max[side]
        });
        let off = |g: &Gap| {
            let (min, max) = g.room.limits;
            let y = hit.at[1];
            (min[1] - y).max(y - max[1]).max(0.0) + g.walk(own.limits)
        };
        let gap = gaps.into_iter().min_by(|a, b| off(a).total_cmp(&off(b)))?;
        let at = hit.at.map(|v| desk.snapped(v));
        let kind = Door::kind(desk);
        near::link(desk.doc.kept(), own, &gap.room, Some(at), kind)
    }

    fn is_taken(desk: &Desk, link: &Link) -> bool {
        let plan = desk.doc.kept();
        let mut all = ["doors", "corridors", "windows"]
            .into_iter()
            .flat_map(|list| {
                let count = plan[list].as_array().map_or(0, Vec::len);
                (0..count).map(move |i| Place::row(list, i))
            });
        all.any(|place| {
            grips::limits_of(desk, &place).is_some_and(|((min, max), _)| {
                (0..3).all(|i| min[i] < link.limits.1[i] && max[i] > link.limits.0[i])
            })
        })
    }

    fn puts(&mut self, desk: &mut Desk) {
        let Some(link) = self.link.take() else {
            return;
        };
        let kind = Door::kind(desk);
        let title = title(link.kind).to_lowercase();
        let made = format!("New {title}. The white squares change its size.");
        let place = desk.doc.change(&format!("New {title}"), |plan| {
            rows::add(plan, link.list, link.row)
        });
        if let Some(place) = place {
            desk.doc.choose(&[place]);
            desk.put = desk.doc.picks();
        }
        desk.say(match link.kind {
            Way::Opening if kind != Way::Opening => {
                "The floors differ, so this is an opening with steps."
            }
            Way::Balcony if kind != Way::Balcony => {
                "Too steep for steps, so this is an open balcony at the upper floor. A lift or stairs can lead up to it."
            }
            Way::Gate => "New gate. It stays shut until something sets it off: use Connect.",
            _ => &made,
        });
    }
}

fn gap_of(a: &near::Room, b: &near::Room, axis: usize) -> f64 {
    (b.limits.0[axis] - a.limits.1[axis]).max(a.limits.0[axis] - b.limits.1[axis])
}

fn on_way(desk: &Desk, places: &[Place]) -> bool {
    let first = places.iter().find(|p| p.list != "rooms");
    first.is_some_and(|p| rows::is_way(p) && desk.doc.row(p).is_some())
}

impl Hand for Door {
    fn flat(&mut self, ui: &mut Ui, view: &Flat, touch: &Touch, desk: &mut Desk) {
        ui.cursor = Shape::Cross;
        if touch.over {
            self.link = Door::flat_link(view, view.to_map(ui.mouse), desk);
            self.taken = self.link.take_if(|l| Door::is_taken(desk, l)).is_some();
            let there = select::hits(ui, view, desk);
            let there: Vec<Place> = there.iter().map(|h| h.place).collect();
            if on_way(desk, &there) || grips::flat_hot(ui, view, desk) {
                self.link = None;
            }
        }
        if touch.click {
            if self.link.is_some() {
                self.puts(desk);
            } else {
                select::click(ui, view, desk);
                if self.taken {
                    desk.say("There is a door or a window here already.");
                } else if desk.doc.chosen().is_empty() {
                    desk.say("A door needs two rooms that face each other with rock between them.");
                }
            }
            ui.again();
        }
    }

    fn flat_over(&mut self, ui: &mut Ui, view: &Flat, desk: &mut Desk) {
        let Some(link) = &self.link else {
            return;
        };
        ui.paint.clip(view.area);
        let limits = link.limits;
        let box_ = view.box_of(limits.0, limits.1).cross(&view.area);
        if box_.w > 0.0 && box_.h > 0.0 {
            ui.paint.fill(box_, thin(colour::DOOR, 60));
            grips::ghost(ui, view, limits, colour::DOOR);
            if ui.over(view.area) {
                let words = match link.kind {
                    Way::Opening if Door::kind(desk) != Way::Opening => "Opening with steps",
                    kind => title(kind),
                };
                let spot = [box_.x + box_.w / 2.0, box_.y - 14.0];
                ui.tag(spot, words, colour::DOOR);
            }
        }
        ui.paint.unclip();
    }

    fn space(&mut self, ui: &mut Ui, view: &Space, touch: &Touch, desk: &mut Desk) {
        if touch.over {
            self.link = Door::space_link(view, ui.mouse, desk);
            self.taken = self.link.take_if(|l| Door::is_taken(desk, l)).is_some();
            if self.link.is_some() {
                ui.cursor = Shape::Cross;
            }
        }
        if touch.click {
            if self.link.is_some() {
                self.puts(desk);
            } else {
                select::click_space(ui, view, desk);
                if self.taken {
                    desk.say("There is a door or a window here already.");
                } else if !desk.doc.chosen().iter().any(rows::is_way) {
                    desk.say("There is no room behind this wall to join.");
                }
            }
            ui.again();
        }
    }

    fn space_over(&mut self, ui: &mut Ui, view: &Space, _: &mut Desk) {
        if let Some(link) = &self.link {
            space_box(ui, view, link.limits, colour::DOOR);
        }
    }

    fn drop(&mut self, _: &mut Desk) {
        self.link = None;
    }
}
