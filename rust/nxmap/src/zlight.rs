use crate::crew::{all, each};
use crate::light::Toll;
use crate::map::Vec3;
use crate::trace::Scene;
use crate::vector::{add, dot, scaled, sub};
use std::cmp::Reverse;
use std::sync::atomic::{AtomicU32, Ordering};

pub const CORNER: usize = 16;
const AROUND: f32 = 16.0;
const LAMP_LIFT: f32 = 3.0;
const SUN_LIFT: f32 = 5.0;
const SUN_FACING: f32 = 0.75;
const HOLES: usize = 3;
const REST: usize = 8;
const AWAY: f32 = 200_000.0;
const FILLED: u32 = 0xff00_0000;

pub struct Rules {
    spare: f32,
    soft: usize,
    base_is_floor: bool,
}

pub const MAPS: Rules = Rules {
    spare: 48.0,
    soft: 2,
    base_is_floor: true,
};

#[cfg(test)]
const PROGRAM: Rules = Rules {
    spare: 0.0,
    soft: 4,
    base_is_floor: false,
};

pub struct Face {
    pub at: [Vec3; 3],
    pub uv: [[f32; 2]; 3],
    pub normal: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Everywhere,
    Point,
    Sun(Vec3),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lamp {
    pub kind: Kind,
    pub at: Vec3,
    pub reach: f32,
    pub color: Vec3,
    pub facing: bool,
}

impl Lamp {
    fn reaches(&self, face: &Face) -> bool {
        let off = [0, 1, 2].map(|a| {
            let [x, y, z] = face.at.map(|p| p[a]);
            let (low, high) = (x.min(y).min(z) - AROUND, x.max(y).max(z) + AROUND);
            (low - self.at[a]).max(self.at[a] - high).max(0.0)
        });
        match self.kind {
            Kind::Everywhere => true,
            Kind::Point => dot(off, off) <= self.reach * self.reach,
            Kind::Sun(_) => off.iter().all(|v| *v <= self.reach),
        }
    }

    fn dark(&self, scene: &Scene, spare: f32, at: Vec3, normal: Vec3, last: &mut usize) -> bool {
        let way = sub(self.at, at);
        if spare == 0.0 {
            let from = add(at, scaled(normal, LAMP_LIFT));
            return scene.shut(from, add(from, way), 1.0, last);
        }
        let mut met = |high: f32, near: f32| {
            let to = add(at, scaled(normal, high));
            let off = sub(to, self.at);
            let end = 1.0 - near / dot(off, off).sqrt();
            end > 0.0 && scene.shut(self.at, to, end, last)
        };
        met(SUN_LIFT, 0.0) && (dot(way, normal) < 0.0 || met(SUN_LIFT, spare) || met(spare, 0.0))
    }

    fn part(&self, scene: &Scene, spare: f32, at: Vec3, normal: Vec3, last: &mut usize) -> f32 {
        let way = sub(self.at, at);
        match self.kind {
            Kind::Everywhere => 0.0,
            Kind::Point => {
                let distance = dot(way, way).sqrt();
                if distance > self.reach || distance == 0.0 {
                    return 0.0;
                }
                if self.dark(scene, spare, at, normal, last) {
                    return 0.0;
                }
                let facing = if self.facing {
                    (dot(normal, way) / distance).abs()
                } else {
                    1.0
                };
                (1.0 - distance / self.reach) * facing
            }
            Kind::Sun(front) => {
                if way.iter().any(|v| v.abs() > self.reach) {
                    return 0.0;
                }
                let facing = if self.facing {
                    (-dot(normal, front)).max(0.0) * SUN_FACING
                } else {
                    1.0
                };
                let from = add(at, scaled(normal, SUN_LIFT));
                let to = sub(from, scaled(front, AWAY));
                if facing == 0.0 || scene.shut(from, to, 1.0, last) {
                    return 0.0;
                }
                facing
            }
        }
    }
}

impl Face {
    fn size(&self) -> f32 {
        let [a, b, c] = self.uv;
        ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs() * 0.5
    }

