use crate::brush::{P, dot as dot64, less};
use crate::crew::each;
use crate::face::{Chart, Model};
use crate::map::Vec3;
use crate::plan::{Light, Lighting, Plan};
use crate::png::Image;
use crate::shape::{Shape, wide};
use crate::trace::Scene;
use crate::vector::{add, cross, dot, scaled, sub};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

pub type Watch<'a> = dyn Fn(f32) -> bool + Sync + 'a;
pub const STOPPED: &str = "stopped";

const TEXEL_MIN: f32 = 16.0;
const COARSE: usize = 4;
const BOUNCES: usize = 48;
const REFLECTED: f32 = 0.5;
const EXPOSURE: f32 = 1.4;
const SOFT: usize = 16;
const SINGLE: f32 = 256.0;
const DOME: usize = 48;
const SHAFTS: usize = 512;
pub const SKY: usize = 12;
const AWAY: f32 = 60_000.0;

pub struct Baked {
    pub image: Image,
    places: Vec<[usize; 2]>,
    sizes: Vec<[usize; 2]>,
}

impl Baked {
    pub fn uv(&self, model: &Model, chart: usize, at: P) -> [f32; 2] {
        let c = &model.charts[chart];
        let off = less(at, c.origin);
        let part = [dot64(off, c.u) / c.size[0], dot64(off, c.v) / c.size[1]];
        [0, 1].map(|a| {
            let texel = self.places[chart][a] as f64
                + 0.5
                + part[a].clamp(0.0, 1.0) * (self.sizes[chart][a] - 1) as f64;
            (texel / self.image.width as f64) as f32
        })
    }
}

struct Spot {
    at: Vec3,
    normal: Vec3,
    color: Vec3,
}

struct Lamp<'a> {
    light: &'a Light,
    points: Vec<Vec3>,
}

struct Sun {
    ways: Vec<Vec3>,
    color: Vec3,
}

struct Glow {
    middle: Vec3,
    reach: f32,
    spots: std::ops::Range<usize>,
}

struct Room<'a> {
    plan: &'a Plan,
    scene: &'a Scene,
    lamps: Vec<Lamp<'a>>,
    sun: Option<Sun>,
    spots: Vec<Spot>,
    glows: Vec<Glow>,
    faint: f32,
    dome: Vec<Vec3>,
    sky: Vec3,
}

type Ring = Vec<([f32; 2], f32)>;

fn length(v: Vec3) -> f32 {
    dot(v, v).sqrt()
}

fn sizes(charts: &[Chart], texel: f32) -> Vec<[usize; 2]> {
    charts
        .iter()
        .map(|c| {
            if c.lit {
                c.size
                    .map(|side| (side as f32 / texel).round().max(1.0) as usize + 1)
            } else {
                [2, 2]
            }
        })
        .collect()
}

fn pack(sizes: &[[usize; 2]], order: &[usize], image: usize) -> Option<Vec<[usize; 2]>> {
    let mut out = vec![[0; 2]; sizes.len()];
    let [mut x, mut y, mut tall] = [0; 3];
    for &i in order {
        let [w, h] = sizes[i];
        if x + w + 1 > image {
            (x, y, tall) = (0, y + tall, 0);
        }
        if x + w + 1 > image || y + h + 1 > image {
            return None;
        }
        out[i] = [x, y];
        x += w + 1;
        tall = tall.max(h + 1);
    }
    Some(out)
}

fn sphere(count: usize) -> impl Iterator<Item = Vec3> {
    (0..count).map(move |i| {
        let y = 1.0 - (2 * i + 1) as f32 / count as f32;
        let ring = (1.0 - y * y).sqrt();
        let turn = i as f32 * 2.399_963;
        [ring * turn.cos(), y, ring * turn.sin()]
    })
}

fn frame(normal: Vec3) -> (Vec3, Vec3) {
    let aside = if normal[1].abs() > 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let u = cross(aside, normal);
    let u = scaled(u, 1.0 / length(u));
    (u, cross(normal, u))
}

fn fade(distance: f32, radius: f32) -> f32 {
    let part = distance / radius;
    (1.0 - part * part).max(0.0).powi(2)
}

fn linear(distance: f32, radius: f32) -> f32 {
    (1.0 - distance / radius).max(0.0)
}

fn game_byte(value: f32, ambient: f32) -> u8 {
    (255.0 * value.max(ambient)).clamp(1.0, 255.0) as u8
}

