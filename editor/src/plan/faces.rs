use super::{Place, rows};
use nxmap::{Lie, Sheet, Tailor};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap};

pub const KEYS: [&str; 8] = [
    "texture", "floor", "wall", "ceiling", "panel", "glass", "lamp", "edge",
];
const LAID: [&str; 4] = ["shift", "scale", "turn", "fit"];
const PARTS: [&str; 3] = ["floor", "wall", "ceiling"];
const AIRS: [&str; 6] = ["rooms", "pits", "tunnels", "corridors", "doors", "windows"];
const SIDED: [&str; 9] = [
    "rooms", "pits", "blocks", "stairs", "ramps", "pillars", "walls", "hulls", "props",
];
const USUAL: [&str; 3] = ["tile157", "tile514", "tile124"];

fn each(value: &mut Value, act: &mut dyn FnMut(&mut String)) {
    match value {
        Value::Object(fields) => {
            for (key, value) in fields.iter_mut() {
                match value {
                    Value::String(name) if KEYS.contains(&key.as_str()) => act(name),
                    Value::Object(_) | Value::Array(_) if !matches!(&**key, "editor" | "set") => {
                        each(value, act);
                    }
                    _ => {}
                }
            }
        }
        Value::Array(all) => all.iter_mut().for_each(|v| each(v, act)),
        _ => {}
    }
}

fn look(value: &Value, act: &mut dyn FnMut(&str)) {
    match value {
        Value::Object(fields) => {
            for (key, value) in fields {
                match value {
                    Value::String(name) if KEYS.contains(&key.as_str()) => act(name),
                    Value::Object(_) | Value::Array(_) if !matches!(&**key, "editor" | "set") => {
                        look(value, act);
                    }
                    _ => {}
                }
            }
        }
        Value::Array(all) => all.iter().for_each(|v| look(v, act)),
        _ => {}
    }
}

pub fn names(row: &Value) -> Vec<String> {
    let mut out = vec![];
    look(row, &mut |name| out.push(name.to_owned()));
    out
}

pub fn used(plan: &Value) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    look(plan, &mut |name| {
        if !name.is_empty() && name != "none" {
            *out.entry(name.to_owned()).or_insert(0) += 1;
        }
    });
    for (part, usual) in PARTS.iter().zip(USUAL) {
        let set = ["texture", part].map(|k| rows::word(plan, k));
        if set.iter().all(|w| w.is_empty()) && plan.get("rooms").is_some() {
            out.entry(usual.to_owned()).or_insert(1);
        }
    }
    out
}

pub fn replace(plan: &mut Value, from: &str, to: &str) -> usize {
    let mut count = 0;
    each(plan, &mut |name| {
        if name == from {
            to.clone_into(name);
            count += 1;
        }
    });
    if let Some(fields) = plan.as_object_mut().filter(|f| f.contains_key("rooms")) {
        for (part, usual) in PARTS.iter().zip(USUAL) {
            let set = ["texture", part].map(|k| fields.contains_key(k));
            if usual == from && set == [false; 2] {
                fields.insert((*part).into(), json!(to));
                count += 1;
            }
        }
    }
    count
}

pub fn part(normal: [f64; 3]) -> &'static str {
    match normal[1] {
        up if up > 0.5 => "floor",
        up if up < -0.5 => "ceiling",
        _ => "wall",
    }
}

fn faces(row: &mut Value) -> Option<&mut Map<String, Value>> {
    let fields = row.as_object_mut()?;
    let faces = fields.entry("faces").or_insert_with(|| json!({}));
    faces.as_object_mut()
}

fn tidy(row: &mut Value) {
    if let Some(fields) = row.as_object_mut()
        && let Some(faces) = fields.get_mut("faces").and_then(Value::as_object_mut)
    {
        faces.retain(|_, v| v.as_object().is_none_or(|o| !o.is_empty()));
        if faces.is_empty() {
            fields.remove("faces");
        }
    }
}

pub fn entry<'a>(plan: &'a Value, place: &Place, side: &str) -> Option<&'a Value> {
    rows::row(plan, place)?.get("faces")?.get(side)
}

fn with(plan: &mut Value, place: &Place, side: &str, act: impl FnOnce(&mut Map<String, Value>)) {
    let Some(row) = rows::row_mut(plan, place) else {
        return;
    };
    if let Some(faces) = faces(row) {
        let face = faces.entry(side).or_insert_with(|| json!({}));
        if let Some(face) = face.as_object_mut() {
            act(face);
        }
    }
    tidy(row);
}

