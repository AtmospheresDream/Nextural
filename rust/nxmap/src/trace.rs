use crate::map::Vec3;
#[cfg(test)]
use crate::vector::add;
use crate::vector::{cross, dot, sub};

const LEAF: usize = 4;
const NEAR: f32 = 0.25;
const BINS: usize = 12;
const DEEP: usize = 40;

struct Node {
    min: Vec3,
    max: Vec3,
    first: u32,
    count: u32,
}

struct Triangle {
    source: usize,
    corner: Vec3,
    first: Vec3,
    second: Vec3,
    sky: bool,
    tint: Vec3,
}

pub struct Hit {
    pub source: usize,
    pub part: f32,
    pub normal: Vec3,
    pub sky: bool,
    pub tint: Vec3,
}

pub struct Scene {
    nodes: Vec<Node>,
    triangles: Vec<Triangle>,
}

fn bounds(triangles: &[Triangle]) -> (Vec3, Vec3) {
    let mut out = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for t in triangles {
        for a in 0..3 {
            for v in [0.0, t.first[a], t.second[a]] {
                out.0[a] = out.0[a].min(t.corner[a] + v);
                out.1[a] = out.1[a].max(t.corner[a] + v);
            }
        }
    }
    out
}

type Bin = (usize, Vec3, Vec3);

fn joined(a: Bin, b: Bin) -> Bin {
    (
        a.0 + b.0,
        [0, 1, 2].map(|i| a.1[i].min(b.1[i])),
        [0, 1, 2].map(|i| a.2[i].max(b.2[i])),
    )
}

fn weight((count, min, max): Bin) -> f32 {
    if count == 0 {
        return 0.0;
    }
    let [x, y, z] = sub(max, min);
    (x * y + y * z + z * x) * count as f32
}

impl Scene {
    pub fn nearby(&self, point: Vec3, radius: f32, mut visit: impl FnMut(usize) -> bool) {
        let mut stack = [0u32; 64];
        let mut top = usize::from(!self.nodes.is_empty());
        while top > 0 {
            top -= 1;
            let node = &self.nodes[stack[top] as usize];
            let d = [0, 1, 2].map(|i| {
                (node.min[i] - point[i])
                    .max(point[i] - node.max[i])
                    .max(0.0)
            });
            if dot(d, d) >= radius * radius {
                continue;
            }
            if node.count == 0 {
                stack[top] = node.first;
                stack[top + 1] = node.first + 1;
                top += 2;
            } else {
                for i in node.first..node.first + node.count {
                    if !visit(self.triangles[i as usize].source) {
                        return;
                    }
                }
            }
        }
    }
    #[cfg(test)]
    pub fn new(corners: impl Iterator<Item = ([Vec3; 3], bool)>, quick: bool) -> Self {
        Self::coloured(corners.map(|(tri, sky)| (tri, sky, [1.0; 3])), quick)
    }

    pub fn coloured(corners: impl Iterator<Item = ([Vec3; 3], bool, Vec3)>, quick: bool) -> Self {
        let triangles: Vec<Triangle> = corners
            .enumerate()
            .map(|(source, ([a, b, c], sky, tint))| Triangle {
                source,
                tint,
                corner: a,
                first: sub(b, a),
                second: sub(c, a),
                sky,
            })
            .collect();
        let mut out = Self {
            nodes: Vec::new(),
            triangles,
        };
        if !out.triangles.is_empty() {
            out.nodes.push(Node {
                min: [0.0; 3],
                max: [0.0; 3],
                first: 0,
                count: 0,
            });
            out.grow(0, 0, out.triangles.len(), if quick { 0 } else { DEEP });
        }
        out
    }

    pub fn stamp(&self) -> crate::light_cache::Stamp {
        let mut stamp = crate::light_cache::Stamp::default();
        stamp.add(self.triangles.len());
        for t in &self.triangles {
            stamp.point(t.corner);
            stamp.point(t.first);
            stamp.point(t.second);
            stamp.add(t.sky);
        }
        stamp
    }

