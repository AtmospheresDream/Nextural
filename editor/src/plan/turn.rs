use super::rows::{self, number, word};
use super::size::{corners, list, middle, point, points, spun, spun_about, value};
use nxmap::Place;
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum How {
    Turn(f64),
    Across,
    Deep,
}

#[derive(Clone, Copy)]
struct Move {
    how: How,
    about: [f64; 2],
}

impl How {
    fn way(self, v: [f64; 3]) -> [f64; 3] {
        match self {
            How::Turn(by) => spun(v, by),
            How::Across => [-v[0], v[1], v[2]],
            How::Deep => [v[0], v[1], -v[2]],
        }
    }

    fn spin(self, v: [f64; 3]) -> [f64; 3] {
        match self {
            How::Turn(by) => spun(v, by),
            How::Across => [v[0], -v[1], -v[2]],
            How::Deep => [-v[0], -v[1], v[2]],
        }
    }

    fn angle(self, angle: f64) -> f64 {
        match self {
            How::Turn(by) => angle + by,
            How::Across => -angle,
            How::Deep => 180.0 - angle,
        }
    }

    fn own_turn(self, angle: f64) -> f64 {
        match self {
            How::Turn(by) => angle + by,
            How::Across | How::Deep => -angle,
        }
    }

    fn is_square(self) -> bool {
        !matches!(self, How::Turn(by) if by.rem_euclid(90.0) != 0.0)
    }

    fn is_flip(self) -> bool {
        !matches!(self, How::Turn(_))
    }
}

pub fn even(angle: f64) -> f64 {
    let angle = angle.rem_euclid(360.0);
    if angle > 180.0 { angle - 360.0 } else { angle }
}

const COMPASS: [(&str, [f64; 3]); 4] = [
    ("north", [0.0, 0.0, -1.0]),
    ("east", [1.0, 0.0, 0.0]),
    ("south", [0.0, 0.0, 1.0]),
    ("west", [-1.0, 0.0, 0.0]),
];

fn rename(row: &mut Value, to: impl Fn(&str) -> Option<&'static str>) {
    if let Some(faces) = row.get_mut("faces").and_then(Value::as_object_mut) {
        *faces = std::mem::take(faces)
            .into_iter()
            .map(|(name, look)| (to(&name).map_or(name, str::to_owned), look))
            .collect();
    }
}

fn set_angle(row: &mut Value, key: &str, angle: f64) {
    let angle = if value(row, key, 0.0) > 180.0 {
        angle.rem_euclid(360.0)
    } else {
        even(angle)
    };
    if angle == 0.0 && row.get(key).is_none() {
        return;
    }
    row[key] = number(angle);
}

impl Move {
    fn point(&self, p: [f64; 3]) -> [f64; 3] {
        let [x, z] = self.about;
        let q = self.how.way([p[0] - x, p[1], p[2] - z]);
        [q[0] + x, q[1], q[2] + z]
    }

    fn flat(&self, p: [f64; 2]) -> [f64; 2] {
        let q = self.point([p[0], 0.0, p[1]]);
        [q[0], q[2]]
    }

    fn shape(&self, kind: &str, row: &mut Value) {
        let own = value(row, "turn", 0.0);
        if let Some(mut all) = corners(row) {
            if own != 0.0 {
                let flat = all.iter().map(|c| [c[0], 0.0, c[1]]);
                let [x, _, z] = super::size::around(flat).map(middle).unwrap_or_default();
                for c in &mut all {
                    let q = spun([c[0] - x, 0.0, c[1] - z], own);
                    *c = [q[0] + x, q[2] + z];
                }
                if let Some(fields) = row.as_object_mut() {
                    fields.remove("turn");
                }
            }
            row["corners"] = all.iter().map(|c| list(&self.flat(*c))).collect();
            return;
        }
        let (Some(min), Some(max)) = (point(row, "min"), point(row, "max")) else {
            return;
        };
        let stands = own == 0.0 && self.how.is_square();
        if stands {
            let (p, q) = (self.point(min), self.point(max));
            row["min"] = list(&[0, 1, 2].map(|i| p[i].min(q[i])));
            row["max"] = list(&[0, 1, 2].map(|i| p[i].max(q[i])));
        } else {
            let old = middle((min, max));
            let new = self.point(old);
            let by = [0, 1, 2].map(|i| new[i] - old[i]);
            row["min"] = list(&[0, 1, 2].map(|i| min[i] + by[i]));
            row["max"] = list(&[0, 1, 2].map(|i| max[i] + by[i]));
            if matches!(kind, "blocks" | "movers") {
                set_angle(row, "turn", self.how.own_turn(own));
            }
        }
        if stands || self.how.is_flip() {
            rename(row, |name| {
                let way = COMPASS.iter().find(|c| c.0 == name)?.1;
                let now = self.how.way(way);
                COMPASS.iter().find(|c| c.1 == now).map(|c| c.0)
            });
        }
    }

