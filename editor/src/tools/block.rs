use super::draw::Draw;
use super::{Hand, draft};
use crate::desk::{Desk, Kind};
use crate::plan::size::Limits;
use crate::plan::{near, rows, size};
use crate::ui::{Touch, Ui};
use crate::view::Flat;
use serde_json::{Value, json};

pub const SHAPES: [(&str, &str, &str); 4] = [
    ("blocks", "box", "Box"),
    ("pillars", "round", "Round"),
    ("stairs", "tun", "Stairs"),
    ("ramps", "ramp", "Ramp"),
];

pub fn in_hand(desk: &Desk, row: &mut Value) {
    let texture = desk.column.texture.as_str();
    let usual = rows::word(desk.doc.kept(), "wall");
    if !texture.is_empty() && texture != usual {
        row["texture"] = json!(texture);
    }
}

fn climbs(desk: &Desk, row: &mut Value, limits: Limits) {
    let (Some(from), Some(to)) = (size::point(row, "from"), size::point(row, "to")) else {
        return;
    };
    let axis = if from[0] == to[0] { 2 } else { 0 };
    let up = to[axis] > from[axis];
    let ledge = |up| near::ledge(desk.doc.kept(), limits, axis, up);
    let (mut low, mut high) = (from, to);
    let top = match (ledge(up), ledge(!up)) {
        (Some(top), _) => top,
        (None, Some(top)) => {
            (low[axis], high[axis]) = (to[axis], from[axis]);
            top
        }
        _ => return,
    };
    high[1] = top;
    row["from"] = size::list(&low);
    row["to"] = size::list(&high);
}

#[derive(Default)]
pub struct Block {
    draw: Draw,
}

impl Hand for Block {
    fn tick(&mut self, _: &mut Ui, desk: &mut Desk) {
        self.draw.remember(desk);
        let Some((place, row)) = &mut desk.column.fresh else {
            return;
        };
        if place.list == "stairs"
            && let (Some(from), Some(to)) = (size::point(row, "from"), size::point(row, "to"))
        {
            let step = ((to[1] - from[1]) / desk.strip.steps.max(1.0)).clamp(4.0, 90.0);
            size::set(row, "step", (step * 1000.0).ceil() / 1000.0);
        }
        if place.list == "pillars" {
            row["sides"] = json!(desk.strip.sides.clamp(3.0, 24.0) as i64);
        }
    }

    fn flat(&mut self, ui: &mut Ui, view: &Flat, touch: &Touch, desk: &mut Desk) {
        let list = SHAPES[desk.strip.block.min(3)].0;
        if let Some(drawn) = self.draw.flat(ui, view, touch, desk, list) {
            let mut row = size::of_box(list, drawn.limits, drawn.along);
            in_hand(desk, &mut row);
            if view.kind == Kind::Top && matches!(list, "stairs" | "ramps") {
                climbs(desk, &mut row, drawn.limits);
            }
            draft::begin(desk, list, row);
            draft::warns(desk);
        }
    }

    fn drop(&mut self, desk: &mut Desk) {
        self.draw.stop();
        draft::keep(desk);
    }
}
