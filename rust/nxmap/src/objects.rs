use crate::Vec3;
use crate::plan::{Light, Plan};
use std::collections::BTreeMap;
use std::fmt::Write;

#[derive(Clone, Debug, PartialEq)]
pub struct Glow {
    pub name: String,
    pub on: Option<bool>,
    pub fixed: Option<bool>,
    pub colour: Option<Vec3>,
    pub strength: f32,
    pub reach: f32,
    pub cone: f32,
    pub push: Option<bool>,
    pub carry: Option<bool>,
}

type Row = BTreeMap<String, String>;

fn identified(row: &mut Row, name: &str) {
    if !name.is_empty() && name.len() <= 64 {
        let mut digits = String::new();
        for b in name.bytes() {
            let _ = write!(digits, "{b:02x}");
        }
        row.insert("nxid".into(), digits);
    }
}

pub fn lamp(row: &mut Row, l: &Light) {
    identified(row, &l.name);
    let [r, g, b] = l.color;
    row.insert(
        "nxglow".into(),
        format!(
            "{} {} {r} {g} {b} 0 0",
            l.power.min(8.),
            l.radius.min(4096.)
        ),
    );
    row.remove("frad");
}

pub fn rolls(kind: &str) -> bool {
    matches!(
        kind,
        "beachball" | "basketball" | "soccerball" | "heavyball"
    )
}

pub fn native_body(kind: &str) -> bool {
    rolls(kind)
        || matches!(
            kind,
            "emptycrate"
                | "explocrate"
                | "explobarrel"
                | "firebarrel"
                | "trashbag"
                | "trashcrate"
                | "officechair"
                | "icecube"
                | "crate"
                | "oil"
        )
}

pub fn fixed_kind(kind: &str) -> bool {
    matches!(
        kind,
        "vending"
            | "vending2"
            | "vending3"
            | "vending_ammo"
            | "vent"
            | "ventrust"
            | "torchfire"
            | "torchfirebig"
            | "decocam"
            | "lamp"
            | "console"
            | "harddeco"
            | "hardglass"
    )
}

pub fn infer(kind: &str) -> Option<Vec3> {
    let lower = kind.to_ascii_lowercase();
    if lower.starts_with("vending")
        || lower.contains("screen")
        || lower.contains("monitor")
        || lower == "console"
    {
        Some([0.24, 0.48, 1.])
    } else if lower.contains("fire")
        || lower.contains("flame")
        || lower.contains("lava")
        || lower.contains("torch")
    {
        Some([1., 0.34, 0.065])
    } else if lower.contains("light") || lower.contains("lamp") || lower.contains("neon") {
        Some(crate::light::albedo(&lower))
    } else {
        None
    }
}

impl Glow {
    pub fn fixed(&self, kind: &str, link: &str) -> bool {
        link.is_empty()
            && self.name.is_empty()
            && !self.carry.unwrap_or(false)
            && !self.push.unwrap_or(false)
            && self.cone == 0.
            && self.fixed.unwrap_or_else(|| fixed_kind(kind))
            && !native_body(kind)
            && !kind.starts_with("beast_")
    }

    pub fn rgb(&self, kind: &str) -> Option<Vec3> {
        if self.on == Some(false) {
            return None;
        }
        self.colour
            .or_else(|| infer(kind))
            .or_else(|| self.on.unwrap_or(false).then_some([1., 0.78, 0.48]))
    }

    pub(crate) fn write(&self, row: &mut Row, kind: &str, link: &str, mover: bool) {
        let name = if self.name.is_empty() {
            row.get("wname").cloned().unwrap_or_default()
        } else {
            self.name.clone()
        };
        let colour = self.rgb(kind).or_else(|| {
            (self.on.is_none()
                && row
                    .get("glow")
                    .is_some_and(|s| s == "true" || s.parse::<f32>().is_ok_and(|n| n > 0.)))
            .then_some([1., 0.78, 0.48])
        });
        let mut flags = if mover { 2 } else { 1 };
        if native_body(kind) && !mover {
            for (value, mask) in [(self.push, 4), (self.carry, 16)] {
                if let Some(on) = value {
                    flags |= if on { mask } else { mask * 2 };
                }
            }
        }
        if colour.is_none() && flags < 4 {
            return;
        }
        if !mover && name.is_empty() && self.fixed(kind, link) {
            flags |= 64;
        }
        identified(row, &name);
        let [r, g, b] = colour.unwrap_or_default();
        row.insert(
            "nxglow".into(),
            format!(
                "{} {} {r} {g} {b} {} {flags}",
                self.strength, self.reach, self.cone
            ),
        );
    }
}

pub(crate) fn baked(plan: &Plan) -> Option<Plan> {
    if !plan.lighting.modern() {
        return None;
    }
    let mut extra = plan
        .actors
        .iter()
        .filter_map(|a| {
            if !a.glow.fixed(&a.kind, &a.link) || a.set.contains_key("wname") {
                return None;
            }
            let mut at = a.at;
            at[1] += a.lift.unwrap_or(if a.kind.starts_with("vending") {
                112.
            } else {
                48.
            });
            Some(Light {
                name: String::new(),
                shaft: Some(false),
                at,
                color: a.glow.rgb(&a.kind)?,
                radius: a.glow.reach,
                size: 32.,
                power: a.glow.strength,
                flare: 0.,
                lamp: String::new(),
                facing: false,
            })
        })
        .take(128)
        .peekable();
    if extra.peek().is_none() && plan.lights.iter().all(|l| l.name.is_empty()) {
        return None;
    }
    let mut fixed = plan.clone();
    fixed.lights.retain(|l| l.name.is_empty());
    fixed.lights.extend(extra);
    Some(fixed)
}