    fn part(&mut self, from: usize, to: usize) -> Option<usize> {
        let list = &mut self.triangles[from..to];
        let middle = |t: &Triangle, a: usize| t.corner[a] + (t.first[a] + t.second[a]) / 3.0;
        let mut best: Option<(f32, usize, f32, f32, usize)> = None;
        for axis in 0..3 {
            let (low, high) = list
                .iter()
                .map(|t| middle(t, axis))
                .fold((f32::INFINITY, f32::NEG_INFINITY), |(l, h), m| {
                    (l.min(m), h.max(m))
                });
            if high - low < 0.01 {
                continue;
            }
            let scale = BINS as f32 / (high - low);
            let mut bins = [(0usize, [f32::INFINITY; 3], [f32::NEG_INFINITY; 3]); BINS];
            for t in list.iter() {
                let bin = &mut bins[(((middle(t, axis) - low) * scale) as usize).min(BINS - 1)];
                let (min, max) = bounds(std::slice::from_ref(t));
                *bin = joined(*bin, (1, min, max));
            }
            let empty = (0, [f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
            let mut costs = [0.0f32; BINS];
            let mut side = empty;
            for i in (1..BINS).rev() {
                side = joined(side, bins[i]);
                costs[i] = weight(side);
            }
            side = empty;
            for i in 1..BINS {
                side = joined(side, bins[i - 1]);
                let cost = costs[i] + weight(side);
                if best.is_none_or(|b| cost < b.0) {
                    best = Some((cost, axis, low, scale, i));
                }
            }
        }
        let (_, axis, low, scale, cut) = best?;
        let mut count = 0;
        for i in 0..list.len() {
            if (((middle(&list[i], axis) - low) * scale) as usize).min(BINS - 1) < cut {
                list.swap(i, count);
                count += 1;
            }
        }
        (count > 0 && count < list.len()).then_some(count)
    }

    fn grow(&mut self, node: usize, from: usize, to: usize, depth: usize) {
        let (min, max) = bounds(&self.triangles[from..to]);
        let size = sub(max, min);
        let axis = (0..3)
            .max_by(|&a, &b| size[a].total_cmp(&size[b]))
            .unwrap_or(0);
        let leaf = to - from <= LEAF || size[axis] < 0.01;
        (self.nodes[node].min, self.nodes[node].max) = (min, max);
        if leaf {
            self.nodes[node].first = from as u32;
            self.nodes[node].count = (to - from) as u32;
            return;
        }
        let middle = |t: &Triangle| t.corner[axis] * 3.0 + t.first[axis] + t.second[axis];
        let cut = if depth < DEEP {
            self.part(from, to)
        } else {
            None
        };
        let half = cut.unwrap_or_else(|| {
            let half = (to - from) / 2;
            self.triangles[from..to]
                .select_nth_unstable_by(half, |a, b| middle(a).total_cmp(&middle(b)));
            half
        });
        let left = self.nodes.len();
        for _ in 0..2 {
            self.nodes.push(Node {
                min,
                max,
                first: 0,
                count: 0,
            });
        }
        self.nodes[node].first = left as u32;
        self.grow(left, from, from + half, depth + 1);
        self.grow(left + 1, from + half, to, depth + 1);
    }

    fn walk(&self, from: Vec3, to: Vec3, mut far: f32, mut visit: impl FnMut(usize, f32) -> f32) {
        if self.nodes.is_empty() {
            return;
        }
        let way = sub(to, from);
        let turn = way.map(|v| 1.0 / if v.abs() < 1e-12 { 1e-12 } else { v });
        let mut stack = [0u32; 64];
        let mut top = 1;
        while top > 0 {
            top -= 1;
            let node = &self.nodes[stack[top] as usize];
            let (mut enter, mut leave) = (0.0f32, far);
            for a in 0..3 {
                let (x, y) = (
                    (node.min[a] - 0.01 - from[a]) * turn[a],
                    (node.max[a] + 0.01 - from[a]) * turn[a],
                );
                enter = enter.max(x.min(y));
                leave = leave.min(x.max(y));
            }
            if enter > leave {
                continue;
            }
            if node.count == 0 {
                stack[top] = node.first;
                stack[top + 1] = node.first + 1;
                top += 2;
                continue;
            }
            for i in node.first..node.first + node.count {
                if let Some(part) = self.cut(i as usize, from, way)
                    && part < far
                {
                    far = visit(i as usize, part);
                    if far <= 0.0 {
                        return;
                    }
                }
            }
        }
    }

    fn cut(&self, i: usize, from: Vec3, way: Vec3) -> Option<f32> {
        let t = &self.triangles[i];
        let p = cross(way, t.second);
        let scale = dot(t.first, p);
        if scale.abs() < 1e-6 {
            return None;
        }
        let off = sub(from, t.corner);
        let u = dot(off, p) / scale;
        if !(-1e-5..=1.000_01).contains(&u) {
            return None;
        }
        let q = cross(off, t.first);
        let v = dot(way, q) / scale;
        if v < -1e-5 || u + v > 1.000_01 {
            return None;
        }
        let part = dot(t.second, q) / scale;
        (part > 0.0).then_some(part)
    }

    pub fn hit(&self, from: Vec3, to: Vec3) -> Option<Hit> {
        let mut best = None;
        self.walk(from, to, 1.0, |i, part| {
            best = Some((i, part));
            part
        });
        best.map(|(i, part)| {
            let t = &self.triangles[i];
            let normal = cross(t.first, t.second);
            let size = dot(normal, normal).sqrt().max(1e-12);
            let flip = if dot(normal, sub(to, from)) > 0.0 {
                -1.0
            } else {
                1.0
            };
            Hit {
                source: t.source,
                part,
                normal: normal.map(|v| v / size * flip),
                sky: t.sky,
                tint: t.tint,
            }
        })
    }

    pub fn blocked(&self, from: Vec3, to: Vec3, last: &mut usize) -> bool {
        let way = sub(to, from);
        let long = dot(way, way).sqrt().max(1e-6);
        self.shut(from, to, 1.0 - (NEAR / long).min(0.5), last)
    }

    pub fn shut(&self, from: Vec3, to: Vec3, end: f32, last: &mut usize) -> bool {
        let way = sub(to, from);
        if *last < self.triangles.len() && self.cut(*last, from, way).is_some_and(|p| p < end) {
            return true;
        }
        let mut found = false;
        self.walk(from, to, end, |i, _| {
            found = true;
            *last = i;
            0.0
        });
        found
    }
}

#[cfg(test)]
impl Scene {
    pub fn corners(&self) -> impl Iterator<Item = [Vec3; 3]> {
        let of = |t: &Triangle| [[0.0; 3], t.first, t.second].map(|v| add(t.corner, v));
        self.triangles.iter().map(of)
    }

    pub fn size(&self) -> usize {
        self.nodes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_trees_see_the_same() {
        let mut state = 7u32;
        let mut next = |span: f32| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) as f32 / 16_777_216.0 * span
        };
        let mut corners = Vec::new();
        for i in 0..2000 {
            let at = [next(4096.0), next(512.0), next(4096.0)];
            let mut near = || [0, 1, 2].map(|a| at[a] + next(200.0));
            corners.push(([near(), near(), at], i % 5 == 0));
        }
        corners.extend(vec![([[9.0; 3]; 3], false); 40]);
        let plain = Scene::new(corners.iter().copied(), false);
        let quick = Scene::new(corners.iter().copied(), true);
        let mut hits = 0;
        for _ in 0..4000 {
            let from = [next(4096.0), next(512.0), next(4096.0)];
            let to = [next(4096.0), next(512.0), next(4096.0)];
            let seen = [&plain, &quick].map(|s| s.hit(from, to).map(|h| (h.part, h.sky)));
            assert_eq!(seen[0], seen[1]);
            hits += usize::from(seen[0].is_some());
        }
        assert!(hits > 400 && hits < 3600, "{hits}");
    }
}
