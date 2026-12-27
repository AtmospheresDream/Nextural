use super::size::{Flat, corners, list, point, value};
use serde_json::{Map, Value};

const COMPASS: [&str; 4] = ["north", "east", "south", "west"];
const MOST: usize = 32;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Spot {
    Corner(usize),
    Wall(usize, Flat),
}

fn around(kind: &str, row: &Value) -> Option<Vec<Flat>> {
    if !matches!(kind, "rooms" | "blocks" | "pits") || row.get("parts").is_some() {
        return None;
    }
    if let Some(all) = corners(row) {
        return (value(row, "turn", 0.0) == 0.0).then_some(all);
    }
    let (a, b) = (point(row, "min")?, point(row, "max")?);
    (value(row, "turn", 0.0) == 0.0)
        .then(|| vec![[a[0], a[2]], [b[0], a[2]], [b[0], b[2]], [a[0], b[2]]])
}

fn far(p: Flat, q: Flat) -> f64 {
    (p[0] - q[0]).hypot(p[1] - q[1])
}

fn onto(p: Flat, a: Flat, b: Flat) -> Flat {
    let way = [b[0] - a[0], b[1] - a[1]];
    let long = way[0] * way[0] + way[1] * way[1];
    if long == 0.0 {
        return a;
    }
    let part = ((p[0] - a[0]) * way[0] + (p[1] - a[1]) * way[1]) / long;
    let part = part.clamp(0.0, 1.0);
    [a[0] + way[0] * part, a[1] + way[1] * part]
}

pub fn near(kind: &str, row: &Value, at: Flat, reach: f64) -> Option<Spot> {
    let all = around(kind, row)?;
    let least = |list: Vec<(f64, Spot)>| {
        let near = list.into_iter().filter(|s| s.0 <= reach);
        near.min_by(|a, b| a.0.total_cmp(&b.0)).map(|s| s.1)
    };
    let points = all.iter().enumerate();
    let points = points.map(|(i, c)| (far(*c, at), Spot::Corner(i)));
    least(points.collect()).or_else(|| {
        let walls = (0..all.len()).map(|i| {
            let p = onto(at, all[i], all[(i + 1) % all.len()]);
            (far(p, at), Spot::Wall(i, p))
        });
        least(walls.collect())
    })
}

pub fn can_take(kind: &str, row: &Value) -> bool {
    around(kind, row).is_some_and(|all| all.len() > 3)
}

pub fn can_add(kind: &str, row: &Value) -> bool {
    around(kind, row).is_some_and(|all| all.len() < MOST)
}

fn number(name: &str) -> Option<usize> {
    let own = COMPASS.iter().position(|c| *c == name);
    own.or_else(|| name.strip_prefix("wall")?.parse().ok())
}

fn write(row: &mut Value, all: &[Flat], to: impl Fn(usize) -> Vec<usize>) {
    let ends = point(row, "min").zip(point(row, "max"));
    let Some(fields) = row.as_object_mut() else {
        return;
    };
    if let Some((min, max)) = ends.filter(|_| !fields.contains_key("corners")) {
        fields.insert("bottom".into(), super::rows::number(min[1]));
        fields.insert("top".into(), super::rows::number(max[1]));
        fields.remove("min");
        fields.remove("max");
    }
    fields.insert("corners".into(), all.iter().map(|c| list(c)).collect());
    if let Some(faces) = fields.get_mut("faces").and_then(Value::as_object_mut) {
        let mut new = Map::new();
        for (name, look) in std::mem::take(faces) {
            match number(&name) {
                Some(i) => {
                    for k in to(i) {
                        new.insert(format!("wall{k}"), look.clone());
                    }
                }
                None => {
                    new.insert(name, look);
                }
            }
        }
        *faces = new;
    }
}

pub fn add(kind: &str, row: &mut Value, wall: usize, at: Flat) -> Option<usize> {
    let mut all = around(kind, row).filter(|a| wall < a.len() && a.len() < MOST)?;
    all.insert(wall + 1, at);
    write(row, &all, |i| match i.cmp(&wall) {
        std::cmp::Ordering::Less => vec![i],
        std::cmp::Ordering::Equal => vec![i, i + 1],
        std::cmp::Ordering::Greater => vec![i + 1],
    });
    Some(wall + 1)
}

pub fn take(kind: &str, row: &mut Value, corner: usize) -> bool {
    let Some(mut all) = around(kind, row).filter(|a| corner < a.len() && a.len() > 3) else {
        return false;
    };
    all.remove(corner);
    let count = all.len();
    write(row, &all, |i| match i {
        i if i == corner => vec![],
        i if i > corner => vec![(i - 1).min(count - 1)],
        i => vec![i],
    });
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn room() -> Value {
        json!({"name": "a", "min": [0, 0, 0], "max": [512, 256, 512],
            "faces": {"east": {"texture": "t1"}, "south": {"texture": "t2"}, "floor": {"texture": "t3"}}})
    }

    #[test]
    fn a_new_corner_keeps_the_looks_of_the_walls() {
        let mut row = room();
        let at = near("rooms", &row, [500.0, 256.0], 20.0);
        assert_eq!(at, Some(Spot::Wall(1, [512.0, 256.0])));
        assert_eq!(add("rooms", &mut row, 1, [640.0, 256.0]), Some(2));
        assert_eq!(
            row,
            json!({"name": "a", "bottom": 0, "top": 256,
                "corners": [[0, 0], [512, 0], [640, 256], [512, 512], [0, 512]],
                "faces": {"wall1": {"texture": "t1"}, "wall2": {"texture": "t1"},
                    "wall3": {"texture": "t2"}, "floor": {"texture": "t3"}}})
        );
        assert!(take("rooms", &mut row, 2));
        assert_eq!(
            row["corners"],
            json!([[0, 0], [512, 0], [512, 512], [0, 512]])
        );
        assert_eq!(row["faces"]["wall1"]["texture"], "t1");
        assert_eq!(row["faces"]["wall2"]["texture"], "t2");
        assert!(row["faces"].get("wall3").is_none());
    }

    #[test]
    fn three_corners_stay() {
        let mut row = json!({"corners": [[0, 0], [64, 0], [0, 64]], "bottom": 0, "top": 64});
        assert!(!can_take("blocks", &row));
        assert!(!take("blocks", &mut row, 0));
        assert_eq!(
            near("blocks", &row, [66.0, 1.0], 8.0),
            Some(Spot::Corner(1))
        );
        assert_eq!(near("lights", &row, [0.0, 0.0], 8.0), None);
    }
}