    fn row(&self, kind: &str, row: &mut Value) {
        for key in ["at", "from", "to", "pivot"] {
            if let Some(p) = point(row, key) {
                row[key] = list(&self.point(p));
            }
        }
        if let Some(all) = points(row) {
            row["points"] = all.iter().map(|p| list(&self.point(*p))).collect();
        }
        self.shape(kind, row);
        match kind {
            "start" | "exit" | "actors" | "props" if row.get("at").is_some() => {
                set_angle(row, "angle", self.how.angle(value(row, "angle", 0.0)));
            }
            "pillars" => {
                let part = 360.0 / value(row, "sides", 8.0).max(1.0);
                let turn = self.how.own_turn(value(row, "turn", 0.0));
                let turn = turn.rem_euclid(part);
                set_angle(row, "turn", if part - turn < 1e-6 { 0.0 } else { turn });
            }
            "stairs" | "ramps" | "walls" if self.how.is_flip() => rename(row, |name| match name {
                "left" => Some("right"),
                "right" => Some("left"),
                _ => None,
            }),
            "movers" => self.mover(row),
            _ => {}
        }
    }

    fn mover(&self, row: &mut Value) {
        let faces = ["conveyor", "swingdoor", "wooddoor", "rotdoor"];
        if row.get("angle").is_some() || faces.contains(&word(row, "kind")) {
            set_angle(row, "angle", self.how.angle(value(row, "angle", 0.0)));
        }
        if let Some(axis) = point(row, "axis") {
            row["axis"] = list(&self.how.spin(axis));
        }
        for stop in row
            .get_mut("path")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            if let Some(by) = point(stop, "by") {
                stop["by"] = list(&self.how.way(by));
            }
            if let Some(turn) = point(stop, "turn") {
                stop["turn"] = list(&self.how.spin(turn));
            }
        }
        if let Some(parts) = row.get_mut("parts").and_then(Value::as_object_mut) {
            for (kind, list) in parts {
                for part in list.as_array_mut().into_iter().flatten() {
                    self.row(kind, part);
                }
            }
        }
    }
}

fn has_no_side(place: &Place, row: &Value) -> bool {
    match place.list {
        "lights" | "trims" => true,
        "exit" => row.get("at").is_none() && row.get("min").is_none(),
        _ => rows::is_way(place),
    }
}

pub fn can_turn(plan: &Value, all: &[Place]) -> [bool; 3] {
    let found = all.iter().filter_map(|p| Some((p, rows::row(plan, p)?)));
    let (plain, firm): (Vec<_>, Vec<_>) = found.partition(|(p, row)| has_no_side(p, row));
    let lamps = plain.iter().filter(|p| p.0.list == "lights").count();
    let any = !firm.is_empty() || lamps > 1;
    let loose =
        !firm.is_empty() && firm.iter().all(|(p, _)| p.list == "hulls") && lamps == plain.len();
    [loose, any, loose]
}

pub fn tilt(plan: &mut Value, all: &[Place], about: [f64; 3], axis: usize, by: f64) {
    let to = |p: [f64; 3]| {
        let q = spun_about([0, 1, 2].map(|i| p[i] - about[i]), axis, by);
        [0, 1, 2].map(|i| about[i] + q[i])
    };
    for place in all {
        let Some(row) = rows::row_mut(plan, place) else {
            continue;
        };
        if let Some(at) = point(row, "at") {
            row["at"] = list(&to(at));
        }
        if let Some(all) = points(row) {
            row["points"] = all.iter().map(|p| list(&to(*p))).collect();
        }
    }
}

pub fn turns_freely(plan: &Value, all: &[Place]) -> bool {
    all.iter().all(|place| {
        let row = rows::row(plan, place);
        !matches!(place.list, "triggers" | "doors" | "windows" | "corridors")
            && !(matches!(place.list, "rooms" | "pits" | "exit")
                && row.is_some_and(|r| r.get("min").is_some()))
    })
}

