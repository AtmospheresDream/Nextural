use crate::plan::{Place, rows};
use nxmap::{Geometry, Solid, Stuff};
use serde_json::Value;

const SLACK: f64 = 1.0;

fn joins(a: &Solid, b: &Solid) -> bool {
    let over = |i: usize| a.max[i].min(b.max[i]) - a.min[i].max(b.min[i]);
    let all = [0, 1, 2].map(over);
    all.iter().all(|v| *v >= -SLACK) && all.iter().filter(|v| **v > SLACK).count() >= 2
}

fn is_glass(plan: &Value, place: &Place) -> bool {
    let open = |row: &Value| rows::word(row, "glass") == "none";
    place.list == "windows" && !rows::row(plan, place).is_some_and(open)
}

pub fn closed(plan: &Value, geometry: &Geometry) -> Vec<Place> {
    let start = plan
        .get("start")
        .and_then(|s| rows::numbers::<3>(s.get("at")));
    let Some(start) = start else {
        return vec![];
    };
    let whole = |place: Place| Place {
        part: None,
        ..place
    };
    let airs: Vec<&Solid> = geometry
        .solids
        .iter()
        .filter(|s| s.stuff == Stuff::Air && !is_glass(plan, &whole(s.place)))
        .collect();
    let holds =
        |s: &Solid| (0..3).all(|i| start[i] >= s.min[i] - 8.0 && start[i] <= s.max[i] + 8.0);
    let mut open: Vec<bool> = airs.iter().map(|s| holds(s)).collect();
    let mut next: Vec<usize> = (0..airs.len()).filter(|i| open[*i]).collect();
    if next.is_empty() {
        return vec![];
    }
    while let Some(at) = next.pop() {
        for (i, air) in airs.iter().enumerate() {
            let same = whole(air.place) == whole(airs[at].place);
            if !open[i] && (same || joins(airs[at], air)) {
                open[i] = true;
                next.push(i);
            }
        }
    }
    let rooms = airs
        .iter()
        .zip(open)
        .filter(|(s, open)| !open && s.place.list == "rooms");
    let mut out: Vec<Place> = rooms.map(|(s, _)| whole(s.place)).collect();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn shut(plan: &Value) -> Vec<Place> {
        closed(plan, &nxmap::geometry(plan))
    }

    #[test]
    fn a_room_without_a_door_has_no_way_in() {
        let mut plan = json!({
            "rooms": [
                {"name": "a", "min": [-512, 0, -512], "max": [512, 384, 512]},
                {"name": "b", "min": [640, 0, -512], "max": [1664, 384, 512]},
                {"name": "c", "min": [1600, 0, -512], "max": [2600, 384, 512]}
            ]
        });
        assert!(shut(&plan).is_empty(), "nobody starts yet");
        plan["start"] = json!({"at": [9000, 0, 0]});
        assert!(shut(&plan).is_empty(), "the start is in no room");
        plan["start"] = json!({"at": [0, 0, 0]});
        assert_eq!(
            shut(&plan),
            [Place::row("rooms", 1), Place::row("rooms", 2)]
        );
        plan["doors"] = json!([{"from": "a", "to": "b"}]);
        assert!(shut(&plan).is_empty(), "b and c overlap");
    }

    #[test]
    fn nobody_climbs_through_glass() {
        let mut plan = json!({
            "rooms": [
                {"name": "a", "min": [-512, 0, -512], "max": [512, 384, 512]},
                {"name": "b", "min": [640, 0, -512], "max": [1664, 384, 512]}
            ],
            "windows": [{"from": "a", "to": "b"}],
            "start": {"at": [0, 0, 0]}
        });
        assert_eq!(shut(&plan), [Place::row("rooms", 1)]);
        plan["windows"][0]["glass"] = json!("none");
        plan["windows"][0]["sill"] = json!(0);
        assert!(shut(&plan).is_empty());
    }
}
