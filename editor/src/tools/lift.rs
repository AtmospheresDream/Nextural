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

fn landing(plan: &Value, own: size::Limits) -> Option<f64> {
    let above = |top: &f64| *top > own.1[1] && *top <= own.0[1] + 2048.0;
    let blocks = [(0, true), (0, false), (2, true), (2, false)]
        .into_iter()
        .filter_map(|(axis, up)| near::ledge(plan, own, axis, up));
    let windows = plan
        .get("windows")
        .and_then(Value::as_array)
        .into_iter()
        .flatten();
    let balconies = windows.enumerate().filter_map(|(i, window)| {
        if rows::word(window, "glass") != "none" || window["sill"] != 0 {
            return None;
        }
        let (side, centre) = rows::opening(plan, &crate::plan::Place::row("windows", i))?;
        let half = size::value(window, "width", 256.0) * 0.5;
        if own.0[side] >= centre + half || own.1[side] <= centre - half {
            return None;
        }
        let room = |key| size::limits("rooms", rows::room(plan, rows::word(window, key))?);
        let (a, b) = (room("from")?, room("to")?);
        let (low, high) = if a.0[1] < b.0[1] { (a, b) } else { (b, a) };
        let axis = 2 - side;
        let edge = if low.1[axis] <= high.0[axis] {
            low.1[axis]
        } else {
            low.0[axis]
        };
        let beside = own.0[axis] <= edge + 1.0 && own.1[axis] >= edge - 1.0;
        (beside && own.0[1] >= low.0[1] && own.0[1] < low.1[1]).then_some(high.0[1])
    });
    blocks.chain(balconies).filter(above).min_by(f64::total_cmp)
}

impl Lift {
    fn dress(desk: &mut Desk) {
        let kind = KINDS[desk.strip.lift.min(KINDS.len() - 1)].0;
        let (speed, wait) = (desk.strip.speed, desk.strip.wait);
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
            row["tag"] = json!(rows::free_tag(desk.doc.kept(), desk.script.code.sent()));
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
            let ledge = (view.kind == Kind::Top)
                .then(|| landing(desk.doc.kept(), drawn.limits))
                .flatten();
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
    #[allow(clippy::unwrap_used)]
    fn a_lift_leaves_the_scripts_signal_free() {
        use std::fs;
        let root = std::env::temp_dir().join(format!("quarry-lift-{}", std::process::id()));
        let folder = root.join("mod");
        fs::create_dir_all(folder.join("scripts")).unwrap();
        fs::write(
            folder.join("mod.txt"),
            "script = scripts/main.luau\n[map a]\n",
        )
        .unwrap();
        fs::write(
            folder.join("scripts/main.luau"),
            r#"on("map_start", function() world.trigger("1") end)"#,
        )
        .unwrap();
        fs::write(folder.join("plan.json"), "{}").unwrap();
        let mut desk = Desk {
            doc: crate::doc::Doc::at(root.join("home")),
            ..Desk::default()
        };
        desk.doc.open(&folder.join("plan.json")).unwrap();
        crate::code::tick(&mut desk, "scripts/main.luau");
        desk.strip.lift = 2;
        for tag in [i64::MAX, 0] {
            desk.doc
                .change("Set tag", |p| p["actors"] = json!([{"tag":tag}]));
            desk.column.fresh = Some((rows::next(desk.doc.kept(), "movers"), json!({})));
            Lift::dress(&mut desk);
            assert_eq!(desk.column.fresh.as_ref().unwrap().1["tag"], 2);
        }
        desk.doc.change("Switch", |p| {
            p["actors"] = json!([{"tag":1},{"kind":"switch_8","set":{"dtag":"2"}}]);
        });
        Lift::dress(&mut desk);
        assert_eq!(desk.column.fresh.as_ref().unwrap().1["tag"], 3);
        desk.doc.end();
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_lift_stops_level_with_the_balcony() {
        let plan = json!({
            "rooms":[{"name":"hall","min":[-512,0,-512],"max":[512,768,512]},
                     {"name":"gallery","min":[640,320,-256],"max":[1152,704,256]}],
            "windows":[{"from":"hall","to":"gallery","sill":0,"glass":"none"}]
        });
        assert_eq!(
            landing(&plan, ([256., 0., -128.], [512., 16., 128.])),
            Some(320.)
        );
        assert_eq!(landing(&plan, ([256., 0., 256.], [512., 16., 512.])), None);
    }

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