pub fn turn(plan: &mut Value, all: &[Place], about: [f64; 2], how: How) {
    let to = Move { how, about };
    let rooms: Vec<String> = all
        .iter()
        .filter(|p| p.list == "rooms")
        .filter_map(|p| Some(word(rows::row(plan, p)?, "name").to_owned()))
        .collect();
    let mut ways = vec![];
    for place in rows::places(plan) {
        let Some(way) = rows::row(plan, &place).filter(|_| rows::is_way(&place)) else {
            continue;
        };
        if !["from", "to"]
            .iter()
            .all(|k| rooms.iter().any(|r| r == word(way, k)))
        {
            continue;
        }
        let Some((axis, at)) = rows::opening(plan, &place) else {
            continue;
        };
        let spot = |at: f64| {
            let mut p = [about[0], 0.0, about[1]];
            p[axis] = at;
            p
        };
        let (now, next) = (to.point(spot(at)), to.point(spot(at + 1.0)));
        let side = if (now[0] - next[0]).abs() > 0.5 { 0 } else { 2 };
        ways.push((place, now[side], next[side] < now[side]));
    }
    for place in all.iter().filter(|p| !rows::is_way(p)) {
        if let Some(row) = rows::row_mut(plan, place) {
            to.row(place.list, row);
        }
    }
    for (place, across, turned) in ways {
        let Some(way) = rows::row_mut(plan, &place) else {
            continue;
        };
        if way.get("across").is_some() {
            way["across"] = number(across);
        }
        let swings = ["swingdoor", "wooddoor", "rotdoor"].contains(&word(way, "kind"));
        if turned && (swings || way.get("hinge").is_some()) {
            let right = word(way, "hinge") == "right";
            way["hinge"] = json!(if right { "left" } else { "right" });
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::plan::size::around;

    fn plan() -> Value {
        json!({
            "start": {"at": [100, 0, 50], "angle": 90},
            "rooms": [
                {"name": "a", "min": [0, 0, 0], "max": [512, 256, 1024], "faces": {"north": {"texture": "tile1"}, "floor": {"texture": "tile2"}}},
                {"name": "b", "min": [640, 0, 256], "max": [1152, 256, 1024]}
            ],
            "doors": [{"from": "a", "to": "b", "across": 400, "kind": "swingdoor"}],
            "blocks": [{"min": [0, 0, 0], "max": [64, 64, 128], "turn": 30}],
            "stairs": [{"from": [0, 0, 0], "to": [256, 128, 0], "faces": {"left": {"texture": "tile3"}}}],
            "pillars": [{"at": [32, 0, 32], "sides": 8}],
            "hulls": [{"points": [[0, 0, 0], [64, 0, 0], [0, 64, 0], [0, 0, 64]]}],
            "movers": [{"kind": "vator", "min": [0, 0, 0], "max": [128, 16, 64], "path": [{"by": [0, 0, -256]}]}],
            "lights": [{"at": [10, 20, 30]}],
            "actors": [{"kind": "beast_gunbot", "at": [64, 0, 64]}]
        })
    }

    #[test]
    fn four_quarters_bring_everything_back() {
        let mut now = plan();
        let all = rows::places(&now);
        for _ in 0..4 {
            turn(&mut now, &all, [300.0, 200.0], How::Turn(90.0));
        }
        let was = plan();
        for key in ["start", "rooms", "stairs", "hulls", "lights"] {
            assert_eq!(now[key], was[key], "{key}");
        }
        assert_eq!(now["doors"][0]["across"], json!(400));
        assert_eq!(now["doors"][0].get("hinge"), Some(&json!("left")));
        assert_eq!(now["blocks"], was["blocks"]);
        assert_eq!(now["movers"], was["movers"]);
    }

    #[test]
    fn only_things_that_fit_can_be_turned_or_tilted() {
        let plan = plan();
        let can = |all: &[Place]| can_turn(&plan, all);
        let row = Place::row;
        assert_eq!(can(&[row("hulls", 0)]), [true; 3]);
        assert_eq!(can(&[row("hulls", 0), row("lights", 0)]), [true; 3]);
        for list in ["rooms", "blocks", "stairs", "actors", "movers"] {
            assert_eq!(can(&[row(list, 0)]), [false, true, false], "{list}");
        }
        for list in ["doors", "lights"] {
            assert_eq!(can(&[row(list, 0)]), [false; 3], "{list}");
        }
        assert_eq!(
            can(&[row("lights", 0), row("blocks", 0)]),
            [false, true, false]
        );
    }

    #[test]
    fn a_tilted_solid_stays_whole() {
        for axis in 0..3 {
            let mut now = plan();
            let all = [Place::row("hulls", 0)];
            for _ in 0..4 {
                tilt(&mut now, &all, [32.0; 3], axis, 90.0);
            }
            assert_eq!(now["hulls"], plan()["hulls"]);
            tilt(&mut now, &all, [32.0; 3], axis, 15.0);
            let old = nxmap::geometry(&plan()).problems.len();
            assert_eq!(nxmap::geometry(&now).problems.len(), old);
        }
    }

    #[test]
    fn a_turned_map_is_the_same_map_seen_from_the_side() {
        let was = plan();
        for how in [
            How::Turn(90.0),
            How::Turn(180.0),
            How::Turn(-90.0),
            How::Across,
            How::Deep,
        ] {
            let mut now = plan();
            let all = rows::places(&now);
            turn(&mut now, &all, [0.0, 0.0], how);
            let (a, b) = (nxmap::geometry(&was), nxmap::geometry(&now));
            assert_eq!(
                b.problems.len(),
                a.problems.len(),
                "{how:?} {:?}",
                b.problems
            );
            assert_eq!(a.solids.len(), b.solids.len());
            for (old, new) in a.solids.iter().zip(&b.solids) {
                let want = around(old.faces.iter().flatten().map(|p| how.way(*p))).unwrap();
                let near = |p: [f64; 3], q: [f64; 3]| (0..3).all(|i| (p[i] - q[i]).abs() < 0.01);
                assert!(
                    near(want.0, new.min) && near(want.1, new.max),
                    "{how:?} {}",
                    old.place
                );
            }
        }
    }

    #[test]
    fn sides_and_angles_go_along() {
        let mut now = plan();
        let all = rows::places(&now);
        turn(&mut now, &all, [0.0, 0.0], How::Turn(90.0));
        assert_eq!(now["rooms"][0]["faces"]["west"]["texture"], "tile1");
        assert_eq!(now["rooms"][0]["faces"]["floor"]["texture"], "tile2");
        assert_eq!(now["start"]["angle"], 180);
        assert_eq!(now["actors"][0]["angle"], 90);
        assert_eq!(now["movers"][0]["path"][0]["by"], json!([-256, 0, 0]));
        assert!(now["pillars"][0].get("turn").is_none());
        turn(&mut now, &all, [0.0, 0.0], How::Across);
        assert_eq!(now["start"]["angle"], 180);
        assert_eq!(now["actors"][0]["angle"], -90);
        assert_eq!(now["rooms"][0]["faces"]["east"]["texture"], "tile1");
        assert_eq!(now["stairs"][0]["faces"]["right"]["texture"], "tile3");
    }

    #[test]
    fn an_angle_stays_in_the_form_it_had() {
        for (was, by, now) in [
            (270, 30, 300),
            (270, 150, 60),
            (-90, 30, -60),
            (90, 180, -90),
        ] {
            let mut plan = json!({"start": {"at": [0, 0, 0], "angle": was}});
            let all = [Place {
                list: "start",
                index: None,
                part: None,
            }];
            turn(&mut plan, &all, [0.0; 2], How::Turn(f64::from(by)));
            assert_eq!(plan["start"]["angle"], json!(now), "{was} {by}");
        }
    }

    #[test]
    fn a_block_turns_by_any_angle_and_a_room_does_not() {
        let mut now = json!({"blocks": [{"min": [0, 0, 0], "max": [64, 64, 128]}], "rooms": [{"min": [0, 0, 0], "max": [1, 1, 1]}]});
        let block = Place::row("blocks", 0);
        assert!(turns_freely(&now, &[block]) && !turns_freely(&now, &[Place::row("rooms", 0)]));
        turn(&mut now, &[block], [32.0, 64.0], How::Turn(15.0));
        assert_eq!(
            now["blocks"][0],
            json!({"min": [0, 0, 0], "max": [64, 64, 128], "turn": 15})
        );
    }
}