impl Room<'_> {
    fn game(&self, at: Vec3, normal: Vec3, last: &mut [usize]) -> Vec3 {
        let from = add(at, normal);
        let mut out = [0.0; 3];
        for (light, last) in self.plan.lights.iter().zip(last) {
            let distance = length(sub(light.at, at));
            let power = light.power * linear(distance, light.radius);
            if power > 0.0 && !self.scene.blocked(from, light.at, last) {
                out = add(out, scaled(light.color, power));
            }
        }
        if let Some(sun) = &self.sun {
            let to = add(from, scaled(sun.ways[0], AWAY));
            if self.scene.hit(from, to).is_none() {
                out = add(out, sun.color);
            }
        }
        out
    }

    fn seen(&self, from: Vec3, points: &[Vec3], last: &mut usize) -> f32 {
        if points.len() < SOFT {
            return f32::from(!self.scene.blocked(from, points[0], last));
        }
        let (first, rest) = points.split_at(4);
        let mut clear = |to: &Vec3| !self.scene.blocked(from, *to, last);
        let hits = first.iter().filter(|p| clear(p)).count();
        if hits == 0 || hits == first.len() {
            return hits as f32 / first.len() as f32;
        }
        (hits + rest.iter().filter(|p| clear(p)).count()) as f32 / points.len() as f32
    }

    fn direct(&self, at: Vec3, normal: Vec3, last: &mut [usize]) -> Vec3 {
        let mut out = [0.0; 3];
        for (lamp, last) in self.lamps.iter().zip(last.iter_mut()) {
            let light = lamp.light;
            let to = sub(light.at, at);
            let distance = length(to).max(1.0);
            let facing = dot(normal, to) / distance * 0.85 + 0.15;
            if distance >= light.radius || facing <= 0.0 {
                continue;
            }
            let power = light.power * fade(distance, light.radius) * facing;
            if power > if self.plan.draft { 0.008 } else { 0.002 } {
                out = add(
                    out,
                    scaled(light.color, power * self.seen(at, &lamp.points, last)),
                );
            }
        }
        if let Some(sun) = &self.sun {
            let facing = dot(normal, sun.ways[0]);
            if facing > 0.0 {
                let bright = |way: &Vec3| {
                    let hit = self.scene.hit(at, add(at, scaled(*way, AWAY)));
                    hit.is_some_and(|h| h.sky)
                };
                let (first, rest) = sun.ways.split_at(if self.plan.draft { 1 } else { 4 });
                let hits = first.iter().filter(|w| bright(w)).count();
                let part = if hits == 0 || hits == first.len() {
                    hits as f32 / first.len() as f32
                } else {
                    let more = rest.iter().filter(|w| bright(w)).count();
                    (hits + more) as f32 / sun.ways.len() as f32
                };
                out = add(out, scaled(sun.color, facing * part));
            }
        }
        out
    }

    fn indirect(&self, at: Vec3, normal: Vec3, last: &mut [usize]) -> Vec3 {
        let mut out = [0.0; 3];
        for (glow, last) in self.glows.iter().zip(last.iter_mut()) {
            let away = sub(glow.middle, at);
            if dot(away, away) > glow.reach * glow.reach {
                continue;
            }
            for spot in &self.spots[glow.spots.clone()] {
                let to = sub(spot.at, at);
                let square = dot(to, to).max(1.0);
                let (near, far) = (dot(normal, to), -dot(spot.normal, to));
                if near <= 0.0 || far <= 0.0 {
                    continue;
                }
                let power = near * far / square / square.max(160.0 * 160.0);
                if dot(spot.color, [power; 3]) > self.faint
                    && !self.scene.blocked(at, spot.at, last)
                {
                    out = add(out, scaled(spot.color, power));
                }
            }
        }
        if !self.dome.is_empty() {
            let (u, v) = frame(normal);
            let open = self.dome.iter().filter(|d| {
                let way = add(add(scaled(u, d[0]), scaled(normal, d[1])), scaled(v, d[2]));
                let hit = self.scene.hit(at, add(at, scaled(way, AWAY)));
                hit.is_some_and(|h| h.sky)
            });
            let part = open.count() as f32 / self.dome.len() as f32;
            out = add(out, scaled(self.sky, part));
        }
        out
    }
}

