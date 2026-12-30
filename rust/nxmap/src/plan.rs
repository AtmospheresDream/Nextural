use crate::letters::{about, odd};
use crate::map::Vec3;
use crate::place::{Faults, Place, Result, joined};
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

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dress {
    pub emission: Option<u16>,
    pub skin: String,
    pub glows: Option<bool>,
    pub reflection: Option<u8>,
    pub roughness: Option<u8>,
    pub lay: Option<Lay>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lay {
    pub shift: [f64; 2],
    pub scale: Option<[f64; 2]>,
    pub turn: f64,
    pub fit: Option<[f64; 2]>,
}

pub type Faces = BTreeMap<String, Dress>;

#[derive(Clone, Debug, PartialEq)]
pub struct Outline {
    pub boxed: bool,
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
    pub shaft: Option<bool>,
    pub name: String,
    pub outline: Outline,
    pub sky: Option<f32>,
    pub skins: Skins,
    pub faces: Faces,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pit {
    pub outline: Outline,
    pub skins: Skins,
    pub faces: Faces,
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
    pub shaft: Option<bool>,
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
    pub sends: i64,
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
    pub light: f32,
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
    pub faces: Faces,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub outline: Outline,
    pub turn: f32,
    pub skins: Skins,
    pub faces: Faces,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ramp {
    pub from: Vec3,
    pub to: Vec3,
    pub width: f32,
    pub thickness: f32,
    pub skins: Skins,
    pub faces: Faces,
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
    pub faces: Faces,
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
    pub faces: Faces,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hulk {
    pub points: Vec<Vec3>,
    pub flat: bool,
    pub skins: Skins,
    pub faces: Faces,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Prop {
    pub glow: crate::objects::Glow,
    pub kind: String,
    pub at: Vec3,
    pub angle: f32,
    pub size: Option<Vec3>,
    pub skin: String,
    pub edge: String,
    pub faces: Faces,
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
    pub(crate) rows: Rows,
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
    pub facing: bool,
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
    pub name: String,
    pub shaft: Option<bool>,
    pub at: Vec3,
    pub color: Vec3,
    pub radius: f32,
    pub size: f32,
    pub power: f32,
    pub flare: f32,
    pub lamp: String,
    pub facing: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Actor {
    pub glow: crate::objects::Glow,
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
    pub glow: crate::objects::Glow,
    pub kind: String,
    pub name: String,
    pub link: String,
    pub boxed: bool,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lighting {
    Quarry,
    Game,
    Zlightmap,
    Off,
    Old,
    Normal,
    High,
}

impl Lighting {
    pub fn modern(self) -> bool {
        matches!(self, Self::Off | Self::Old | Self::Normal | Self::High)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub skins: Skins,
    pub scale: f32,
    pub scales: BTreeMap<String, f32>,
    pub ambient: Vec3,
    pub lighting: Lighting,
    pub reflections: u8,
    pub lightmap: usize,
    pub sky: Option<Sky>,
    pub sectors: bool,
    pub compact: bool,
    pub stream: bool,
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
    pub(crate) rows: Rows,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Rows(BTreeMap<&'static str, Vec<usize>>);

impl Rows {
    pub fn of(&self, list: &'static str, i: usize) -> usize {
        let kept = self.0.get(list).and_then(|kept| kept.get(i));
        kept.copied().unwrap_or(i)
    }

    pub fn lost(&self, list: &str) -> bool {
        self.0.contains_key(list)
    }

    pub fn any(&self) -> bool {
        !self.0.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub name: String,
    pub falls: bool,
    pub dark: Vec3,
    pub bright: Vec3,
}

const FAR: f32 = 32_000.0;
const CORNERS_MAX: usize = 32;
const POINTS_MAX: usize = 64;
const SIDES_MAX: i64 = 24;
const FACES_MAX: usize = 256;
const NAME_MAX: usize = 200;
const PICTURES_MAX: usize = 64;
const SHIFT_MAX: f64 = 65_536.0;

const SPECS: [&str; 2] = ["unlit", "nocol"];
const NOTES_MAX: usize = 256 << 10;
const ROW_NOTES_MAX: usize = 4 << 10;

struct Keys<'a> {
    place: Place,
    inner: String,
    object: &'a Object<String, Value>,
    known: Vec<&'static str>,
    faults: Faults,
    rows: Rows,
}

impl<'a> Keys<'a> {
    fn new(place: Place, inner: String, value: &'a Value) -> Result<Self> {
        let Some(object) = value.as_object() else {
            let words = joined(&place.to_string(), &inner);
            let what = format!("{words}: expected an object");
            return Err(place.fault(&inner, what).into());
        };
        Ok(Self {
            place,
            inner,
            object,
            known: Vec::new(),
            faults: Faults::default(),
            rows: Rows::default(),
        })
    }

    fn below(&self, key: &'static str, index: Option<usize>) -> (Place, String) {
        if self.place == Place::PLAN {
            let place = Place {
                index,
                ..Place::whole(key)
            };
            return (place, String::new());
        }
        if let ("parts", Some(index)) = (self.inner.as_str(), index) {
            let place = Place {
                part: Some((key, index)),
                ..self.place
            };
            return (place, String::new());
        }
        let row = index.map_or(String::new(), |i| format!("[{i}]"));
        (self.place, joined(&self.inner, &format!("{key}{row}")))
    }

    fn get(&mut self, key: &'static str) -> Option<&'a Value> {
        self.known.push(key);
        self.object.get(key).filter(|v| !v.is_null())
    }

    fn fault<T>(&self, key: &str, what: &str) -> Result<T> {
        let place = joined(&self.place.to_string(), &self.inner);
        let key = joined(&self.inner, key);
        Err(self.place.fault(&key, format!("{place}: {what}")).into())
    }

    fn wrong<T>(&self, key: &str, expected: &str) -> Result<T> {
        self.fault(key, &format!("`{key}` must be {expected}"))
    }

    fn missing<T>(&self, key: &str) -> Result<T> {
        self.fault(key, &format!("`{key}` is missing"))
    }

    fn text(&mut self, key: &'static str, default: &str) -> Result<String> {
        match self.get(key) {
            None => Ok(default.to_owned()),
            Some(Value::String(s)) if printable(s) => Ok(s.clone()),
            Some(text) => match text.as_str().and_then(odd) {
                Some(letter) => self.fault(key, &format!("`{key}`: {}", about(letter))),
                None => self.wrong(key, "plain text without quotes, & or angle brackets"),
            },
        }
    }

    fn need_text(&mut self, key: &'static str) -> Result<String> {
        let text = self.text(key, "")?;
        if text.is_empty() {
            return self.missing(key);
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
        match self.vector(key)? {
            Some(point) => Ok(point),
            None => self.missing(key),
        }
    }

    fn bounds(&mut self) -> Result<(Vec3, Vec3)> {
        let (min, max) = (self.point("min")?, self.point("max")?);
        if min.iter().zip(&max).any(|(a, b)| a >= b) {
            return self.fault(
                "max",
                "every number of `max` must be larger than the one in `min`",
            );
        }
        Ok((min, max))
    }

    fn shaft(&mut self) -> Result<Option<bool>> {
        match self.get("shaft") {
            None => Ok(None),
            Some(Value::Bool(on)) => Ok(Some(*on)),
            Some(Value::String(word)) if word == "auto" => Ok(None),
            Some(Value::String(word)) if word == "on" => Ok(Some(true)),
            Some(Value::String(word)) if word == "off" => Ok(Some(false)),
            _ => self.wrong("shaft", "auto, on or off"),
        }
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
                boxed: true,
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
            boxed: false,
            corners,
            bottom,
            top,
        })
    }

    fn need(&mut self, key: &'static str) -> Result<f32> {
        if self.get(key).is_none() {
            return self.missing(key);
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

    fn frame(&mut self) -> Option<Frame> {
        self.part("frame", |k| {
            Ok(Frame {
                width: k.within("width", 32.0, 4.0, 512.0)?,
                depth: k.within("depth", 16.0, 1.0, 512.0)?,
                skin: k.text("texture", "")?,
            })
        })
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

    fn pair(
        &mut self,
        key: &'static str,
        low: f64,
        high: f64,
        single: bool,
    ) -> Result<Option<[f64; 2]>> {
        let Some(value) = self.get(key) else {
            return Ok(None);
        };
        let pair = match value.as_array().map(Vec::as_slice) {
            Some([a, b]) => a.as_f64().zip(b.as_f64()),
            None if single => value.as_f64().map(|v| (v, v)),
            _ => None,
        };
        match pair {
            Some((a, b)) if [a, b].iter().all(|v| (low..=high).contains(v)) => Ok(Some([a, b])),
            _ if single => self.wrong(
                key,
                &format!("a number or two numbers [across, up] from {low} to {high}"),
            ),
            _ => self.wrong(
                key,
                &format!("two numbers [right, up] from {low} to {high}"),
            ),
        }
    }

    fn percent(&mut self, key: &'static str) -> Result<Option<u8>> {
        match self.get(key) {
            None => Ok(None),
            Some(value) => match value.as_u64() {
                Some(n @ 0..=100) => Ok(Some(n as u8)),
                _ => self.wrong(key, "a whole number from 0 to 100"),
            },
        }
    }

    fn dress(&mut self) -> Result<Dress> {
        let shift = self.pair("shift", -SHIFT_MAX, SHIFT_MAX, false)?;
        let scale = self.pair("scale", 0.001, 10_000_000.0, true)?;
        let fit = self.pair("fit", 0.01, 1000.0, true)?;
        let turn = match self.get("turn").map(Value::as_f64) {
            None => None,
            Some(Some(v)) if (-360.0..=360.0).contains(&v) => Some(v),
            Some(_) => return self.wrong("turn", "a number from -360 to 360"),
        };
        if fit.is_some() && scale.is_some() {
            return self.fault(
                "fit",
                "`fit` and `scale` both say how large the picture is; leave one of them out",
            );
        }
        let placed = shift.is_some() || scale.is_some() || fit.is_some() || turn.is_some();
        let emission = match self.get("emission").map(Value::as_u64) {
            None => None,
            Some(Some(n @ 0..=400)) => Some(n as u16),
            _ => return self.wrong("emission", "a whole percentage from 0 to 400"),
        };
        Ok(Dress {
            reflection: self.percent("reflection")?,
            roughness: self.percent("roughness")?,
            emission,
            skin: self.text("texture", "")?,
            glows: match self.get("glows") {
                None => None,
                Some(_) => Some(self.flag("glows", false)?),
            },
            lay: placed.then(|| Lay {
                shift: shift.unwrap_or_default(),
                scale,
                turn: turn.unwrap_or_default(),
                fit,
            }),
        })
    }

    fn faces(&mut self) -> Faces {
        let mut out = Faces::new();
        let Some(value) = self.get("faces") else {
            return out;
        };
        let Some(object) = value.as_object().filter(|o| o.len() <= FACES_MAX) else {
            let expected = format!("an object with the names of at most {FACES_MAX} sides");
            self.faults.keep::<()>(self.wrong("faces", &expected));
            return out;
        };
        for (name, value) in object {
            let plain = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-';
            if !(1..=NAME_MAX).contains(&name.len()) || !name.bytes().all(plain) {
                let what = "a side in `faces` has a name such as `north`, `wall2` or `0-1-2-3`";
                self.faults.keep::<()>(self.fault("faces", what));
                continue;
            }
            let inner = joined(&self.inner, &format!("faces.{name}"));
            let dress = self.inside(self.place, inner, value, Self::dress);
            out.extend(dress.map(|dress| (name.clone(), dress)));
        }
        out
    }

    fn set(&mut self) -> Result<BTreeMap<String, String>> {
        let Some(value) = self.get("set") else {
            return Ok(BTreeMap::new());
        };
        let (place, inner) = self.below("set", None);
        let own = Keys::new(place, inner, value)?;
        own.object
            .iter()
            .map(|(key, value)| {
                let text = match value {
                    Value::String(s) => s.clone(),
                    Value::Number(n) => n.to_string(),
                    _ => return own.wrong(key, "text or a number"),
                };
                let named = !key.is_empty()
                    && key.bytes().all(|c| c.is_ascii_alphanumeric())
                    && key.starts_with(|c: char| c.is_ascii_alphabetic());
                if !named || !printable(&text) {
                    return own.fault(key, &format!("`{key}` is not a usable attribute"));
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

    fn part<T>(
        &mut self,
        key: &'static str,
        read: impl FnOnce(&mut Keys<'a>) -> Result<T>,
    ) -> Option<T> {
        let value = self.get(key)?;
        let (place, inner) = self.below(key, None);
        self.inside(place, inner, value, read)
    }

    fn inside<T>(
        &mut self,
        place: Place,
        inner: String,
        value: &'a Value,
        read: impl FnOnce(&mut Keys<'a>) -> Result<T>,
    ) -> Option<T> {
        let mut keys = self.faults.keep(Keys::new(place, inner, value))?;
        let made = read(&mut keys);
        let (made, faults) = keys.end(made);
        self.faults.0.extend(faults.0);
        made
    }

    fn list<T>(
        &mut self,
        key: &'static str,
        mut read: impl FnMut(&mut Keys<'a>) -> Result<T>,
    ) -> Vec<T> {
        let items = match self.get(key) {
            None => return Vec::new(),
            Some(Value::Array(items)) => items,
            Some(_) => {
                self.faults.keep::<()>(self.wrong(key, "a list"));
                self.rows.0.insert(key, Vec::new());
                return Vec::new();
            }
        };
        let (mut out, mut kept) = (Vec::new(), Vec::new());
        for (i, item) in items.iter().enumerate() {
            let (place, inner) = self.below(key, Some(i));
            let own = inner.is_empty();
            let made = self.inside(place, inner, item, |k| {
                let made = read(k)?;
                if own {
                    k.notes(ROW_NOTES_MAX);
                }
                Ok(made)
            });
            if let Some(made) = made {
                out.push(made);
                kept.push(i);
            }
        }
        if out.len() < items.len() {
            self.rows.0.insert(key, kept);
        }
        out
    }

    fn light_name(&self) -> String {
        self.object
            .get("editor")
            .and_then(|o| o.get("name"))
            .and_then(Value::as_str)
            .filter(|s| s.len() <= 64 && !s.contains('\0'))
            .unwrap_or("")
            .to_owned()
    }

    fn glow(&mut self) -> Result<crate::objects::Glow> {
        let mode = self.text("glow", "auto")?;
        let fixed = match self.text("lighting", "auto")?.as_str() {
            "auto" => None,
            "fixed" => Some(true),
            "moving" => Some(false),
            _ => return self.wrong("lighting", "auto, fixed or moving"),
        };
        let flag = |k: &mut Self, key| {
            if k.has(key) {
                k.flag(key, false).map(Some)
            } else {
                Ok(None)
            }
        };
        Ok(crate::objects::Glow {
            name: self.light_name(),
            on: match mode.as_str() {
                "auto" => None,
                "off" => Some(false),
                "on" => Some(true),
                _ => return self.wrong("glow", "auto, off or on"),
            },
            fixed,
            colour: if self.has("glow_color") {
                Some(self.color("glow_color", [1.; 3])?)
            } else {
                None
            },
            strength: self.within("glow_power", 1., 0., 8.)?,
            reach: self.within("glow_radius", 448., 32., 4096.)?,
            cone: self.within("cone", 0., 0., 85.)?,
            push: flag(self, "pushable")?,
            carry: flag(self, "carryable")?,
        })
    }

    fn notes(&mut self, most: usize) {
        let Some(notes) = self.get("editor") else {
            return;
        };
        if !notes.is_object() || notes.to_string().len() > most {
            let expected = format!("an object with at most {} KiB of text", most >> 10);
            self.faults.keep::<()>(self.wrong("editor", &expected));
        }
    }

    fn has(&self, key: &str) -> bool {
        self.object.get(key).is_some_and(|v| !v.is_null())
    }

    fn needed<T>(
        &mut self,
        key: &'static str,
        read: impl FnOnce(&mut Keys<'a>) -> Result<T>,
    ) -> Option<T> {
        if !self.has(key) {
            self.faults.keep::<()>(self.missing(key));
        }
        let made = self.part(key, read);
        if made.is_none() {
            self.rows.0.insert(key, Vec::new());
        }
        made
    }

    fn or<T>(&mut self, result: Result<T>, otherwise: T) -> T {
        self.faults.keep(result).unwrap_or(otherwise)
    }

    fn end<T>(mut self, result: Result<T>) -> (Option<T>, Faults) {
        let made = self.faults.keep(result);
        let known = &self.known;
        let unknown = self.object.keys().filter(|k| !known.contains(&k.as_str()));
        let unknown: Vec<&str> = unknown.map(|k| k.as_str()).collect();
        if let (Some(_), Some(first)) = (&made, unknown.first()) {
            let hint = match unknown.iter().find(|k| SPECS.contains(k)) {
                Some(word) if known.contains(&"spec") => {
                    format!(". Write it as `\"spec\": \"{word}\"`")
                }
                _ => String::new(),
            };
            let what = format!(
                "unknown key `{}`; it takes {}{hint}",
                unknown.join("`, `"),
                known.join(", ")
            );
            self.faults.keep::<()>(self.fault(first, &what));
        }
        (made, self.faults)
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
            light: k.within("light", 1.0, 0.0, 1.0)?,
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
    let sends = if way == Way::Open {
        0
    } else {
        k.whole("sends", 0)?
    };
    if sends != 0 && panel.as_ref().is_some_and(|p| p.set.contains_key("dtag")) {
        return k.fault("sends", "remove dtag from set before using sends");
    }
    Ok(Passage {
        shaft: if way == Way::Window { k.shaft()? } else { None },
        sends,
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
                name if name == "none" && sends != 0 => {
                    return k.wrong("sends", "a window with a pane");
                }
                name if name == "none" => String::new(),
                name => name,
            },
            _ => String::new(),
        },
        frame: k.frame(),
        skins: k.skins()?,
        panel,
    })
}

fn parts(k: &mut Keys<'_>) -> Parts {
    Parts {
        blocks: k.list("blocks", |k| {
            Ok(Block {
                outline: k.outline()?,
                turn: k.within("turn", 0.0, -360.0, 360.0)?,
                skins: k.skins()?,
                faces: k.faces(),
            })
        }),
        stairs: k.list("stairs", |k| {
            Ok(Stair {
                from: k.point("from")?,
                to: k.point("to")?,
                width: k.within("width", 256.0, 8.0, 8192.0)?,
                step: k.within("step", 32.0, 4.0, 90.0)?,
                skins: k.skins()?,
                faces: k.faces(),
            })
        }),
        ramps: k.list("ramps", |k| {
            Ok(Ramp {
                from: k.point("from")?,
                to: k.point("to")?,
                width: k.within("width", 256.0, 8.0, 8192.0)?,
                thickness: k.within("thickness", 0.0, 0.0, 4096.0)?,
                skins: k.skins()?,
                faces: k.faces(),
            })
        }),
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
                faces: k.faces(),
            })
        }),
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
                }),
                skins: k.skins()?,
                faces: k.faces(),
            })
        }),
        hulls: k.list("hulls", |k| {
            Ok(Hulk {
                points: k.points(4, POINTS_MAX)?,
                flat: k.flag("flat", false)?,
                skins: k.skins()?,
                faces: k.faces(),
            })
        }),
        props: k.list("props", |k| {
            let size = k.vector("size")?;
            if size.is_some_and(|s| s.iter().any(|v| !(8.0..=4096.0).contains(v))) {
                return k.wrong("size", "three numbers [wide, high, deep] from 8 to 4096");
            }
            Ok(Prop {
                glow: k.glow()?,
                kind: k.need_text("kind")?,
                at: k.point("at")?,
                angle: k.within("angle", 0.0, -360.0, 360.0)?,
                size,
                skin: k.text("texture", "")?,
                edge: k.text("edge", "")?,
                faces: k.faces(),
            })
        }),
        rows: k.rows.clone(),
    }
}

fn sky(k: &mut Keys<'_>) -> Result<Sky> {
    Ok(Sky {
        light: k.color("light", [0.35, 0.4, 0.5])?,
        sun: k.color("sun", [0.0; 3])?,
        angle: k.within("angle", 0.0, -360.0, 360.0)?,
        height: k.within("height", 50.0, 1.0, 90.0)?,
        soft: k.within("soft", 2.0, 0.0, 45.0)?,
        facing: k.flag("facing", false)?,
    })
}

fn exit(k: &mut Keys<'_>) -> Result<Exit> {
    Ok(match k.text("kind", "button")?.as_str() {
        "button" => Exit::Button {
            at: k.point("at")?,
            angle: k.within("angle", 0.0, -360.0, 360.0)?,
            tag: k.whole("tag", 0)?,
            label: k.text("label", "")?,
        },
        "zone" => {
            let (min, max) = k.bounds()?;
            Exit::Zone { min, max }
        }
        "tag" => match k.whole("tag", 0)? {
            0 => return k.wrong("tag", "the number something sends to end the level"),
            tag => Exit::Tag(tag),
        },
        _ => return k.wrong("kind", "button, zone or tag"),
    })
}

impl Plan {
    pub const DEFAULT_REFLECTIONS: u8 = 25;

    pub fn from_json(value: &Value) -> std::result::Result<Self, String> {
        let (plan, faults) = Self::open(value);
        faults.told()?;
        Ok(plan)
    }

    pub(crate) fn open(value: &Value) -> (Self, Faults) {
        let none = Object::new();
        let mut k = Keys::new(Place::PLAN, String::new(), value).unwrap_or_else(|faults| Keys {
            place: Place::PLAN,
            inner: String::new(),
            object: &none,
            known: Vec::new(),
            faults,
            rows: Rows::default(),
        });
        let plan = Self::read(&mut k);
        let (_, faults) = k.end(Ok(()));
        (plan, faults)
    }

    pub(crate) fn place(&self, list: &'static str, i: usize) -> Place {
        Place::row(list, self.rows.of(list, i))
    }

    fn read(k: &mut Keys<'_>) -> Self {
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
        let start = k.needed("start", |k| {
            Ok((k.point("at")?, k.within("angle", 0.0, -360.0, 360.0)?))
        });
        let exit = k.needed("exit", exit);
        let scale = k.within("scale", 512.0, 16.0, 8192.0);
        let scales = k.scales();
        let ambient = k.color("ambient", [0.12; 3]);
        let lighting = k.text("lighting", "quarry").and_then(|s| match s.as_str() {
            "quarry" => Ok(Lighting::Quarry),
            "game" => Ok(Lighting::Game),
            "zlightmap" => Ok(Lighting::Zlightmap),
            "off" => Ok(Lighting::Off),
            "old" => Ok(Lighting::Old),
            "normal" => Ok(Lighting::Normal),
            "high" => Ok(Lighting::High),
            _ => k.wrong(
                "lighting",
                "off, old, normal, high, quarry, game or zlightmap",
            ),
        });
        let lighting = k.or(lighting, Lighting::Quarry);
        let reflections = k.percent("reflections");
        let side = if lighting == Lighting::High {
            4096
        } else if matches!(lighting, Lighting::Zlightmap | Lighting::Normal) {
            2048
        } else {
            1024
        };
        let lightmap = k.whole("lightmap", side).and_then(|n| match n {
            128 | 256 | 512 | 1024 | 2048 | 4096 => Ok(n as usize),
            _ => k.wrong("lightmap", "128, 256, 512, 1024, 2048 or 4096"),
        });
        let sky = k.part("sky", sky);
        let sectors = k.flag("sectors", true);
        let compact = k.flag("compact", false);
        let stream = k.flag("stream", false);
        let draft = k.flag("draft", false);
        let mut plan = Self {
            skins,
            scale: k.or(scale, 512.0),
            scales: k.or(scales, BTreeMap::new()),
            ambient: k.or(ambient, [0.12; 3]),
            lighting,
            reflections: k.or(reflections, None).unwrap_or(Self::DEFAULT_REFLECTIONS),
            lightmap: k.or(lightmap, side as usize),
            sky,
            sectors: k.or(sectors, true),
            compact: k.or(compact, false),
            stream:k.or(stream,false),
            draft: k.or(draft, false),
            start: start.unwrap_or_default(),
            exit: exit.unwrap_or(Exit::Tag(0)),
            rooms: k.list("rooms", |k| {
                Ok(Room {
                    shaft: k.shaft()?,
                    name: k.need_text("name")?,
                    outline: k.outline()?,
                    sky: match k.get("sky") {
                        None => None,
                        Some(_) => Some(k.within("sky", 0.0, 0.0, 32_000.0)?),
                    },
                    skins: k.skins()?,
                    faces: k.faces(),
                })
            }),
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
            }),
            pits: k.list("pits", |k| {
                Ok(Pit {
                    outline: k.outline()?,
                    skins: k.skins()?,
                    faces: k.faces(),
                })
            }),
            tunnels: k.list("tunnels", |k| {
                Ok(Tunnel {
                    points: k.points(2, POINTS_MAX)?,
                    width: k.within("width", 256.0, 80.0, 8192.0)?,
                    height: k.within("height", 256.0, 100.0, 8192.0)?,
                    skins: k.skins()?,
                })
            }),
            corridors: k.list("corridors", |k| passage(k, Way::Open)),
            doors: k.list("doors", |k| passage(k, Way::Door)),
            windows: k.list("windows", |k| passage(k, Way::Window)),
            parts: parts(k),
            trims: k.list("trims", |k| {
                Ok(Trim {
                    room: k.need_text("room")?,
                    at: k.within("at", 0.0, -32_000.0, 32_000.0)?,
                    height: k.within("height", 24.0, 1.0, 4096.0)?,
                    depth: k.within("depth", 12.0, 1.0, 1024.0)?,
                    skins: k.skins()?,
                })
            }),
            surfaces: k.list("surfaces", |k| {
                let (min, max) = k.bounds().map_err(|mut faults| {
                    for fault in &mut faults.0 {
                        fault.message += ". A surface is a box around the face: let it reach a few units past the face on both sides";
                    }
                    faults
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
            }),
            lights: k.list("lights", |k| {
                let name=k.text("name",&k.light_name())?;
                if name.len()>64{return k.wrong("name","at most 64 bytes");}
                Ok(Light {name,
                    shaft: k.shaft()?,
                    at: k.point("at")?,
                    color: k.color("color", [1.0, 0.93, 0.8])?,
                    radius: k.within("radius", 1200.0, 32.0, 32_000.0)?,
                    size: k.within("size", 48.0, 0.0, 4096.0)?,
                    power: k.within("power", 1.0, 0.0, 100.0)?,
                    flare: k.within("flare", 0.0, 0.0, 4096.0)?,
                    lamp: k.text("lamp", "")?,
                    facing: k.flag("facing", false)?,
                })
            }),
            actors: k.list("actors", |k| {
                let kind = k.need_text("kind")?;
                let mut skill = k.whole("skill", 255)?;
                let mut set = k.set()?;
                let wait = k.text("wait", "")?;
                match wait.as_str() {
                    "" => {}
                    _ if !kind.starts_with("beast_") => return k.wrong("wait", "only for enemies"),
                    "hidden" | "asleep" => {
                        if set.contains_key("value") || set.contains_key("skill") {
                            return k.fault("wait", "remove value and skill from set before using wait");
                        }
                        if wait == "hidden" {
                            set.insert("value".into(), "7".into());
                        } else {
                            skill &= !(128 | 4096);
                        }
                    }
                    _ => return k.wrong("wait", "hidden or asleep"),
                }
                Ok(Actor { glow:k.glow()?,
                    kind,
                    link: k.text("link", "")?,
                    at: k.point("at")?,
                    angle: k.within("angle", 0.0, -360.0, 360.0)?,
                    lift: match k.get("lift") {
                        None => None,
                        Some(_) => Some(k.within("lift", 0.0, -4096.0, 4096.0)?),
                    },
                    tag: k.whole("tag", 0)?,
                    sends: k.whole("sends", 0)?,
                    skill,
                    set,
                })
            }),
            movers: k.list("movers", |k| {
                let made = k.part("parts", |k| Ok(parts(k)));
                let parts = match made {
                    Some(parts) => parts,
                    None if k.has("parts") => return Err(Faults::default()),
                    None => Parts {
                        blocks: vec![Block {
                            outline: k.outline()?,
                            turn: k.within("turn", 0.0, -360.0, 360.0)?,
                            skins: Skins::default(),
                            faces: Faces::new(),
                        }],
                        ..Parts::default()
                    },
                };
                Ok(Moving { glow:k.glow()?,
                    kind: k.need_text("kind")?,
                    name: k.text("name", "")?,
                    link: k.text("link", "")?,
                    boxed: !k.has("parts"),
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
                    }),
                    tag: k.whole("tag", 0)?,
                    sends: k.whole("sends", 0)?,
                    set: k.set()?,
                })
            }),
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
            }),
            rows: std::mem::take(&mut k.rows),
        };
        k.notes(NOTES_MAX);
        if plan.rooms.is_empty() && !plan.rows.lost("rooms") {
            k.faults
                .keep::<()>(k.fault("rooms", "a level needs at least one room"));
        }
        if plan.pictures.len() > PICTURES_MAX {
            plan.pictures.truncate(PICTURES_MAX);
            let expected = format!("a list of at most {PICTURES_MAX} pictures");
            k.faults.keep::<()>(k.wrong("pictures", &expected));
        }
        plan
    }
}
