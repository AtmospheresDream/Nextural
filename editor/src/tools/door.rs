use super::{Hand, Space, grips, magnet, select, space_box};
use crate::commands::Do;
use crate::desk::{Desk, Tool};
use crate::look::{thin, view as colour};
use crate::parts::strip::DOORS;
use crate::plan::near::{self, Gap, Link, WAYS, Way};
use crate::plan::size::{self, Limits};
use crate::plan::{Place, rows};
use crate::ui::{Touch, Ui};
use crate::view::{Flat, pick};
use crate::window::Shape;
use serde_json::{Value, json};

#[derive(Default)]
pub struct Door {
    link: Option<Link>,
    taken: bool,
    square: bool,
    checked: Option<(u64, &'static str, Value)>,
}

pub fn order(id: Do, desk: &mut Desk) -> bool {
    if id != Do::FrameDoor {
        return false;
    }
    desk.strip.frame = desk.tool != Tool::Door || !desk.strip.frame;
    desk.tool = Tool::Door;
    desk.say("Set the frame above the views, then click between two rooms.");
    true
}

pub fn square(plan: &Value, list: &'static str, row: &Value) -> bool {
    let room = |key| rows::room(plan, rows::word(row, key));
    let (Some(a), Some(b)) = (room("from"), room("to")) else {
        return false;
    };
    if a.get("corners").is_none() && b.get("corners").is_none() {
        return true;
    }
    let outline = |room: &Value| {
        let mut out = json!({});
        for key in ["name", "corners", "bottom", "top", "min", "max"] {
            if let Some(v) = room.get(key) {
                out[key] = v.clone();
            }
        }
        out
    };
    let mut opening = json!({"frame":{}});
    for key in ["from", "to", "width", "across", "slope", "step"] {
        if let Some(v) = row.get(key) {
            opening[key] = v.clone();
        }
    }
    let small = json!({"rooms":[outline(a),outline(b)],(list):[opening]});
    let built = nxmap::geometry(&small);
    built
        .solids
        .iter()
        .any(|s| s.place == Place::row(list, 0) && s.stuff == nxmap::Stuff::Solid)
        && !built.problems.iter().any(|p| p.key == "frame")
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
        let whole = near::link(
            plan,
            &rooms[i],
            &rooms[j],
            None,
            kind,
            desk.script.code.sent(),
        )?;
        let side = if gap_of(&rooms[i], &rooms[j], 0) > 0.0 {
            2
        } else {
            0
        };
        if side == 3 - a - b {
            return Some(whole);
        }
        let link = |at| {
            let sent = desk.script.code.sent();
            near::link(plan, &rooms[i], &rooms[j], Some(at), kind, sent)
        };
        link(clicks(desk, link(at)?.limits, side))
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
        let kind = Door::kind(desk);
        let link = |at| {
            let sent = desk.script.code.sent();
            near::link(desk.doc.kept(), own, &gap.room, Some(at), kind, sent)
        };
        link(clicks(desk, link(hit.at)?.limits, side))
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

    fn check(&mut self, desk: &Desk) {
        let Some(link) = &self.link else { return };
        if !desk.strip.frame {
            return;
        }
        let key = (desk.doc.version(), link.list, link.row.clone());
        if self.checked.as_ref() != Some(&key) {
            self.square = square(desk.doc.kept(), link.list, &link.row);
            self.checked = Some(key);
        }
    }

    fn puts(&mut self, desk: &mut Desk) {
        let Some(mut link) = self.link.take() else {
            return;
        };
        let kind = Door::kind(desk);
        let title = title(link.kind).to_lowercase();
        let set = &desk.strip;
        let slanted = set.frame && !self.square;
        if set.frame && self.square {
            let mut frame = json!({"width": rows::number(set.frame_width), "depth": rows::number(set.frame_depth)});
            if !set.frame_texture.is_empty() {
                frame["texture"] = json!(set.frame_texture);
            }
            link.row["frame"] = frame;
        }
        let made = format!("New {title}. The white squares change its size.");
        let place = desk.doc.change(&format!("New {title}"), |plan| {
            rows::add(plan, link.list, link.row)
        });
        if let Some(place) = place {
            desk.doc.choose(&[place]);
            desk.put = desk.doc.picks();
        }
        desk.say(match link.kind {
            _ if slanted => "No frame here. The wall slopes across the opening.",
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

fn clicks(desk: &Desk, (min, max): Limits, side: usize) -> [f64; 3] {
    let mid = size::middle((min, max));
    let less = |p: [f64; 3]| [0, 1, 2].map(|i| p[i] - mid[i]);
    magnet::put(
        desk,
        "doors",
        mid,
        (less(min), less(max)),
        &[side],
        &[],
        &[],
    )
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
            self.check(desk);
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
                    _ if desk.strip.frame && !self.square => "Slanted wall, no frame",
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
            self.check(desk);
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

    fn space_over(&mut self, ui: &mut Ui, view: &Space, desk: &mut Desk) {
        if let Some(link) = &self.link {
            space_box(ui, view, link.limits, colour::DOOR);
            if desk.strip.frame && !self.square && ui.over(view.area) {
                ui.tag(
                    [ui.mouse[0], ui.mouse[1] - 18.0],
                    "Slanted wall, no frame",
                    colour::DOOR,
                );
            }
        }
    }

    fn drop(&mut self, _: &mut Desk) {
        self.link = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_climb_with_square_walls_accepts_a_frame() {
        let plan = json!({"rooms":[
            {"name":"first","min":[-512,0,-512],"max":[512,384,512]},
            {"name":"east","corners":[[552,-512],[1576,-512],[1576,512],[552,512]],"bottom":40,"top":424}
        ]});
        for (key, value) in [("step", json!(20)), ("slope", json!(true))] {
            let row = json!({"from":"first","to":"east","width":256,(key):value});
            assert!(square(&plan, "corridors", &row));
        }
    }

    #[test]
    fn the_wall_at_the_opening_decides_whether_the_frame_fits() {
        let plan = json!({"rooms":[
            {"name":"hall","min":[0,0,0],"max":[512,512,1024]},
            {"name":"bay","corners":[[640,0],[1536,0],[1536,1024],[768,1024],[640,512]],"bottom":0,"top":512}
        ]});
        let opening = |y| json!({"from":"hall","to":"bay","across":y,"width":192});
        assert!(square(&plan, "doors", &opening(256)));
        assert!(!square(&plan, "doors", &opening(768)));
        assert!(!square(&plan, "doors", &opening(512)));
        assert!(!square(&plan, "windows", &opening(768)));
    }
}
