use super::pick::{strike, through};
use super::scene::{normal, turned};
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
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};

type P = [f32; 3];

const PICTURE: usize = 128;
const FINE: usize = PICTURE * 2;
const MOST: usize = 60_000;
const EACH: usize = 3;
const PLAIN: Tint = rgb(0xa9_b4_ba);
const HEART: Tint = rgb(0xd8_2c_2c);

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

struct Made {
    corners: Vec<Corner>,
    skin: Option<nxmap::Image>,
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

#[derive(Default)]
struct Shelf {
    game: Option<PathBuf>,
    stock: Option<Stock>,
    sizes: HashMap<String, f32>,
}

impl Shelf {
    fn turn_to(&mut self, game: &Path) {
        if self.game.as_deref() == Some(game) {
            return;
        }
        self.game = Some(game.into());
        self.stock = Stock::open(game).ok();
        let text = std::fs::read(game.join("editor/cleanmesh/meshdata.script"));
        let text = text.unwrap_or_default();
        self.sizes = String::from_utf8_lossy(&text)
            .lines()
            .filter_map(|line| {
                let mut words = line.split_whitespace();
                let known = words.next()? == "SCALEACT";
                let (kind, size) = (words.next()?, words.next()?.parse::<f32>().ok()?);
                (known && size > 0.0 && size < 100.0).then(|| (kind.to_owned(), size))
            })
            .collect();
    }

    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.stock.as_ref()?.read(path).ok()
    }

    fn known(&self, path: &str, frame: usize) -> Option<(Raw, nxmap::Image)> {
        let (path, skin) = path.split_once('=').unwrap_or((path, path));
        let mut raw = mesh(&self.read(&format!("data/mesh_{path}.mdx4"))?)?;
        let skins = ["", "_skin"].map(|end| format!("data/mesh_{skin}{end}.png"));
        let skin = skins.iter().find_map(|s| self.read(s))?;
        let skin = nxmap::Image::decode(&skin).filter(|i| i.width > 0 && i.height > 0)?;
        if let (Some(bones), Some(poses)) = (
            self.read(&format!("data/mesh_{path}.xskb")),
            self.read(&format!("data/mesh_{path}_anim.xska")),
        ) {
            let text = |end: &str| {
                let data = self.read(&format!("data/mesh_{path}{end}"));
                String::from_utf8_lossy(&data.unwrap_or_default()).into_owned()
            };
            let hidden = flashes(&text("_skelname.txt"), &text("_anim.script"));
            stand(&mut raw, (&bones, &poses), frame, &hidden);
        }
        Some((raw, skin))
    }

    fn made(&self, kind: &str) -> Option<Made> {
        let named = NAMES.iter().find(|n| kind.starts_with(n.0));
        let named = named.map(|n| (n.1.to_owned(), n.2));
        let short = kind.strip_prefix("beast_").unwrap_or(kind);
        let own = ["beast", "item", "deco", "door"].map(|folder| {
            if folder == "beast" {
                format!("beast/{short}/{short}")
            } else {
                format!("{folder}/{kind}")
            }
        });
        let own = own.into_iter().map(|path| (path, 0));
        let mut paths = named.into_iter().chain(own);
        let found = paths.find_map(|(path, frame)| self.known(&path, frame));
        let (raw, skin) = if let Some((raw, skin)) = found {
            (raw, Some(skin))
        } else {
            let file = format!("editor/cleanmesh/{kind}.mdx4");
            let data = std::fs::read(self.game.as_ref()?.join(file)).ok()?;
            let skin = self
                .game
                .as_ref()?
                .join(format!("editor/cleanmesh/{kind}.png"));
            let skin = std::fs::read(skin).ok();
            (mesh(&data)?, skin.and_then(|s| nxmap::Image::decode(&s)))
        };
        if raw.order.is_empty() {
            return None;
        }
        let size = self.sizes.get(kind).copied().unwrap_or(1.0);
        let base = match (skin.is_some(), kind) {
            (true, _) => [255; 4],
            (_, "item_heart") => HEART,
            _ => PLAIN,
        };
        let corners = corners(&raw, base, size);
        let picture = picture(&corners, skin.as_ref(), kind.starts_with("beast_"));
        Some(Made {
            corners,
            skin,
            picture,
        })
    }
}