pub fn inherits(plan: &Value, place: &Place, part: &str) -> Option<String> {
    let row = rows::row(plan, place)?;
    let of = |row: &Value| {
        let mut words = [part, "texture"].into_iter().map(|k| rows::word(row, k));
        words.find(|w| !w.is_empty()).map(str::to_owned)
    };
    let usual = || {
        let at = PARTS.iter().position(|p| *p == part)?;
        Some(USUAL[at].to_owned())
    };
    let room = AIRS.contains(&place.list);
    of(row).or_else(|| room.then(|| of(plan).or_else(usual)).flatten())
}

pub fn put(plan: &mut Value, place: &Place, (side, part): (&str, &str), texture: &str) {
    let same = inherits(plan, place, part).as_deref() == Some(texture);
    with(plan, place, side, |face| {
        if same {
            face.remove("texture");
        } else {
            face.insert("texture".into(), json!(texture));
        }
    });
}

pub fn take_off(plan: &mut Value, place: &Place, side: &str) {
    with(plan, place, side, |face| {
        face.remove("texture");
    });
}

pub fn put_whole(
    plan: &mut Value,
    place: &Place,
    key: &str,
    sides: &[(String, &'static str)],
    texture: &str,
) {
    let solid = !AIRS.contains(&place.list);
    let Some(row) = rows::row_mut(plan, place) else {
        return;
    };
    if let Some(faces) = row.get_mut("faces").and_then(Value::as_object_mut) {
        for (side, part) in sides {
            let face = faces.get_mut(side).and_then(Value::as_object_mut);
            if let Some(face) = face.filter(|_| solid || *part == key) {
                face.remove("texture");
            }
        }
    }
    tidy(row);
    let Some(fields) = row.as_object_mut() else {
        return;
    };
    let every = PARTS.contains(&key) && solid;
    let key = if every { "texture" } else { key };
    if every {
        for part in PARTS {
            fields.remove(part);
        }
    }
    fields.insert(key.into(), json!(texture));
}

pub fn put_entry(plan: &mut Value, place: &Place, side: &str, entry: Value) {
    with(plan, place, side, |face| {
        if let Value::Object(entry) = entry {
            *face = entry;
        }
    });
}

pub fn lay(plan: &mut Value, place: &Place, side: &str, laid: Value) {
    with(plan, place, side, |face| {
        for key in LAID {
            face.remove(key);
        }
        if let Value::Object(laid) = laid {
            face.extend(laid);
        }
    });
}

pub fn glows(plan: &Value, place: &Place, side: &str) -> Option<bool> {
    entry(plan, place, side)?.get("glows")?.as_bool()
}

pub fn set_emission(plan: &mut Value, place: &Place, side: &str, amount: Option<u16>) {
    with(plan, place, side, |face| {
        if let Some(value) = amount {
            face.insert("emission".into(), json!(value));
        } else {
            face.remove("emission");
        }
    });
}

pub fn set_glows(plan: &mut Value, place: &Place, side: &str, on: Option<bool>) {
    with(plan, place, side, |face| {
        match on {
            Some(on) => face.insert("glows".into(), json!(on)),
            None => face.remove("glows"),
        };
    });
}

pub fn set_finish(plan: &mut Value, place: &Place, side: &str, key: &str, value: Option<u8>) {
    with(plan, place, side, |face| {
        match value {
            Some(number) => face.insert(key.into(), json!(number)),
            None => face.remove(key),
        };
    });
}

pub struct Few {
    tailor: Tailor,
    places: HashMap<Place, Place>,
}

impl Few {
    pub fn new(plan: &Value, all: &[Place]) -> Few {
        let mut small = json!({});
        for key in ["texture", "floor", "wall", "ceiling", "scale", "scales"] {
            if let Some(value) = plan.get(key) {
                small[key] = value.clone();
            }
        }
        let mut places = HashMap::new();
        let whole = plan.get("scales").is_some() && all.iter().any(|p| p.list != "rooms");
        if let Some(rooms) = plan.get("rooms").filter(|_| whole) {
            small["rooms"] = rooms.clone();
        }
        for place in all
            .iter()
            .filter(|p| SIDED.contains(&p.list) && p.part.is_none())
        {
            let new = if whole && place.list == "rooms" {
                Some(*place)
            } else {
                let row = rows::row(plan, place).cloned();
                row.and_then(|r| rows::add(&mut small, place.list, r))
            };
            places.extend(new.map(|n| (*place, n)));
        }
        Few {
            tailor: Tailor::new(&small),
            places,
        }
    }

    pub fn names(&self, place: &Place) -> Vec<String> {
        let own = self.places.get(place);
        own.map_or(vec![], |p| self.tailor.names(*p))
    }

    pub fn sheets(&self, place: &Place, side: &str) -> Vec<Sheet> {
        let own = self.places.get(place);
        own.and_then(|p| self.tailor.sheets(*p, side).ok())
            .unwrap_or_default()
    }

    pub fn laid(&self, sheet: &Sheet, lie: &Lie) -> Option<Value> {
        self.tailor.laid(sheet, lie).ok()
    }
}

pub fn hold(old: &Few, after: &mut Value, all: &[Place], by: [f64; 3]) {
    if by == [0.0; 3] || old.places.is_empty() {
        return;
    }
    let new = Few::new(after, all);
    for place in all {
        for side in old.names(place) {
            let (Some(was), Some(is)) = (
                old.sheets(place, &side).into_iter().next(),
                new.sheets(place, &side).into_iter().next(),
            ) else {
                continue;
            };
            let lie = was.lie.moved(by);
            if !is.shows(&lie)
                && let Some(laid) = new.laid(&is, &lie)
            {
                lay(after, place, &side, laid);
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn plan() -> Value {
        json!({
            "wall": "tile315",
            "rooms": [{"name": "a", "min": [-512, 0, -512], "max": [512, 384, 512],
                "faces": {"north": {"texture": "sign", "shift": [8, 0]}}}],
            "blocks": [{"min": [0, 0, 0], "max": [64, 64, 64], "texture": "tile9", "floor": "sign"}],
            "doors": [{"from": "a", "to": "a", "panel": "bigdoor8", "frame": {"texture": "sign"}}],
            "actors": [{"kind": "x", "at": [0, 0, 0], "set": {"wall": "sign"}}],
            "windows": [{"from": "a", "to": "a", "glass": "none"}]
        })
    }

    const ROOM: Place = Place::row("rooms", 0);
    const BLOCK: Place = Place::row("blocks", 0);

    #[test]
    fn textures_are_counted_and_replaced_everywhere() {
        let mut plan = plan();
        let got = used(&plan);
        assert_eq!((got["sign"], got["tile315"], got["bigdoor8"]), (3, 1, 1));
        assert!(got.contains_key("tile157") && !got.contains_key("tile514"));
        assert!(!got.contains_key("none"));
        assert_eq!(replace(&mut plan, "sign", "new"), 3);
        assert_eq!(plan["blocks"][0]["floor"], "new");
        assert_eq!(plan["actors"][0]["set"]["wall"], "sign");
        assert_eq!(replace(&mut plan, "tile157", "new"), 1);
        assert_eq!(plan["floor"], "new");
    }

    #[test]
    fn a_texture_on_one_side_keeps_how_it_lies() {
        let mut plan = plan();
        put(&mut plan, &ROOM, ("north", "wall"), "tile1");
        assert_eq!(
            plan["rooms"][0]["faces"]["north"],
            json!({"texture": "tile1", "shift": [8, 0]})
        );
        put(&mut plan, &ROOM, ("north", "wall"), "tile315");
        put(&mut plan, &ROOM, ("floor", "floor"), "tile157");
        assert_eq!(
            plan["rooms"][0]["faces"],
            json!({"north": {"shift": [8, 0]}})
        );
        lay(&mut plan, &ROOM, "north", json!({}));
        assert!(plan["rooms"][0].get("faces").is_none());
    }

    #[test]
    fn a_texture_on_the_whole_thing_covers_every_side() {
        let mut plan = plan();
        let sides = [("north".to_owned(), "wall"), ("floor".to_owned(), "floor")];
        put_whole(&mut plan, &ROOM, "wall", &sides, "tile2");
        assert_eq!(plan["rooms"][0]["wall"], "tile2");
        assert_eq!(
            plan["rooms"][0]["faces"],
            json!({"north": {"shift": [8, 0]}})
        );
        put_whole(&mut plan, &BLOCK, "wall", &sides, "tile2");
        assert_eq!(plan["blocks"][0]["texture"], "tile2");
        assert!(plan["blocks"][0].get("floor").is_none());
        put_whole(&mut plan, &Place::row("doors", 0), "panel", &[], "tile2");
        assert_eq!(plan["doors"][0]["panel"], "tile2");
    }

    #[test]
    fn pictures_go_along_and_leave_no_trace_when_they_fit_again() {
        let plan = plan();
        let mut moved = plan.clone();
        rows::shift_all(&mut moved, &[BLOCK], [64.0, 32.0, 0.0], true);
        let faces = moved["blocks"][0]["faces"].clone();
        assert_eq!(faces["south"]["shift"], json!([64, 0]), "{faces}");
        rows::shift_all(&mut moved, &[BLOCK], [-64.0, -32.0, 0.0], true);
        assert!(moved["blocks"][0].get("faces").is_none(), "{moved}");
        rows::shift_all(&mut moved, &[ROOM, BLOCK], [512.0, 0.0, -1024.0], true);
        assert!(moved["blocks"][0].get("faces").is_none(), "{moved}");
        assert_eq!(moved["rooms"][0]["faces"], plan["rooms"][0]["faces"]);
    }
}