    fn place(&self) -> Option<impl Fn(usize, usize, f64) -> Vec3> {
        let [a, b, c] = self.uv.map(|p| p.map(f64::from));
        let [p, q, r] = self.at.map(|p| p.map(f64::from));
        let (s, t) = ([b[0] - a[0], b[1] - a[1]], [c[0] - a[0], c[1] - a[1]]);
        let whole = s[0] * t[1] - s[1] * t[0];
        (whole != 0.0).then_some(move |x: usize, y: usize, side: f64| {
            let [u, v] = [(x, a[0]), (y, a[1])].map(|(n, from)| (n as f64 + 0.5) / side - from);
            let along = (u * t[1] - v * t[0]) / whole;
            let up = (s[0] * v - s[1] * u) / whole;
            [0, 1, 2].map(|i| (p[i] + (q[i] - p[i]) * along + (r[i] - p[i]) * up) as f32)
        })
    }

    fn strips(&self, side: usize, mut strip: impl FnMut(usize, i32, i32)) {
        let mut p = self.uv.map(|p| p.map(|v| v * side as f32));
        for (a, b) in [(0, 1), (0, 2), (1, 2)] {
            if p[b][1] < p[a][1] {
                p.swap(a, b);
            }
        }
        let step = |a: [f32; 2], b: [f32; 2]| {
            if b[1] == a[1] {
                0.0
            } else {
                (b[0] - a[0]) / (b[1] - a[1])
            }
        };
        let (mut far, far_step) = (p[0][0], step(p[0], p[2]));
        for half in 0..2 {
            let ([mut near, mut y], end) = (p[half], p[half + 1]);
            let near_step = step(p[half], end);
            while y < end[1] {
                let row = y as i32;
                if (0..side as i32).contains(&row) {
                    strip(row as usize, near.min(far) as i32, near.max(far) as i32);
                }
                near += near_step;
                far += far_step;
                y += 1.0;
            }
        }
    }

