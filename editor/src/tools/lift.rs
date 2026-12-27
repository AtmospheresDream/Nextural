use super::draw::Draw;
use super::{Hand, draft, grips};
use crate::desk::{Desk, Kind};
use crate::plan::{near, rows, size};
use crate::ui::{Touch, Ui};
use crate::view::Flat;
use serde_json::{Value, json};

pub const KINDS: [(&str, &str); 4] = [
    ("vator", "Lift"),
    ("vator_backforth", "To and fro"),
    ("destpathvator_trig", "Once, when set off"),
    ("rotate", "Turns round"),
];

#[derive(Default)]
pub struct Lift {
    draw: Draw,
}

pub fn pace(row: &mut Value, speed: f64, wait: f64) {
    let mut last = [0.0; 3];
    for (i, by) in grips::stops(row).into_iter().enumerate() {
        let far = (0..3)
            .map(|k| (by[k] - last[k]).powi(2))
            .sum::<f64>()
            .sqrt();
        let time = (far / speed.max(1.0) * 10.0).round() / 10.0;
        size::set(&mut row["path"][i], "seconds", time.clamp(0.1, 600.0));
        size::set(&mut row["path"][i], "wait", wait.clamp(0.0, 600.0));
        last = by;
    }
}

impl Lift {
    fn dress(desk: &mut Desk) {
        let kind = KINDS[desk.strip.lift.min(KINDS.len() - 1)].0;
        let (speed, wait) = (desk.strip.speed, desk.strip.wait);
        let tag = rows::free_tag(desk.doc.kept());
        let Some((place, row)) = &mut desk.column.fresh else {
            return;
        };
        if place.list != "movers" {
            return;
        }
        row["kind"] = json!(kind);
        if kind == "rotate" {
            if let Some(fields) = row.as_object_mut() {
                fields.remove("path");
            }
        } else if row.get("path").is_none() {
            let high = size::limits("movers", row).map_or(0.0, |(a, b)| b[1] - a[1]);
            let up = if high < 128.0 { 256.0 - high } else { high };
            row["path"] = json!([{"by": [0, rows::number(up), 0]}]);
        }
        if kind == "destpathvator_trig" {
            row["tag"] = json!(tag);
        } else if let Some(fields) = row.as_object_mut() {
            fields.remove("tag");
        }
        pace(row, speed, wait);
    }
}

impl Hand for Lift {
    fn tick(&mut self, _: &mut Ui, desk: &mut Desk) {
        self.draw.remember(desk);
        Lift::dress(desk);
    }

    fn flat(&mut self, ui: &mut Ui, view: &Flat, touch: &Touch, desk: &mut Desk) {
        if let Some(drawn) = self.draw.flat(ui, view, touch, desk, "movers") {
            let ledge = [(0, true), (0, false), (2, true), (2, false)]
                .into_iter()
                .find_map(|(axis, up)| near::ledge(desk.doc.kept(), drawn.limits, axis, up))
                .filter(|top| view.kind == Kind::Top && *top > drawn.limits.1[1]);
            let path = match ledge {
                Some(top) => {
                    let up = rows::number(top - drawn.limits.1[1]);
                    Some(json!([{ "by": [0, up, 0] }]))
                }
                None => draft::row(desk).and_then(|r| r.get("path").cloned()),
            };
            let mut row = size::of_box("movers", drawn.limits, drawn.along);
            super::block::in_hand(desk, &mut row);
            if let Some(path) = path {
                row["path"] = path;
            }
            draft::begin(desk, "movers", row);
            Lift::dress(desk);
            draft::warns(desk);
        }
    }

    fn drop(&mut self, desk: &mut Desk) {
        self.draw.stop();
        draft::keep(desk);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_way_and_the_speed_give_the_time() {
        let mut row = json!({"path": [{"by": [0, 256, 0]}, {"by": [512, 256, 0], "wait": 9}]});
        pace(&mut row, 128.0, 3.0);
        assert_eq!(
            row["path"],
            json!([
                {"by": [0, 256, 0], "seconds": 2, "wait": 3},
                {"by": [512, 256, 0], "seconds": 4, "wait": 3}
            ])
        );
    }
}
