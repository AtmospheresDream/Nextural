use crate::map::Vec3;
use crate::walk::STEP;
use serde_json::{Map as Object, Value};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Skins {
    pub floor: String,
    pub wall: String,
    pub ceiling: String,
}

impl Skins {
    pub fn all(name: &str) -> Self {
        Self {
            floor: name.to_owned(),
            wall: name.to_owned(),
            ceiling: name.to_owned(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Outline {
    pub corners: Vec<[f32; 2]>,
    pub bottom: f32,
    pub top: f32,
}

impl Outline {
    pub fn holds(&self, [x, y, z]: Vec3) -> bool {
        let corners = &self.corners;
        let crossed = (0..corners.len()).filter(|&i| {
            let ([ax, az], [bx, bz]) = (corners[i], corners[(i + 1) % corners.len()]);
            (az > z) != (bz > z) && x < ax + (bx - ax) * (z - az) / (bz - az)
        });
        (self.bottom - STEP..=self.top).contains(&y) && crossed.count() % 2 == 1
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Room {
    pub name: String,
    pub outline: Outline,
    pub sky: Option<f32>,
    pub skins: Skins,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pit {
    pub outline: Outline,
    pub skins: Skins,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tunnel {
    pub points: Vec<Vec3>,
    pub width: f32,
    pub height: f32,
    pub skins: Skins,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub width: f32,
    pub depth: f32,
    pub skin: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Passage {
    pub from: String,
    pub to: String,
    pub width: f32,
    pub height: f32,
    pub across: Option<f32>,
    pub step: f32,
    pub slope: bool,
    pub sill: f32,
    pub arch: f32,
    pub frame: Option<Frame>,
    pub window: bool,
    pub glass: String,
    pub skins: Skins,
    pub panel: Option<Panel>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub kind: String,
    pub skin: String,
    pub opens: Opens,
    pub thickness: f32,
    pub seconds: f32,
    pub tag: i64,
    pub leaves: i64,
    pub right: bool,
    pub set: BTreeMap<String, String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Opens {
    Up,
    Down,
    Side,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stair {
    pub from: Vec3,
    pub to: Vec3,
    pub width: f32,
    pub step: f32,
    pub skins: Skins,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub outline: Outline,
    pub turn: f32,
    pub skins: Skins,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ramp {
    pub from: Vec3,
    pub to: Vec3,
    pub width: f32,
    pub thickness: f32,
    pub skins: Skins,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pillar {
    pub at: Vec3,
    pub height: f32,
    pub radius: f32,
    pub top: f32,
    pub sides: usize,
    pub turn: f32,
    pub skins: Skins,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Opening {
    pub at: f32,
    pub width: f32,
    pub height: f32,
    pub sill: f32,
    pub arch: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Wall {
    pub from: Vec3,
    pub to: Vec3,
    pub height: f32,
    pub thickness: f32,
    pub openings: Vec<Opening>,
    pub skins: Skins,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hulk {
    pub points: Vec<Vec3>,
    pub skins: Skins,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Prop {
    pub kind: String,
    pub at: Vec3,
    pub angle: f32,
    pub size: Option<Vec3>,
    pub skin: String,
    pub edge: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Parts {
    pub blocks: Vec<Block>,
    pub stairs: Vec<Stair>,
    pub ramps: Vec<Ramp>,
    pub pillars: Vec<Pillar>,
    pub walls: Vec<Wall>,
    pub hulls: Vec<Hulk>,
    pub props: Vec<Prop>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Trim {
    pub room: String,
    pub at: f32,
    pub height: f32,
    pub depth: f32,
    pub skins: Skins,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sky {
    pub light: Vec3,
    pub sun: Vec3,
    pub angle: f32,
    pub height: f32,
    pub soft: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side {
    Any,
    Floor,
    Wall,
    Ceiling,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Patch {
    pub min: Vec3,
    pub max: Vec3,
    pub side: Side,
    pub skin: String,
    pub spec: String,
    pub scale: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Light {
    pub at: Vec3,
    pub color: Vec3,
    pub radius: f32,
    pub size: f32,
    pub power: f32,
    pub flare: f32,
    pub lamp: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Actor {
    pub kind: String,
    pub link: String,
    pub at: Vec3,
    pub angle: f32,
    pub lift: Option<f32>,
    pub tag: i64,
    pub sends: i64,
    pub skill: i64,
    pub set: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Moving {
    pub kind: String,
    pub name: String,
    pub link: String,
    pub parts: Parts,
    pub pivot: Option<Vec3>,
    pub angle: f32,
    pub axis: Vec3,
    pub skin: String,
    pub path: Vec<Stop>,
    pub tag: i64,
    pub sends: i64,
    pub set: BTreeMap<String, String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stop {
    pub by: Vec3,
    pub turn: Vec3,
    pub seconds: f32,
    pub wait: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Trigger {
    pub kind: String,
    pub min: Vec3,
    pub max: Vec3,
    pub tag: i64,
    pub sends: i64,
    pub set: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Exit {
    Button {
        at: Vec3,
        angle: f32,
        tag: i64,
        label: String,
    },
    Zone {
        min: Vec3,
        max: Vec3,
    },
    Tag(i64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub skins: Skins,
    pub scale: f32,
    pub scales: BTreeMap<String, f32>,
    pub ambient: Vec3,
    pub lightmap: usize,
    pub sky: Option<Sky>,
    pub sectors: bool,
    pub draft: bool,
    pub start: (Vec3, f32),
    pub exit: Exit,
    pub rooms: Vec<Room>,
    pub pits: Vec<Pit>,
    pub tunnels: Vec<Tunnel>,
    pub corridors: Vec<Passage>,
    pub doors: Vec<Passage>,
    pub windows: Vec<Passage>,
    pub parts: Parts,
    pub trims: Vec<Trim>,
    pub surfaces: Vec<Patch>,
    pub lights: Vec<Light>,
    pub actors: Vec<Actor>,
    pub movers: Vec<Moving>,
    pub triggers: Vec<Trigger>,
    pub pictures: Vec<Picture>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub name: String,
    pub falls: bool,
    pub dark: Vec3,
    pub bright: Vec3,
}

type Result<T> = std::result::Result<T, String>;

const FAR: f32 = 32_000.0;
const CORNERS_MAX: usize = 32;
const POINTS_MAX: usize = 64;
const SIDES_MAX: i64 = 24;

const SPECS: [&str; 2] = ["unlit", "nocol"];
const FAULTS_MAX: usize = 20;

#[derive(Default)]
pub(crate) struct Faults(Vec<String>);

impl Faults {
    pub(crate) fn keep<T>(&mut self, result: Result<T>) -> Option<T> {
        result.map_err(|fault| self.0.push(fault)).ok()
    }

    pub(crate) fn told(&mut self) -> Result<()> {
        let mut all = std::mem::take(&mut self.0);
        if all.is_empty() {
            return Ok(());
        }
        if all.len() > FAULTS_MAX {
            let more = all.len() - FAULTS_MAX;
            all.truncate(FAULTS_MAX);
            all.push(format!("and {more} more like these"));
        }
        Err(all.join("\n"))
    }
}

struct Keys<'a> {
    place: String,
    object: &'a Object<String, Value>,
    known: Vec<&'static str>,
    faults: Faults,
}

impl<'a> Keys<'a> {
    fn new(place: String, value: &'a Value) -> Result<Self> {
        let object = value
            .as_object()
            .ok_or_else(|| format!("{place}: expected an object"))?;
        Ok(Self {
            place,
            object,
            known: Vec::new(),
            faults: Faults::default(),
        })
    }

    fn get(&mut self, key: &'static str) -> Option<&'a Value> {
        self.known.push(key);
        self.object.get(key).filter(|v| !v.is_null())
    }

    fn wrong<T>(&self, key: &str, expected: &str) -> Result<T> {
        Err(format!("{}: `{key}` must be {expected}", self.place))
    }

    fn text(&mut self, key: &'static str, default: &str) -> Result<String> {
        match self.get(key) {
            None => Ok(default.to_owned()),
            Some(Value::String(s)) if printable(s) => Ok(s.clone()),
            Some(_) => self.wrong(key, "plain text without quotes, & or angle brackets"),
        }
    }

    fn need_text(&mut self, key: &'static str) -> Result<String> {
        let text = self.text(key, "")?;
        if text.is_empty() {
            return Err(format!("{}: `{key}` is missing", self.place));
        }
        Ok(text)
    }

    fn within(&mut self, key: &'static str, default: f32, low: f32, high: f32) -> Result<f32> {
        match self.get(key) {
            None => Ok(default),
            Some(v) => match v.as_f64().map(|v| v as f32) {
                Some(v) if (low..=high).contains(&v) => Ok(v),
                _ => self.wrong(key, &format!("a number from {low} to {high}")),
            },
        }
    }

    fn whole(&mut self, key: &'static str, default: i64) -> Result<i64> {
        match self.get(key) {
            None => Ok(default),
            Some(v) => match v.as_i64() {
                Some(v) if (0..=1_000_000).contains(&v) => Ok(v),
                _ => self.wrong(key, "a whole number from 0 to 1000000"),
            },
        }
    }

    fn vector(&mut self, key: &'static str) -> Result<Option<Vec3>> {
        let Some(value) = self.get(key) else {
            return Ok(None);
        };
        let numbers: Option<Vec<f32>> = value.as_array().map(|a| {
            a.iter()
                .filter_map(|v| v.as_f64().map(|v| v as f32))
                .collect()
        });
        match numbers.as_deref() {
            Some(&[x, y, z]) if [x, y, z].iter().all(|v| v.abs() <= 32_000.0) => {
                Ok(Some([x, y, z]))
            }
            _ => self.wrong(key, "three numbers [x, y, z] from -32000 to 32000"),
        }
    }

    fn point(&mut self, key: &'static str) -> Result<Vec3> {
        self.vector(key)?
            .ok_or_else(|| format!("{}: `{key}` is missing", self.place))
    }

    fn bounds(&mut self) -> Result<(Vec3, Vec3)> {
        let (min, max) = (self.point("min")?, self.point("max")?);
        if min.iter().zip(&max).any(|(a, b)| a >= b) {
            return Err(format!(
                "{}: every number of `max` must be larger than the one in `min`",
                self.place
            ));
        }
        Ok((min, max))
    }

    fn flag(&mut self, key: &'static str, default: bool) -> Result<bool> {
        match self.get(key) {
            None => Ok(default),
            Some(Value::Bool(v)) => Ok(*v),
            Some(_) => self.wrong(key, "true or false"),
        }
    }

    fn outline(&mut self) -> Result<Outline> {
        let Some(value) = self.get("corners") else {
            let (min, max) = self.bounds()?;
            return Ok(Outline {
                corners: vec![
                    [min[0], min[2]],
                    [max[0], min[2]],
                    [max[0], max[2]],
                    [min[0], max[2]],
                ],
                bottom: min[1],
                top: max[1],
            });
        };
        let corners: Option<Vec<[f32; 2]>> = value.as_array().and_then(|list| {
            list.iter()
                .map(|pair| match pair.as_array()?.as_slice() {
                    [x, z] => Some([x.as_f64()? as f32, z.as_f64()? as f32]),
                    _ => None,
                })
                .collect()
        });
        let far = |c: &[f32; 2]| c.iter().any(|v| v.is_nan() || v.abs() > FAR);
        let corners = match corners {
            Some(c) if (3..=CORNERS_MAX).contains(&c.len()) && !c.iter().any(far) => c,
            _ => {
                return self.wrong(
                    "corners",
                    &format!("3 to {CORNERS_MAX} pairs [x, z] around the shape"),
                );
            }
        };
        let (bottom, top) = (self.need("bottom")?, self.need("top")?);
        if bottom >= top {
            return self.wrong("top", "larger than `bottom`");
        }
        Ok(Outline {
            corners,
            bottom,
            top,
        })
    }

    fn need(&mut self, key: &'static str) -> Result<f32> {
        if self.get(key).is_none() {
            return Err(format!("{}: `{key}` is missing", self.place));
        }
        self.within(key, 0.0, -FAR, FAR)
    }

    fn points(&mut self, least: usize, most: usize) -> Result<Vec<Vec3>> {
        let points: Option<Vec<Vec3>> = self.get("points").and_then(|value| {
            let point = |v: &Value| match v.as_array()?.as_slice() {
                [x, y, z] => Some([x, y, z].map(|v| v.as_f64().map_or(f32::NAN, |v| v as f32))),
                _ => None,
            };
            value.as_array()?.iter().map(point).collect()
        });
        match points {
            Some(p)
                if (least..=most).contains(&p.len())
                    && p.as_flattened().iter().all(|v| v.abs() <= FAR) =>
            {
                Ok(p)
            }
            _ => self.wrong("points", &format!("{least} to {most} points [x, y, z]")),
        }
    }

    fn frame(&mut self) -> Result<Option<Frame>> {
        let Some(value) = self.get("frame") else {
            return Ok(None);
        };
        let mut k = Keys::new(format!("{}.frame", self.place), value)?;
        let frame = Frame {
            width: k.within("width", 32.0, 4.0, 512.0)?,
            depth: k.within("depth", 16.0, 1.0, 512.0)?,
            skin: k.text("texture", "")?,
        };
        k.done()?;
        Ok(Some(frame))
    }

    fn color(&mut self, key: &'static str, default: Vec3) -> Result<Vec3> {
        match self.vector(key)? {
            None => Ok(default),
            Some(c) if c.iter().all(|v| (0.0..=1.0).contains(v)) => Ok(c),
            Some(_) => self.wrong(key, "three numbers [red, green, blue] from 0 to 1"),
        }
    }

    fn skins(&mut self) -> Result<Skins> {
        let every = self.text("texture", "")?;
        Ok(Skins {
            floor: self.text("floor", &every)?,
            wall: self.text("wall", &every)?,
            ceiling: self.text("ceiling", &every)?,
        })
    }

    fn set(&mut self) -> Result<BTreeMap<String, String>> {
        let Some(value) = self.get("set") else {
            return Ok(BTreeMap::new());
        };
        let place = format!("{}.set", self.place);
        let object = value
            .as_object()
            .ok_or_else(|| format!("{place}: expected an object"))?;
        object
            .iter()
            .map(|(key, value)| {
                let text = match value {
                    Value::String(s) => s.clone(),
                    Value::Number(n) => n.to_string(),
                    _ => return Err(format!("{place}: `{key}` must be text or a number")),
                };
                let named = !key.is_empty()
                    && key.bytes().all(|c| c.is_ascii_alphanumeric())
                    && key.starts_with(|c: char| c.is_ascii_alphabetic());
                if !named || !printable(&text) {
                    return Err(format!("{place}: `{key}` is not a usable attribute"));
                }
                Ok((key.clone(), text))
            })
            .collect()
    }

    fn scales(&mut self) -> Result<BTreeMap<String, f32>> {
        let Some(value) = self.get("scales") else {
            return Ok(BTreeMap::new());
        };
        let pairs = value.as_object().map(|o| {
            o.iter()
                .filter_map(|(k, v)| Some((k.clone(), v.as_f64()? as f32)))
                .filter(|(k, v)| printable(k) && (16.0..=8192.0).contains(v))
                .collect::<BTreeMap<_, _>>()
        });
        match pairs {
            Some(pairs) if value.as_object().is_some_and(|o| o.len() == pairs.len()) => Ok(pairs),
            _ => self.wrong("scales", "texture names with numbers from 16 to 8192"),
        }
    }

    fn list<T>(
        &mut self,
        key: &'static str,
        mut read: impl FnMut(&mut Keys<'a>) -> Result<T>,
    ) -> Result<Vec<T>> {
        let Some(value) = self.get(key) else {
            return Ok(Vec::new());
        };
        let Some(items) = value.as_array() else {
            return self.wrong(key, "a list");
        };
        let mut out = Vec::new();
        for (i, item) in items.iter().enumerate() {
            let place = match self.place.as_str() {
                "plan" => format!("{key}[{i}]"),
                place => format!("{place}.{key}[{i}]"),
            };
            let made = Keys::new(place, item).and_then(|mut keys| {
                let made = read(&mut keys);
                keys.end(made)
            });
            out.extend(self.faults.keep(made));
        }
        Ok(out)
    }

    fn or<T>(&mut self, result: Result<T>, otherwise: T) -> T {
        self.faults.keep(result).unwrap_or(otherwise)
    }

    fn end<T>(mut self, result: Result<T>) -> Result<T> {
        let whole = result.is_ok();
        let made = self.faults.keep(result);
        let known = &self.known;
        let unknown = self.object.keys().filter(|k| !known.contains(&k.as_str()));
        let unknown: Vec<&str> = unknown.map(|k| k.as_str()).collect();
        if whole && !unknown.is_empty() {
            let hint = match unknown.iter().find(|k| SPECS.contains(k)) {
                Some(word) if known.contains(&"spec") => {
                    format!(". Write it as `\"spec\": \"{word}\"`")
                }
                _ => String::new(),
            };
            self.faults.0.push(format!(
                "{}: unknown key `{}`; it takes {}{hint}",
                self.place,
                unknown.join("`, `"),
                known.join(", ")
            ));
        }
        self.faults.told()?;
        made.ok_or_else(|| format!("{}: could not be read", self.place))
    }

    fn done(self) -> Result<()> {
        self.end(Ok(()))
    }
}

fn printable(text: &str) -> bool {
    text.len() <= 200
        && text
            .bytes()
            .all(|c| (b' '..=b'~').contains(&c) && !b"\"<>&".contains(&c))
}

#[derive(Clone, Copy, PartialEq)]
enum Way {
    Open,
    Door,
    Window,
}

fn passage(k: &mut Keys<'_>, way: Way) -> Result<Passage> {
    let panel = if way == Way::Door {
        Some(Panel {
            kind: k.text("kind", "closedoor")?,
            skin: k.text("panel", "bigdoor8")?,
            opens: match k.text("opens", "up")?.as_str() {
                "up" => Opens::Up,
                "down" => Opens::Down,
                "side" => Opens::Side,
                _ => return k.wrong("opens", "up, down or side"),
            },
            thickness: k.within("thickness", 32.0, 1.0, 512.0)?,
            seconds: k.within("seconds", 0.4, 0.1, 30.0)?,
            tag: k.whole("tag", 0)?,
            leaves: match k.whole("leaves", 1)? {
                n @ (1 | 2) => n,
                _ => return k.wrong("leaves", "1 or 2"),
            },
            right: match k.text("hinge", "left")?.as_str() {
                "left" => false,
                "right" => true,
                _ => return k.wrong("hinge", "left or right"),
            },
            set: k.set()?,
        })
    } else {
        None
    };
    let (width, height, low) = match way {
        Way::Open => (320.0, 320.0, 176.0),
        Way::Door => (256.0, 256.0, 100.0),
        Way::Window => (256.0, 160.0, 16.0),
    };
    let narrow = if way == Way::Window { 16.0 } else { 80.0 };
    let (width, height) = (
        k.within("width", width, narrow, 8192.0)?,
        k.within("height", height, low, 8192.0)?,
    );
    let arch = k.within("arch", 0.0, 0.0, 4096.0)?;
    if arch >= height {
        return k.wrong("arch", "less than the `height` of the opening");
    }
    Ok(Passage {
        from: k.need_text("from")?,
        to: k.need_text("to")?,
        width,
        height,
        arch,
        across: match k.get("across") {
            None => None,
            Some(_) => Some(k.within("across", 0.0, -32_000.0, 32_000.0)?),
        },
        step: match way {
            Way::Open => k.within("step", 32.0, 4.0, 90.0)?,
            _ => 32.0,
        },
        slope: way == Way::Open && k.flag("slope", false)?,
        sill: match way {
            Way::Window => k.within("sill", 72.0, 0.0, 8192.0)?,
            _ => 0.0,
        },
        window: way == Way::Window,
        glass: match way {
            Way::Window => match k.text("glass", "glass")? {
                name if name == "none" => String::new(),
                name => name,
            },
            _ => String::new(),
        },
        frame: k.frame()?,
        skins: k.skins()?,
        panel,
    })
}

fn parts(k: &mut Keys<'_>) -> Result<Parts> {
    Ok(Parts {
        blocks: k.list("blocks", |k| {
            Ok(Block {
                outline: k.outline()?,
                turn: k.within("turn", 0.0, -360.0, 360.0)?,
                skins: k.skins()?,
            })
        })?,
        stairs: k.list("stairs", |k| {
            Ok(Stair {
                from: k.point("from")?,
                to: k.point("to")?,
                width: k.within("width", 256.0, 8.0, 8192.0)?,
                step: k.within("step", 32.0, 4.0, 90.0)?,
                skins: k.skins()?,
            })
        })?,
        ramps: k.list("ramps", |k| {
            Ok(Ramp {
                from: k.point("from")?,
                to: k.point("to")?,
                width: k.within("width", 256.0, 8.0, 8192.0)?,
                thickness: k.within("thickness", 0.0, 0.0, 4096.0)?,
                skins: k.skins()?,
            })
        })?,
        pillars: k.list("pillars", |k| {
            let radius = k.within("radius", 64.0, 1.0, 8192.0)?;
            Ok(Pillar {
                at: k.point("at")?,
                height: k.within("height", 256.0, 1.0, 32_000.0)?,
                radius,
                top: k.within("top", radius, 0.0, 8192.0)?,
                sides: match k.whole("sides", 8)? {
                    n @ 3..=SIDES_MAX => n as usize,
                    _ => return k.wrong("sides", &format!("a whole number from 3 to {SIDES_MAX}")),
                },
                turn: k.within("turn", 0.0, -360.0, 360.0)?,
                skins: k.skins()?,
            })
        })?,
        walls: k.list("walls", |k| {
            let height = k.within("height", 256.0, 1.0, 32_000.0)?;
            Ok(Wall {
                from: k.point("from")?,
                to: k.point("to")?,
                height,
                thickness: k.within("thickness", 32.0, 1.0, 4096.0)?,
                openings: k.list("openings", |k| {
                    let opening = Opening {
                        at: k.need("at")?,
                        width: k.within("width", 192.0, 1.0, 32_000.0)?,
                        height: k.within("height", 208.0, 1.0, 32_000.0)?,
                        sill: k.within("sill", 0.0, 0.0, 32_000.0)?,
                        arch: k.within("arch", 0.0, 0.0, 32_000.0)?,
                    };
                    if opening.arch >= opening.height {
                        return k.wrong("arch", "less than the `height` of the opening");
                    }
                    if opening.sill + opening.height > height {
                        return k.wrong("height", "lower than the wall, `sill` included");
                    }
                    Ok(opening)
                })?,
                skins: k.skins()?,
            })
        })?,
        hulls: k.list("hulls", |k| {
            Ok(Hulk {
                points: k.points(4, POINTS_MAX)?,
                skins: k.skins()?,
            })
        })?,
        props: k.list("props", |k| {
            let size = k.vector("size")?;
            if size.is_some_and(|s| s.iter().any(|v| !(8.0..=4096.0).contains(v))) {
                return k.wrong("size", "three numbers [wide, high, deep] from 8 to 4096");
            }
            Ok(Prop {
                kind: k.need_text("kind")?,
                at: k.point("at")?,
                angle: k.within("angle", 0.0, -360.0, 360.0)?,
                size,
                skin: k.text("texture", "")?,
                edge: k.text("edge", "")?,
            })
        })?,
    })
}

fn sky(value: &Value) -> Result<Sky> {
    let mut k = Keys::new("sky".to_owned(), value)?;
    let sky = Sky {
        light: k.color("light", [0.35, 0.4, 0.5])?,
        sun: k.color("sun", [0.0; 3])?,
        angle: k.within("angle", 0.0, -360.0, 360.0)?,
        height: k.within("height", 50.0, 1.0, 90.0)?,
        soft: k.within("soft", 2.0, 0.0, 45.0)?,
    };
    k.done()?;
    Ok(sky)
}

impl Plan {
    pub fn from_json(value: &Value) -> Result<Self> {
        let mut k = Keys::new("plan".to_owned(), value)?;
        let plan = Self::read(&mut k);
        k.end(plan)
    }

    fn read(k: &mut Keys<'_>) -> Result<Self> {
        let skins = k.skins();
        let mut skins = k.or(skins, Skins::default());
        for (name, default) in [
            (&mut skins.floor, "tile157"),
            (&mut skins.wall, "tile514"),
            (&mut skins.ceiling, "tile124"),
        ] {
            if name.is_empty() {
                default.clone_into(name);
            }
        }
        let start = k.get("start").ok_or("plan: `start` is missing".to_owned());
        let start = start.and_then(|value| {
            let mut s = Keys::new("start".to_owned(), value)?;
            let start = (s.point("at")?, s.within("angle", 0.0, -360.0, 360.0)?);
            s.done()?;
            Ok(start)
        });
        let start = k.or(start, ([0.0; 3], 0.0));
        let exit = k.get("exit").ok_or("plan: `exit` is missing".to_owned());
        let exit = exit.and_then(|value| {
            let mut e = Keys::new("exit".to_owned(), value)?;
            let exit = match e.text("kind", "button")?.as_str() {
                "button" => Exit::Button {
                    at: e.point("at")?,
                    angle: e.within("angle", 0.0, -360.0, 360.0)?,
                    tag: e.whole("tag", 0)?,
                    label: e.text("label", "")?,
                },
                "zone" => {
                    let (min, max) = e.bounds()?;
                    Exit::Zone { min, max }
                }
                "tag" => match e.whole("tag", 0)? {
                    0 => return e.wrong("tag", "the number something sends to end the level"),
                    tag => Exit::Tag(tag),
                },
                _ => return e.wrong("kind", "button, zone or tag"),
            };
            e.done()?;
            Ok(exit)
        });
        let exit = k.or(exit, Exit::Tag(0));
        let scale = k.within("scale", 512.0, 16.0, 8192.0);
        let scales = k.scales();
        let ambient = k.color("ambient", [0.12; 3]);
        let lightmap = k.whole("lightmap", 1024).and_then(|n| match n {
            128 | 256 | 512 | 1024 | 2048 | 4096 => Ok(n as usize),
            _ => k.wrong("lightmap", "128, 256, 512, 1024, 2048 or 4096"),
        });
        let sky = k.get("sky").map(sky).transpose();
        let sectors = k.flag("sectors", true);
        let draft = k.flag("draft", false);
        let plan = Self {
            skins,
            scale: k.or(scale, 512.0),
            scales: k.or(scales, BTreeMap::new()),
            ambient: k.or(ambient, [0.12; 3]),
            lightmap: k.or(lightmap, 1024),
            sky: k.or(sky, None),
            sectors: k.or(sectors, true),
            draft: k.or(draft, false),
            start,
            exit,
            rooms: k.list("rooms", |k| {
                Ok(Room {
                    name: k.need_text("name")?,
                    outline: k.outline()?,
                    sky: match k.get("sky") {
                        None => None,
                        Some(_) => Some(k.within("sky", 0.0, 0.0, 32_000.0)?),
                    },
                    skins: k.skins()?,
                })
            })?,
            pictures: k.list("pictures", |k| {
                let name = k.need_text("name")?;
                let plain = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_';
                if name.len() > 31 || !name.bytes().all(plain) || name.starts_with("lmap") {
                    return k.wrong(
                        "name",
                        "at most 31 small letters, digits and _, and not begin with lmap",
                    );
                }
                let falls = match k.need_text("kind")?.as_str() {
                    "fall" => true,
                    "spot" => false,
                    _ => return k.wrong("kind", "fall or spot"),
                };
                Ok(Picture {
                    name,
                    falls,
                    dark: k.color("dark", [0.16, 0.51, 0.75])?,
                    bright: k.color("bright", [0.78, 0.93, 1.0])?,
                })
            })?,
            pits: k.list("pits", |k| {
                Ok(Pit {
                    outline: k.outline()?,
                    skins: k.skins()?,
                })
            })?,
            tunnels: k.list("tunnels", |k| {
                Ok(Tunnel {
                    points: k.points(2, POINTS_MAX)?,
                    width: k.within("width", 256.0, 80.0, 8192.0)?,
                    height: k.within("height", 256.0, 100.0, 8192.0)?,
                    skins: k.skins()?,
                })
            })?,
            corridors: k.list("corridors", |k| passage(k, Way::Open))?,
            doors: k.list("doors", |k| passage(k, Way::Door))?,
            windows: k.list("windows", |k| passage(k, Way::Window))?,
            parts: parts(k)?,
            trims: k.list("trims", |k| {
                Ok(Trim {
                    room: k.need_text("room")?,
                    at: k.within("at", 0.0, -32_000.0, 32_000.0)?,
                    height: k.within("height", 24.0, 1.0, 4096.0)?,
                    depth: k.within("depth", 12.0, 1.0, 1024.0)?,
                    skins: k.skins()?,
                })
            })?,
            surfaces: k.list("surfaces", |k| {
                let (min, max) = k.bounds().map_err(|e| {
                    format!("{e}. A surface is a box around the face: let it reach a few units past the face on both sides")
                })?;
                Ok(Patch {
                    min,
                    max,
                    side: match k.text("side", "any")?.as_str() {
                        "any" => Side::Any,
                        "floor" => Side::Floor,
                        "wall" => Side::Wall,
                        "ceiling" => Side::Ceiling,
                        _ => return k.wrong("side", "any, floor, wall or ceiling"),
                    },
                    skin: k.text("texture", "")?,
                    spec: k.text("spec", "none")?,
                    scale: k.within("scale", 0.0, 16.0, 8192.0)?,
                })
            })?,
            lights: k.list("lights", |k| {
                Ok(Light {
                    at: k.point("at")?,
                    color: k.color("color", [1.0, 0.93, 0.8])?,
                    radius: k.within("radius", 1200.0, 32.0, 32_000.0)?,
                    size: k.within("size", 48.0, 0.0, 4096.0)?,
                    power: k.within("power", 1.0, 0.0, 100.0)?,
                    flare: k.within("flare", 0.0, 0.0, 4096.0)?,
                    lamp: k.text("lamp", "")?,
                })
            })?,
            actors: k.list("actors", |k| {
                Ok(Actor {
                    kind: k.need_text("kind")?,
                    link: k.text("link", "")?,
                    at: k.point("at")?,
                    angle: k.within("angle", 0.0, -360.0, 360.0)?,
                    lift: match k.get("lift") {
                        None => None,
                        Some(_) => Some(k.within("lift", 0.0, -4096.0, 4096.0)?),
                    },
                    tag: k.whole("tag", 0)?,
                    sends: k.whole("sends", 0)?,
                    skill: k.whole("skill", 255)?,
                    set: k.set()?,
                })
            })?,
            movers: k.list("movers", |k| {
                let parts = match k.get("parts") {
                    None => Parts {
                        blocks: vec![Block {
                            outline: k.outline()?,
                            turn: k.within("turn", 0.0, -360.0, 360.0)?,
                            skins: Skins::default(),
                        }],
                        ..Parts::default()
                    },
                    Some(value) => {
                        let mut inner = Keys::new(format!("{}.parts", k.place), value)?;
                        let made = parts(&mut inner);
                        inner.end(made)?
                    }
                };
                Ok(Moving {
                    kind: k.need_text("kind")?,
                    name: k.text("name", "")?,
                    link: k.text("link", "")?,
                    parts,
                    pivot: k.vector("pivot")?,
                    angle: k.within("angle", 0.0, -360.0, 360.0)?,
                    axis: match k.vector("axis")? {
                        None => [0.0, 1.0, 0.0],
                        Some(axis) if axis.iter().any(|v| v.abs() > 0.001) => axis,
                        Some(_) => return k.wrong("axis", "a direction, for example [0, 1, 0]"),
                    },
                    skin: k.text("texture", "tile101")?,
                    path: k.list("path", |k| {
                        Ok(Stop {
                            by: k.vector("by")?.unwrap_or_default(),
                            turn: k.vector("turn")?.unwrap_or_default(),
                            seconds: k.within("seconds", 2.0, 0.05, 600.0)?,
                            wait: k.within("wait", 0.0, 0.0, 600.0)?,
                        })
                    })?,
                    tag: k.whole("tag", 0)?,
                    sends: k.whole("sends", 0)?,
                    set: k.set()?,
                })
            })?,
            triggers: k.list("triggers", |k| {
                let (min, max) = k.bounds()?;
                Ok(Trigger {
                    kind: k.need_text("kind")?,
                    min,
                    max,
                    tag: k.whole("tag", 0)?,
                    sends: k.whole("sends", 0)?,
                    set: k.set()?,
                })
            })?,
        };
        if plan.rooms.is_empty() && k.faults.0.is_empty() {
            k.faults
                .0
                .push("plan: a level needs at least one room".to_owned());
        }
        Ok(plan)
    }
}