    fn sampled(&self, side: usize, mut texel: impl FnMut(usize, usize)) {
        self.strips(side, |y, from, to| {
            let trim = i32::from(to - from > 4);
            for x in (from + trim).max(0)..=(to - trim).min(side as i32 - 1) {
                texel(x as usize, y);
            }
        });
    }
}

fn byte(value: f32) -> u32 {
    ((value * (1.0 / 255.0)).min(1.0) * 255.0) as u32
}

fn shaded(
    faces: &[Face],
    lamps: &[Lamp],
    scene: &Scene,
    side: usize,
    rules: &Rules,
    watch: &crate::light::Watch<'_>,
) -> Option<Vec<u32>> {
    let (base, lamps): (Vec<&Lamp>, Vec<&Lamp>) =
        lamps.iter().partition(|l| l.kind == Kind::Everywhere);
    let base = base.iter().fold([0.0; 3], |sum, l| add(sum, l.color));
    let (start, floor) = if rules.base_is_floor {
        ([0.0; 3], base.map(|v| byte(v).max(1)))
    } else {
        (base, [0; 3])
    };
    let mut order: Vec<usize> = (0..faces.len()).collect();
    order.sort_by(|&a, &b| faces[a].size().total_cmp(&faces[b].size()));
    let mut owner = vec![0u32; side * side];
    for &i in &order {
        if faces[i].place().is_some() {
            faces[i].sampled(side, |x, y| owner[y * side + x] = i as u32 + 1);
        }
    }
    let whole = owner.iter().filter(|o| **o != 0).count();
    let toll = Toll::new(whole, watch);
    let texels: Vec<AtomicU32> = owner.into_iter().map(AtomicU32::new).collect();
    order.sort_by_key(|&i| Reverse((faces[i].size() * 1e9) as u64));
    let mut base_key = scene.stamp();
    base_key.add(("zlight", side, rules.spare.to_bits(), floor));
    base_key.point(start);
    if let Some(eye) = crate::light::eye() {
        order.sort_by_cached_key(|&i| {
            let off = sub(faces[i].at[0], eye);
            dot(off, off) as u64
        });
    }
    let work = |n: usize| {
        let (own, face) = (order[n] as u32 + 1, &faces[order[n]]);
        let place = face.place();
        let mut near: Vec<(&Lamp, usize)> = lamps
            .iter()
            .filter(|l| l.reaches(face))
            .map(|l| (*l, usize::MAX))
            .collect();
        let mut key = base_key.clone();
        key.point(face.normal);
        for point in face.at {
            key.point(point);
        }
        for uv in face.uv {
            key.add(uv.map(f32::to_bits));
        }
        for (lamp, _) in &near {
            key.point(lamp.at);
            key.point(lamp.color);
            key.add((
                lamp.reach.to_bits(),
                lamp.facing,
                matches!(lamp.kind, Kind::Sun(_)),
            ));
            if let Kind::Sun(direction) = lamp.kind {
                key.point(direction);
            }
        }
        let mut count = 0;
        face.sampled(side, |x, y| {
            let i = y * side + x;
            if texels[i].load(Ordering::Relaxed) == own {
                key.add(i);
                count += 1;
            }
        });
        let saved = key.get(count);
        let mut painted = Vec::new();
        let mut at_pixel = 0;
        let mut row = (usize::MAX, 0);
        let mut go_on = true;
        face.sampled(side, |x, y| {
            if y != row.0 {
                go_on = go_on && toll.pay(row.1);
                row = (y, 0);
            }
            let texel = &texels[y * side + x];
            let Some(place) = place.as_ref().filter(|_| go_on) else {
                return;
            };
            if texel.load(Ordering::Relaxed) != own {
                return;
            }
            if let Some(saved) = &saved {
                texel.store(u32::from_le_bytes(saved[at_pixel]), Ordering::Relaxed);
                at_pixel += 1;
                row.1 += 1;
                return;
            }
            let at = place(x, y, side as f64);
            let mut sum = start;
            for (lamp, last) in &mut near {
                let part = lamp.part(scene, rules.spare, at, face.normal, last);
                sum = add(sum, scaled(lamp.color, part));
            }
            let [r, g, b] = [0, 1, 2].map(|i| byte(sum[i]).max(floor[i]));
            let rgb = FILLED | (b << 16) | (g << 8) | r;
            painted.push(rgb.to_le_bytes());
            texel.store(rgb, Ordering::Relaxed);
            row.1 += 1;
        });
        if go_on && painted.len() == count && count > 0 {
            key.put(painted);
        }
        (go_on && toll.pay(row.1)).then_some(())
    };
    let done = each(order.len(), work);
    done.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
    let texels = texels.into_iter().map(AtomicU32::into_inner).collect();
    toll.paid().then_some(texels)
}

#[derive(Clone, Copy, PartialEq)]
enum Pass<'a> {
    Holes(&'a [bool]),
    Soft(&'a [bool]),
    Rest,
}

fn passed(from: &[u32], side: usize, pass: Pass<'_>) -> Vec<u32> {
    let inside = 1..side.saturating_sub(2).max(1);
    let mixed = |i: usize| {
        let (mut sum, mut count) = ([0; 3], 0u32);
        for i in [i, i + 1, i - 1, i + side, i - side] {
            let counts = match pass {
                Pass::Holes(mask) | Pass::Soft(mask) => mask[i],
                Pass::Rest => true,
            };
            if counts && from[i] != 0 {
                let [r, g, b, _] = from[i].to_le_bytes().map(u32::from);
                sum = [sum[0] + r, sum[1] + g, sum[2] + b];
                count += 1;
            }
        }
        let part = |v: u32| v.checked_div(count);
        let [r, g, b] = sum.map(part);
        match (r, g, b) {
            (Some(r), Some(g), Some(b)) => FILLED | (b << 16) | (g << 8) | r,
            _ => 0,
        }
    };
    let rows = all(side, 32, |y| {
        let mut row = vec![0; side];
        if inside.contains(&y) {
            for x in inside.clone() {
                let i = y * side + x;
                row[x] = if from[i] != 0 && !matches!(pass, Pass::Soft(_)) {
                    from[i]
                } else {
                    mixed(i)
                };
            }
        }
        row
    });
    rows.concat()
}

pub fn paint(
    faces: &[Face],
    lamps: &[Lamp],
    scene: &Scene,
    side: usize,
    rules: &Rules,
    watch: &crate::light::Watch<'_>,
) -> Option<Vec<[u8; 4]>> {
    let mut texels = shaded(faces, lamps, scene, side, rules, watch)?;
    let mut mask = vec![false; side * side];
    for face in faces {
        face.strips(side, |y, from, to| {
            for x in from.max(0)..=to.min(side as i32 - 1) {
                mask[y * side + x as usize] = true;
            }
        });
    }
    let steps = [
        (Pass::Holes(&mask), HOLES),
        (Pass::Soft(&mask), rules.soft),
        (Pass::Rest, REST),
    ];
    for (pass, times) in steps {
        for _ in 0..times {
            texels = passed(&texels, side, pass);
        }
    }
    for row in texels.chunks_mut(side).take(CORNER) {
        row.iter_mut().take(CORNER).for_each(|t| *t = u32::MAX);
    }
    Some(texels.into_iter().map(u32::to_le_bytes).collect())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::build::{Level, mesh_bytes, scene};
    use crate::light::bulbs;
    use crate::plan::Plan;
    use crate::png::Image;
    use crate::vector::cross;
    use std::fs;
    use std::path::{Path, PathBuf};

    fn folders() -> Vec<PathBuf> {
        let list = std::env::var_os("ZLIGHT").unwrap();
        std::env::split_paths(&list).collect()
    }

    fn numbers(data: &[u8]) -> Vec<f32> {
        let all = data.as_chunks().0.iter();
        all.map(|b| f32::from_le_bytes(*b)).collect()
    }

    fn count(data: &[u8]) -> usize {
        u32::from_le_bytes(data[..4].try_into().unwrap()) as usize
    }

    fn faces(data: &[u8]) -> Vec<Face> {
        let (triangles, rest) = data[80..].split_at(count(data) * 12);
        let vertices: Vec<Vec<f32>> = rest
            .as_chunks::<32>()
            .0
            .iter()
            .map(|v| numbers(v))
            .collect();
        let face = |t: &[u8]| {
            let t = [0, 4, 8].map(|i| &vertices[count(&t[i..])]);
            let at = t.map(|v| [v[0], v[1], v[2]]);
            let way = cross(sub(at[1], at[0]), sub(at[2], at[0]));
            let long = dot(way, way).sqrt();
            Face {
                at,
                uv: t.map(|v| [v[5], v[6]]),
                normal: scaled(way, 1.0 / if long > 0.0 { long } else { 1.0 }),
            }
        };
        let all = triangles
            .as_chunks::<12>()
            .0
            .iter()
            .map(|t| t.as_slice())
            .map(face);
        all.filter(|f| f.uv[0] != f.uv[1]).collect()
    }

    fn lamps(data: &[u8], strong: bool) -> Vec<Lamp> {
        let lamp = |r: &[u8]| {
            let n = numbers(r);
            let of = |i: usize| [n[i], n[i + 1], n[i + 2]];
            let kind = match count(&r[40..]) {
                0 => Kind::Point,
                1 => Kind::Sun(of(3)),
                9999 => Kind::Everywhere,
                _ => return None,
            };
            Some(Lamp {
                kind,
                at: of(0),
                reach: n[9],
                color: scaled(of(6), if strong { n[18] } else { 1.0 }),
                facing: r[44] == 0,
            })
        };
        data[4..]
            .as_chunks::<76>()
            .0
            .iter()
            .map(|r| r.as_slice())
            .filter_map(lamp)
            .collect()
    }

    fn record(lamp: &Lamp) -> Vec<u8> {
        let (kind, front) = match lamp.kind {
            Kind::Point => (0u32, [0.0; 3]),
            Kind::Sun(front) => (1, front),
            Kind::Everywhere => (9999, [0.0; 3]),
        };
        let mut out = Vec::new();
        for v in lamp.at.iter().chain(&front).chain(&lamp.color) {
            out.extend(v.to_le_bytes());
        }
        out.extend(lamp.reach.to_le_bytes());
        out.extend(kind.to_le_bytes());
        out.extend([u8::from(!lamp.facing), 0, 0, 0]);
        out.resize(72, 0);
        out.extend(1f32.to_le_bytes());
        out
    }

    #[test]
    #[ignore = "ZLIGHT names folders with a plan.json, the files for zlightmap are written there"]
    fn files_for_zlightmap() {
        for dir in folders() {
            let text = fs::read(dir.join("plan.json")).unwrap();
            let plan = Plan::from_json(&serde_json::from_slice(&text).unwrap()).unwrap();
            let level = Level::new(&plan).unwrap();
            let scene = scene(&plan, &level);
            let baked = crate::light::bake(&plan, &level.shape, &level.model, &scene, 0, &|_| true);
            let baked = baked.unwrap();
            let (mesh, _) = crate::build::level_mesh(&level.shape, &level.model, Some(&baked));
            let lamps = bulbs(&plan);
            let mut lights = (lamps.len() as u32).to_le_bytes().to_vec();
            lights.extend(lamps.iter().flat_map(record));
            let corners: Vec<[Vec3; 3]> = scene.corners().collect();
            let mut casters = (corners.len() as u32).to_le_bytes().to_vec();
            casters.resize(28, 0);
            let all = corners.as_flattened().as_flattened();
            casters.extend(all.iter().flat_map(|v| v.to_le_bytes()));
            for (name, data) in [
                ("map.mdx4", mesh_bytes(&mesh)),
                ("lmap_lights.xca", lights),
                ("lmap_colmesh.xcm", casters),
                ("ours.png", baked.image.encode()),
            ] {
                fs::write(dir.join(name), data).unwrap();
            }
        }
    }

    #[test]
    #[ignore = "ZLIGHT names folders with the files of zlightmap and its lmap.png"]
    fn beside_zlightmap() {
        beside(PROGRAM, "lmap.png");
    }

    #[test]
    #[ignore = "ZLIGHT names folders with the files of zlightmap and the lmap_big.png of the game"]
    fn beside_the_game() {
        beside(MAPS, "lmap_big.png");
    }

    fn beside(rules: Rules, picture: &str) {
        println!("name\tside\tcovered\tsame\twithin 2\twithin 8\tlargest\this mean\tour mean");
        for dir in folders() {
            let read = |name: &str| fs::read(dir.join(name)).unwrap();
            let faces = faces(&read("map.mdx4"));
            let corners = numbers(&read("lmap_colmesh.xcm")[28..]);
            let corners = corners.as_chunks::<9>().0.iter();
            let corners = corners
                .map(|&[a, b, c, d, e, f, g, h, i]| ([[a, b, c], [d, e, f], [g, h, i]], false));
            let scene = Scene::new(corners, false);
            let his = Image::decode(&read(picture)).unwrap();
            let side = his.width;
            let since = std::time::Instant::now();
            let ours = paint(
                &faces,
                &lamps(&read("lmap_lights.xca"), rules.base_is_floor),
                &scene,
                side,
                &rules,
                &|_| true,
            );
            let (ours, took) = (ours.unwrap(), since.elapsed());
            let mut covered = vec![false; side * side];
            for face in &faces {
                face.strips(side, |y, from, to| {
                    for x in from.max(0)..=to.min(side as i32 - 1) {
                        covered[y * side + x as usize] = true;
                    }
                });
            }
            let mut off = [0usize; 256];
            let mut means = [0u64; 2];
            for i in (0..side * side).filter(|i| covered[*i]) {
                let (a, b) = (his.pixels[i], ours[i]);
                let most = (0..3).map(|c| a[c].abs_diff(b[c])).max().unwrap();
                off[usize::from(most)] += 1;
                for (mean, texel) in means.iter_mut().zip([a, b]) {
                    *mean += texel[..3].iter().map(|v| u64::from(*v)).sum::<u64>();
                }
            }
            let all: usize = off.iter().sum();
            let within = |n: usize| off[..=n].iter().sum::<usize>() as f64 / all as f64;
            let largest = off.iter().rposition(|n| *n > 0).unwrap();
            let [his, our] = means.map(|m| m as f64 / all as f64 / 3.0);
            let name = dir.file_name().unwrap_or(Path::new("?").as_os_str());
            println!(
                "{}\t{side}\t{all}\t{:.5}\t{:.5}\t{:.5}\t{largest}\t{his:.3}\t{our:.3}",
                name.to_string_lossy(),
                within(0),
                within(2),
                within(8)
            );
            eprintln!("{took:.2?}");
            let image = Image {
                width: side,
                height: side,
                pixels: ours,
            };
            fs::write(dir.join("ours.png"), image.encode()).unwrap();
        }
    }
}
