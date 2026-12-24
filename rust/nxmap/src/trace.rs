use crate::map::Vec3;
use crate::vector::{cross, dot, sub};

const LEAF: usize = 4;
const NEAR: f32 = 0.25;

struct Node {
    min: Vec3,
    max: Vec3,
    first: u32,
    count: u32,
}

struct Triangle {
    corner: Vec3,
    first: Vec3,
    second: Vec3,
    sky: bool,
}

pub struct Hit {
    pub part: f32,
    pub normal: Vec3,
    pub sky: bool,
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

impl Scene {
    pub fn new(corners: impl Iterator<Item = ([Vec3; 3], bool)>) -> Self {
        let triangles: Vec<Triangle> = corners
            .map(|([a, b, c], sky)| Triangle {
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
            out.grow(0, 0, out.triangles.len());
        }
        out
    }

    fn grow(&mut self, node: usize, from: usize, to: usize) {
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
        let half = (to - from) / 2;
        self.triangles[from..to]
            .select_nth_unstable_by(half, |a, b| middle(a).total_cmp(&middle(b)));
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
        self.grow(left, from, from + half);
        self.grow(left + 1, from + half, to);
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
                part,
                normal: normal.map(|v| v / size * flip),
                sky: t.sky,
            }
        })
    }

    pub fn blocked(&self, from: Vec3, to: Vec3, last: &mut usize) -> bool {
        let way = sub(to, from);
        let long = dot(way, way).sqrt().max(1e-6);
        let end = 1.0 - (NEAR / long).min(0.5);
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