fn bounces(light: &Light, scene: &Scene, ways: usize) -> Vec<Spot> {
    let mut out = Vec::new();
    for way in sphere(ways) {
        let to = add(light.at, scaled(way, light.radius));
        let Some(hit) = scene.hit(light.at, to).filter(|h| !h.sky) else {
            continue;
        };
        let distance = hit.part * light.radius;
        let flux =
            REFLECTED * light.power * fade(distance, light.radius) * distance * distance * 4.0
                / ways as f32;
        if flux > 1.0 {
            let at = add(light.at, scaled(way, distance));
            out.push(Spot {
                at: add(at, hit.normal),
                normal: hit.normal,
                color: scaled(light.color, flux),
            });
        }
    }
    out
}

fn glow(group: &[Spot], first: usize, faint: f32) -> Glow {
    let mut low = [f32::INFINITY; 3];
    let mut high = [f32::NEG_INFINITY; 3];
    for spot in group {
        for a in 0..3 {
            low[a] = low[a].min(spot.at[a]);
            high[a] = high[a].max(spot.at[a]);
        }
    }
    let middle = scaled(add(low, high), 0.5);
    let most = |f: &dyn Fn(&Spot) -> f32| group.iter().map(f).fold(0.0, f32::max);
    let wide = most(&|s| length(sub(s.at, middle)));
    let bright = most(&|s| s.color.iter().sum());
    Glow {
        middle,
        reach: (bright / faint).sqrt() * 1.01 + wide + 1.0,
        spots: first..first + group.len(),
    }
}

fn shafts(sun: &Sun, model: &Model, scene: &Scene, most: usize) -> Vec<Spot> {
    let toward = sun.ways[0];
    let panes: Vec<([Vec3; 3], f32)> = model
        .flats
        .iter()
        .filter(|f| model.looks[f.look].skin == "sky")
        .flat_map(|f| &f.triangles)
        .filter_map(|t| {
            let [a, b, c] = t.map(|i| model.points[i].map(|v| v as f32));
            let face = cross(sub(b, a), sub(c, a));
            let area = -dot(face, toward) / 2.0;
            (area > 0.0).then_some(([a, b, c], area))
        })
        .collect();
    let whole: f32 = panes.iter().map(|p| p.1).sum();
    let each = (whole / most as f32).max(128.0 * 128.0);
    let mut out = Vec::new();
    for ([a, b, c], area) in panes {
        let count = (area / each).ceil().max(1.0) as usize;
        for i in 0..count {
            let s = ((i as f32 + 0.5) / count as f32).sqrt();
            let t = (i as f32 * 0.618_034 + 0.5).fract();
            let from = add(
                a,
                add(scaled(sub(b, a), s * (1.0 - t)), scaled(sub(c, a), s * t)),
            );
            let from = sub(from, toward);
            let Some(hit) = scene.hit(from, sub(from, scaled(toward, AWAY))) else {
                continue;
            };
            if hit.sky {
                continue;
            }
            let at = sub(from, scaled(toward, AWAY * hit.part));
            out.push(Spot {
                at: add(at, hit.normal),
                normal: hit.normal,
                color: scaled(
                    sun.color,
                    REFLECTED * area / count as f32 / std::f32::consts::PI,
                ),
            });
        }
    }
    out
}

fn rings(chart: &Chart) -> Vec<Ring> {
    chart
        .rings
        .iter()
        .map(|ring| {
            let flat: Vec<[f32; 2]> = ring
                .iter()
                .map(|&p| {
                    let off = less(p, chart.origin);
                    [dot64(off, chart.u) as f32, dot64(off, chart.v) as f32]
                })
                .collect();
            (0..flat.len())
                .filter_map(|i| {
                    let (a, b) = (flat[i], flat[(i + 1) % flat.len()]);
                    let way = [b[0] - a[0], b[1] - a[1]];
                    let long = way[0].hypot(way[1]);
                    (long > 0.01).then(|| {
                        let inward = [-way[1] / long, way[0] / long];
                        (inward, inward[0] * a[0] + inward[1] * a[1])
                    })
                })
                .collect()
        })
        .collect()
}

fn settled(rings: &[Ring], at: [f32; 2], slack: f32) -> Option<[f32; 2]> {
    let miss = |ring: &Ring, p: [f32; 2]| {
        ring.iter()
            .map(|(n, d)| 1.0 - (n[0] * p[0] + n[1] * p[1] - d))
            .fold(0.0, f32::max)
    };
    let (ring, off) = rings
        .iter()
        .map(|r| (r, miss(r, at)))
        .min_by(|a, b| a.1.total_cmp(&b.1))?;
    if off > slack {
        return None;
    }
    let mut p = at;
    for _ in 0..3 {
        for (n, d) in ring {
            let short = 1.0 - (n[0] * p[0] + n[1] * p[1] - d);
            if short > 0.0 {
                p = [p[0] + n[0] * short, p[1] + n[1] * short];
            }
        }
    }
    Some(p)
}

