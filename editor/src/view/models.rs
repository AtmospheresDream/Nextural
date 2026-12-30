mod signs;
use super::assets::Sources;
use super::pick::{strike, through};
use super::scene::{normal, turned};
use super::skins::Retry;
use crate::desk::Shown;
use crate::live::Shape;
use crate::look::{Tint, rgb};
use crate::paint::Image;
use crate::paint::stage::{Corner, Grid, Mesh};
use crate::plan::{Place, class, rows};
use crate::ui::Ui;
use crate::window::Waker;
use nxmap::{Stock, Zone};
use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

type P = [f32; 3];

const PICTURE: usize = 128;
const FINE: usize = PICTURE * 2;
const MOST: usize = 60_000;
const EACH: usize = 3;
const HEART: Tint = rgb(0xd8_2c_2c);

const NAMES: [(&str, &str, usize); 71] = [
    ("beast_bat", "beast/devilbat/devilbat", 20),
    ("beast_bigeye", "beast/bigeye", 0),
    ("beast_biginsect", "beast/biginsect/biginsect", 10),
    ("beast_bloop", "beast/bloop/bloop", 70),
    ("beast_brainprime", "beast/brainprime/brainprime", 20),
    (
        "beast_brainsuckerboss",
        "beast/brainsuckerboss/brainsuckerboss",
        10,
    ),
    ("beast_brainsuck", "beast/brainsucker/brainsucker", 10),
    ("beast_brute", "beast/brutex/brutex", 10),
    ("beast_creep", "beast/creep/creep", 30),
    ("beast_dinoblue", "beast/dinoalt/dinoalt", 30),
    ("beast_dino", "beast/dino/dino", 30),
    ("beast_fembrute", "beast/fembrute/fembrute", 10),
    ("beast_femflame", "beast/femflame/femflame", 10),
    ("beast_femhoming", "beast/femhoming/femhoming", 10),
    ("beast_feminvis", "beast/fembrute/fembrute", 10),
    ("beast_femlaunch", "beast/femlaunch/femlaunch", 10),
    ("beast_femmach", "beast/femmach/femmach", 10),
    ("beast_femrocket", "beast/femrocket/femrocket", 10),
    ("beast_femshot", "beast/femshotbrute/femshotbrute", 10),
    ("beast_fishy", "beast/fishy/fishy", 20),
    ("beast_flamebrute", "beast/bruteflame/bruteflame", 10),
    ("beast_floater", "beast/floater/floater", 30),
    ("beast_frogboss", "beast/frogboss/frogboss", 20),
    ("beast_globule", "beast/globule", 0),
    ("beast_greenbrute", "beast/greenbrute/greenbrute", 10),
    ("beast_hollow", "beast/hollow/hollow", 10),
    ("beast_hunter", "beast/hunter/hunter", 10),
    ("beast_insect", "beast/insect/insect", 10),
    ("beast_invader", "beast/invader/invader", 20),
    ("beast_jelly", "beast/jelly/jelly", 40),
    (
        "beast_jumpbruteflame",
        "beast/jumpbrute/jumpbrute=beast/jumpflame/jumpflame",
        10,
    ),
    (
        "beast_jumpbrutelaunch",
        "beast/launchbrutex/launchbrutex",
        10,
    ),
    (
        "beast_jumpbrutemach",
        "beast/jumpmachbrute/jumpmachbrute",
        10,
    ),
    ("beast_jumpbruteshot", "beast/shotbrutex/shotbrutex", 10),
    ("beast_jumpbrute", "beast/jumpbrute/jumpbrute", 10),
    ("beast_largebloop", "beast/megabloop/megabloop", 20),
    ("beast_launchbrute", "beast/launchbrute/launchbrute", 10),
    ("beast_lizardred", "beast/rocketbeastalt/rocketbeastalt", 10),
    ("beast_lizard", "beast/rocketbeast/rocketbeast", 10),
    ("beast_minibloop", "beast/minibloop/minibloop", 5),
    ("beast_minibrute", "beast/minigunbrute/minigunbrute", 10),
    (
        "beast_monsthandleft",
        "beast/monsthandleft/monsthandleft=beast/monsthand/monsthand",
        5,
    ),
    ("beast_monsthand", "beast/monsthand/monsthand", 5),
    ("beast_mouth", "beast/fishy/fishy", 20),
    ("beast_rocketslug", "beast/rocketslug/rocketslug", 10),
    ("beast_sawbot", "beast/sawbot/sawbot", 10),
    ("beast_shotbrute", "beast/shotbrute/shotbrute", 10),
    ("beast_smalleye", "beast/smalleye", 0),
    ("beast_spider", "beast/spider/spider", 30),
    ("beast_unclimb", "beast/uncyb8/uncyb8", 27),
    ("beast_undead", "beast/uncyb8/uncyb8", 27),
    ("beast_waspbrute", "beast/waspbrute/waspbrute", 45),
    ("beast_waspnest", "beast/waspnest/waspnest", 0),
    ("beast_wasp", "beast/wasp/wasp", 30),
    ("beast_waterbeast", "beast/waterbeast/waterbeast", 10),
    ("switch_1", "door/knob", 0),
    ("switch_3", "door/fnswitch", 0),
    ("switch_6", "door/pipeswitch", 0),
    ("switch_7", "door/wallswitch", 0),
    ("switch_8", "door/button", 0),
    ("sbtn", "door/sbtn1", 0),
    ("crate", "deco/crate", 0),
    ("emptycrate", "deco/crate", 0),
    ("jumpexplo", "deco/jumpbarrel", 0),
    ("smallglass", "deco/barglass", 0),
    ("soccerball", "deco/soccer", 0),
    ("vent", "deco/vent", 0),
    ("vending3", "item/vending3", 0),
    ("vending2", "item/vending2", 0),
    ("vending_ammo", "item/vending_ammo", 0),
    ("vending", "item/vending", 0),
];