pub struct Model {
    mesh: Mesh,
    skin: Option<Image>,
    picture: Option<Rc<Image>>,
    pub corners: Vec<Corner>,
    pub low: P,
    pub high: P,
}

type Work = (Sender<(PathBuf, String)>, Receiver<(String, Option<Made>)>);

#[derive(Default)]
pub struct Models {
    all: HashMap<String, Option<Model>>,
    asked: HashSet<String>,
    game: Option<PathBuf>,
    work: Option<Work>,
    pub version: u64,
}

impl Models {
    fn want(&mut self, kind: &str) {
        let Some(game) = &self.game else {
            return;
        };
        if kind.is_empty() || !self.asked.insert(kind.into()) {
            return;
        }
        let (ask, _) = self.work.get_or_insert_with(|| {
            let (ask, asked) = channel::<(PathBuf, String)>();
            let (send, back) = channel();
            let _ = std::thread::Builder::new()
                .name("models".into())
                .spawn(move || {
                    let mut shelf = Shelf::default();
                    while let Ok((game, kind)) = asked.recv() {
                        shelf.turn_to(&game);
                        let made = shelf.made(&kind);
                        if send.send((kind, made)).is_err() {
                            return;
                        }
                        Waker.wake();
                    }
                });
            (ask, back)
        });
        let _ = ask.send((game.clone(), kind.into()));
    }

    pub fn tick(&mut self, gl: &Rc<crate::paint::Gl>, game: Option<&PathBuf>) -> bool {
        if self.game.as_ref() != game {
            *self = Models {
                game: game.cloned(),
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
            let model = made.and_then(|made| {
                let mut mesh = Mesh::faces(gl).ok()?;
                mesh.set_faces(&made.corners);
                let skin = made.skin.and_then(|s| {
                    let size = [s.width as u32, s.height as u32];
                    Image::new(gl, size, &s.pixels)
                });
                let [low, high] = bounds(&made.corners);
                Some(Model {
                    mesh,
                    skin,
                    picture: Image::new(gl, [PICTURE as u32; 2], &made.picture).map(Rc::new),
                    corners: made.corners,
                    low,
                    high,
                })
            });
            self.all.insert(kind, model);
        }
        count == EACH
    }

    pub fn is_busy(&self) -> bool {
        self.asked.len() > self.all.len()
    }

    pub fn get(&self, kind: &str) -> Option<&Model> {
        self.all.get(kind)?.as_ref()
    }

    pub fn picture(&mut self, kind: &str) -> Option<&Rc<Image>> {
        self.want(kind);
        self.get(kind)?.picture.as_ref()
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
            let start = back([0, 1, 2].map(|i| (from[i] - f64::from(zone.at[i])) as f32));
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
            if let Some(model) = self.get(&zone.kind)
                && let Some(place) = zone.place
                && let Some(grid) = grid(&place)
            {
                let image = model.skin.as_ref().map(Image::raw);
                let grid = set(&grid, zone);
                let all = 0..model.corners.len();
                ui.stage.faces(&grid, &model.mesh, all, image, tint(&place));
            }
        }
        ui.stage.solid(false);
    }
}

pub fn shows(zone: &Zone) -> bool {
    zone.spec != "zone" && !matches!(zone.kind.as_str(), "exitmap" | "start")
}

fn set(grid: &Grid, zone: &Zone) -> Grid {
    let mut out = [0.0; 16];
    let ways = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|w| turned(zone.turn, w));
    for i in 0..4 {
        for (k, way) in ways.iter().enumerate() {
            out[k * 4 + i] = (0..3).map(|j| grid[j * 4 + i] * way[j]).sum();
        }
        out[12 + i] = grid[12 + i] + (0..3).map(|j| grid[j * 4 + i] * zone.at[j]).sum::<f32>();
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
}
