use crate::brush::{P, dot as dot64, less};
use crate::crew::each;
use crate::face::{Chart, Model};
use crate::light_cache::{Bounds, Stamp};
use crate::map::Vec3;
use crate::plan::{Light, Lighting, Plan, Sky};
use crate::png::Image;
use crate::shape::{Shape, wide};
use crate::trace::Scene;
use crate::vector::{add, cross, dot, scaled, sub};
use crate::zlight::{self, CORNER, Face, Kind, Lamp as Bulb};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

pub type Watch<'a> = dyn Fn(f32) -> bool + Sync + 'a;
pub const STOPPED: &str = "stopped";

thread_local!(static EYE: std::cell::Cell<Option<Vec3>> = const {std::cell::Cell::new(None)});

pub fn eye() -> Option<Vec3> {
    EYE.get()
}

pub fn background_light(eye: Vec3) {
    crate::ffi::step_aside();
    play_light(eye);
}

pub fn play_light(eye: Vec3) {
    EYE.set(Some(eye));
}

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

const FAR: f32 = 100_000.0;
const FINEST: f32 = 0.5;
const FINE_SIDE: usize = 1024;

const TIGHT: Frame = Frame {
    corner: 0,
    gap: 1,
    edge: 0,
    inset: 0.5,
};
const ROOMY: Frame = Frame {
    corner: CORNER,
    gap: 4,
    edge: 1,
    inset: 0.125,
};

struct Frame {
    corner: usize,
    gap: usize,
    edge: usize,
    inset: f64,
}

pub struct Baked {
    pub image: Image,
    sheet: Sheet,
}

struct Sheet {
    side: usize,
    places: Vec<[usize; 2]>,
    sizes: Vec<[usize; 2]>,
    inset: f64,
}

pub struct Toll<'a> {
    watch: &'a Watch<'a>,
    whole: usize,
    done: AtomicUsize,
    stopped: AtomicBool,
}

impl<'a> Toll<'a> {
    pub fn new(whole: usize, watch: &'a Watch<'a>) -> Self {
        Self {
            watch,
            whole,
            done: AtomicUsize::new(0),
            stopped: AtomicBool::new(whole == 0 && !watch(0.0)),
        }
    }

    pub fn pay(&self, texels: usize) -> bool {
        let done = self.done.fetch_add(texels, Ordering::Relaxed) + texels;
        let part = done as f32 / self.whole.max(1) as f32;
        if !self.stopped.load(Ordering::Relaxed) && !(self.watch)(part) {
            self.stopped.store(true, Ordering::Relaxed);
        }
        !self.stopped.load(Ordering::Relaxed)
    }

    pub fn paid(&self) -> bool {
        !self.stopped.load(Ordering::Relaxed) && (self.whole > 0 || (self.watch)(1.0))
    }
}

impl Baked {
    pub fn uv(&self, model: &Model, chart: usize, at: P) -> [f32; 2] {
        self.sheet.uv(model, chart, at)
    }
}

impl Sheet {
    fn uv(&self, model: &Model, chart: usize, at: P) -> [f32; 2] {
        let c = &model.charts[chart];
        let off = less(at, c.origin);
        let part = [dot64(off, c.u) / c.size[0], dot64(off, c.v) / c.size[1]];
        [0, 1].map(|a| {
            let span = (self.sizes[chart][a] as f64 - 2.0 * self.inset).max(0.0);
            let texel = self.places[chart][a] as f64 + self.inset + part[a].clamp(0.0, 1.0) * span;
            (texel / self.side as f64) as f32
        })
    }