fn whole(data: &[u8], at: usize) -> Option<usize> {
    let four = data.get(at..at.checked_add(4)?)?;
    usize::try_from(i32::from_le_bytes(four.try_into().ok()?)).ok()
}

fn part(data: &[u8], at: usize) -> Option<f32> {
    let four = data.get(at..at.checked_add(4)?)?;
    let value = f32::from_le_bytes(four.try_into().ok()?);
    (value.is_finite() && value.abs() < 1e6).then_some(value)
}

fn parts<const N: usize>(data: &[u8], at: usize) -> Option<[f32; N]> {
    let mut out = [0.0; N];
    for (i, v) in out.iter_mut().enumerate() {
        *v = part(data, at + i * 4)?;
    }
    Some(out)
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Spot {
    at: P,
    from: [f32; 2],
}

#[derive(Debug, Default)]
struct Raw {
    spots: Vec<Spot>,
    order: Vec<usize>,
}

fn mesh(data: &[u8]) -> Option<Raw> {
    let (triangles, count) = (whole(data, 0)?, whole(data, 4)?);
    let first = 80 + triangles.min(MOST) * 12;
    if triangles > MOST || count > MOST || data.len() < first + count * 32 {
        return None;
    }
    let order: Option<Vec<usize>> = (0..triangles * 3)
        .map(|i| whole(data, 80 + i * 4).filter(|i| *i < count))
        .collect();
    let spots: Option<Vec<Spot>> = (0..count)
        .map(|i| {
            let at = first + i * 32;
            Some(Spot {
                at: parts(data, at)?,
                from: parts(data, at + 12)?,
            })
        })
        .collect();
    Some(Raw {
        spots: spots?,
        order: order?,
    })
}

#[derive(Clone, Copy)]
struct Pose {
    at: P,
    turn: [f32; 4],
    size: P,
}

impl Pose {
    fn read(data: &[u8], at: usize) -> Option<Pose> {
        Some(Pose {
            at: parts(data, at)?,
            turn: parts(data, at + 12)?,
            size: parts(data, at + 28).unwrap_or([1.0; 3]),
        })
    }

    fn out(&self, p: P) -> P {
        let p = turned(self.turn, [0, 1, 2].map(|i| p[i] * self.size[i]));
        [0, 1, 2].map(|i| p[i] + self.at[i])
    }

    fn back(&self, p: P) -> P {
        let [x, y, z, w] = self.turn;
        turned([-x, -y, -z, w], [0, 1, 2].map(|i| p[i] - self.at[i]))
    }
}

fn flashes(names: &str, script: &str) -> Vec<usize> {
    let named = names.lines().filter_map(|line| {
        let (bone, name) = line.split_once("::")?;
        let flash = name.trim_start().to_ascii_lowercase().starts_with("muzzle");
        flash.then(|| bone.trim().parse().ok())?
    });
    let told = script.lines().filter_map(|line| {
        let words: Vec<&str> = line.split_whitespace().collect();
        (words.first() == Some(&"SETMUZZLEID")).then(|| words.get(2)?.parse().ok())?
    });
    named.chain(told).collect()
}

fn stand(
    raw: &mut Raw,
    (bones, poses): (&[u8], &[u8]),
    frame: usize,
    hidden: &[usize],
) -> Option<()> {
    let (count, spots) = (whole(bones, 12)?, whole(bones, 16)?);
    let (moving, frames) = (whole(poses, 12)?, whole(poses, 16)?);
    if count == 0 || count > 256 || count != moving || spots != raw.spots.len() {
        return None;
    }
    let first = 36usize.checked_add(frame.min(frames.checked_sub(1)?).checked_mul(count * 40)?)?;
    let mut ways: Vec<Vec<(Pose, Pose)>> = vec![];
    for i in 0..count {
        let at = 36 + i * 76;
        let own = (
            Pose::read(bones, at + 12)?,
            Pose::read(poses, first + i * 40)?,
        );
        let mut way = vec![own];
        if whole(bones, at + 8)? > 0 {
            way.extend(ways.get(whole(bones, at + 4)?)?.iter().copied());
        }
        ways.push(way);
    }
    let skin = 36 + count * 76 + 8;
    let bone = |i: usize| whole(bones, skin + i * 60 + 28);
    let made: Option<Vec<P>> = raw
        .spots
        .iter()
        .enumerate()
        .map(|(i, spot)| {
            let way = ways.get(bone(i)?)?;
            let rest = way.iter().rev().fold(spot.at, |p, pose| pose.0.back(p));
            Some(way.iter().fold(rest, |p, pose| pose.1.out(p)))
        })
        .collect();
    for (spot, at) in raw.spots.iter_mut().zip(made?) {
        spot.at = at;
    }
    let triangles = raw.order.as_chunks::<3>().0.iter();
    let kept = triangles.filter(|t| bone(t[0]).is_none_or(|b| !hidden.contains(&b)));
    raw.order = kept.flatten().copied().collect();
    Some(())
}

fn lit(n: P) -> f32 {
    let long = |v: P| v.map(|x| x * x).iter().sum::<f32>().sqrt().max(1e-6);
    let from: P = [-0.45, 0.8, -0.55];
    let way: f32 = (0..3).map(|i| n[i] * from[i]).sum::<f32>() / long(from) / long(n);
    0.7 + 0.3 * way
}

#[derive(Default)]
struct Made {
    missing: Option<String>,
    corners: Vec<Corner>,
    skins: Vec<(usize, Option<nxmap::Image>)>,
    picture: Vec<Tint>,
}

fn corners(raw: &Raw, base: Tint, size: f32) -> Vec<Corner> {
    let key = |p: P| p.map(|v| (v * 64.0).round() as i32);
    let mut smooth: HashMap<[i32; 3], P> = HashMap::new();
    let triangles = raw.order.as_chunks::<3>().0;
    let spots = |t: &[usize; 3]| t.map(|i| raw.spots[i]);
    for t in triangles {
        let ends = spots(t).map(|s| s.at);
        let n = normal(ends);
        for p in ends {
            let sum = smooth.entry(key(p)).or_default();
            *sum = [0, 1, 2].map(|i| sum[i] + n[i]);
        }
    }
    let mut out = vec![];
    for t in triangles {
        let ends = spots(t);
        let flat = normal(ends.map(|s| s.at));
        out.extend(ends.map(|s| {
            let round = smooth.get(&key(s.at)).copied().unwrap_or(flat);
            let light = lit([0, 1, 2].map(|i| flat[i] * 0.6 + round[i]));
            let tint = [0, 1, 2].map(|i| (f32::from(base[i]) * light).min(255.0) as u8);
            Corner {
                at: s.at.map(|v| v * size),
                from: s.from,
                tint: [tint[0], tint[1], tint[2], 255],
            }
        }));
    }
    out
}

pub fn bounds(corners: &[Corner]) -> [P; 2] {
    let start = [[f32::MAX; 3], [f32::MIN; 3]];
    corners.iter().fold(start, |[l, h], c| {
        [
            [0, 1, 2].map(|i| l[i].min(c.at[i])),
            [0, 1, 2].map(|i| h[i].max(c.at[i])),
        ]
    })
}

fn picture(corners: &[Corner], skins: &[(usize, Option<nxmap::Image>)], front: bool) -> Vec<Tint> {
    let [low, high] = bounds(corners);
    let size = less(high, low);
    let (yaw, pitch) = if front || size[0] >= size[2] {
        (25.0f32, 12.0f32)
    } else {
        (65.0, 16.0)
    };
    let ((sy, cy), (sp, cp)) = (yaw.to_radians().sin_cos(), pitch.to_radians().sin_cos());
    let see = |p: P| {
        let (x, z) = (-p[0] * cy + p[2] * sy, p[0] * sy + p[2] * cy);
        [x, p[1] * cp - z * sp, p[1] * sp + z * cp]
    };
    let seen: Vec<Corner> = corners
        .iter()
        .map(|c| Corner {
            at: see(c.at),
            ..*c
        })
        .collect();
    let [low, high] = bounds(&seen);
    let wide = (high[0] - low[0]).max(high[1] - low[1]).max(1e-3);
    let step = (FINE as f32 - 12.0) / wide;
    let middle = [0, 1].map(|i| f32::midpoint(low[i], high[i]));
    let half = FINE as f32 / 2.0;
    let mut deep = vec![f32::MAX; FINE * FINE];
    let mut dots = vec![[0u8; 4]; FINE * FINE];
    let mut skins = skins.iter().peekable();
    for (i, t) in seen.as_chunks::<3>().0.iter().enumerate() {
        while skins.peek().is_some_and(|s| s.0 <= i * 3) {
            skins.next();
        }
        let skin = skins.peek().and_then(|s| s.1.as_ref());
        let p = t.map(|c| {
            [
                half + (c.at[0] - middle[0]) * step,
                half - (c.at[1] - middle[1]) * step,
            ]
        });
        let whole =
            (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
        if whole >= -1e-6 {
            continue;
        }
        let span = |i: usize| {
            let all = p.map(|q| q[i]);
            let low = all.iter().copied().fold(f32::MAX, f32::min).max(0.0) as usize;
            let high = all.iter().copied().fold(f32::MIN, f32::max).max(0.0) as usize;
            low..(high + 1).min(FINE)
        };
        for y in span(1) {
            for x in span(0) {
                let q = [x as f32 + 0.5, y as f32 + 0.5];
                let edge = |a: [f32; 2], b: [f32; 2]| {
                    ((b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0])) / whole
                };
                let w = [edge(p[1], p[2]), edge(p[2], p[0]), edge(p[0], p[1])];
                if w.iter().any(|v| *v < 0.0) {
                    continue;
                }
                let mix =
                    |of: &dyn Fn(&Corner) -> f32| -> f32 { (0..3).map(|i| of(&t[i]) * w[i]).sum() };
                let far = mix(&|c| c.at[2]);
                let at = y * FINE + x;
                if far >= deep[at] {
                    continue;
                }
                let dot = skin.map_or([255; 4], |s| {
                    let of = |v: f32, n: usize| {
                        ((v - v.floor()) * n as f32).min(n as f32 - 1.0) as usize
                    };
                    s.at(
                        of(mix(&|c| c.from[0]), s.width),
                        of(mix(&|c| c.from[1]), s.height),
                    )
                });
                if dot[3] < 128 {
                    continue;
                }
                deep[at] = far;
                let tint = [0, 1, 2].map(|i| {
                    let light = mix(&|c| f32::from(c.tint[i])) / 255.0;
                    (f32::from(dot[i]) * light * 1.25).min(255.0) as u8
                });
                dots[at] = [tint[0], tint[1], tint[2], 255];
            }
        }
    }
    let mut out = Vec::with_capacity(PICTURE * PICTURE);
    for y in 0..PICTURE {
        for x in 0..PICTURE {
            let four =
                [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(i, j)| dots[(y * 2 + j) * FINE + x * 2 + i]);
            let full = four.iter().filter(|d| d[3] > 0).count().max(1) as u16;
            let sum = |i: usize| four.iter().map(|d| u16::from(d[i])).sum::<u16>();
            out.push([
                (sum(0) / full) as u8,
                (sum(1) / full) as u8,
                (sum(2) / full) as u8,
                (sum(3) / 4) as u8,
            ]);
        }
    }
    out
}

fn less(a: P, b: P) -> P {
    [0, 1, 2].map(|i| a[i] - b[i])
}

fn spawned(kind: &str) -> &str {
    match kind {
        "item_armor" | "item_vest" => "armor_med",
        "item_burger" => "food_burger",
        "item_sixpack" => "food_sixpack",
        "item_soda" => "food_soda",
        _ => kind,
    }
}

fn scale(kind: &str) -> f32 {
    match kind {
        "targetball" => 0.8,
        "beast_rocketslug_small" | "beast_dinosmall" | "beast_smalleye" => 0.5,
        "beast_bat" => 0.6,
        "beast_biginsect" | "beast_waspnest" | "food_burger" => 2.,
        "beast_brainsuckerboss" => 1.2,
        _ => 1.,
    }
}

fn path(kind: &str) -> (String, usize) {
    if let Some(n) = NAMES.iter().find(|n| kind == n.0) {
        return (n.1.into(), n.2);
    }
    let (name, frame) = match kind {
        "beast_zombiecow" => ("test/zombiecow", 10),
        "beast_splaser" => ("test/splaser", 10),
        "beast_jumpbruteinvis" => ("beast/jumpbrute/jumpbrute", 10),
        "beast_dinosmall" | "beast_dinoshade" => ("beast/dino/dino", 30),
        "beast_spiderclimb" | "beast_spiderfall" | "beast_spiderbomb" => {
            ("beast/spider/spider", 30)
        }
        "beast_creepsmall" | "beast_creepboss" => ("beast/creep/creep", 30),
        "beast_rocketslug_small" => ("beast/rocketslug_alt/rocketslug_alt", 10),
        "beast_brainsuckinv" | "beast_brainsucker" => ("beast/brainsucker/brainsucker", 10),
        "smallpalm" => ("deco/smallpalm_body=deco/palm", 0),
        "tallpalm" => ("deco/tallpalm_body=deco/palm", 0),
        "brainjar" => ("deco/pickledbrain", 0),
        "ventrust" => ("deco/vent=@mapskin/ventrust", 0),
        "ventice" => ("deco/vent=@mapskin/ventice", 0),
        "ladder" => ("deco/ladder=@mapskin/ladder", 0),
        "seccam" => ("deco/dcam", 0),
        "conturret" => ("beast/turret/turret", 0),
        "tripmine" => ("test/tripmine", 0),
        "bouldx" => ("test/bouldx", 0),
        "snowman" => ("@mesh/snowman", 0),
        "exit" => ("door/exitbutton", 0),
        "exitbutton" | "numpad" | "wgen" | "xgen" | "liftcall" | "liftcon" | "wallcrack"
        | "targetball" | "trigball" | "heavyball" => return (format!("door/{kind}"), 0),
        "armorbonus" | "candy" | "molecule" | "qmark" => return (format!("item/{kind}"), 0),
        _ if let Some(short) = kind.strip_prefix("beast_") => {
            return (format!("beast/{short}/{short}"), 0);
        }
        _ if ["gun_", "item_", "food_", "ammo_", "armor_", "powerup_"]
            .iter()
            .any(|p| kind.starts_with(p)) =>
        {
            return (format!("item/{kind}"), 0);
        }
        _ => return (format!("deco/{kind}"), 0),
    };
    (name.into(), frame)
}

fn base(name: &str) -> String {
    match name.strip_prefix('@') {
        Some(file) => format!("data/{file}"),
        None => format!("data/mesh_{name}"),
    }
}

fn kept(file: &str) -> bool {
    let Some((folder, name)) = file
        .strip_prefix("data/mesh_")
        .and_then(|p| p.split_once('/'))
    else {
        return false;
    };
    if name.ends_with(".png") {
        return false;
    }
    let starts = match folder {
        "beast" => {
            "biginsect bloop brainprime brainsucker/ bruteflame brutex bule/ ceilturret/ creep dino fem fishy flamebot floater globule greenbrute gunbot hollow hunter/ insect invader jumpbrute jumpmach launchbot launchbrute/ megabloop minibloop minigun monsthand plasmbot rocketb rocketslug sawbot shotbrute/ spider turret/ uncyb8 wasp/"
        }
        "deco" => "dcam plant smallpalm tallpalm",
        "door" => "button exitbutton fnswitch heavyball knob pipeswitch switch. switch_ wallswitch",
        "item" => "food_burger food_soda",
        "test" => "splaser tripmine.",
        _ => return false,
    };
    starts.split_whitespace().any(|word| name.starts_with(word))
}

#[derive(Default)]
struct Shelf {
    stock: Option<Stock>,
    sizes: HashMap<String, f32>,
    files: Arc<Sources>,
    cache: Option<PathBuf>,
}

impl Shelf {
    fn new(game: Option<&Path>, files: Arc<Sources>, cache: Option<PathBuf>) -> Self {
        let stock = game.and_then(|g| Stock::open(g).ok());
        let text = game
            .and_then(|g| {
                nxrun::files::read_plain(&g.join("editor/cleanmesh/meshdata.script"), 1 << 20)
            })
            .unwrap_or_default();
        let sizes = String::from_utf8_lossy(&text)
            .lines()
            .filter_map(|line| {
                let mut words = line.split_whitespace();
                let known = words.next()? == "SCALEACT";
                let (kind, size) = (words.next()?, words.next()?.parse::<f32>().ok()?);
                (known && size > 0. && size < 100.).then(|| (kind.to_owned(), size))
            })
            .collect();
        Self {
            stock,
            sizes,
            files,
            cache,
        }
    }

    fn read(&self, path: &str) -> Option<Vec<u8>> {
        if kept(path)
            && let Some(data) = self.stock.as_ref().and_then(|stock| stock.read(path).ok())
        {
            return Some(data);
        }
        self.files
            .read(path)
            .or_else(|| self.stock.as_ref()?.read(path).ok())
    }

    fn skin(&self, paths: &[String]) -> Result<nxmap::Image, String> {
        for path in paths {
            let data = self
                .files
                .picture(path)
                .map_err(|_| path.clone())?
                .or_else(|| self.stock.as_ref()?.read(path).ok());
            if let Some(data) = data {
                return nxmap::Image::preview(&data).ok_or_else(|| path.clone());
            }
        }
        Err(paths.join(" or "))
    }

    fn part(&self, name: &str, frame: usize, kind: &str, made: &mut Made) -> Result<(), String> {
        let (path, skin) = name.split_once('=').unwrap_or((name, name));
        let path = base(path);
        let file = format!("{path}.mdx4");
        let mut raw = self
            .read(&file)
            .and_then(|data| mesh(&data))
            .ok_or(file.clone())?;
        let skin = base(skin);
        let tex = [format!("{skin}.png"), format!("{skin}_skin.png")];
        let skin = match self.skin(&tex) {
            Ok(image) => Some(image),
            Err(_) if kind == "item_heart" => None,
            Err(why) => {
                made.missing.get_or_insert(why);
                Some(nxmap::Image {
                    width: 8,
                    height: 8,
                    pixels: super::skins::checker().to_vec(),
                })
            }
        };
        let rig = if kind == "beast_brainsuckerboss" {
            "data/mesh_beast/brainsucker/brainsucker"
        } else {
            &path
        };
        let bones = format!("{rig}.xskb");
        let poses = format!("{rig}_anim.xska");
        match (self.read(&bones), self.read(&poses)) {
            (Some(bones), Some(data)) => {
                let text = |end: &str| {
                    let data = self.read(&format!("{rig}{end}"));
                    String::from_utf8_lossy(&data.unwrap_or_default()).into_owned()
                };
                let hidden = flashes(&text("_skelname.txt"), &text("_anim.script"));
                stand(&mut raw, (&bones, &data), frame, &hidden).ok_or(poses)?;
            }
            (Some(_), None) => return Err(poses),
            (None, Some(_)) => return Err(bones),
            _ => {}
        }
        if raw.order.is_empty()
            || raw
                .spots
                .iter()
                .any(|s| s.at.iter().any(|v| !v.is_finite() || v.abs() > 1e8))
        {
            return Err(file);
        }
        let size = self.sizes.get(kind).copied().unwrap_or_else(|| scale(kind));
        let tint = if skin.is_some() { [255; 4] } else { HEART };
        made.corners.extend(corners(&raw, tint, size));
        made.skins.push((made.corners.len(), skin));
        Ok(())
    }

    fn prop(&self, kind: &str, made: &mut Made) -> Result<(), String> {
        let plan = serde_json::json!({"rooms":[{"name":"preview","min":[-512,-128,-512],"max":[512,512,512]}],"props":[{"kind":kind,"at":[0,0,0]}]});
        let geometry = nxmap::geometry(&plan);
        let mut faces = geometry
            .faces
            .iter()
            .filter(|f| f.place.list == "props")
            .collect::<Vec<_>>();
        faces.sort_by_key(|f| &f.texture);
        for group in faces.chunk_by(|a, b| a.texture == b.texture) {
            let name = &group[0].texture;
            let path = format!("data/mapskin/{name}.png");
            let skin = self
                .files
                .map_picture(name)
                .map_err(|_| path.clone())?
                .or_else(|| self.read(&path))
                .and_then(|v| nxmap::Image::preview(&v))
                .ok_or(path)?;
            for face in group {
                for i in face.first..face.first + face.count {
                    let tint = [(lit(face.normal) * 255.) as u8; 4];
                    made.corners
                        .extend(geometry.mesh.corners(i as usize).map(|v| Corner {
                            at: v.at,
                            from: v.uv,
                            tint: [tint[0], tint[1], tint[2], 255],
                        }));
                }
            }
            made.skins.push((made.corners.len(), Some(skin)));
        }
        if made.corners.is_empty() {
            return Err(kind.into());
        }
        Ok(())
    }

    fn made(&self, kind: &str) -> Result<Made, String> {
        let kind = spawned(kind);
        if let Some(sign) = signs::sign(kind) {
            return Ok(sign);
        }
        let mut made = Made::default();
        if let Some(prop) = kind.strip_prefix("prop/") {
            self.prop(prop, &mut made)?;
        } else {
            let (name, frame) = path(kind);
            self.part(&name, frame, kind, &mut made)?;
            let extra = match kind {
                "smallpalm" => Some("deco/smallpalm_top=deco/palm"),
                "tallpalm" => Some("deco/tallpalm_top=deco/palm"),
                "coil" => Some("deco/coiltop"),
                "seccam" => Some("deco/dcam_hold=deco/dcam"),
                _ => None,
            };
            if let Some(name) = extra {
                self.part(name, 0, kind, &mut made)?
            }
        }
        made.picture = thumbnail(self.cache.as_deref(), kind, &made);
        Ok(made)
    }
}

fn thumbnail(cache: Option<&Path>, kind: &str, made: &Made) -> Vec<Tint> {
    let render = || picture(&made.corners, &made.skins, kind.starts_with("beast_"));
    let Some(root) = cache else { return render() };
    let mut hash = DefaultHasher::new();
    2u8.hash(&mut hash);
    kind.hash(&mut hash);
    for c in &made.corners {
        c.at.map(f32::to_bits).hash(&mut hash);
        c.from.map(f32::to_bits).hash(&mut hash);
        c.tint.hash(&mut hash);
    }
    for (end, image) in &made.skins {
        end.hash(&mut hash);
        if let Some(image) = image {
            image.width.hash(&mut hash);
            image.pixels.as_flattened().hash(&mut hash);
        }
    }
    let key = hash.finish();
    let file = root.join(format!("{:03x}.rgba", key % 1024));
    let count = PICTURE * PICTURE * 4 + 8;
    if let Some(bytes) = nxrun::files::read_plain(&file, count as u64)
        && bytes.len() == count
        && bytes[..8] == key.to_le_bytes()
    {
        return bytes[8..].as_chunks::<4>().0.to_vec();
    }
    let result = render();
    let mut bytes = key.to_le_bytes().to_vec();
    bytes.extend_from_slice(result.as_flattened());
    if std::fs::create_dir_all(root).is_ok() {
        let _ = crate::settings::replace(&file, &bytes);
    }
    result
}

pub struct Model {
    mesh: Mesh,
    skins: Vec<(usize, Option<Image>)>,
    picture: Option<Rc<Image>>,
    pub corners: Vec<Corner>,
    pub low: P,
    pub high: P,
}

impl Model {
    fn upload(gl: &Rc<crate::paint::Gl>, made: Made) -> Result<Self, String> {
        let mut mesh = Mesh::faces(gl)?;
        mesh.set_faces(&made.corners);
        let mut skins = Vec::with_capacity(made.skins.len());
        for (end, skin) in made.skins {
            let image = match skin {
                Some(s) => {
                    let size = [s.width as u32, s.height as u32];
                    Some(
                        Image::new(gl, size, &s.pixels)
                            .ok_or("OpenGL could not load the model texture.")?,
                    )
                }
                None => None,
            };
            skins.push((end, image));
        }
        let [low, high] = bounds(&made.corners);
        Ok(Self {
            mesh,
            skins,
            picture: Image::new(gl, [PICTURE as u32; 2], &made.picture).map(Rc::new),
            corners: made.corners,
            low,
            high,
        })
    }
}

type Work = (
    Sender<(String, bool)>,
    Receiver<(String, Result<Made, String>)>,
);

#[derive(Default)]
pub struct Models {
    all: HashMap<String, Option<Model>>,
    asked: HashSet<String>,
    game: Option<PathBuf>,
    files: Arc<Sources>,
    failed: HashMap<String, Retry>,
    pub missing: HashMap<String, String>,
    work: Option<Work>,
    pub version: u64,
}

impl Models {
    fn want(&mut self, kind: &str) {
        if kind.is_empty() || self.asked.contains(kind) || kind.len() > 96 {
            return;
        }
        self.asked.insert(kind.into());
        let (ask, _) = self.work.get_or_insert_with(|| {
            let (ask, asked) = channel::<(String, bool)>();
            let (send, back) = std::sync::mpsc::sync_channel(EACH);
            let game = self.game.clone();
            let files = self.files.clone();
            let _ = std::thread::Builder::new()
                .name("models".into())
                .spawn(move || {
                    let mut shelf = Shelf::new(
                        game.as_deref(),
                        files,
                        Some(crate::settings::data().join("pictures-v1")),
                    );
                    let mut last = None::<std::time::Instant>;
                    while let Ok((kind, retry)) = asked.recv() {
                        if retry
                            && last.is_none_or(|t| {
                                t.elapsed() >= std::time::Duration::from_millis(400)
                            })
                        {
                            shelf.stock = game.as_ref().and_then(|g| Stock::open(g).ok());
                            last = Some(std::time::Instant::now());
                        }
                        let made = shelf.made(&kind);
                        if send.send((kind, made)).is_err() {
                            return;
                        }
                        Waker.wake();
                    }
                });
            (ask, back)
        });
        if ask.send((kind.into(), false)).is_err() {
            self.all.insert(kind.into(), None);
        }
    }

    pub fn tick(
        &mut self,
        ui: &mut Ui,
        log: &mut crate::parts::log::Shared,
        game: Option<&PathBuf>,
        files: &Arc<Sources>,
    ) -> bool {
        if self.game.as_ref() != game || !Arc::ptr_eq(files, &self.files) {
            *self = Models {
                game: game.cloned(),
                files: files.clone(),
                version: self.version + 1,
                ..Models::default()
            };
        }
        let mut count = 0;
        while count < EACH
            && let Some((kind, made)) = self.work.as_ref().and_then(|w| w.1.try_recv().ok())
        {
            count += 1;
            self.version += 1;
            let mut missing = made.as_ref().ok().and_then(|m| m.missing.clone());
            let model = match made.and_then(|m| Model::upload(&ui.gl, m)) {
                Ok(model) => Some(model),
                Err(why) => {
                    missing = Some(why);
                    None
                }
            };
            if let Some(why) = missing {
                if game.is_some() {
                    if !self.failed.entry(kind.clone()).or_default().failed() {
                        continue;
                    }
                    let line = format!("Model {kind} – missing or unreadable {why}");
                    eprintln!("{line}");
                    log.add(line, 4000);
                    self.missing.insert(kind.clone(), why);
                }
            } else {
                self.failed.remove(&kind);
                self.missing.remove(&kind);
            }
            self.all.insert(kind, model);
        }
        if let Some((ask, _)) = &self.work {
            for (kind, retry) in &mut self.failed {
                if retry.due(ui) {
                    let _ = ask.send((kind.clone(), true));
                }
            }
        }
        count == EACH
    }

    pub fn is_busy(&self) -> bool {
        self.asked.len() > self.all.len()
    }

    pub fn loaded(&self, kind: &str) -> bool {
        matches!(self.all.get(kind), Some(Some(_)))
    }

    pub fn get(&self, kind: &str) -> Option<&Model> {
        self.all.get(kind)?.as_ref().filter(|m| !m.skins.is_empty())
    }

    pub fn preview(&mut self, k: &crate::plan::kinds::Kind) -> Option<&Rc<Image>> {
        if k.list == "props" {
            self.picture(&format!("prop/{}", k.kind))
        } else {
            self.picture(k.kind)
        }
    }

    pub fn picture(&mut self, kind: &str) -> Option<&Rc<Image>> {
        self.want(kind);
        self.all.get(kind)?.as_ref()?.picture.as_ref()
    }

    pub fn has(&self, shape: &Shape) -> HashSet<Place> {
        let things = shape.geometry.things.iter();
        let drawn = things.filter(|z| shows(z) && self.get(&z.kind).is_some());
        drawn.filter_map(|z| z.place).collect()
    }

    pub fn strikes(
        &self,
        shape: &Shape,
        shown: &Shown,
        from: [f64; 3],
        ray: [f64; 3],
        allowed: impl Fn(Place) -> bool,
    ) -> Option<(Place, f64)> {
        let mut best: Option<(Place, f64)> = None;
        for zone in shape.geometry.things.iter().filter(|z| shows(z)) {
            let (Some(place), Some(model)) = (zone.place, self.get(&zone.kind)) else {
                continue;
            };
            let row = rows::row(&shape.plan, &place);
            if !allowed(place) || !row.is_some_and(|row| shown.has(class(&place, row))) {
                continue;
            }
            let [x, y, z, w] = zone.turn;
            let back = |p: P| turned([-x, -y, -z, w], p).map(f64::from);
            let at = model_at(zone, model);
            let start = back([0, 1, 2].map(|i| (from[i] - f64::from(at[i])) as f32));
            let way = back(ray.map(|v| v as f32));
            let (low, high) = (model.low.map(f64::from), model.high.map(f64::from));
            if through(low, high, start, way).is_none() {
                continue;
            }
            for t in model.corners.as_chunks::<3>().0 {
                if let Some((far, _)) = strike(start, way, t.map(|c| c.at))
                    && best.is_none_or(|b| far < b.1)
                {
                    best = Some((place, far));
                }
            }
        }
        best
    }

    pub fn show(
        &mut self,
        ui: &Ui,
        shape: &Shape,
        grid: impl Fn(&Place) -> Option<Grid>,
        tint: impl Fn(&Place) -> Tint,
    ) {
        ui.stage.solid(true);
        for zone in shape.geometry.things.iter().filter(|z| shows(z)) {
            self.want(&zone.kind);
            if let Some(Some(model)) = self.all.get(&zone.kind)
                && let Some(place) = zone.place
                && let Some(grid) = grid(&place)
            {
                let grid = set(&grid, zone, model);
                let mut start = 0;
                for (end, image) in &model.skins {
                    ui.stage.faces(
                        &grid,
                        &model.mesh,
                        start..*end,
                        image.as_ref().map(Image::raw),
                        tint(&place),
                    );
                    start = *end;
                }
                if model.skins.is_empty() {
                    ui.stage.one_side(false);
                    ui.stage.faces(
                        &grid,
                        &model.mesh,
                        0..model.corners.len(),
                        None,
                        tint(&place),
                    );
                    ui.stage.one_side(true);
                }
            }
        }
        ui.stage.solid(false);
    }
}

pub fn shows(zone: &Zone) -> bool {
    zone.place.is_some() && zone.kind != "exitmap"
}

fn model_at(zone: &Zone, model: &Model) -> P {
    let mut at = zone.at;
    if nxmap::objects::rolls(&zone.kind) {
        at[1] += (-model.low[1] - 4.).max(0.);
    }
    at
}
fn set(grid: &Grid, zone: &Zone, model: &Model) -> Grid {
    let at = model_at(zone, model);
    let mut out = [0.0; 16];
    let ways = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|w| turned(zone.turn, w));
    for i in 0..4 {
        for (k, way) in ways.iter().enumerate() {
            out[k * 4 + i] = (0..3).map(|j| grid[j * 4 + i] * way[j]).sum();
        }
        out[12 + i] = grid[12 + i] + (0..3).map(|j| grid[j * 4 + i] * at[j]).sum::<f32>();
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn put(out: &mut Vec<u8>, all: &[f32]) {
        out.extend(all.iter().flat_map(|v| v.to_le_bytes()));
    }

    fn file(size: usize, counts: [i32; 2]) -> Vec<u8> {
        let mut out = vec![0; size];
        out[12..16].copy_from_slice(&counts[0].to_le_bytes());
        out[16..20].copy_from_slice(&counts[1].to_le_bytes());
        out
    }

    fn triangle() -> Vec<u8> {
        let mut out = vec![0; 80];
        out[0] = 1;
        out[4] = 3;
        for i in 0..3i32 {
            out.extend(i.to_le_bytes());
        }
        for at in [[0.0, 0.0, 0.0], [0.0, 8.0, 0.0], [8.0, 0.0, 0.0]] {
            put(&mut out, &at);
            put(&mut out, &[0.0; 4]);
            out.extend([255; 4]);
        }
        out
    }

    #[test]
    fn a_changed_skin_replaces_the_cached_picture() {
        let folder = nxrun::files::Scratch(std::env::temp_dir().join(nxrun::files::unused()));
        let raw = mesh(&triangle()).unwrap();
        let colour = |r| nxmap::Image {
            width: 1,
            height: 1,
            pixels: vec![[r, 80, 125, 255]],
        };
        let mut made = Made {
            corners: corners(&raw, [255; 4], 1.),
            skins: vec![(3, Some(colour(10)))],
            ..Made::default()
        };
        let draw = |made: &Made| thumbnail(Some(&folder.0), "test", made);
        let first = draw(&made);
        let slot = std::fs::read_dir(&folder.0)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        assert_eq!(first, draw(&made));
        std::fs::write(&slot, b"incomplete").unwrap();
        assert_eq!(first, draw(&made));
        assert_eq!(
            std::fs::metadata(&slot).unwrap().len(),
            (8 + PICTURE * PICTURE * 4) as u64
        );
        made.skins[0].1 = Some(colour(240));
        assert_ne!(first, draw(&made));
    }

    #[test]
    fn a_bent_bone_takes_its_corners_along() {
        let mut raw = mesh(&triangle()).unwrap();
        let mut bones = file(36, [2, 3]);
        let still = [0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
        for (i, (over, deep)) in [(-1i32, 0i32), (0, 1)].into_iter().enumerate() {
            bones.extend((i as i32).to_le_bytes());
            bones.extend(over.to_le_bytes());
            bones.extend(deep.to_le_bytes());
            put(&mut bones, &[0.0, 4.0 * i as f32, 0.0]);
            put(&mut bones, &still);
            put(&mut bones, &[0.0; 6]);
        }
        bones.extend([0; 8]);
        for bone in [0i32, 1, 0] {
            bones.extend([0; 24]);
            bones.extend(1i32.to_le_bytes());
            bones.extend(bone.to_le_bytes());
            bones.extend([0; 28]);
        }
        let mut poses = file(36, [2, 1]);
        let half = std::f32::consts::FRAC_1_SQRT_2;
        put(&mut poses, &[0.0, 0.0, 0.0]);
        put(&mut poses, &still);
        put(
            &mut poses,
            &[0.0, 4.0, 0.0, 0.0, 0.0, half, half, 1.0, 1.0, 1.0],
        );
        stand(&mut raw, (&bones, &poses), 7, &[]).unwrap();
        let at = raw.spots[1].at;
        assert!(
            less(at, [-4.0, 4.0, 0.0]).iter().all(|v| v.abs() < 1e-4),
            "{at:?}"
        );
        assert_eq!(raw.spots[2].at, [8.0, 0.0, 0.0]);
        assert_eq!(raw.order.len(), 3);
        stand(&mut raw, (&bones, &poses), 0, &[0]).unwrap();
        assert!(raw.order.is_empty());
    }

    #[test]
    fn the_fire_of_a_gun_is_found_by_its_name() {
        let names = "0 :: body \r\n\r\n6 :: Muzzle01 \r\n7 :: foot";
        assert_eq!(flashes(names, ""), [6]);
        assert_eq!(flashes("", "SETRIBID bot 2\r\nSETMUZZLEID bot 5\r\n"), [5]);
    }

    #[test]
    fn a_broken_file_is_no_model() {
        let good = triangle();
        assert!(mesh(&good).is_some());
        for cut in 0..good.len() {
            assert!(mesh(&good[..cut]).is_none());
        }
        let mut wild = good.clone();
        wild[80] = 9;
        assert!(mesh(&wild).is_none());
        wild[..8].fill(255);
        assert!(mesh(&wild).is_none());
    }

    fn inventory() -> std::collections::BTreeSet<String> {
        let mut all = std::collections::BTreeSet::new();
        for k in crate::plan::kinds::KINDS {
            if k.list == "props" {
                assert!(nxmap::prop_size(k.kind).is_some());
                all.insert(format!("prop/{}", k.kind));
            } else {
                all.insert(k.kind.into());
            }
        }
        for entry in nxmap::catalogue::entries()
            .unwrap()
            .iter()
            .filter(|e| e.kind == "thing")
        {
            if !entry.facts.starts_with("mover,") {
                all.insert(entry.name.into());
            }
        }
        all
    }

    #[test]
    fn the_game_keeps_early_models_and_accepts_their_pictures() {
        let file = |kind, ext| format!("{}.{ext}", base(&path(kind).0));
        assert!(kept(&file("beast_brutex", "mdx4")));
        assert!(!kept(&file("beast_brutex", "png")));
        assert!(!kept(&file("beast_launchbrutex", "mdx4")));
        assert!(kept(&file("food_burger", "mdx4")));
        assert!(!kept(&file("gun_shotgun", "mdx4")));
    }

    #[test]
    fn old_pickups_use_the_models_and_sizes_that_spawn_in_play() {
        for (old, model, size) in [
            ("item_armor", "item/armor_med", 1.),
            ("item_vest", "item/armor_med", 1.),
            ("item_burger", "item/food_burger", 2.),
            ("item_soda", "item/food_soda", 1.),
            ("item_sixpack", "item/food_sixpack", 1.),
        ] {
            let kind = spawned(old);
            assert_eq!(path(kind).0, model);
            assert_eq!(scale(kind), size);
        }
    }

    #[test]
    fn every_kind_has_a_model_a_sign_or_map_geometry() {
        let table = include_str!("../../../docs/editor/thing-coverage.md");
        let known = nxmap::catalogue::entries().unwrap();
        for entry in known
            .iter()
            .filter(|e| e.kind == "thing" && e.facts.starts_with("mover,"))
        {
            assert!(
                table.contains(&format!("| `{}` |", entry.name)),
                "Add mover {} to thing-coverage.md",
                entry.name
            );
        }
        for kind in inventory() {
            assert!(
                table.contains(&format!("| `{kind}` |")),
                "Add {kind} to thing-coverage.md"
            );
            if signs::symbol(&kind).is_some() || kind.starts_with("prop/") {
                continue;
            }
            let (name, _) = path(spawned(&kind));
            let mesh = base(name.split('=').next().unwrap());
            let model = mesh.trim_start_matches("data/");
            assert!(
                matches!(
                    kind.as_str(),
                    "snowman" | "beast_zombiecow" | "beast_splaser" | "tripmine" | "bouldx"
                ) || known.iter().any(|e| e.kind == "model" && e.name == model),
                "{kind} needs {model}"
            );
        }
    }

    #[test]
    #[ignore = "set QUARRY_TEST_GAME to a private copy of the game"]
    fn render_every_kind() {
        let game = PathBuf::from(std::env::var_os("QUARRY_TEST_GAME").unwrap());
        let shelf = Shelf::new(Some(&game), Arc::default(), None);
        let mut wrong = Vec::new();
        for kind in inventory() {
            match shelf.made(&kind) {
                Ok(made) => {
                    if let Some(why) = &made.missing {
                        wrong.push(format!("{kind} needs {why}"));
                    }
                    let [lo, hi] = bounds(&made.corners);
                    println!("{kind} {lo:.1?} {hi:.1?}");
                    if !made.picture.iter().any(|p| p[3] > 128) {
                        wrong.push(format!("{kind} is blank"))
                    }
                    if let Some(folder) = std::env::var_os("QUARRY_PICTURES") {
                        let png = nxmap::Image {
                            width: PICTURE,
                            height: PICTURE,
                            pixels: made.picture,
                        };
                        let name = kind.replace('/', "-");
                        std::fs::write(
                            PathBuf::from(folder).join(format!("{name}.png")),
                            png.encode(),
                        )
                        .unwrap();
                    }
                }
                Err(why) => wrong.push(format!("{kind} needs {why}")),
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