fn shaded(
    room: &Room<'_>,
    chart: &Chart,
    [w, h]: [usize; 2],
    go_on: &dyn Fn(usize) -> bool,
) -> Option<Vec<[u8; 4]>> {
    if !chart.lit {
        return Some(vec![[255; 4]; w * h]);
    }
    let rings = rings(chart);
    let size = chart.size.map(|v| v as f32);
    let normal = chart.normal.map(|v| v as f32);
    let part = |i: usize, n: usize| i as f32 / (n - 1) as f32;
    let place = |s: f32, t: f32, slack: f32| {
        settled(&rings, [s * size[0], t * size[1]], slack).map(|p| {
            let at = [0, 1, 2].map(|a| {
                chart.origin[a] + chart.u[a] * f64::from(p[0]) + chart.v[a] * f64::from(p[1])
            });
            at.map(|v| v as f32)
        })
    };
    let texel = (size[0] / (w - 1) as f32).max(size[1] / (h - 1) as f32);
    let (cw, ch) = (w.div_ceil(COARSE).max(2), h.div_ceil(COARSE).max(2));
    let game = room.plan.lighting == Lighting::Game;
    let single = room.plan.draft && size[0].max(size[1]) < SINGLE;
    let wide = (size[0] / (cw - 1) as f32).max(size[1] / (ch - 1) as f32);
    let mut last = vec![usize::MAX; room.glows.len()];
    let samples = if game {
        0
    } else if single {
        1
    } else {
        cw * ch
    };
    let mut coarse = Vec::with_capacity(samples);
    for i in 0..samples {
        if i % cw == 0 && !go_on(0) {
            return None;
        }
        coarse.push(
            place(part(i % cw, cw), part(i / cw, ch), wide * 1.5)
                .map(|at| room.indirect(add(at, normal), normal, &mut last)),
        );
    }
    if single && !game {
        coarse.resize(cw * ch, coarse.first().copied().flatten());
    }
    let mut last = vec![usize::MAX; room.plan.lights.len()];
    let mut texel_at = |i: usize| -> Option<Vec3> {
        let (s, t) = (part(i % w, w), part(i / w, h));
        let at = place(s, t, texel * 1.5)?;
        if game {
            return Some(room.game(at, normal, &mut last));
        }
        let at = add(at, normal);
        let mut light = add(room.direct(at, normal, &mut last), room.plan.ambient);
        let (x, y) = (s * (cw - 1) as f32, t * (ch - 1) as f32);
        let (cx, cy) = ((x as usize).min(cw - 2), (y as usize).min(ch - 2));
        let (fx, fy) = (x - cx as f32, y - cy as f32);
        let (mut sum, mut weight) = ([0.0; 3], 0.0);
        for (dx, dy, part) in [
            (0, 0, (1.0 - fx) * (1.0 - fy)),
            (1, 0, fx * (1.0 - fy)),
            (0, 1, (1.0 - fx) * fy),
            (1, 1, fx * fy),
        ] {
            if let Some(near) = coarse[(cy + dy) * cw + cx + dx] {
                sum = add(sum, scaled(near, part + 1e-4));
                weight += part + 1e-4;
            }
        }
        if weight > 0.0 {
            light = add(light, scaled(sum, 1.0 / weight));
        }
        Some(light)
    };
    let mut out: Vec<Option<Vec3>> = Vec::with_capacity(w * h);
    for i in 0..w * h {
        if i % w == 0 && !go_on(w) {
            return None;
        }
        out.push(texel_at(i));
    }
    for _ in 0..2 {
        let before = out.clone();
        for (i, texel) in out.iter_mut().enumerate().filter(|(_, t)| t.is_none()) {
            let (x, y) = (i % w, i / w);
            let (mut sum, mut count) = ([0.0; 3], 0.0);
            for row in y.saturating_sub(1)..(y + 2).min(h) {
                for column in x.saturating_sub(1)..(x + 2).min(w) {
                    if let Some(near) = before[row * w + column] {
                        sum = add(sum, near);
                        count += 1.0;
                    }
                }
            }
            if count > 0.0 {
                *texel = Some(scaled(sum, 1.0 / count));
            }
        }
    }
    let texels = out.into_iter().map(|light| {
        let light = light.unwrap_or([0.0; 3]);
        let [r, g, b] = if game {
            [0, 1, 2].map(|i| game_byte(light[i], room.plan.ambient[i]))
        } else {
            light.map(|v| ((EXPOSURE * v).tanh() * 255.0).round() as u8)
        };
        [r, g, b, 255]
    });
    Some(texels.collect())
}