#[derive(Clone, Copy)]
#[repr(C)]
pub struct Fixture {
    pub name: [u8; 65],
    pub kind: [u8; 65],
    pub flags: u32,
    pub row: u32,
    pub light: crate::moving::Light,
    pub power: f32,
}

impl Fixture {
    pub fn read(z: &crate::Zone) -> Option<Self> {
        let mut values = z.text("nxglow").split_ascii_whitespace();
        let mut next = |low, high| {
            let n = values.next()?.parse::<f32>().ok()?;
            (low..=high).contains(&n).then_some(n)
        };
        let power = next(0., 8.)?;
        let reach = next(32., 4096.)?;
        let colour = [next(0., 1.)?, next(0., 1.)?, next(0., 1.)?];
        let cone = next(0., 85.)?;
        let flags = values.next()?.parse::<u32>().ok()?;
        if flags > 127
            || flags & 3 == 3
            || values.next().is_some()
            || z.at.iter().any(|v| !v.is_finite() || v.abs() > 1e6)
            || z.kind.len() > 64
            || z.kind.is_empty()
        {
            return None;
        }
        let mut name = [0; 65];
        let id = z.text("nxid");
        if !id.len().is_multiple_of(2) || id.len() > 128 || !id.is_ascii() {
            return None;
        }
        for (v, pair) in name.iter_mut().zip(id.as_bytes().as_chunks::<2>().0) {
            *v = u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()?;
            if *v == 0 {
                return None;
            }
        }
        let mut kind = [0; 65];
        kind[..z.kind.len()].copy_from_slice(z.kind.as_bytes());
        let [x, y, zq, w] = z.turn;
        let direction = [
            -2. * (w * y + zq * x),
            -2. * (zq * y - x * w),
            2. * (x * x + y * y) - 1.,
        ];
        Some(Self {
            name,
            kind,
            flags,
            row: 0,
            power,
            light: crate::moving::Light {
                at: z.at,
                reach,
                colour,
                direction,
                cone,
            },
        })
    }
}

#[unsafe(no_mangle)]
extern "C" fn nx_fixtures(data: *const u8, len: usize, out: *mut Fixture, cap: usize) -> usize {
    if data.is_null() || len > 8 << 20 || out.is_null() || cap > 128 {
        return 0;
    }
    let bytes = unsafe { std::slice::from_raw_parts(data, len) };
    if !bytes.windows(7).any(|s| s == b"nxglow=") {
        return 0;
    }
    let Ok(zones) = crate::map::zones(bytes) else {
        return 0;
    };
    let mut n = 0;
    for (index, z) in zones.iter().enumerate() {
        if n == cap {
            break;
        }
        let Some(mut source) = Fixture::read(z) else {
            continue;
        };
        source.row = index as u32;
        unsafe {
            out.add(n).write(source);
        }
        n += 1;
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn room() -> serde_json::Value {
        json!({"lighting":"normal","rooms":[{"min":[-256,0,-256],"max":[256,256,256],"name":"store"}],"start":{"at":[0,0,160]},"exit":{"at":[0,0,-192]},"actors":[{"kind":"beachball","at":[0,0,0],"glow":"on","editor":{"name":"red ball"}}]})
    }
    #[test]
    fn names_and_switches() -> Result<(), String> {
        let mut value = room();
        value["lights"] = json!([{"at":[0,155,0],"name":"ceiling","lamp":"bluelight1","size":64}]);
        let p = Plan::from_json(&value)?;
        assert!(baked(&p).is_some_and(|p| p.lights.is_empty()));
        let files = crate::map_files(&p)?;
        let bytes = &files
            .iter()
            .find(|(s, _)| *s == "map.zone")
            .ok_or("no zones")?
            .1;
        let z = crate::map::zones(bytes)?;
        let sources: Vec<_> = z.iter().filter_map(Fixture::read).collect();
        assert_eq!(sources.len(), 2);
        assert_eq!(&sources[0].name[..7], b"ceiling");
        assert_eq!(&sources[1].name[..8], b"red ball");
        assert_eq!(sources[1].flags, 1);
        Ok(())
    }

    #[test]
    fn fixed_and_detachable_do_not_share_a_pool() -> Result<(), String> {
        let mut v = room();
        v["actors"] = json!([{"kind":"vending","at":[0,0,0]}]);
        let p = Plan::from_json(&v)?;
        assert!(baked(&p).is_some_and(|p| p.lights.len() == 1));
        v["actors"][0]["lighting"] = json!("moving");
        assert!(baked(&Plan::from_json(&v)?).is_none());
        v["actors"][0]["glow_radius"] = json!(65536);
        assert!(Plan::from_json(&v).is_err());
        Ok(())
    }
}
