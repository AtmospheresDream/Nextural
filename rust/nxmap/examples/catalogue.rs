use nxmap::{
    Archive, Image,
    catalogue::{Item, installed},
    read_zones, stock_maps,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};

type Tint = [u8; 4];
#[derive(Clone, Copy)]
struct Corner {
    at: P,
    from: [f32; 2],
    tint: Tint,
}

type P = [f32; 3];

const PICTURE: usize = 256;
const FINE: usize = PICTURE * 2;
const MOST: usize = 60_000;
const NAMES: [(&str, &str, usize); 76] = [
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
    ("beast_fembrute", "beast/fembrute/fembrute", 7),
    ("beast_femflame", "beast/femflame/femflame", 7),
    ("beast_femhoming", "beast/femhoming/femhoming", 7),
    ("beast_feminvis", "beast/fembrute/fembrute", 7),
    ("beast_femlaunch", "beast/femlaunch/femlaunch", 7),
    ("beast_femmach", "beast/femmach/femmach", 7),
    ("beast_femrocket", "beast/femrocket/femrocket", 7),
    ("beast_femshot", "beast/femshotbrute/femshotbrute", 7),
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
    ("beast_largebloop", "beast/megabloop/megabloop", 10),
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
    ("beast_waspbrute", "beast/waspbrute/waspbrute", 10),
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
    ("item_armor", "item/removed/item_armor", 0),
    ("item_burger", "item/removed/item_burger", 0),
    ("item_sixpack", "item/removed/item_sixpack", 0),
    ("item_soda", "item/removed/item_soda", 0),
    ("item_vest", "item/removed/item_vest", 0),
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
    let first = 36 + frame.min(frames.checked_sub(1)?) * count * 40;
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

fn bounds(corners: &[Corner]) -> [P; 2] {
    let start = [[f32::MAX; 3], [f32::MIN; 3]];
    corners.iter().fold(start, |[l, h], c| {
        [
            [0, 1, 2].map(|i| l[i].min(c.at[i])),
            [0, 1, 2].map(|i| h[i].max(c.at[i])),
        ]
    })
}

fn picture(corners: &[Corner], skin: Option<&nxmap::Image>, front: bool) -> Vec<Tint> {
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
    for t in seen.as_chunks::<3>().0 {
        let p = t.map(|c| {
            [
                half + (c.at[0] - middle[0]) * step,
                half - (c.at[1] - middle[1]) * step,
            ]
        });
        let whole =
            (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
        if whole.abs() < 1e-6 {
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
fn normal([a, b, c]: [[f32; 3]; 3]) -> [f32; 3] {
    let (u, v) = (less(b, a), less(c, a));
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let long = n.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-9);
    n.map(|v| v / long)
}
fn turned([x, y, z, w]: [f32; 4], p: [f32; 3]) -> [f32; 3] {
    let cross = |a: [f32; 3], b: [f32; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let q = [x, y, z];
    let t = cross(q, p).map(|v| v * 2.0);
    let u = cross(q, t);
    [0, 1, 2].map(|i| p[i] + t[i] * w + u[i])
}
const GLYPHS: [(char, [u8; 7]); 39] = [
    ('0', [14, 17, 19, 21, 25, 17, 14]),
    ('1', [4, 12, 4, 4, 4, 4, 14]),
    ('2', [14, 17, 1, 2, 4, 8, 31]),
    ('3', [31, 2, 4, 2, 1, 17, 14]),
    ('4', [2, 6, 10, 18, 31, 2, 2]),
    ('5', [31, 16, 30, 1, 1, 17, 14]),
    ('6', [6, 8, 16, 30, 17, 17, 14]),
    ('7', [31, 1, 2, 4, 8, 8, 8]),
    ('8', [14, 17, 17, 14, 17, 17, 14]),
    ('9', [14, 17, 17, 15, 1, 2, 12]),
    ('a', [14, 17, 17, 31, 17, 17, 17]),
    ('b', [30, 17, 17, 30, 17, 17, 30]),
    ('c', [14, 17, 16, 16, 16, 17, 14]),
    ('d', [28, 18, 17, 17, 17, 18, 28]),
    ('e', [31, 16, 16, 30, 16, 16, 31]),
    ('f', [31, 16, 16, 30, 16, 16, 16]),
    ('g', [14, 17, 16, 23, 17, 17, 15]),
    ('h', [17, 17, 17, 31, 17, 17, 17]),
    ('i', [14, 4, 4, 4, 4, 4, 14]),
    ('j', [7, 2, 2, 2, 2, 18, 12]),
    ('k', [17, 18, 20, 24, 20, 18, 17]),
    ('l', [16, 16, 16, 16, 16, 16, 31]),
    ('m', [17, 27, 21, 21, 17, 17, 17]),
    ('n', [17, 17, 25, 21, 19, 17, 17]),
    ('o', [14, 17, 17, 17, 17, 17, 14]),
    ('p', [30, 17, 17, 30, 16, 16, 16]),
    ('q', [14, 17, 17, 17, 21, 18, 13]),
    ('r', [30, 17, 17, 30, 20, 18, 17]),
    ('s', [15, 16, 16, 14, 1, 1, 30]),
    ('t', [31, 4, 4, 4, 4, 4, 4]),
    ('u', [17, 17, 17, 17, 17, 17, 14]),
    ('v', [17, 17, 17, 17, 17, 10, 4]),
    ('w', [17, 17, 17, 21, 21, 21, 10]),
    ('x', [17, 17, 10, 4, 10, 17, 17]),
    ('y', [17, 17, 17, 10, 4, 4, 4]),
    ('z', [31, 1, 2, 4, 8, 16, 31]),
    ('_', [0, 0, 0, 0, 0, 0, 31]),
    ('-', [0, 0, 0, 31, 0, 0, 0]),
    ('/', [1, 2, 2, 4, 8, 8, 16]),
];

fn blank(width: usize, height: usize) -> Image {
    Image {
        width,
        height,
        pixels: vec![[38, 41, 46, 255]; width * height],
    }
}

fn paste(to: &mut Image, from: &Image, left: usize, top: usize, width: usize, height: usize) {
    for y in 0..height {
        for x in 0..width {
            let pixel = from.at(x * from.width / width, y * from.height / height);
            let dest = &mut to.pixels[(top + y) * to.width + left + x];
            let a = u16::from(pixel[3]);
            for i in 0..3 {
                dest[i] = ((u16::from(pixel[i]) * a + u16::from(dest[i]) * (255 - a)) / 255) as u8;
            }
        }
    }
}

fn save(dir: &Path, name: &str, image: &Image) -> Result<(), String> {
    let path = dir.join(format!("{name}.png"));
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(&path, image.encode()).map_err(|e| format!("{}: {e}", path.display()))
}

fn sheet(dir: &Path, kind: &str, page: usize, items: &[(String, Image)]) -> Result<(), String> {
    let width = if kind == "sky" { 512 } else { 288 };
    let height = if kind == "sky" { 128 } else { 256 };
    let mut sheet = blank(4 * width, 4 * (height + 36));
    for (i, (name, image)) in items.iter().enumerate() {
        let (x, y) = (i % 4 * width, i / 4 * (height + 36));
        let span = width.min(image.width);
        paste(&mut sheet, image, x + (width - span) / 2, y, span, height);
        let scale = if name.len() * 12 <= width - 4 { 2 } else { 1 };
        for (n, ch) in name.chars().take(width / 6).enumerate() {
            let Some((_, glyph)) = GLYPHS.iter().find(|g| g.0 == ch.to_ascii_lowercase()) else {
                continue;
            };
            for (j, bits) in glyph.iter().enumerate() {
                for k in (0..5).filter(|k| bits >> (4 - k) & 1 != 0) {
                    let at =
                        (y + height + 6 + j * scale) * sheet.width + x + 2 + (n * 6 + k) * scale;
                    for dy in 0..scale {
                        let start = at + dy * sheet.width;
                        sheet.pixels[start..start + scale].fill([245; 4]);
                    }
                }
            }
        }
    }
    save(dir, &format!("sheets/{kind}_{page:02}"), &sheet)
}

fn colours(image: &Image) -> String {
    let mut counts = BTreeMap::new();
    for &[r, g, b, a] in &image.pixels {
        if a < 128 {
            continue;
        }
        let [r, g, b] = [r, g, b].map(f32::from);
        let hi = r.max(g).max(b);
        let range = hi - r.min(g).min(b);
        let name = if hi < 30.0 {
            "black"
        } else if range < hi * 0.18 || range < 12.0 {
            if hi > 220.0 { "white" } else { "grey" }
        } else {
            let hue = if hi == r {
                (g - b) / range
            } else if hi == g {
                2.0 + (b - r) / range
            } else {
                4.0 + (r - g) / range
            };
            match (60.0 * hue.rem_euclid(6.0)) as u16 {
                0..=13 | 345.. => "red",
                14..=49 if hi < 180.0 => "brown",
                14..=43 => "orange",
                44..=69 => "yellow",
                70..=164 => "green",
                165..=194 => "cyan",
                195..=254 => "blue",
                255..=309 => "purple",
                _ => "pink",
            }
        };
        *counts.entry(name).or_insert(0usize) += 1;
    }
    let total = counts.values().sum::<usize>();
    let mut ranked: Vec<_> = counts.into_iter().collect();
    ranked.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    ranked
        .iter()
        .take(2)
        .filter(|(_, n)| n * 10 >= total)
        .map(|(name, _)| *name)
        .collect::<Vec<_>>()
        .join(" and ")
}

fn png(data: &Archive, file: &str) -> Result<Image, String> {
    Image::decode(&data.read(file)?).ok_or_else(|| format!("cannot read {file}"))
}

fn sky(data: &Archive, folder: &str) -> Result<(String, Image), String> {
    let mut strip = blank(2048, 512);
    let mut sizes = BTreeSet::new();
    for (i, face) in ["ft", "rt", "bk", "lt", "up", "dn"].iter().enumerate() {
        let image = png(data, &format!("{folder}/sky_{face}.png"))?;
        sizes.insert(format!("{} x {}", image.width, image.height));
        if i < 4 {
            for y in 0..512 {
                for x in 0..512 {
                    strip.pixels[y * strip.width + i * 512 + x] =
                        image.at(x * image.width / 512, y * image.height / 512);
                }
            }
        }
    }
    let sizes = sizes.into_iter().collect::<Vec<_>>().join(", ");
    Ok((
        format!("6 faces, {sizes} pixels, {}", colours(&strip)),
        strip,
    ))
}

#[derive(Default)]
struct Notes {
    scales: BTreeMap<String, f32>,
    skins: BTreeMap<String, BTreeSet<String>>,
    used: BTreeMap<(&'static str, String), BTreeSet<String>>,
    things: BTreeMap<String, (usize, BTreeSet<String>)>,
}

impl Notes {
    fn record(&mut self, kind: &'static str, name: &str, place: String) {
        self.used
            .entry((kind, name.to_ascii_lowercase()))
            .or_default()
            .insert(place);
    }

    fn script(&mut self, text: &str) {
        for line in text.lines() {
            let mut tokens = line.split_ascii_whitespace().map(|s| s.trim_matches('"'));
            let (Some(key), Some(first), Some(second)) =
                (tokens.next(), tokens.next(), tokens.next())
            else {
                continue;
            };
            let first = first.to_ascii_lowercase();
            match key.to_ascii_uppercase().as_str() {
                "SETMAPBGM" => self.record("music", second, first),
                "SETMAPSKY" => self.record("sky", second, first),
                "SETMSKIN" if !first.starts_with("mover_") => {
                    self.skins
                        .entry(first)
                        .or_default()
                        .insert(second.to_ascii_lowercase());
                }
                "SCALEACT" => {
                    if let Ok(s) = second.parse::<f32>()
                        && s > 0.0
                        && s < 100.0
                    {
                        self.scales.insert(first, s);
                    }
                }
                _ => {}
            }
        }
    }

    fn gather(game: &Path, data: &Archive) -> Result<Self, String> {
        let mut notes = Self::default();
        for (name, _) in data.names().filter(|(n, _)| n.ends_with(".script")) {
            notes.script(&String::from_utf8_lossy(&data.read(name)?));
        }
        for entry in fs::read_dir(game.join("custom")).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            if entry.file_type().map_err(|e| e.to_string())?.is_file()
                && entry.path().extension().is_some_and(|s| s == "script")
            {
                notes.script(&String::from_utf8_lossy(&bounded(&entry.path())?));
            }
        }
        let meshdata = game.join("editor/cleanmesh/meshdata.script");
        let bytes = bounded(&meshdata)?;
        notes.script(&String::from_utf8_lossy(&bytes));
        for level in stock_maps(game)? {
            let short = level.name.strip_prefix("map_").unwrap_or(&level.name);
            let name = if level.path.parent().is_some_and(|p| p.ends_with("oldmap")) {
                format!("oldmap/{short}")
            } else {
                short.to_owned()
            };
            for z in read_zones(&level.path)? {
                let (count, specs) = notes.things.entry(z.kind.clone()).or_default();
                *count += 1;
                specs.insert(z.spec.clone());
                notes.record("thing", &z.kind, name.clone());
                let kind = match z.kind.as_str() {
                    "trigsound" | "ambient" | "ambientsound" | "moveamb" => "sound",
                    "setbgm" => "music",
                    _ => continue,
                };
                notes.record(kind, z.text("wname"), format!("{name} ({})", z.kind));
            }
        }
        notes.record(
            "sound",
            "hollow_respawn",
            "when a hollow gets back up".into(),
        );
        Ok(notes)
    }
}

fn shared(path: &str) -> Option<&str> {
    Some(match path {
        "beast/bigeyepain" => "beast/bigeye",
        "beast/smalleyepain" => "beast/smalleye",
        "bull/bruterocketb" | "bull/bruterocketc" => "bull/bruterocket",
        "bull/dumpling3" => "bull/dumpling",
        "deco/dcam_hold" => "deco/dcam",
        "deco/hardcrate_old" => "deco/hardcrate",
        "deco/smallpalm_body"
        | "deco/smallpalm_top"
        | "deco/tallpalm_body"
        | "deco/tallpalm_top" => "deco/palm",
        "deco/ventopen" | "deco/ventopenb" => "deco/vent",
        "door/switch" => "door/switch_off",
        "door/switch5" => "door/switch5_off",
        "item/bucket_paint" => "item/powerup_bucket",
        _ => match path.trim_end_matches(|c: char| c.is_ascii_digit()) {
            "debris/bloopgib" => "debris/bloopgib0",
            "debris/botgib" => "debris/botgibx",
            "debris/braingib" => "debris/braingib0",
            "debris/sawbotgib" => "debris/sawbotgib0",
            "debris/slate" => "debris/slate0",
            "debris/gib" => "debris/gib_skin",
            _ => return None,
        },
    })
}

fn model(
    data: &Archive,
    files: &BTreeSet<&str>,
    notes: &Notes,
    item: &Item,
) -> Result<(String, Image), String> {
    let path = item.name.trim_start_matches("mesh_");
    let stem = item.file.trim_end_matches(".mdx4");
    let short = path.rsplit('/').next().unwrap_or(path);
    let named = NAMES
        .iter()
        .find(|(_, p, _)| p.split('=').next() == Some(path) && !p.contains('='))
        .or_else(|| {
            NAMES
                .iter()
                .find(|(_, p, _)| p.split('=').next() == Some(path))
        });
    let (actor, frame) = named.map_or((short, 0), |(kind, _, f)| (*kind, *f));
    let size = notes.scales.get(actor).copied().unwrap_or(1.0);
    let mut raw = mesh(&data.read(&item.file)?).ok_or("invalid mesh")?;
    let bones = format!("{stem}.xskb");
    let poses = format!("{stem}_anim.xska");
    let mut animation = String::new();
    if files.contains(poses.as_str()) {
        let poses = data.read(&poses)?;
        let bones = data.read(&bones)?;
        let text = |suffix: &str| {
            data.read(&format!("{stem}{suffix}"))
                .map(|v| String::from_utf8_lossy(&v).into_owned())
                .unwrap_or_default()
        };
        let hidden = flashes(&text("_skelname.txt"), &text("_anim.script"));
        stand(&mut raw, (&bones, &poses), frame, &hidden).ok_or("invalid pose")?;
        let frames = whole(&poses, 16).ok_or("missing frame count")?;
        let count = whole(&poses, 12).ok_or("missing bone count")?;
        if frames > (poses.len() - 36) / (count * 40) {
            return Err("truncated animation".into());
        }
        animation = format!(", {frames} frames");
    }
    let folder = path.rsplit_once('/').ok_or("missing folder")?.0;
    let assigned = [item.name.as_str(), path, short]
        .iter()
        .find_map(|name| notes.skins.get(*name))
        .and_then(|skins| {
            if skins.len() == 1 {
                skins.first()
            } else {
                None
            }
        })
        .map(|s| format!("{folder}/{s}"));
    let alias = named.and_then(|(_, p, _)| p.split_once('=').map(|(_, s)| s));
    let skin = [assigned.as_deref(), alias, Some(path), shared(path)]
        .into_iter()
        .flatten()
        .flat_map(|p| ["", "_skin"].map(|end| format!("data/mesh_{p}{end}.png")))
        .find(|p| files.contains(p.as_str()));
    let texture = skin.as_deref().map(|s| png(data, s)).transpose()?;
    let tint = if texture.is_some() {
        [255; 4]
    } else {
        [170, 170, 170, 255]
    };
    let corners = corners(&raw, tint, size);
    if corners.is_empty()
        || corners
            .iter()
            .any(|c| c.at.iter().any(|v| !v.is_finite() || v.abs() > 1e8))
    {
        return Err("empty or invalid pose".into());
    }
    let [min, max] = bounds(&corners);
    let [w, h, d] = less(max, min);
    let image = Image {
        width: PICTURE,
        height: PICTURE,
        pixels: picture(&corners, texture.as_ref(), actor.starts_with("beast_")),
    };
    if !image.pixels.iter().any(|p| p[3] >= 128) {
        return Err("empty picture".into());
    }
    let skin = if let Some(file) = skin {
        let name = file
            .rsplit('/')
            .next()
            .unwrap_or(&file)
            .trim_end_matches(".png");
        format!("{name}, {}", colours(&image))
    } else {
        "unknown".into()
    };
    Ok((
        format!("{w:.1} x {h:.1} x {d:.1} units{animation}, skin {skin}"),
        image,
    ))
}

fn bounded(path: &Path) -> Result<Vec<u8>, String> {
    let mut bytes = vec![];
    let file = fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    file.take((128 << 20) + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > 128 << 20 {
        return Err("file too large".into());
    }
    Ok(bytes)
}

fn music(bytes: Vec<u8>) -> Result<String, String> {
    nxparse::content::accept("data5/bgm/track.ogg", &bytes, &[]).map_err(str::to_owned)?;
    let mut child = Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-v",
            "error",
            "-xerror",
            "-threads",
            "1",
            "-filter_threads",
            "1",
            "-f",
            "ogg",
            "-i",
            "pipe:0",
            "-vn",
            "-ac",
            "1",
            "-ar",
            "16000",
            "-f",
            "s16le",
            "pipe:1",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("ffmpeg: {e}"))?;
    let mut input = child.stdin.take().ok_or("no ffmpeg input")?;
    let output = child.stdout.take().ok_or("no ffmpeg output")?;
    let writer = std::thread::spawn(move || input.write_all(&bytes));
    let mut pcm = Vec::new();
    let read = output.take((64 << 20) + 1).read_to_end(&mut pcm);
    let status = child.wait().map_err(|e| e.to_string())?;
    let sent = writer.join().map_err(|_| "ffmpeg pipe failed")?;
    read.map_err(|e| e.to_string())?;
    if !status.success() || sent.is_err() || pcm.is_empty() || pcm.len() > 64 << 20 {
        return Err("could not decode music within 64 MiB".into());
    }
    let mut facts = format!("{:.2} s", pcm.len() as f64 / 32000.0);
    let levels: Vec<_> = pcm
        .as_chunks::<32000>()
        .0
        .iter()
        .map(|second| {
            let energy = second
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&s| f32::from(i16::from_le_bytes(s)).powi(2))
                .sum::<f32>();
            (energy / 16000.0).sqrt()
        })
        .collect();
    if levels.len() >= 10 {
        let average = rms(&levels);
        if levels[0] < average * 0.25 && levels[4] > levels[0] * 2.0 {
            facts.push_str(", rises");
        }
        let end = &levels[levels.len() - 5..];
        if end[4] < average * 0.25 && end[0] > end[4] * 2.0 {
            facts.push_str(", fades out");
        } else if levels
            .iter()
            .all(|&s| s > average * 0.5 && s < average * 1.5)
        {
            facts.push_str(", steady");
        }
    }
    Ok(facts)
}

fn wave(bytes: &[u8]) -> Option<String> {
    nxparse::content::accept("data3/sound/clip.wav", bytes, &[]).ok()?;
    let mut rest = bytes.get(12..whole(bytes, 4)?.checked_add(8)?)?;
    let mut fmt = None;
    let mut data = None;
    let mut marker = false;
    while rest.len() >= 8 {
        let n = whole(rest, 4)?;
        let (chunk, tail) = rest.get(8..)?.split_at_checked(n)?;
        match &rest[..4] {
            b"fmt " => fmt = Some(chunk),
            b"data" => data = Some(chunk),
            b"smpl" if chunk.len() >= 60 && whole(chunk, 28)? > 0 => marker = true,
            _ => {}
        }
        rest = if n % 2 == 1 && !tail.is_empty() {
            &tail[1..]
        } else {
            tail
        };
    }
    let fmt = fmt?;
    let small = |at: usize| {
        Some(usize::from(u16::from_le_bytes(
            fmt.get(at..at + 2)?.try_into().ok()?,
        )))
    };
    let (channels, rate, bits) = (small(2)?, whole(fmt, 4)?, small(14)?);
    if small(0)? != 1
        || !(1..=2).contains(&channels)
        || !(8000..=192000).contains(&rate)
        || !matches!(bits, 8 | 16 | 24)
    {
        return None;
    }
    let width = bits / 8;
    let data = data?;
    if data.len() > 32 << 20 || !data.len().is_multiple_of(width * channels) {
        return None;
    }
    let samples: Vec<_> = data
        .chunks_exact(width * channels)
        .map(|frame| {
            frame
                .chunks_exact(width)
                .map(|s| match s {
                    [v] => (f32::from(*v) - 128.0) / 128.0,
                    [a, b] => f32::from(i16::from_le_bytes([*a, *b])) / 32768.0,
                    [a, b, c] => i32::from_le_bytes([0, *a, *b, *c]) as f32 / 2147483648.0,
                    _ => 0.0,
                })
                .sum::<f32>()
                / channels as f32
        })
        .collect();
    if samples.is_empty() {
        return None;
    }
    Some(describe(&samples, rate, marker))
}

fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
}

fn describe(samples: &[f32], rate: usize, marker: bool) -> String {
    let duration = samples.len() as f32 / rate as f32;
    let mut facts = vec![format!("{duration:.2} s")];
    let window = (rate / 40).min(samples.len() / 6).max(1);
    let levels: Vec<_> = samples.chunks(window).map(rms).collect();
    let peak = levels.iter().copied().fold(0.0, f32::max);
    if peak > 0.0001 {
        let mut crossings = 0;
        let (mut bass, mut mid, mut energy, mut low, mut high) = (0.0, 0.0, 0.0, 0.0, 0.0);
        let alpha = |hz: f32| 1.0 - (-std::f32::consts::TAU * hz / rate as f32).exp();
        let (a, b) = (alpha(300.0), alpha(2000.0));
        let mut prev = samples[0];
        for &s in samples {
            crossings += usize::from((prev < 0.0) != (s < 0.0));
            prev = s;
            bass += a * (s - bass);
            mid += b * (s - mid);
            energy += s * s;
            low += bass * bass;
            high += (s - mid) * (s - mid);
        }
        let hz = crossings as f32 / (2.0 * duration);
        if low > 0.48 * energy || hz < 350.0 {
            facts.push("low".into());
        } else if high > 0.30 * energy || hz > 2300.0 {
            facts.push("high".into());
        }
        let tone = periodicity(samples, rate, &levels, window, peak);
        if tone > 0.75 {
            facts.push("tonal".into());
        } else if tone < 0.38 && hz > 750.0 {
            facts.push("noisy".into());
        }
        let span = (levels.len() / 5).max(1);
        let first = rms(&levels[..span]);
        let last = rms(&levels[levels.len() - span..]);
        let mut hits = 0;
        let mut quiet = 3;
        for &v in &levels {
            if v > peak * 0.43 {
                if quiet >= 3 {
                    hits += 1;
                }
                quiet = 0;
            } else if v < peak * 0.19 {
                quiet += 1;
            }
        }
        if hits >= 2 {
            facts.push("several hits".into());
        }
        if first < last * 0.45 {
            facts.push("rises".into());
        }
        if last < peak * 0.22 && last < first * 0.65 {
            facts.push("fades out".into());
        } else if rms(&levels) > peak * 0.55 && first.min(last) > peak * 0.35 {
            facts.push("steady".into());
        }
        if !marker && samples.len() >= window * 6 && duration > 0.15 {
            let ends = (levels[0], levels[levels.len() - 1]);
            let seam = (samples[0] - samples[samples.len() - 1]).abs();
            if ends.0.min(ends.1) > peak * 0.18
                && ends.0.min(ends.1) > ends.0.max(ends.1) * 0.8
                && seam < peak * 0.08
            {
                facts.push("ends join".into());
            }
        }
    }
    if marker {
        facts.push("loops".into());
    }
    facts.join(", ")
}

fn periodicity(samples: &[f32], rate: usize, levels: &[f32], window: usize, peak: f32) -> f32 {
    let mut strongest: Vec<_> = levels
        .iter()
        .enumerate()
        .filter(|(_, v)| **v > peak * 0.5)
        .collect();
    strongest.sort_by(|a, b| b.1.total_cmp(a.1));
    let mut total = 0.0;
    let mut count = 0;
    for (i, _) in strongest.into_iter().take(5) {
        let block = &samples[i * window..];
        let block = &block[..block.len().min(window)];
        let mut best = 0.0f32;
        for lag in (rate / 3000).max(2)..=block.len() / 2 {
            let (mut dot, mut power) = (0.0, 0.0);
            for (&a, &b) in block
                .iter()
                .zip(&block[lag..])
                .step_by((rate / 12000).max(1))
            {
                dot += a * b;
                power += a * a + b * b;
            }
            best = best.max(2.0 * dot / power.max(1e-10));
        }
        total += best;
        count += 1;
    }
    total / count.max(1) as f32
}

fn run(game: &Path, facts: &Path, pictures: &Path) -> Result<(), String> {
    let items = installed(game)?;
    let data = Archive::open(&game.join("data.dat"))?;
    let sounds = Archive::open(&game.join("data3.dat"))?;
    let tracks = Archive::open(&game.join("data5.dat"))?;
    let files: BTreeSet<_> = data.names().map(|p| p.0).collect();
    let notes = Notes::gather(game, &data)?;
    let mut output = String::new();
    let mut page = Vec::new();
    let mut number = 1;
    for (i, item) in items.iter().enumerate() {
        let name = &item.name;
        let kind = item.kind;
        let text = match kind {
            "model" | "sky" => {
                let (facts, image) = if kind == "sky" {
                    sky(&data, &item.file)
                } else {
                    model(&data, &files, &notes, item)
                }
                .map_err(|e| format!("{name}: {e}"))?;
                save(pictures, &format!("{kind}/{name}"), &image)?;
                page.push((name.clone(), image));
                let last = items.get(i + 1).is_none_or(|next| next.kind != kind);
                if page.len() == 16 || last {
                    sheet(pictures, kind, number, &page)?;
                    page.clear();
                    number = if last { 1 } else { number + 1 };
                }
                facts
            }
            "sound" => {
                wave(&sounds.read(&item.file)?).ok_or_else(|| format!("invalid WAV: {name}"))?
            }
            "music" => {
                let bytes = if item.file.starts_with("custom/") {
                    bounded(&game.join(&item.file))?
                } else {
                    tracks.read(&item.file)?
                };
                music(bytes).map_err(|e| format!("{name}: {e}"))?
            }
            "thing" => {
                let (count, specs) = notes.things.get(name).ok_or("missing thing")?;
                let specs = specs.iter().cloned().collect::<Vec<_>>().join(", ");
                if *count == 1 {
                    format!("{specs}, placed once")
                } else {
                    format!("{specs}, placed {count} times")
                }
            }
            _ => return Err(format!("unknown kind {kind}")),
        };
        let used = notes
            .used
            .get(&(kind, name.clone()))
            .map(|s| s.iter().cloned().collect::<Vec<_>>().join(", "))
            .unwrap_or_default();
        if text.contains(['\n', '\r', '\t']) || used.contains(['\n', '\r', '\t']) {
            return Err(format!("invalid fields for {name}"));
        }
        output.push_str(&format!("{kind}\t{name}\t{text}\t{used}\n"));
    }
    fs::write(facts, output).map_err(|e| e.to_string())
}

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [game, facts, pictures] = args.as_slice() else {
        return Err("usage: catalogue <game folder> <facts.tsv> <pictures folder>".into());
    };
    run(Path::new(game), Path::new(facts), Path::new(pictures))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_marker_means_loops() {
        let mut bytes=b"RIFF\x2c\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x40\x1f\0\0\x01\0\x08\0data\x08\0\0\0".to_vec();
        bytes.extend([128; 8]);
        assert!(!wave(&bytes).is_none_or(|s| s.contains("loops")));
        bytes.extend(b"smpl\x3c\0\0\0");
        let mut chunk = [0; 60];
        chunk[28] = 1;
        chunk[48] = 7;
        bytes.extend(chunk);
        bytes[4] = 112;
        assert!(wave(&bytes).is_some_and(|s| s.ends_with("loops")));
        bytes.pop();
        assert!(wave(&bytes).is_none());
    }

    #[test]
    fn smooth_and_fading_tones() {
        let mut samples: Vec<_> = (0..16000)
            .map(|i| (i as f32 * std::f32::consts::TAU / 160.0).cos())
            .collect();
        let facts = describe(&samples, 16000, false);
        assert_eq!(facts, "1.00 s, low, tonal, steady, ends join");
        for (i, s) in samples.iter_mut().enumerate() {
            *s *= 1.0 - i as f32 / 16000.0;
        }
        let facts = describe(&samples, 16000, false);
        assert!(facts.contains("fades out") && !facts.contains("ends join"));
    }

    #[test]
    fn mover_skins_do_not_name_models() {
        let mut notes = Notes::default();
        notes.script(
            "SETMSKIN \"mover_1\" \"brick\" 0 0 2\nSETMAPSKY yard \"city\" plane\nSCALEACT box 0.5",
        );
        assert!(notes.skins.is_empty());
        assert_eq!(notes.scales.get("box"), Some(&0.5));
        assert!(notes.used[&("sky", "city".into())].contains("yard"));
        assert!(mesh(&[255; 80]).is_none());
    }
}