fn sun(plan: &Plan) -> Option<Sun> {
    let sky = plan.sky.as_ref().filter(|s| s.sun != [0.0; 3])?;
    let (turn, high) = (sky.angle.to_radians(), sky.height.to_radians());
    let toward = [
        -turn.sin() * high.cos(),
        high.sin(),
        -turn.cos() * high.cos(),
    ];
    if plan.lighting == Lighting::Game {
        return Some(Sun {
            ways: vec![toward],
            color: sky.sun,
        });
    }
    let (u, v) = frame(toward);
    let spread = sky.soft.to_radians().tan();
    let ways = (0..SOFT)
        .map(|i| {
            let i = i * 5 % SOFT;
            let radius = ((i as f32 + 0.5) / SOFT as f32).sqrt() * spread;
            let (sin, cos) = (i as f32 * 2.399_963).sin_cos();
            let way = add(
                toward,
                add(scaled(u, cos * radius), scaled(v, sin * radius)),
            );
            scaled(way, 1.0 / length(way))
        })
        .collect();
    Some(Sun {
        ways,
        color: sky.sun,
    })
}

pub fn bake(
    plan: &Plan,
    shape: &Shape,
    model: &Model,
    scene: &Scene,
    sky_when_quick: usize,
    watch: &Watch<'_>,
) -> Result<Baked, String> {
    let charts = &model.charts;
    let game = plan.lighting == Lighting::Game;
    let ways = if game {
        0
    } else if plan.draft {
        sky_when_quick
    } else {
        DOME
    };
    let mut texel = if plan.draft && !game {
        2.0 * TEXEL_MIN
    } else {
        TEXEL_MIN
    };
    let (sizes, image, places) = loop {
        let sizes = sizes(charts, texel);
        let mut order: Vec<usize> = (0..charts.len()).collect();
        order.sort_by_key(|&i| std::cmp::Reverse((sizes[i][1], sizes[i][0])));
        let fit = [128, 256, 512, 1024, 2048, 4096]
            .into_iter()
            .filter(|&n| n <= plan.lightmap)
            .find_map(|n| Some((n, pack(&sizes, &order, n)?)));
        match fit {
            Some((image, places)) => break (sizes, image, places),
            None if texel > 4096.0 => {
                return Err("the level has too many faces for this `lightmap` size".to_owned());
            }
            None => texel *= 1.1,
        }
    };
    let soft = if game { &[][..] } else { &plan.lights[..] };
    let even: Vec<Vec3> = sphere(SOFT).collect();
    let lamps = soft
        .iter()
        .map(|light| {
            let count = if light.size == 0.0 || plan.draft {
                1
            } else {
                SOFT
            };
            let points = (0..count)
                .map(|i| {
                    let off = scaled(even[i * 5 % SOFT], light.size / 2.0);
                    let to = add(light.at, off);
                    if light.size > 0.0 && shape.open(wide(to)) {
                        to
                    } else {
                        light.at
                    }
                })
                .collect();
            Lamp { light, points }
        })
        .collect();
    let sun = sun(plan);
    let faint = if plan.draft { 0.004 } else { 0.0005 };
    let (mut spots, mut glows) = (Vec::new(), Vec::new());
    for light in soft {
        if !watch(0.0) {
            return Err(STOPPED.to_owned());
        }
        let first = spots.len();
        spots.extend(bounces(light, scene, if plan.draft { 8 } else { BOUNCES }));
        let mut near = glow(&spots[first..], first, faint);
        if plan.draft {
            near.reach = near.reach.min(light.radius);
        }
        glows.push(near);
    }
    if let Some(sun) = sun.as_ref().filter(|_| ways > 0) {
        let first = spots.len();
        spots.extend(shafts(sun, model, scene, SHAFTS * ways / DOME));
        glows.push(glow(&spots[first..], first, faint));
    }
    let light = plan.sky.as_ref().map_or([0.0; 3], |s| s.light);
    let dome = if ways == 0 || light == [0.0; 3] || model.looks.iter().all(|l| l.skin != "sky") {
        Vec::new()
    } else {
        (0..ways)
            .map(|i| {
                let square = (i as f32 + 0.5) / ways as f32;
                let (sin, cos) = (i as f32 * 2.399_963).sin_cos();
                [
                    square.sqrt() * cos,
                    (1.0 - square).sqrt(),
                    square.sqrt() * sin,
                ]
            })
            .collect()
    };
    let room = Room {
        plan,
        scene,
        lamps,
        sun,
        glows,
        spots,
        faint,
        dome,
        sky: light,
    };
    let lit = charts.iter().zip(&sizes).filter(|(c, _)| c.lit);
    let whole: usize = lit.map(|(_, [w, h])| w * h).sum();
    if whole == 0 && !watch(0.0) {
        return Err(STOPPED.to_owned());
    }
    let (done, stopped) = (AtomicUsize::new(0), AtomicBool::new(false));
    let go_on = |texels: usize| {
        let part = (done.fetch_add(texels, Ordering::Relaxed) + texels) as f32 / whole as f32;
        if !stopped.load(Ordering::Relaxed) && !watch(part) {
            stopped.store(true, Ordering::Relaxed);
        }
        !stopped.load(Ordering::Relaxed)
    };
    let results = each(charts.len(), |i| {
        shaded(&room, &charts[i], sizes[i], &go_on)
    })
    .map_err(|_| "the light calculation stopped".to_owned())?;
    if stopped.load(Ordering::Relaxed) || (whole == 0 && !watch(1.0)) {
        return Err(STOPPED.to_owned());
    }

    let mut pixels = vec![[0, 0, 0, 255]; image * image];
    for (i, texels) in results.into_iter().enumerate() {
        let ([x, y], [w, h]) = (places[i], sizes[i]);
        for row in 0..=h {
            for column in 0..=w {
                pixels[(y + row) * image + x + column] =
                    texels[row.min(h - 1) * w + column.min(w - 1)];
            }
        }
    }
    Ok(Baked {
        image: Image {
            width: image,
            height: image,
            pixels,
        },
        places,
        sizes,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::field::Field;
    use crate::{lit, map_files, read_files};
    use serde_json::{Value, json};

    #[test]
    fn linear_light_stops_at_the_radius_and_uses_ambient_as_a_floor() {
        for (distance, radius, expected) in [
            (0.0, 1024.0, 255),
            (384.0, 1024.0, 159),
            (96.0, 192.0, 127),
            (120.0, 160.0, 63),
            (900.0, 1000.0, 25),
            (1024.0, 1024.0, 1),
            (2048.0, 1024.0, 1),
        ] {
            assert_eq!(game_byte(linear(distance, radius), 0.0), expected);
        }
        assert_eq!(game_byte(0.0, 0.12), 30);
        assert_eq!(game_byte(0.5, 0.12), 127);
        assert_eq!(game_byte(1.5, 0.12), 255);
    }

    fn readings(plan: &Value) -> [u8; 3] {
        let files = map_files(&Plan::from_json(plan).unwrap()).unwrap();
        let map = read_files(&files).unwrap();
        let field = Field::new(&map);
        let image = map.lightmap.as_ref().unwrap();
        if plan["lighting"] == "game" {
            let quick = lit(plan, true, &|_| true).unwrap();
            assert_eq!(quick.mesh, map.mesh);
            assert_eq!(quick.image, *image);
        }
        [-192.0, 0.0, 192.0].map(|z| {
            let (y, i) = field
                .heights(0.0, z)
                .into_iter()
                .find(|(y, _)| y.abs() < 0.1)
                .unwrap();
            let triangle = field.triangles[i].index;
            let value = crate::walk::floor_light(&map.mesh, image, triangle, [0.0, y, z]);
            (255.0 * value).round() as u8
        })
    }

    #[test]
    fn the_angle_size_and_sky_do_not_lift_or_dim_a_point_lamp() {
        let mut plan = json!({
            "lighting":"game", "ambient":[0.12,0.12,0.12],
            "start":{"at":[0,0,128]}, "exit":{"at":[0,0,-224],"angle":180},
            "rooms":[{"name":"room","min":[-256,0,-256],"max":[256,512,256],"sky":512}],
            "sky":{"light":[1,1,1]},
            "lights":[{"at":[96,72,0],"radius":160,"size":200,"color":[1,1,1]}]
        });
        assert_eq!(readings(&plan), [30, 63, 30]);
        plan["lights"][0]["at"] = json!([0, 96, 0]);
        plan["lights"][0]["radius"] = json!(192);
        assert_eq!(readings(&plan), [30, 127, 30]);
        plan["lights"][0]["power"] = json!(3);
        assert_eq!(readings(&plan), [30, 255, 30]);
        plan["lighting"] = json!("unknown");
        assert!(Plan::from_json(&plan).is_err());
    }

    #[test]
    fn moving_a_map_keeps_the_same_share_of_dark_floor() {
        let [here, moved] = [0, 64].map(|z| {
            let mut rooms = Vec::new();
            let mut corridors = Vec::new();
            let mut lights = Vec::new();
            for i in 0..6 {
                let x = z + 640 * i;
                rooms.push(json!({"name":i.to_string(),"min":[x,0,z],"max":[x+512,384,z+512]}));
                lights.push(json!({"at":[x+256,128,z+256],"radius":351,"color":[1,0.94,0.82]}));
                if i > 0 {
                    corridors
                        .push(json!({"from":(i-1).to_string(),"to":i.to_string(),"width":192}));
                    lights.push(json!({"at":[x-64,128,z+256],"radius":256,"color":[1,1,1]}));
                }
            }
            let plan = json!({
                "lighting":"game", "rooms":rooms, "corridors":corridors, "lights":lights,
                "start":{"at":[z+256,0,z+256]}, "exit":{"at":[z+3680,0,z+256],"angle":90}
            });
            let full = lit(&plan, false, &|_| true).unwrap();
            full.dark_floor(&crate::geometry(&plan)).unwrap()
        });
        assert_eq!(here, moved);
        assert!((0.12..0.19).contains(&here), "{here}");
    }

    #[test]
    fn a_door_separates_the_lamps_without_shading_the_sill() {
        let mut plan = json!({
            "start":{"at":[0,0,768]}, "exit":{"at":[0,0,-1056],"angle":180},
            "rooms":[
                {"name":"near","min":[-512,0,64],"max":[512,384,1088]},
                {"name":"far","min":[-512,0,-1088],"max":[512,384,-64]}
            ],
            "doors":[{"from":"near","to":"far","kind":"usedoorstay"}],
            "lights":[
                {"at":[0,192,384],"radius":1536,"color":[1,1,1]},
                {"at":[0,192,-384],"radius":1536,"color":[1,1,1]}
            ]
        });
        let old = readings(&plan);
        assert!(old[1] + 100 < old[0].min(old[2]), "{old:?}");
        plan["lighting"] = json!("quarry");
        assert_eq!(readings(&plan), old);
        plan["lighting"] = json!("game");
        for (opens, leaves) in [("up", 1), ("side", 2)] {
            plan["doors"][0]["opens"] = json!(opens);
            plan["doors"][0]["leaves"] = json!(leaves);
            assert_eq!(readings(&plan), [209, 183, 209]);
        }
        plan["lights"][1]["power"] = json!(0);
        let [far, _, near] = readings(&plan);
        assert_eq!((far, near), (30, 209));
        plan["doors"][0]["set"] = json!({"extra":"none"});
        assert!(readings(&plan)[0] > 140);
    }

    #[test]
    fn movers_do_not_leave_a_shadow() {
        let mut plan = json!({
            "lighting":"game", "start":{"at":[0,0,128]}, "exit":{"at":[0,0,-480],"angle":180},
            "rooms":[{"name":"hall","min":[-512,0,-512],"max":[512,512,512]}],
            "lights":[{"at":[0,384,0],"radius":1024,"color":[1,1,1]}]
        });
        let bare = readings(&plan);
        assert_eq!(bare[1], 159);
        plan["movers"] = json!([
            {"kind":"vator","min":[-128,32,-128],"max":[128,48,128],"path":[{"by":[0,192,0]}]},
            {"kind":"pathvator","min":[-128,72,-128],"max":[128,96,128],"path":[{"by":[240,0,0]}]},
            {"kind":"glass","min":[-128,120,-128],"max":[128,124,128],"texture":"glass"},
            {"kind":"explowall","min":[-128,132,-128],"max":[128,148,128]}
        ]);
        assert_eq!(readings(&plan), bare);
    }
}