    fn new(
        plan: &Plan,
        mut texel: f32,
        frame: &Frame,
        sizes: impl Fn(f32) -> Vec<[usize; 2]>,
    ) -> Result<Self, String> {
        loop {
            let sizes = sizes(texel);
            let mut order: Vec<usize> = (0..sizes.len()).filter(|&i| sizes[i][0] > 0).collect();
            order.sort_by_key(|&i| std::cmp::Reverse((sizes[i][1], sizes[i][0])));
            let most = if texel < 1.0 {
                plan.lightmap.min(FINE_SIDE)
            } else {
                plan.lightmap
            };
            let fit = [128, 256, 512, 1024, 2048, 4096]
                .into_iter()
                .filter(|&n| n <= most)
                .find_map(|n| Some((n, pack(&sizes, &order, n, frame)?)));
            match fit {
                Some((side, places)) => {
                    return Ok(Self {
                        side,
                        places,
                        sizes,
                        inset: frame.inset,
                    });
                }
                None if texel > 4096.0 => {
                    return Err("the level has too many faces for this `lightmap` size".to_owned());
                }
                None if texel < 1.0 => texel = (texel * 1.1).min(1.0),
                None => texel *= 1.1,
            }
        }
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

struct Pool {
    source: Vec3,
    offset: Vec3,
    half: Vec3,
    axis: usize,
    toward: Vec3,
}

impl Pool {
    fn from((centre, part): (P, &crate::brush::Brush)) -> Option<Self> {
        let source = centre.map(|v| v as f32);
        let low = part.min.map(|v| v as f32);
        let high = part.max.map(|v| v as f32);
        let offset = sub(add(high, low), scaled(source, 2.));
        let half = scaled(sub(sub(high, low), offset.map(f32::abs)), 0.5);
        let axis = half.iter().position(|&x| x < 0.01)?;
        let toward = scaled(offset, -1.0 / length(offset));
        Some(Self {
            source,
            offset,
            half,
            axis,
            toward,
        })
    }

    fn light(&self, scene: &Scene, at: Vec3, normal: Vec3, high: bool) -> f32 {
        let rise = (at[self.axis] - self.source[self.axis]) / self.offset[self.axis];
        let facing = dot(self.toward, normal);
        if rise <= 0.0 || rise > 1.0 + 6.0 / self.offset[self.axis].abs() || facing <= 0.0 {
            return 0.0;
        }
        let target = sub(at, scaled(self.offset, rise));
        let d = sub(target, self.source);
        let width = if high { 0.17 } else { 0.28 };
        let mut blend = 1.0;
        for (i, x) in d.into_iter().enumerate() {
            if i != self.axis {
                let t = ((1.0 - x.abs() / self.half[i]) / width + 0.5).clamp(0., 1.);
                blend *= t * t * (3.0 - 2.0 * t);
            }
        }
        let mut last = usize::MAX;
        if blend == 0.0 || scene.blocked(at, target, &mut last) {
            return 0.0;
        }
        blend * facing * if high { 1.55 } else { 1.05 }
    }
}

struct Room<'a> {
    pools: Vec<Pool>,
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

fn pitch(size: [f64; 2]) -> f32 {
    let (small, large) = (size[0].min(size[1]), size[0].max(size[1]));
    if large < 256.0 && small < 128.0 {
        if small < 64.0 { 8.0 } else { 16.0 }
    } else if small > 4096.0 {
        128.0
    } else if small > 2048.0 {
        64.0
    } else {
        32.0
    }
}

fn pack(
    sizes: &[[usize; 2]],
    order: &[usize],
    image: usize,
    frame: &Frame,
) -> Option<Vec<[usize; 2]>> {
    let (gap, room) = (frame.gap, image - frame.edge);
    let mut out = vec![[frame.corner / 2; 2]; sizes.len()];
    let [mut x, mut y, mut tall] = [frame.corner, 0, frame.corner];
    for &i in order {
        let [w, h] = sizes[i];
        if x + w + gap > room {
            (x, y, tall) = (0, y + tall, 0);
        }
        if x + w + gap > room || y + h + gap > room {
            return None;
        }
        out[i] = [x + gap / 2, y + gap / 2];
        x += w + gap;
        tall = tall.max(h + gap);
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

fn exposed(light: Vec3) -> [u8; 3] {
    let peak = light.into_iter().fold(0.0, f32::max).max(0.0001);
    let low = light.into_iter().fold(peak, f32::min);
    let colour = (1.7 * (peak - low) / peak).min(0.92);
    let scale = (EXPOSURE * peak).tanh() / peak;
    light.map(|v| {
        let diffuse = (EXPOSURE * v).tanh();
        ((diffuse + colour * (v * scale - diffuse)) * 255.).round() as u8
    })
}

fn game_byte(value: f32, ambient: f32) -> u8 {
    (255.0 * value.max(ambient)).clamp(1.0, 255.0) as u8
}

impl Room<'_> {
    fn affects(&self, bounds: &Bounds, at: Vec3, radius: f32) -> bool {
        !self.plan.lighting.modern() || bounds.near(at, radius)
    }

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
            let hit = self.scene.hit(from, to);
            let visible = match self.plan.lighting {
                Lighting::Old => hit.is_some_and(|h| h.sky),
                _ => hit.is_none(),
            };
            if visible {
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

    fn direct(&self, at: Vec3, normal: Vec3, last: &mut [(usize, usize)]) -> Vec3 {
        let mut out = [0.0; 3];
        for (i, last) in last {
            let lamp = &self.lamps[*i];
            let light = lamp.light;
            let to = sub(light.at, at);
            let distance = length(to).max(1.0);
            let facing = dot(normal, to) / distance * 0.85 + 0.15;
            if distance >= light.radius || facing <= 0.0 {
                continue;
            }
            let mut power = light.power * fade(distance, light.radius) * facing;
            if self.plan.lighting.modern() {
                let high = self.plan.lighting == Lighting::High;
                let range = distance / light.radius;
                let core = 1.0 / (1.0 + 45.0 * range * range);
                if !light.lamp.is_empty() || light.shaft == Some(true) {
                    let down = (to[1] / distance).max(0.);
                    let cone = if high {
                        2.4 * down.powi(12)
                    } else {
                        1.45 * down.powi(8)
                    };
                    power *= 0.28 + 2.1 * core + cone;
                } else {
                    power *= 0.91 + if high { 1.6 } else { 1.05 } * core;
                }
            }
            if power > if self.plan.draft { 0.008 } else { 0.002 } {
                out = add(
                    out,
                    scaled(light.color, power * self.seen(at, &lamp.points, last)),
                );
            }
        }
        if !self.pools.is_empty() {
            let high = self.plan.lighting == Lighting::High;
            let power = self
                .pools
                .iter()
                .map(|p| p.light(self.scene, at, normal, high))
                .sum();
            out = add(out, scaled(crate::shaft::sky(self.plan), power));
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

    fn indirect(&self, at: Vec3, normal: Vec3, last: &mut [(usize, usize)]) -> Vec3 {
        let mut out = [0.0; 3];
        for (i, last) in last {
            let glow = &self.glows[*i];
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

pub fn albedo(skin: &str) -> Vec3 {
    match skin {
        "light2" | "light9" | "lightile17" | "arrow" | "exitsign" | "doorlight0" | "tile216" => {
            [1.0, 0.18, 0.15]
        }
        "light1" | "light3" | "light8" | "lightile09" | "doorlight1" | "tile333" | "tile339" => {
            [0.24, 0.40, 1.0]
        }
        "light20" | "lightile13" | "lightile11" | "lightile19" => [0.56, 0.36, 1.0],
        "light19" | "lightstripe7" | "lightstripe8" => [1.0, 0.24, 0.56],
        "light10" | "lightile05" | "lightstripe4" | "lightstripe9" | "doorlight2" | "tile224"
        | "tile227" | "tile229" => [0.23, 1.0, 0.22],
        "lightstripe6" | "lightstripe11" | "tile06" | "tile226" | "tile228" => [0.66, 1.0, 0.19],
        "light6" | "light16" | "lightile01" | "lightile06" | "lightile07" | "lightile08"
        | "lightstripe3" | "lightstripe5" | "tile225" => [1.0, 0.79, 0.38],
        "lightile16" | "lightile22" => [1.0, 0.63, 0.60],
        "lightile04" | "lightsquare2" | "lightsquare3" | "tile128" | "targcomp" => {
            [0.45, 0.84, 1.0]
        }
        "redcarpet" | "carpetred" | "redlight" | "light12" | "lava" | "ovenlight" => {
            [1.0, 0.2, 0.10]
        }
        "bluecarpet" | "bluelight1" | "bluelight3" | "light5" | "coldlamp" => [0.25, 0.52, 1.0],
        "slime" | "light18" | "lightile12" | "light7" => [0.29, 1.0, 0.40],
        "lightile03" | "orangelight" | "lightile10" | "light14" | "lightile18" | "amberlamp" => {
            [1.0, 0.53, 0.19]
        }
        "lightsquare" | "lightplate1" | "roundlight5" | "lightile14" => [1.0, 0.92, 0.77],
        _ if skin.contains("red") => [1.0, 0.24, 0.19],
        _ if skin.contains("green") || skin.contains("slime") => [0.32, 1.0, 0.36],
        _ if skin.contains("blue") => [0.3, 0.55, 1.0],
        _ if skin.contains("rust") || skin.contains("brick") => [0.9, 0.53, 0.38],
        _ if skin.contains("screen") || skin.contains("monitor") => [0.36, 0.80, 1.0],
        _ => [0.78; 3],
    }
}

pub fn emission(look: &crate::face::Look) -> Option<Vec3> {
    let name = look.skin.as_str();
    if matches!(name, "sky" | "fullblack") || look.spec.contains("novis") {
        return None;
    }
    let usual = match name {
        "lava" | "lava2" => 0.65,
        "slime" | "slime2" => 0.38,
        "exitsign" | "arrow" | "targcomp" | "tile128" | "tile175" | "tile216" | "tile224"
        | "tile225" | "tile226" | "tile227" | "tile228" | "tile229" | "tile333" | "tile339"
        | "tile508" => 0.22,
        "blacklight1" | "blacklight3" | "doorlight0" | "doorlight1" | "doorlight2" => 0.36,
        _ if name.contains("light") || name.ends_with("lamp") => 1.0,
        _ if name.contains("monitor") || name.contains("screen") => 0.35,
        _ if name.contains("neon") => 0.72,
        _ if look.spec.contains("unlit") || look.spec.contains("light") => 0.48,
        _ => 0.0,
    };
    let strength = look.emission.map_or(usual, |n| f32::from(n) * 0.01);
    (strength > 0.0).then(|| scaled(albedo(name), strength))
}

fn panels(model: &Model, plan: &Plan, spots: &mut Vec<Spot>, glows: &mut Vec<Glow>, faint: f32) {
    for flat in &model.flats {
        let Some(colour) = emission(&model.looks[flat.look]) else {
            continue;
        };
        let normal = flat.normal.map(|v| v as f32);
        let first = spots.len();
        for triangle in &flat.triangles {
            let [a, b, c] = triangle.map(|i| model.points[i].map(|v| v as f32));
            let (u, v) = (sub(b, a), sub(c, a));
            let area = length(cross(u, v)) * 0.5;
            let maximum = if plan.draft {
                1
            } else if plan.lighting == Lighting::High {
                48
            } else {
                16
            };
            let samples = ((area / 16384.0).ceil() as usize).clamp(1, maximum);
            let gain = if plan.lighting == Lighting::High {
                3.8
            } else {
                2.3
            };
            let flux = (area / samples as f32).min(65536.0) * gain;
            for i in 0..samples {
                let s = if samples == 1 {
                    2.0 / 3.0
                } else {
                    ((i as f32 + 0.5) / samples as f32).sqrt()
                };
                let t = (i as f32 * 0.618_034 + 0.5).fract();
                let at = add(a, add(scaled(u, s * (1.0 - t)), scaled(v, s * t)));
                spots.push(Spot {
                    at: add(at, normal),
                    normal,
                    color: scaled(colour, flux),
                });
            }
        }
        if first < spots.len() {
            glows.push(glow(&spots[first..], first, faint));
        }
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
                color: [0, 1, 2].map(|i| light.color[i] * flux * hit.tint[i]),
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
                    [0, 1, 2].map(|i| sun.color[i] * hit.tint[i]),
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

fn stamp(room: &Room<'_>) -> Stamp {
    let mut key = room.scene.stamp();
    key.add((
        room.plan.lighting as u8,
        room.plan.draft,
        room.faint.to_bits(),
        room.dome.len(),
    ));
    key.point(room.plan.ambient);
    key.point(room.sky);
    for pool in &room.pools {
        key.point(pool.source);
        key.point(pool.offset);
        key.point(pool.half);
        key.point(crate::shaft::sky(room.plan));
    }
    if let Some(sun) = &room.sun {
        key.point(sun.color);
        for &way in &sun.ways {
            key.point(way);
        }
    }
    key
}

#[derive(Clone, Copy)]
struct Tile {
    chart: usize,
    x: usize,
    y: usize,
    width: usize,
    height: usize,
}

impl Tile {
    fn bounds(self, chart: &Chart, [w, h]: [usize; 2]) -> Bounds {
        if (self.width, self.height) == (w, h) {
            return Bounds::new(chart.rings.iter().flatten().map(|p| p.map(|v| v as f32)));
        }
        let point = |x: f64, y: f64| {
            [0, 1, 2].map(|i| {
                (chart.origin[i]
                    + chart.u[i] * chart.size[0] * x / (w - 1) as f64
                    + chart.v[i] * chart.size[1] * y / (h - 1) as f64) as f32
            })
        };
        let [x0, y0] = [self.x, self.y].map(|n| n as f64 - 2.0);
        let [x1, y1] = [self.x + self.width, self.y + self.height].map(|n| n as f64 + 1.0);
        let points = [point(x0, y0), point(x1, y0), point(x0, y1), point(x1, y1)];
        let pitch = (chart.size[0] / (w - 1) as f64).max(chart.size[1] / (h - 1) as f64);
        Bounds::new(points.into_iter()).expanded((pitch * 15.0) as f32)
    }
}

fn chart_stamp(mut key: Stamp, chart: &Chart, size: [usize; 2]) -> Stamp {
    key.add((size, chart.lit, chart.size.map(f64::to_bits)));
    for p in [chart.origin, chart.u, chart.v, chart.normal] {
        key.add(p.map(f64::to_bits));
    }
    for ring in &chart.rings {
        key.add(ring.len());
        for p in ring {
            key.add(p.map(f64::to_bits));
        }
    }
    key
}

fn tile_stamp(
    mut key: Stamp,
    room: &Room<'_>,
    tile: Tile,
    bounds: &Bounds,
    groups: &[u64],
) -> Stamp {
    key.add((tile.x, tile.y, tile.width, tile.height));
    for (i, light) in room.plan.lights.iter().enumerate() {
        if room.affects(bounds, light.at, light.radius) {
            key.point(light.at);
            key.add(!light.lamp.is_empty() || light.shaft == Some(true));
            key.point(light.color);
            key.point([light.radius, light.power, light.size]);
            if let Some(lamp) = room.lamps.get(i) {
                for &point in &lamp.points {
                    key.point(point);
                }
            }
        }
    }
    for (g, group) in room.glows.iter().zip(groups) {
        if room.affects(bounds, g.middle, g.reach) {
            key.add(group);
        }
    }
    key
}

fn shaded(
    room: &Room<'_>,
    chart: &Chart,
    [w, h]: [usize; 2],
    tile: Tile,
    bounds: &Bounds,
    go_on: &dyn Fn(usize) -> bool,
) -> Option<Vec<[u8; 4]>> {
    if !chart.lit {
        return Some(vec![[255; 4]; tile.width * tile.height]);
    }
    let rings = rings(chart);
    let size = chart.size.map(|v| v as f32);
    let normal = chart.normal.map(|v| v as f32);
    let part = |i: usize, n: usize| i as f32 / (n - 1) as f32;
    let place = |s: f32, t: f32, slack: f32| {
        let target = [s * size[0], t * size[1]];
        settled(&rings, target, slack)
            .filter(|p| {
                !room.plan.lighting.modern()
                    || (p[0] - target[0]).hypot(p[1] - target[1]) <= 2.0 * slack
            })
            .map(|p| {
                let at = [0, 1, 2].map(|a| {
                    chart.origin[a] + chart.u[a] * f64::from(p[0]) + chart.v[a] * f64::from(p[1])
                });
                at.map(|v| v as f32)
            })
    };
    let texel = (size[0] / (w - 1) as f32).max(size[1] / (h - 1) as f32);
    let step = if room.plan.lighting.modern() && !room.plan.draft {
        3
    } else {
        COARSE
    };
    let (cw, ch) = (w.div_ceil(step).max(2), h.div_ceil(step).max(2));
    let game = matches!(room.plan.lighting, Lighting::Game | Lighting::Old);
    let single = room.plan.draft && !room.plan.lighting.modern() && size[0].max(size[1]) < SINGLE;
    let wide = (size[0] / (cw - 1) as f32).max(size[1] / (ch - 1) as f32);
    let (x0, y0) = (tile.x.saturating_sub(2), tile.y.saturating_sub(2));
    let (x1, y1) = (
        (tile.x + tile.width + 2).min(w),
        (tile.y + tile.height + 2).min(h),
    );
    let (span, rows) = (x1 - x0, y1 - y0);
    let coarse_range = |a: usize, b: usize, n: usize, c: usize| {
        let sample = |i| ((part(i, n) * (c - 1) as f32) as usize).min(c - 2);
        let first = sample(a);
        (first, sample(b - 1) + 2 - first)
    };
    let (sx, cols) = coarse_range(x0, x1, w, cw);
    let (sy, lines) = coarse_range(y0, y1, h, ch);
    let mut last: Vec<_> = room
        .glows
        .iter()
        .enumerate()
        .filter(|(_, g)| room.affects(bounds, g.middle, g.reach))
        .map(|(i, _)| (i, usize::MAX))
        .collect();
    let samples = if game || room.glows.is_empty() && room.dome.is_empty() {
        0
    } else if single {
        1
    } else {
        cols * lines
    };
    let mut coarse = Vec::with_capacity(samples);
    for i in 0..samples {
        if i % cols == 0 && !go_on(0) {
            return None;
        }
        coarse.push(
            place(part(sx + i % cols, cw), part(sy + i / cols, ch), wide * 1.5).map(|at| {
                let origin = add(at, normal);
                (origin, room.indirect(origin, normal, &mut last))
            }),
        );
    }
    if single && samples == 1 {
        coarse.resize(cw * ch, coarse.first().copied().flatten());
    }
    let mut game_last = if game {
        vec![usize::MAX; room.plan.lights.len()]
    } else {
        vec![]
    };
    let mut last: Vec<_> = room
        .lamps
        .iter()
        .enumerate()
        .filter(|(_, l)| room.affects(bounds, l.light.at, l.light.radius))
        .map(|(i, _)| (i, usize::MAX))
        .collect();
    let mut blocker = usize::MAX;
    let mut texel_at = |i: usize| -> Option<Vec3> {
        let (s, t) = (part(i % w, w), part(i / w, h));
        let at = place(s, t, texel * 1.5)?;
        if game {
            return Some(room.game(at, normal, &mut game_last));
        }
        let at = add(at, normal);
        let mut light = add(room.direct(at, normal, &mut last), room.plan.ambient);
        if coarse.is_empty() {
            return Some(light);
        }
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
            if let Some((origin, near)) = coarse[(cy + dy - sy) * cols + cx + dx - sx] {
                if room.plan.lighting.modern()
                    && origin != at
                    && room.scene.blocked(at, origin, &mut blocker)
                {
                    continue;
                }
                sum = add(sum, scaled(near, part + 1e-4));
                weight += part + 1e-4;
            }
        }
        if weight > 0.0 {
            light = add(light, scaled(sum, 1.0 / weight));
        }
        Some(light)
    };
    let mut out: Vec<Option<Vec3>> = Vec::with_capacity(span * rows);
    for y in y0..y1 {
        let paid = if (tile.y..tile.y + tile.height).contains(&y) {
            tile.width
        } else {
            0
        };
        if !go_on(paid) {
            return None;
        }
        out.extend((x0..x1).map(|x| texel_at(y * w + x)));
    }
    let (w, h) = (span, rows);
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
    let texels = out
        .chunks_exact(w)
        .skip(tile.y - y0)
        .take(tile.height)
        .flat_map(|row| row[tile.x - x0..tile.x - x0 + tile.width].iter().copied())
        .map(|light| {
            let light = light.unwrap_or([0.0; 3]);
            let [r, g, b] = if room.plan.lighting == Lighting::Old {
                let level = dot(light, [0.30, 0.59, 0.11]);
                [0, 1, 2].map(|i| {
                    let value = 0.72 * light[i] + 0.28 * level;
                    let steps = (value.max(room.plan.ambient[i]) * 15.0).round().min(15.0);
                    (steps * 17.0) as u8
                })
            } else if game {
                [0, 1, 2].map(|i| game_byte(light[i], room.plan.ambient[i]))
            } else if room.plan.lighting.modern() {
                exposed(light)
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
    if matches!(plan.lighting, Lighting::Game | Lighting::Old) {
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

fn toward(sky: &Sky) -> Vec3 {
    let [turn, high] = [sky.angle, sky.height].map(|v| f64::from(v).to_radians().sin_cos());
    [-turn.0 * high.1, high.0, -turn.1 * high.1].map(|v| v as f32)
}

pub fn bulbs(plan: &Plan) -> Vec<Bulb> {
    let bright = |color: Vec3, power: f32| scaled(color, power * 255.0);
    let mut out = vec![Bulb {
        kind: Kind::Everywhere,
        at: [0.0; 3],
        reach: 0.0,
        color: bright(plan.ambient, 1.0),
        facing: false,
    }];
    out.extend(plan.lights.iter().map(|light| Bulb {
        kind: Kind::Point,
        at: light.at,
        reach: light.radius,
        color: bright(light.color, light.power),
        facing: light.facing,
    }));
    out.extend(plan.sky.iter().map(|sky| Bulb {
        kind: Kind::Sun(scaled(toward(sky), -1.0)),
        at: [0.0; 3],
        reach: FAR,
        color: bright(sky.sun, 1.0),
        facing: sky.facing,
    }));
    out.retain(|b| b.color != [0.0; 3]);
    out
}

fn zlightmap(
    plan: &Plan,
    model: &Model,
    scene: &Scene,
    watch: &Watch<'_>,
) -> Result<Baked, String> {
    let sheet = Sheet::new(plan, FINEST, &ROOMY, |grown| {
        let size = |c: &Chart| {
            let texel = grown * pitch(c.size);
            c.size
                .map(|side| (side as f32 / texel).round().max(1.0) as usize)
        };
        let of = |c: &Chart| if c.lit { size(c) } else { [0; 2] };
        model.charts.iter().map(of).collect()
    })?;
    let lit = model.flats.iter().filter(|f| model.charts[f.chart].lit);
    let faces: Vec<Face> = lit
        .flat_map(|flat| {
            let normal = flat.normal.map(|v| v as f32);
            let points = flat.triangles.iter().map(|t| t.map(|i| model.points[i]));
            points.map(move |t| (t, flat.chart, normal))
        })
        .map(|(t, chart, normal)| Face {
            at: t.map(|p| p.map(|v| v as f32)),
            uv: t.map(|p| sheet.uv(model, chart, p)),
            normal,
        })
        .collect();
    let pixels = zlight::paint(
        &faces,
        &bulbs(plan),
        scene,
        sheet.side,
        &zlight::MAPS,
        watch,
    );
    Ok(Baked {
        image: Image {
            width: sheet.side,
            height: sheet.side,
            pixels: pixels.ok_or(STOPPED)?,
        },
        sheet,
    })
}

fn layout(plan: &Plan, charts: &[Chart]) -> Result<Sheet, String> {
    let game = matches!(plan.lighting, Lighting::Game | Lighting::Old);
    let texel = if plan.lighting.modern() {
        match (plan.draft, plan.lighting) {
            (true, _) => 48.0,
            (_, Lighting::Old) => 32.0,
            (_, Lighting::High) => 8.0,
            _ => 16.0,
        }
    } else if plan.draft && !game {
        2.0 * TEXEL_MIN
    } else {
        TEXEL_MIN
    };
    Sheet::new(plan, texel, &TIGHT, |texel| sizes(charts, texel))
}

pub(crate) fn reuse(plan: &Plan, model: &Model, image: Image) -> Option<Baked> {
    if plan.draft || !matches!(plan.lighting, Lighting::Normal | Lighting::High) {
        return None;
    }
    let sheet = layout(plan, &model.charts).ok()?;
    (image.width == sheet.side
        && image.height == sheet.side
        && image.pixels.len() == sheet.side * sheet.side)
        .then_some(Baked { image, sheet })
}

pub fn bake(
    plan: &Plan,
    shape: &Shape,
    model: &Model,
    scene: &Scene,
    sky_when_quick: usize,
    watch: &Watch<'_>,
) -> Result<Baked, String> {
    let fixed = crate::objects::baked(plan);
    let plan = fixed.as_ref().unwrap_or(plan);
    if plan.lighting == Lighting::Zlightmap {
        return zlightmap(plan, model, scene, watch);
    }
    let charts = &model.charts;
    if plan.lighting == Lighting::Off {
        if !watch(1.0) {
            return Err(STOPPED.into());
        }
        return Ok(Baked {
            image: Image {
                width: 16,
                height: 16,
                pixels: vec![[255; 4]; 256],
            },
            sheet: Sheet {
                side: 16,
                places: vec![[7; 2]; charts.len()],
                sizes: vec![[1; 2]; charts.len()],
                inset: 0.5,
            },
        });
    }
    let game = matches!(plan.lighting, Lighting::Game | Lighting::Old);
    let ways = if game || (plan.lighting.modern() && plan.draft) {
        0
    } else if plan.draft {
        sky_when_quick
    } else if plan.lighting == Lighting::Normal {
        12
    } else {
        DOME
    };
    let sheet = layout(plan, charts)?;
    let (sizes, places, image) = (&sheet.sizes, &sheet.places, sheet.side);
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
                    let off = scaled(
                        even[i * 5 % SOFT],
                        if plan.draft && plan.lighting.modern() {
                            0.0
                        } else {
                            light.size / 2.0
                        },
                    );
                    let to = add(light.at, off);
                    let mut last = usize::MAX;
                    if light.size > 0.0
                        && shape.open(wide(to))
                        && (!plan.lighting.modern() || !scene.blocked(light.at, to, &mut last))
                    {
                        to
                    } else {
                        light.at
                    }
                })
                .collect();
            Lamp { light, points }
        })
        .collect();
    let sun = if plan.lighting.modern() && model.looks.iter().all(|l| l.skin != "sky") {
        None
    } else {
        sun(plan)
    };
    let faint = if plan.draft {
        0.004
    } else if plan.lighting == Lighting::Normal {
        0.002
    } else {
        0.0005
    };
    let (mut spots, mut glows) = (Vec::new(), Vec::new());
    for light in soft {
        if plan.lighting.modern() && plan.draft {
            break;
        }
        if !watch(0.0) {
            return Err(STOPPED.to_owned());
        }
        let first = spots.len();
        spots.extend(bounces(
            light,
            scene,
            if plan.draft {
                8
            } else if plan.lighting == Lighting::Normal {
                24
            } else {
                BOUNCES
            },
        ));
        if plan.lighting == Lighting::High {
            for spot in &mut spots[first..] {
                spot.color = scaled(spot.color, 1.55);
            }
        }
        let mut near = glow(&spots[first..], first, faint);
        if plan.draft || plan.lighting.modern() {
            near.reach = near.reach.min(light.radius);
        }
        glows.push(near);
    }
    if let Some(sun) = sun.as_ref().filter(|_| ways > 0) {
        let first = spots.len();
        spots.extend(shafts(sun, model, scene, SHAFTS * ways / DOME));
        glows.push(glow(&spots[first..], first, faint));
    }
    if matches!(plan.lighting, Lighting::Normal | Lighting::High) {
        panels(model, plan, &mut spots, &mut glows, faint);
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
        pools: shape
            .bodies
            .iter()
            .filter(|body| crate::shaft::is_shaft(body) && body.place.list != "lights")
            .flat_map(crate::shaft::panes)
            .filter_map(Pool::from)
            .collect(),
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
    let lit = charts.iter().zip(sizes).filter(|(c, _)| c.lit);
    let whole: usize = lit.map(|(_, [w, h])| w * h).sum();
    let toll = Toll::new(whole, watch);
    let base = stamp(&room);
    let mut order = Vec::new();
    let mut keys = Vec::with_capacity(charts.len());
    for (i, chart) in charts.iter().enumerate() {
        if !watch(0.0) {
            return Err(STOPPED.into());
        }
        let [w, h] = sizes[i];
        keys.push(chart_stamp(base.clone(), chart, [w, h]));
        let step = if plan.lighting.modern() && !plan.draft && chart.lit {
            32
        } else {
            w.max(h)
        };
        for y in (0..h).step_by(step) {
            for x in (0..w).step_by(step) {
                let tile = Tile {
                    chart: i,
                    x,
                    y,
                    width: step.min(w - x),
                    height: step.min(h - y),
                };
                order.push((tile, tile.bounds(chart, [w, h])));
            }
        }
    }
    if let Some(eye) = EYE.get() {
        order.sort_by_cached_key(|(_, bounds)| bounds.distance(eye) as u64);
    }
    let groups: Vec<_> = room
        .glows
        .iter()
        .map(|g| {
            let mut key = Stamp::default();
            key.point(g.middle);
            key.add(g.reach.to_bits());
            for spot in &room.spots[g.spots.clone()] {
                key.point(spot.at);
                key.point(spot.normal);
                key.point(spot.color);
            }
            key.id()
        })
        .collect();
    let results = each(order.len(), |n| {
        if !toll.pay(0) {
            return None;
        }
        let (tile, bounds) = &order[n];
        let i = tile.chart;
        let key = tile_stamp(keys[i].clone(), &room, *tile, bounds, &groups);
        let count = tile.width * tile.height;
        if let Some(data) = key.get(count) {
            return toll
                .pay(if charts[i].lit { count } else { 0 })
                .then_some(data);
        }
        shaded(&room, &charts[i], sizes[i], *tile, bounds, &|texels| {
            toll.pay(texels)
        })
        .map(|pixels| key.put(pixels))
    })
    .map_err(|_| "the light calculation stopped".to_owned())?;
    if !toll.paid() {
        return Err(STOPPED.to_owned());
    }

    let mut pixels = vec![[0, 0, 0, 255]; image * image];
    for ((tile, _), texels) in order.into_iter().zip(results) {
        let ([x, y], [w, h]) = (places[tile.chart], sizes[tile.chart]);
        let stride = tile.width;
        for row in 0..tile.height + usize::from(tile.y + tile.height == h) {
            let start = (y + tile.y + row) * image + x + tile.x;
            let from = row.min(tile.height - 1) * stride;
            pixels[start..start + stride].copy_from_slice(&texels[from..from + stride]);
            if tile.x + stride == w {
                pixels[start + stride] = texels[from + stride - 1];
            }
        }
    }
    Ok(Baked {
        image: Image {
            width: image,
            height: image,
            pixels,
        },
        sheet,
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
    fn a_bright_orange_pool_does_not_turn_white() {
        let [r, g, b] = exposed([4., 2., 1.]);
        assert!(r > 248 && (124..153).contains(&g) && b < 84);
        assert_eq!(exposed([0.; 3]), [0; 3]);
    }

    #[test]
    fn the_starter_lamp_casts_a_pool_on_the_floor() {
        let text = include_str!("../../../editor/starts/room.json");
        let mut value: Value = serde_json::from_str(text).unwrap();
        value["lighting"] = json!("normal");
        let plan = Plan::from_json(&value).unwrap();
        let map = read_files(&map_files(&plan).unwrap()).unwrap();
        let stats = crate::measure(&map);
        let light = &stats["light"]["floors"];
        let median = light["median"].as_f64().unwrap();
        assert!((0.60..0.69).contains(&median), "{light}");
        assert!(light["most"].as_f64().unwrap() > 0.95);
        assert!(light["least"].as_f64().unwrap() < 0.42);
        value["lighting"] = json!("old");
        let old = lit(&value, false, &|_| true).unwrap();
        assert!(old.image.pixels.iter().flatten().all(|v| v % 17 == 0));
    }

    #[test]
    fn old_style_sun_enters_through_sky_but_not_through_a_ceiling_lamp() {
        let mut plan = json!({
            "lighting":"old","start":{"at":[0,0,300]},"exit":{"at":[0,0,-350],"angle":180},
            "sky":{"light":[0,0,0],"sun":[1,1,1],"height":90},
            "rooms":[{"name":"hall","min":[-448,0,-448],"max":[448,384,448]},
                     {"name":"well","min":[-128,384,128],"max":[128,512,352],"sky":0}],
            "lights":[{"at":[0,320,0],"lamp":"lightsquare","size":128,"power":0.1}]
        });
        let covered = floor(&plan, 0.);
        let open = floor(&plan, 224.);
        plan["sky"]["sun"] = json!([0., 0., 0.]);
        assert_eq!(floor(&plan, 0.), covered);
        assert!(floor(&plan, 224.) + 100 < open);
    }

    #[test]
    fn a_crossbar_shadows_only_part_of_the_shaft() {
        let mut plan = json!({
            "lighting":"normal","start":{"at":[0,0,300]},"exit":{"at":[0,0,-350],"angle":180},
            "sky":{"light":[0,0,0],"sun":[0.45,0.7,1.0],"height":90},
            "rooms":[{"name":"hall","min":[-448,0,-448],"max":[448,384,448]},
                     {"name":"well","min":[-196,384,-196],"max":[196,448,196],"shaft":true}],
            "blocks":[{"min":[-208,320,-24],"max":[208,352,24]}]
        });
        let pool = floor(&plan, 112.);
        assert!(pool > floor(&plan, 0.) + 50);
        plan["rooms"][1]["shaft"] = json!(false);
        assert!(pool > floor(&plan, 112.) + 50);
    }

    #[test]
    fn gorge_draft_keeps_the_original_light_along_the_edge() {
        let text = include_str!("../../../examples/outposts/plans/gorge.json");
        let mut value: Value = serde_json::from_str(text).unwrap();
        let old: Value = serde_json::from_str(include_str!("../tests/gorge-light.json")).unwrap();
        value["lighting"] = json!("quarry");
        value["ambient"] = old["ambient"].clone();
        value["sky"] = old["sky"].clone();
        for (lamp, previous) in value["lights"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .zip(old["lights"].as_array().unwrap())
        {
            lamp["color"] = previous[0].clone();
            lamp["power"] = previous[1].clone();
        }
        let mut plan = Plan::from_json(&value).unwrap();
        plan.draft = true;
        let map = read_files(&map_files(&plan).unwrap()).unwrap();
        let image = map.lightmap.unwrap();
        assert_eq!(image.at(274, 287), [111, 56, 43, 255]);
        assert_eq!(image.at(276, 287), [125, 62, 45, 255]);
        assert_eq!(image.at(286, 287), [200, 103, 57, 255]);
    }

    #[test]
    fn quality_levels_keep_the_old_default_and_stop_on_request() {
        let mut plan = json!({
            "rooms":[{"name":"test","min":[-256,0,-256],"max":[256,256,256]}],
            "lights":[{"at":[0,192,0],"radius":420}]
        });
        let legacy = lit(&plan, false, &|_| true).unwrap();
        plan["lighting"] = json!("quarry");
        assert_eq!(legacy.image, lit(&plan, false, &|_| true).unwrap().image);
        plan["lighting"] = json!("off");
        assert!(
            lit(&plan, false, &|_| true)
                .unwrap()
                .image
                .pixels
                .iter()
                .all(|p| *p == [255; 4])
        );
        let mut widths = vec![];
        for mode in ["old", "normal", "high"] {
            plan["lighting"] = json!(mode);
            assert!(matches!(lit(&plan,false,&|_|false),Err(s) if s==STOPPED));
            let calls = AtomicUsize::new(0);
            let cold = lit(&plan, false, &|_| {
                calls.fetch_add(1, Ordering::Relaxed);
                true
            })
            .unwrap()
            .image;
            widths.push(cold.width);
            let uncached = calls.swap(0, Ordering::Relaxed);
            let warm = lit(&plan, false, &|_| {
                calls.fetch_add(1, Ordering::Relaxed);
                true
            })
            .unwrap();
            assert_eq!(cold, warm.image);
            assert!(calls.load(Ordering::Relaxed) * 2 < uncached);
        }
        assert!(widths[2] > widths[0]);
    }

    #[test]
    fn a_luminous_panel_colours_the_floor_and_zero_turns_it_off() {
        let mut plan = json!({"lighting":"normal","ambient":[0,0,0],"rooms":[
            {"name":"room","min":[-128,0,-128],"max":[128,192,128],"faces":{"ceiling":{"texture":"redlight"}}}
        ]});
        let read = |v: &Value| {
            let lit = lit(v, false, &|_| true).unwrap();
            let mut value = [0; 3];
            for vertex in &lit.mesh.vertices {
                if vertex.at[1] != 0.0 {
                    continue;
                }
                let [u, v] = vertex.light_uv;
                let [r, g, b, _] = lit.image.at(
                    (u * lit.image.width as f32) as usize,
                    (v * lit.image.height as f32) as usize,
                );
                if r > value[0] {
                    value = [r, g, b];
                }
            }
            value
        };
        let on = read(&plan);
        assert!(on[0] > on[1] && on[0] > 10, "{on:?}");
        plan["rooms"][0]["faces"]["ceiling"]["emission"] = json!(0);
        assert_eq!(read(&plan), [0; 3]);
        plan["rooms"][0]["faces"]["ceiling"]["emission"] = json!(401);
        assert!(Plan::from_json(&plan).is_err());
    }

    #[test]
    fn coloured_floors_tint_the_wall_but_light_stops_at_the_partition() {
        let mut plan = json!({
            "lighting":"normal","ambient":[0,0,0],
            "start":{"at":[0,0,256]}, "exit":{"at":[0,0,480]},
            "rooms":[{"name":"near","min":[-256,0,8],"max":[256,256,520],"floor":"redcarpet"},
                     {"name":"far","min":[-256,0,-520],"max":[256,256,-8]}],
            "lights":[{"at":[0,144,256],"color":[1,1,1],"power":0.4,"radius":1024}]
        });
        let reflected = |v: &Value| {
            let lit = lit(v, false, &|_| true).unwrap();
            let mut tint = 0;
            for tri in 0..lit.mesh.triangles.len() {
                let corners = lit.mesh.corners(tri);
                if corners.iter().all(|v| v.at[0] == 256.0 && v.at[2] > 0.0) {
                    for v in corners {
                        let [r, _, b, _] = lit.image.near(v.light_uv);
                        tint += i32::from(r) - i32::from(b);
                    }
                }
            }
            tint
        };
        let red = reflected(&plan);
        plan["rooms"][0]["floor"] = json!("bluecarpet");
        let blue = reflected(&plan);
        assert!(red > 0 && blue < 0, "{red} {blue}");
        for z in [-24.0, -64.0, -300.0] {
            assert_eq!(floor(&plan, z), 0, "{z}");
        }
    }

    #[test]
    fn a_lamp_at_one_end_of_a_long_floor_only_invalidates_local_tiles() {
        let mut plan = json!({
            "lighting":"normal","rooms":[{"name":"long","min":[-3200,0,-192],"max":[3200,256,192]}],
            "lights":[{"at":[-2752,200,0],"radius":330,"power":0.625}]
        });
        let run = |v: &Value| {
            let work = AtomicUsize::new(0);
            let image = lit(v, false, &|_| {
                work.fetch_add(1, Ordering::Relaxed);
                true
            })
            .unwrap()
            .image;
            (image, work.load(Ordering::Relaxed))
        };
        let (before, cold) = run(&plan);
        plan["lights"][0]["at"][0] = json!(-2512);
        let (edited, changed) = run(&plan);
        assert_ne!(before, edited);
        assert!(changed * 2 < cold, "{changed} {cold}");
        plan["ambient"] = json!([0.12, 0.12, 0.12]);
        assert_eq!(edited, run(&plan).0);
    }

    #[test]
    fn edited_light_only_repaints_nearby_charts() {
        let mut plan = json!({
            "lighting":"normal",
            "rooms":[{"name":"a","min":[-256,0,-256],"max":[256,256,256]},
                     {"name":"b","min":[3000,0,-256],"max":[3500,256,256]}],
            "lights":[{"at":[0,192,0],"radius":460,"power":0.791}]
        });
        let count = AtomicUsize::new(0);
        let run = |v: &Value| {
            count.store(0, Ordering::Relaxed);
            let image = lit(v, false, &|_| {
                count.fetch_add(1, Ordering::Relaxed);
                true
            })
            .unwrap()
            .image;
            (image, count.load(Ordering::Relaxed))
        };
        let (before, cold) = run(&plan);
        plan["lights"][0]["power"] = json!(0.392);
        let (after, edit) = run(&plan);
        assert_ne!(before, after);
        assert!(edit < cold, "{edit} {cold}");
        assert_eq!(after, run(&plan).0);
    }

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
        if plan["lighting"] != "quarry" && plan.get("lighting").is_some() {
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

    fn close(told: [u8; 3], wanted: [f32; 3]) {
        for (a, b) in told.into_iter().zip(wanted) {
            assert!((f32::from(a) - b).abs() <= 4.0, "{told:?} {wanted:?}");
        }
    }

    #[test]
    fn zlightmap_adds_the_lamps_and_keeps_the_base_light() {
        let mut plan = json!({
            "lighting":"zlightmap", "ambient":[0.12,0.12,0.12],
            "start":{"at":[0,0,128]}, "exit":{"at":[0,0,-480],"angle":180},
            "rooms":[{"name":"room","min":[-512,0,-512],"max":[512,512,512]}],
            "lights":[{"at":[0,256,0],"radius":1024,"color":[0.5,0.5,0.5]}]
        });
        let light = |distance: f32| 255.0 * 0.5 * (1.0 - distance / 1024.0);
        let (side, middle) = (light(320.0), light(256.0));
        close(readings(&plan), [side, middle, side]);
        plan["lights"][0]["facing"] = json!(true);
        close(readings(&plan), [side * 0.8, middle, side * 0.8]);
        plan["lights"][0]["facing"] = json!(false);
        let lamp = plan["lights"][0].clone();
        plan["lights"].as_array_mut().unwrap().push(lamp);
        close(readings(&plan), [2.0 * side, 2.0 * middle, 2.0 * side]);
        plan["lights"].as_array_mut().unwrap().pop();
        plan["lights"][0]["power"] = json!(2);
        close(readings(&plan), [2.0 * side, 2.0 * middle, 2.0 * side]);
        plan["blocks"] = json!([{"min":[-512,0,96],"max":[512,512,112]}]);
        close(readings(&plan), [2.0 * side, 2.0 * middle, 30.6]);
    }

    #[test]
    fn the_sun_of_zlightmap_needs_a_clear_way_and_turns_with_the_face_if_asked() {
        let mut plan = json!({
            "lighting":"zlightmap", "ambient":[0,0,0],
            "start":{"at":[0,0,128]}, "exit":{"at":[0,0,-480],"angle":180},
            "rooms":[{"name":"yard","min":[-512,0,-512],"max":[512,512,512],"sky":512}],
            "blocks":[{"min":[-512,300,96],"max":[512,320,512]}],
            "sky":{"sun":[0.5,0.5,0.5],"height":90,"light":[1,1,1]}
        });
        close(readings(&plan), [127.5, 127.5, 0.0]);
        plan["sky"]["facing"] = json!(true);
        close(readings(&plan), [95.6, 95.6, 0.0]);
    }

    fn floor(plan: &Value, z: f32) -> u8 {
        let files = map_files(&Plan::from_json(plan).unwrap()).unwrap();
        let map = read_files(&files).unwrap();
        let field = Field::new(&map);
        let heights = field.heights(0.0, z).into_iter();
        let i = heights
            .min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
            .unwrap()
            .1;
        let image = map.lightmap.as_ref().unwrap();
        let triangle = field.triangles[i].index;
        (255.0 * crate::walk::floor_light(&map.mesh, image, triangle, [0.0, 0.0, z])) as u8
    }

    #[test]
    fn a_thin_wall_and_a_closed_door_keep_the_light_out_and_a_ledge_throws_no_shadow() {
        let mut plan = json!({
            "lighting":"zlightmap", "ambient":[0,0,0],
            "start":{"at":[0,0,768]}, "exit":{"at":[0,0,1000]},
            "rooms":[
                {"name":"near","min":[-512,0,16],"max":[512,384,1024]},
                {"name":"far","min":[-512,0,-1024],"max":[512,384,-16]}
            ],
            "lights":[{"at":[0,192,384],"radius":1536,"color":[1,1,1]}]
        });
        for z in [-20.0, -40.0, -60.0] {
            assert_eq!(floor(&plan, z), 1, "{z}");
        }
        plan["doors"] = json!([{"from":"near","to":"far","kind":"usedoorstay"}]);
        for z in [-20.0, -40.0, -60.0] {
            assert_eq!(floor(&plan, z), 1, "{z}");
        }
        let clear = floor(&plan, 660.0);
        plan["blocks"] = json!([{"min":[-256,0,600],"max":[256,24,640]}]);
        assert!(floor(&plan, 660.0).abs_diff(clear) < 4);
        plan["blocks"] = json!([{"min":[-256,0,600],"max":[256,160,640]}]);
        assert!(floor(&plan, 660.0) < 20);
    }

    #[test]
    fn a_closed_door_in_a_deep_doorway_parts_the_light_at_its_leaf() {
        let mut plan = json!({
            "lighting":"zlightmap", "ambient":[0,0,0],
            "start":{"at":[0,0,768]}, "exit":{"at":[0,0,1000]},
            "rooms":[
                {"name":"near","min":[-512,0,64],"max":[512,384,1088]},
                {"name":"far","min":[-512,0,-1088],"max":[512,384,-64]}
            ],
            "doors":[{"from":"near","to":"far","width":256,"height":256}],
            "lights":[{"at":[0,256,576],"radius":1200,"color":[1,1,1]}]
        });
        let light = |z: f32| 255.0 * (1.0 - (576.0 - z).hypot(256.0) / 1200.0);
        for (opens, leaves) in [("up", 1), ("side", 2)] {
            plan["doors"][0]["opens"] = json!(opens);
            plan["doors"][0]["leaves"] = json!(leaves);
            for z in [-4.0, -20.0, -40.0, -60.0, -80.0] {
                assert_eq!(floor(&plan, z), 1, "{z}");
            }
            for z in [12.0, 20.0, 40.0] {
                let (told, wanted) = (f32::from(floor(&plan, z)), light(z));
                assert!((told - wanted).abs() < 5.0, "{z}: {told} {wanted}");
            }
        }
        plan["doors"][0]["set"] = json!({"extra":"none"});
        assert!(floor(&plan, -20.0) > 100);
        let faces = |plan: &Value| crate::geometry(plan).mesh.triangles.len();
        let open = faces(&plan);
        plan["doors"][0]["set"] = json!({});
        assert!(faces(&plan) > open);
        plan["lighting"] = json!("game");
        assert_eq!(faces(&plan), open);
    }

    #[test]
    fn a_small_map_gets_finer_light_than_a_large_one() {
        let made = |wide: i32, most: usize| {
            let plan = json!({
                "lighting":"zlightmap", "ambient":[0,0,0], "lightmap":most,
                "start":{"at":[0,0,128]}, "exit":{"kind":"zone","min":[0,0,400],"max":[64,64,464]},
                "rooms":[{"name":"yard","min":[-wide,0,-wide],"max":[wide,512,wide],"sky":512}],
                "blocks":[
                    {"min":[-48,0,48],"max":[48,96,144]},
                    {"min":[-512,0,-300],"max":[512,384,-292]}
                ],
                "sky":{"sun":[1,1,1],"angle":0,"height":45}
            });
            let plan = Plan::from_json(&plan).unwrap();
            let map = read_files(&map_files(&plan).unwrap()).unwrap();
            let image = map.lightmap.as_ref().unwrap();
            let corners = (0..map.mesh.triangles.len()).map(|i| map.mesh.corners(i));
            let floor = corners
                .filter(|c| c.iter().all(|c| c.at[1] == 0.0))
                .map(|c| {
                    let long = |a: [f32; 2], b: [f32; 2]| (b[0] - a[0]).hypot(b[1] - a[1]);
                    let [a, b] = [0, 1].map(|i| [c[i].at[0], c[i].at[2]]);
                    long(a, b) / long(c[0].light_uv, c[1].light_uv) / image.width as f32
                });
            let units = floor.fold(0.0, f32::max);
            (image.width, units)
        };
        let (side, units) = made(512, 2048);
        assert!(
            side <= 512 && (15.0..17.0).contains(&units),
            "{side} {units}"
        );
        let (side, units) = made(6000, 2048);
        assert!(
            side == 1024 && (32.0..200.0).contains(&units),
            "{side} {units}"
        );
        let (side, units) = made(512, 128);
        assert!(side == 128 && units > 17.0, "{side} {units}");
    }

    #[test]
    fn both_trees_give_the_same_zlightmap() {
        let plan = Plan::from_json(&json!({
            "lighting":"zlightmap",
            "start":{"at":[0,0,128]}, "exit":{"at":[0,0,-480],"angle":180},
            "rooms":[{"name":"yard","min":[-512,0,-512],"max":[512,512,512],"sky":256}],
            "pillars":[
                {"at":[100,0,100],"height":200,"radius":60,"sides":12},
                {"at":[-200,0,-100],"height":300,"radius":90,"sides":9}
            ],
            "stairs":[{"from":[-400,0,300],"to":[-400,160,-100],"width":160}],
            "sky":{"sun":[0.4,0.3,0.2],"angle":33,"height":41},
            "lights":[{"at":[0,200,0],"radius":900,"color":[0.3,0.5,0.7]}]
        }))
        .unwrap();
        let level = crate::build::Level::new(&plan).unwrap();
        let used = crate::build::scene(&plan, &level);
        let slow = Scene::new(used.corners().map(|c| (c, false)), false);
        assert_ne!(used.size(), slow.size());
        let picture = |scene: &Scene| zlightmap(&plan, &level.model, scene, &|_| true).unwrap();
        assert!(picture(&used).image == picture(&slow).image);
    }

    #[test]
    fn zlightmap_gives_the_same_picture_on_every_computer() {
        let plan = json!({
            "lighting":"zlightmap",
            "start":{"at":[0,0,128]}, "exit":{"at":[0,0,-480],"angle":180},
            "rooms":[{"name":"yard","min":[-512,0,-512],"max":[512,512,512],"sky":256}],
            "pillars":[{"at":[100,0,100],"height":200,"radius":60,"sides":7}],
            "ramps":[{"from":[-300,0,0],"to":[-300,120,-300],"width":200}],
            "sky":{"sun":[0.4,0.3,0.2],"angle":33,"height":41},
            "lights":[
                {"at":[0,200,0],"radius":700,"color":[0.3,0.5,0.7]},
                {"at":[300,90,-200],"radius":400,"color":[0.7,0.2,0.1],"facing":true}
            ]
        });
        let made = lit(&plan, false, &|_| true).unwrap();
        for _ in 0..3 {
            assert!(lit(&plan, false, &|_| true).unwrap().image == made.image);
        }
        let texels = made.image.pixels.as_flattened().iter();
        let sum = texels.fold(0xcbf2_9ce4_8422_2325u64, |sum, v| {
            (sum ^ u64::from(*v)).wrapping_mul(0x0100_0000_01b3)
        });
        assert_eq!((made.image.width, sum), (256, 1_521_375_893_799_866_845));
        let mut calls = AtomicUsize::new(0);
        let stop = |_| calls.fetch_add(1, Ordering::Relaxed) < 5;
        assert_eq!(lit(&plan, false, &stop).err().as_deref(), Some(STOPPED));
        assert!(*calls.get_mut() < 200);
    }

    #[test]
    fn a_face_that_glows_lies_in_the_white_corner() {
        let plan = Plan::from_json(&json!({
            "lighting":"zlightmap", "ambient":[0,0,0],
            "start":{"at":[0,0,128]}, "exit":{"at":[0,0,-480],"angle":180},
            "rooms":[{"name":"room","min":[-512,0,-512],"max":[512,512,512],
                "faces":{"ceiling":{"texture":"lightsquare","glows":true}}}]
        }))
        .unwrap();
        let map = read_files(&map_files(&plan).unwrap()).unwrap();
        let image = map.lightmap.as_ref().unwrap();
        let mut glowing = 0;
        for i in 0..map.mesh.triangles.len() {
            let corners = map.mesh.corners(i);
            let top = corners.iter().all(|c| c.at[1] == 512.0);
            for corner in corners {
                let wanted = if top { [255; 4] } else { [1, 1, 1, 255] };
                assert_eq!(image.near(corner.light_uv), wanted, "{:?}", corner.at);
            }
            glowing += usize::from(top);
        }
        assert!(glowing > 0);
    }
}
