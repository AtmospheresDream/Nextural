use crate::desk::Desk;
use crate::plan::kinds::{self, Group};
use crate::plan::{Place, rows};
use crate::view::pick;
use nxmap::{Geometry, Problem, Weight};
use serde_json::Value;

const ON: f64 = 16.0;

struct Foot {
    place: Place,
    at: [f64; 3],
    hangs: bool,
}

fn foot(place: Place, row: &Value) -> Option<Foot> {
    if !matches!(place.list, "actors" | "triggers" | "start" | "exit")
        || !rows::word(row, "link").is_empty()
    {
        return None;
    }
    let two = |key: &str| rows::numbers::<3>(row.get(key));
    let at = two("at").or_else(|| {
        let (min, max) = (two("min")?, two("max")?);
        let mid = |i: usize| f64::midpoint(min[i], max[i]);
        Some([mid(0), min[1].min(max[1]), mid(2)])
    })?;
    let hangs = place.list == "exit" || rows::word(row, "kind").starts_with("switch_");
    Some(Foot { place, at, hangs })
}

fn lift(foot: &Foot, old: &[[f64; 2]], new: &[[f64; 2]]) -> f64 {
    let high = foot.at[1];
    let below = old.iter().rev().find(|f| f[0] <= high + 1.0);
    let from = below.map_or(high, |f| f[0]);
    let stands = foot.hangs || below.is_some() && high - from <= ON;
    if !stands && new.iter().any(|[low, roof]| high >= *low && high < *roof) {
        return 0.0;
    }
    let far = |f: &&[f64; 2]| (f[0] - from).abs();
    let to = new.iter().min_by(|a, b| far(a).total_cmp(&far(b)));
    to.map_or(0.0, |f| f[0] - from)
}

pub fn lifts(desk: &Desk, by: [f64; 3]) -> Vec<(Place, f64)> {
    let chosen = desk.doc.chosen();
    let loose = |p: &Place| matches!(p.list, "actors" | "triggers" | "start" | "exit" | "lights");
    if by[1] != 0.0 || !chosen.iter().all(loose) {
        return vec![];
    }
    let plan = desk.doc.kept();
    let feet = chosen.iter();
    let feet: Vec<Foot> = feet.filter_map(|p| foot(*p, rows::row(plan, p)?)).collect();
    let old = feet.iter().map(|f| [f.at[0], f.at[2]]);
    let new = feet.iter().map(|f| [f.at[0] + by[0], f.at[2] + by[2]]);
    let spots: Vec<[f64; 2]> = old.chain(new).collect();
    let floors = pick::floors(&desk.live.shape.geometry, &spots);
    let (old, new) = floors.split_at(feet.len());
    let each = feet.iter().zip(old.iter().zip(new));
    each.map(|(foot, (old, new))| (foot.place, lift(foot, old, new)))
        .filter(|l| l.1 != 0.0)
        .collect()
}

const JUMP: f64 = 145.0;

fn falls(place: &Place, row: &Value) -> bool {
    if matches!(place.list, "start" | "exit") {
        return place.list == "start";
    }
    let kind = kinds::of(place.list, rows::word(row, "kind"));
    kind.is_some_and(|k| match k.group {
        Group::Weapons | Group::Pickups => true,
        Group::Enemies => {
            kinds::family(k) == "On the ground"
                && !["Hangs", "climb", "Climb", "wall", "mine"]
                    .iter()
                    .any(|w| k.says.contains(w))
        }
        _ => false,
    })
}

pub fn hanging(plan: &Value, geometry: &Geometry) -> Vec<Problem> {
    let all = rows::places(plan);
    let feet = all.iter().filter_map(|p| {
        let row = rows::row(plan, p)?;
        falls(p, row).then(|| foot(*p, row)).flatten()
    });
    let feet: Vec<Foot> = feet.collect();
    let spots: Vec<[f64; 2]> = feet.iter().map(|f| [f.at[0], f.at[2]]).collect();
    let floors = pick::floors(geometry, &spots);
    let each = feet.iter().zip(&floors);
    each.filter_map(|(foot, floors)| {
        let below = floors.iter().rev().find(|f| f[0] <= foot.at[1] + 1.0)?;
        let high = (foot.at[1] - below[0]).round();
        (high > JUMP).then(|| Problem {
            weight: Weight::Warning,
            code: "thing-hangs",
            message: format!("hangs {high} above the floor; a jump is {JUMP} high"),
            at: Some(foot.at.map(|v| v as f32)),
            place: Some(foot.place),
            key: String::new(),
        })
    })
    .collect()
}

pub fn put(plan: &mut Value, lifts: &[(Place, f64)]) {
    for (place, up) in lifts {
        if let Some(row) = rows::row_mut(plan, place) {
            rows::shift(row, [0.0, *up, 0.0]);
        }
    }
}

pub fn says(lifts: &[(Place, f64)]) -> String {
    match lifts {
        [(_, up)] => format!(", up {}", super::grips::signed(*up)),
        _ => String::new(),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::plan::mend;
    use serde_json::json;

    fn plan() -> Value {
        json!({
            "rooms": [
                {"name": "up", "min": [0, 256, 0], "max": [512, 640, 512]},
                {"name": "low", "min": [512, 0, 0], "max": [1536, 640, 512]}
            ],
            "blocks": [{"min": [1024, 128, 0], "max": [1280, 160, 512]}],
            "start": {"at": [64, 256, 64], "angle": 0},
            "actors": [{"kind": "food_soda", "at": [256, 256, 256]}]
        })
    }

    fn moved(at: [f64; 3], to: [f64; 2]) -> f64 {
        let floors = pick::floors(&nxmap::geometry(&plan()), &[[at[0], at[2]], to]);
        let place = Place::row("actors", 0);
        let row = json!({"kind": "food_soda", "at": at});
        at[1] + lift(&foot(place, &row).unwrap(), &floors[0], &floors[1])
    }

    #[test]
    fn a_thing_keeps_its_feet_on_the_floor() {
        let soda = [256.0, 256.0, 256.0];
        assert_eq!(moved(soda, [700.0, 256.0]), 0.0, "into the lower room");
        assert_eq!(moved([700.0, 0.0, 256.0], [256.0, 256.0]), 256.0, "back up");
        assert_eq!(moved([700.0, 0.0, 256.0], [1100.0, 256.0]), 0.0, "below it");
        assert_eq!(moved(soda, [1100.0, 256.0]), 160.0, "the nearest floor");
        assert_eq!(moved(soda, [300.0, 300.0]), 256.0);
        assert_eq!(moved(soda, [9000.0, 256.0]), 256.0, "no floor there");
        assert_eq!(moved([256.0, 400.0, 256.0], [700.0, 256.0]), 400.0, "hung");
        assert_eq!(moved([700.0, 100.0, 256.0], [256.0, 256.0]), 356.0, "solid");
    }

    #[test]
    fn a_thing_high_up_is_told_and_put_down() {
        let mut plan = plan();
        assert!(hanging(&plan, &nxmap::geometry(&plan)).is_empty());
        plan["actors"][0]["at"] = json!([700, 256, 256]);
        let found = hanging(&plan, &nxmap::geometry(&plan));
        assert_eq!(found.len(), 1);
        assert_eq!(
            mend::words(&found[0]),
            "Hangs 256 above the floor. A jump is 145 high."
        );
        mend::repair(&mut plan, &found[0], &[].into());
        assert_eq!(plan["actors"][0]["at"], json!([700, 0, 256]));
    }
}
