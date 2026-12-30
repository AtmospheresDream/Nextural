use std::collections::HashMap;

pub type P = [f64; 3];

pub const TOUCH: f64 = 0.01;
const WIDE: f64 = 100_000.0;
const PARALLEL: f64 = 1e-12;

pub fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: P, b: P) -> P {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub fn plus(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn less(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn times(a: P, by: f64) -> P {
    a.map(|v| v * by)
}

pub fn long(a: P) -> f64 {
    dot(a, a).sqrt()
}

pub fn unit(a: P) -> P {
    times(a, 1.0 / long(a).max(1e-300))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plane {
    pub normal: P,
    pub at: f64,
}

impl Plane {
    pub fn through(normal: P, point: P) -> Self {
        let normal = unit(normal);
        Self {
            normal,
            at: dot(normal, point),
        }
    }

    pub fn height(&self, point: P) -> f64 {
        dot(self.normal, point) - self.at
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Brush {
    pub planes: Vec<Plane>,
    pub faces: Vec<Vec<P>>,
    pub min: P,
    pub max: P,
}

pub fn area(poly: &[P]) -> f64 {
    let sum = (2..poly.len()).fold([0.0; 3], |sum, i| {
        plus(
            sum,
            cross(less(poly[i - 1], poly[0]), less(poly[i], poly[0])),
        )
    });
    long(sum) / 2.0
}

fn sliver(poly: &[P]) -> bool {
    let edge = |i: usize| long(less(poly[(i + 1) % poly.len()], poly[i]));
    poly.len() < 3 || area(poly) < (0..poly.len()).map(edge).fold(0.0, f64::max) * TOUCH * 2.0
}

pub fn split(poly: &[P], plane: &Plane) -> (Vec<P>, Vec<P>) {
    let heights: Vec<f64> = poly.iter().map(|&p| plane.height(p)).collect();
    if heights.iter().all(|&h| h <= TOUCH) {
        return (poly.to_vec(), Vec::new());
    }
    if heights.iter().all(|&h| h >= -TOUCH) {
        return (Vec::new(), poly.to_vec());
    }
    let (mut inside, mut outside) = (Vec::new(), Vec::new());
    for i in 0..poly.len() {
        let next = (i + 1) % poly.len();
        let (a, b) = (heights[i], heights[next]);
        if a <= TOUCH {
            inside.push(poly[i]);
        }
        if a >= -TOUCH {
            outside.push(poly[i]);
        }
        if (a > TOUCH && b < -TOUCH) || (a < -TOUCH && b > TOUCH) {
            let mut cut = plus(poly[i], times(less(poly[next], poly[i]), a / (a - b)));
            for axis in 0..3 {
                if poly[i][axis] == poly[next][axis] {
                    cut[axis] = poly[i][axis];
                }
            }
            inside.push(cut);
            outside.push(cut);
        }
    }
    for part in [&mut inside, &mut outside] {
        if sliver(part) {
            part.clear();
        }
    }
    (inside, outside)
}

fn facets(points: &[P]) -> Vec<(Plane, f64)> {
    let mut planes: Vec<(Plane, f64)> = Vec::new();
    for (i, &a) in points.iter().enumerate() {
        for (j, &b) in points.iter().enumerate().skip(i + 1) {
            for &c in &points[j + 1..] {
                let normal = cross(less(b, a), less(c, a));
                if long(normal) < 0.05 {
                    continue;
                }
                let plane = Plane::through(normal, a);
                let most = points.iter().map(|&p| plane.height(p));
                let (low, high) = most.fold((0.0f64, 0.0f64), |(l, h), v| (l.min(v), h.max(v)));
                if high < TOUCH && low < -TOUCH {
                    planes.push((plane, long(normal)));
                } else if low > -TOUCH && high > TOUCH {
                    let turned = Plane {
                        normal: times(plane.normal, -1.0),
                        at: -plane.at,
                    };
                    planes.push((turned, long(normal)));
                }
            }
        }
    }
    planes
}

impl Brush {
    pub fn new(planes: &[Plane]) -> Option<Self> {
        let mut out = Self {
            planes: Vec::new(),
            faces: Vec::new(),
            min: [f64::INFINITY; 3],
            max: [f64::NEG_INFINITY; 3],
        };
        for (i, plane) in planes.iter().enumerate() {
            let double = |p: &Plane| {
                (p.at - plane.at).abs() < TOUCH && long(less(p.normal, plane.normal)) < 1e-6
            };
            if planes[..i].iter().any(double) {
                continue;
            }
            let flat = (0..3)
                .min_by(|&a, &b| plane.normal[a].abs().total_cmp(&plane.normal[b].abs()))
                .unwrap_or(0);
            let mut aside = [0.0; 3];
            aside[flat] = 1.0;
            let u = unit(cross(plane.normal, aside));
            let v = cross(plane.normal, u);
            let middle = times(plane.normal, plane.at);
            let mut face: Vec<P> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                .iter()
                .map(|(s, t)| plus(middle, plus(times(u, s * WIDE), times(v, t * WIDE))))
                .collect();
            for (j, other) in planes.iter().enumerate() {
                if i != j && !double(other) && !face.is_empty() {
                    face = split(&face, other).0;
                }
            }
            if face.is_empty() {
                continue;
            }
            for p in &face {
                for (axis, v) in p.iter().enumerate() {
                    out.min[axis] = out.min[axis].min(*v);
                    out.max[axis] = out.max[axis].max(*v);
                }
            }
            out.planes.push(*plane);
            out.faces.push(face);
        }
        let closed = (0..3).all(|a| out.min[a] > -WIDE / 2.0 && out.max[a] < WIDE / 2.0);
        (out.faces.len() >= 4 && closed).then_some(out)
    }

    pub fn cuboid(min: P, max: P) -> Option<Self> {
        let planes: Vec<Plane> = (0..3)
            .flat_map(|axis| {
                let mut normal = [0.0; 3];
                normal[axis] = 1.0;
                let far = Plane {
                    normal,
                    at: max[axis],
                };
                normal[axis] = -1.0;
                let near = Plane {
                    normal,
                    at: -min[axis],
                };
                [far, near]
            })
            .collect();
        Self::new(&planes)
    }

    pub fn hull(points: &[P]) -> Option<Self> {
        let found = facets(points);
        let planes: Vec<Plane> = found.iter().map(|f| f.0).collect();
        let whole = Self::new(&planes);
        if whole.as_ref().is_some_and(Self::shut) {
            return whole;
        }
        let mut sides: Vec<(u64, f64, Plane)> = Vec::new();
        for (plane, wide) in found {
            let on = |set, (n, &p)| set | u64::from(plane.height(p).abs() < TOUCH) << (n % 64);
            let set = points.iter().enumerate().fold(0, on);
            match sides.iter_mut().find(|s| s.0 == set) {
                Some(old) if old.1 < wide => *old = (set, wide, plane),
                Some(_) => {}
                None => sides.push((set, wide, plane)),
            }
        }
        let once = Self::new(&sides.iter().map(|s| s.2).collect::<Vec<_>>());
        if once.as_ref().is_some_and(Self::shut) {
            once
        } else {
            whole
        }
    }

    pub fn even(points: &[P]) -> Option<Self> {
        let mut found: Vec<(Plane, Vec<bool>, f64)> = Vec::new();
        for (plane, _) in facets(points) {
            let heights: Vec<f64> = points.iter().map(|&p| plane.height(p).abs()).collect();
            let on: Vec<bool> = heights.iter().map(|h| *h < TOUCH).collect();
            let off = heights.iter().filter(|h| **h < TOUCH).sum::<f64>();
            let within = |a: &[bool], b: &[bool]| a.iter().zip(b).all(|(a, b)| !a || *b);
            let facing = |other: &Plane| dot(other.normal, plane.normal) > 0.0;
            let better = |(old, known, best): &(Plane, Vec<bool>, f64)| {
                facing(old) && within(&on, known) && (*known != on || *best <= off)
            };
            if !found.iter().any(better) {
                found.retain(|(old, known, _)| !facing(old) || !within(known, &on));
                found.push((plane, on, off));
            }
        }
        let planes: Vec<Plane> = found.into_iter().map(|(plane, ..)| plane).collect();
        Self::new(&planes)
    }

    fn shut(&self) -> bool {
        let (mut sum, mut all) = ([0.0; 3], 0.0);
        for (plane, face) in self.planes.iter().zip(&self.faces) {
            sum = plus(sum, times(plane.normal, area(face)));
            all += area(face);
        }
        long(sum) < all * 1e-3
    }

    pub fn tube(ring: &[P], way: P) -> Option<Self> {
        let mut single: Vec<P> = Vec::new();
        for &p in ring {
            if single.iter().all(|&q| long(less(p, q)) > TOUCH) {
                single.push(p);
            }
        }
        let count = single.len() as f64;
        let sum = single.iter().fold([0.0; 3], |sum, &p| plus(sum, p));
        let middle = plus(times(sum, 1.0 / count), times(way, 0.5));
        let ends = (1..single.len().saturating_sub(1))
            .map(|i| cross(less(single[i], single[0]), less(single[i + 1], single[0])))
            .max_by(|a, b| long(*a).total_cmp(&long(*b)))?;
        let mut planes = vec![
            Plane::through(ends, single[0]),
            Plane::through(ends, plus(single[0], way)),
        ];
        for (i, &a) in single.iter().enumerate() {
            let edge = less(single[(i + 1) % single.len()], a);
            planes.push(Plane::through(cross(edge, way), a));
        }
        for plane in &mut planes {
            if plane.height(middle) > 0.0 {
                *plane = Plane {
                    normal: times(plane.normal, -1.0),
                    at: -plane.at,
                };
            }
        }
        Self::new(&planes)
    }

    pub fn holds(&self, point: P, slack: f64) -> bool {
        self.planes.iter().all(|p| p.height(point) <= slack)
    }

    pub fn meets(&self, min: P, max: P) -> bool {
        (0..3).all(|a| self.min[a] <= max[a] + TOUCH && self.max[a] >= min[a] - TOUCH)
    }

    pub fn carve(&self, poly: Vec<P>, push: P, slack: f64) -> (Vec<P>, Vec<Vec<P>>) {
        let mut inside = poly.clone();
        let mut rest = Vec::new();
        for plane in &self.planes {
            let aside = cross(plane.normal, push);
            if dot(aside, aside) < PARALLEL {
                let height = plane.height(inside[0]);
                let leaves = dot(plane.normal, push) > 0.0;
                if height > TOUCH + slack || (slack == 0.0 && leaves && height > -TOUCH) {
                    return (Vec::new(), vec![poly]);
                }
                continue;
            }
            let (within, beyond) = split(&inside, plane);
            if within.is_empty() {
                return (Vec::new(), vec![poly]);
            }
            if !beyond.is_empty() {
                rest.push(beyond);
            }
            inside = within;
        }
        (inside, rest)
    }

    pub fn moved(&self, change: impl Fn(P) -> P) -> Option<Self> {
        let points: Vec<P> = self.faces.iter().flatten().map(|&p| change(p)).collect();
        let mut single: Vec<P> = Vec::new();
        for p in points {
            if single.iter().all(|&q| long(less(p, q)) > TOUCH) {
                single.push(p);
            }
        }
        Self::hull(&single)
    }
}

pub fn turning(corners: &[[f64; 2]]) -> f64 {
    let sum: f64 = (0..corners.len())
        .map(|i| {
            let (a, b) = (corners[i], corners[(i + 1) % corners.len()]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    sum.signum()
}

fn side(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn crossing(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
    let over = |p: f64, q: f64| (p >= 0.0) != (q >= 0.0) || p == 0.0 || q == 0.0;
    let apart = |axis: usize| {
        a[axis].max(b[axis]) < c[axis].min(d[axis]) || c[axis].max(d[axis]) < a[axis].min(b[axis])
    };
    !apart(0)
        && !apart(1)
        && over(side(a, b, c), side(a, b, d))
        && over(side(c, d, a), side(c, d, b))
}

pub fn convex_parts(corners: &[[f64; 2]]) -> Option<Vec<Vec<[f64; 2]>>> {
    let n = corners.len();
    let turn = turning(corners);
    for i in 0..n {
        let next = (i + 1) % n;
        let side = [0, 1].map(|a| corners[i][a] - corners[next][a]);
        let long = (side[0] * side[0] + side[1] * side[1]).sqrt();
        if long < 1.0 {
            return None;
        }
        for j in i + 2..n {
            if (j + 1) % n != i
                && crossing(corners[i], corners[next], corners[j], corners[(j + 1) % n])
            {
                return None;
            }
        }
    }
    let mut left: Vec<[f64; 2]> = corners.to_vec();
    if turn < 0.0 {
        left.reverse();
    }
    let mut parts: Vec<Vec<[f64; 2]>> = Vec::new();
    while left.len() > 3 {
        let count = left.len();
        let ear = (0..count).find(|&i| {
            let (a, b, c) = (
                left[(i + count - 1) % count],
                left[i],
                left[(i + 1) % count],
            );
            let free = |p: &[f64; 2]| {
                *p == a
                    || *p == b
                    || *p == c
                    || side(a, b, *p) < 0.0
                    || side(b, c, *p) < 0.0
                    || side(c, a, *p) < 0.0
            };
            side(a, b, c) > 0.0 && left.iter().all(free)
        });
        let Some(i) = ear else {
            left.retain({
                let all = left.clone();
                let mut at = 0;
                move |p| {
                    let (a, c) = (all[(at + count - 1) % count], all[(at + 1) % count]);
                    at += 1;
                    side(a, *p, c) != 0.0
                }
            });
            if left.len() == count {
                return None;
            }
            continue;
        };
        parts.push(vec![
            left[(i + count - 1) % count],
            left[i],
            left[(i + 1) % count],
        ]);
        left.remove(i);
    }
    if left.len() == 3 {
        parts.push(left);
    }
    'again: loop {
        for i in 0..parts.len() {
            for j in i + 1..parts.len() {
                if let Some(whole) = joined_flat(&parts[i], &parts[j]) {
                    parts[i] = whole;
                    parts.remove(j);
                    continue 'again;
                }
            }
        }
        return Some(parts);
    }
}

fn joined_flat(a: &[[f64; 2]], b: &[[f64; 2]]) -> Option<Vec<[f64; 2]>> {
    for i in 0..a.len() {
        let (from, to) = (a[i], a[(i + 1) % a.len()]);
        let Some(j) = (0..b.len()).find(|&j| b[j] == to && b[(j + 1) % b.len()] == from) else {
            continue;
        };
        let mut out: Vec<[f64; 2]> = (1..=a.len()).map(|k| a[(i + k) % a.len()]).collect();
        out.extend((2..b.len()).map(|k| b[(j + k) % b.len()]));
        let n = out.len();
        let round = (0..n).all(|k| side(out[k], out[(k + 1) % n], out[(k + 2) % n]) >= 0.0);
        return round.then_some(out);
    }
    None
}

#[derive(Default)]
pub struct Points {
    pub list: Vec<P>,
    grid: HashMap<[i64; 3], Vec<usize>>,
}

const WELD: f64 = 0.03;

impl Points {
    fn cell(p: P) -> [i64; 3] {
        p.map(|v| (v * 4.0).floor() as i64)
    }

    pub fn id(&mut self, p: P) -> usize {
        let near = p.map(|v| {
            [
                ((v - WELD) * 4.0).floor() as i64,
                ((v + WELD) * 4.0).floor() as i64,
            ]
        });
        for x in near[0][0]..=near[0][1] {
            for y in near[1][0]..=near[1][1] {
                for z in near[2][0]..=near[2][1] {
                    let close = self.grid.get(&[x, y, z]).into_iter().flatten().copied();
                    for id in close {
                        if (0..3).all(|a| (self.list[id][a] - p[a]).abs() <= WELD) {
                            return id;
                        }
                    }
                }
            }
        }
        let round = p.map(|v| {
            let near = (v * 16.0).round() / 16.0;
            if (near - v).abs() < 1e-4 { near } else { v }
        });
        self.list.push(round);
        let id = self.list.len() - 1;
        self.grid.entry(Self::cell(round)).or_default().push(id);
        id
    }
}

fn straight(points: &[P], a: usize, b: usize, c: usize) -> bool {
    let (first, second) = (less(points[b], points[a]), less(points[c], points[b]));
    long(cross(first, second)) <= TOUCH * long(less(points[c], points[a]))
}

pub fn tidy(points: &[P], ring: Vec<usize>) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::with_capacity(ring.len());
    for id in ring {
        if out.last() != Some(&id) {
            out.push(id);
        }
    }
    while out.len() > 1 && out.first() == out.last() {
        out.pop();
    }
    let mut i = 0;
    while out.len() >= 3 && i < out.len() {
        let n = out.len();
        if straight(points, out[(i + n - 1) % n], out[i], out[(i + 1) % n]) {
            out.remove(i);
            i = i.saturating_sub(1);
        } else {
            i += 1;
        }
    }
    if out.len() < 3 {
        out.clear();
    }
    out
}

pub fn merged(points: &[P], normal: P, rings: Vec<Vec<usize>>) -> Vec<Vec<usize>> {
    let mut rings: Vec<Option<Vec<usize>>> = rings
        .into_iter()
        .map(|r| Some(tidy(points, r)).filter(|r| !r.is_empty()))
        .collect();
    let mut edges: HashMap<(usize, usize), usize> = HashMap::new();
    let sides = |ring: &[usize]| -> Vec<(usize, usize)> {
        (0..ring.len())
            .map(|i| (ring[i], ring[(i + 1) % ring.len()]))
            .collect()
    };
    for (i, ring) in rings.iter().enumerate() {
        for edge in sides(ring.as_deref().unwrap_or(&[])) {
            edges.insert(edge, i);
        }
    }
    let mut i = 0;
    while i < rings.len() {
        let mut next = None;
        if let Some(ring) = &rings[i] {
            for (a, b) in sides(ring) {
                let Some(&j) = edges.get(&(b, a)) else {
                    continue;
                };
                let Some(other) = rings[j].as_ref().filter(|_| j != i) else {
                    continue;
                };
                if let Some(whole) = joined(points, normal, ring, other, (a, b)) {
                    next = Some((j, whole));
                    break;
                }
            }
        }
        let Some((j, whole)) = next else {
            i += 1;
            continue;
        };
        for old in [i, j] {
            for edge in sides(&rings[old].take().unwrap_or_default()) {
                if edges.get(&edge) == Some(&old) {
                    edges.remove(&edge);
                }
            }
        }
        for edge in sides(&whole) {
            edges.insert(edge, rings.len());
        }
        rings.push(Some(whole));
        i += 1;
    }
    rings.into_iter().flatten().collect()
}

fn joined(
    points: &[P],
    normal: P,
    first: &[usize],
    second: &[usize],
    (a, b): (usize, usize),
) -> Option<Vec<usize>> {
    let i = first.iter().position(|&p| p == b)?;
    let j = second.iter().position(|&p| p == a)?;
    let mut out: Vec<usize> = (0..first.len())
        .map(|k| first[(i + k) % first.len()])
        .collect();
    out.extend((1..second.len() - 1).map(|k| second[(j + k) % second.len()]));
    let n = out.len();
    for k in 0..n {
        let [p, q, r] = [0, 1, 2].map(|m| points[out[(k + m) % n]]);
        let (u, v) = (less(q, p), less(r, q));
        if dot(cross(u, v), normal) < -TOUCH * long(less(r, p)).max(1.0) {
            return None;
        }
    }
    let out = tidy(points, out);
    (!out.is_empty()).then_some(out)
}

pub struct Stitch {
    tree: crate::neighbours::Tree,
    used: Vec<usize>,
    order: [Vec<usize>; 3],
}

impl Stitch {
    pub fn new(points: &[P], used: &[usize]) -> Self {
        Self {
            tree: crate::neighbours::Tree::new(used.len(), |i| (points[used[i]], points[used[i]])),
            used: used.to_vec(),
            order: [0, 1, 2].map(|axis| {
                let mut ids = used.to_vec();
                ids.sort_by(|&a, &b| points[a][axis].total_cmp(&points[b][axis]));
                ids
            }),
        }
    }

    pub fn threaded(&self, points: &[P], ring: &[usize]) -> Vec<usize> {
        let mut out = Vec::with_capacity(ring.len());
        for (i, &a) in ring.iter().enumerate() {
            let b = ring[(i + 1) % ring.len()];
            out.push(a);
            let (p, q) = (points[a], points[b]);
            let (axis, near) = (0..3)
                .map(|axis| {
                    let list = &self.order[axis];
                    let low = p[axis].min(q[axis]) - WELD;
                    let high = p[axis].max(q[axis]) + WELD;
                    let from = list.partition_point(|&i| points[i][axis] < low);
                    let to = list.partition_point(|&i| points[i][axis] <= high);
                    (axis, &list[from..to])
                })
                .min_by_key(|(_, list)| list.len())
                .unwrap_or_default();
            let way = less(q, p);
            let square = dot(way, way);
            let mut between = Vec::new();
            let mut test = |id: usize| {
                if id == a || id == b {
                    return;
                }
                let off = less(points[id], p);
                let part = dot(off, way) / square;
                if part > 0. && part < 1. && long(less(off, times(way, part))) <= WELD {
                    between.push((part, id));
                }
            };
            if near.len() <= 192 {
                near.iter().copied().for_each(test);
            } else {
                let low = [0, 1, 2].map(|k| p[k].min(q[k]) - WELD);
                let high = [0, 1, 2].map(|k| p[k].max(q[k]) + WELD);
                self.tree.visit(low, high, |k| {
                    let i = self.used[k];
                    if points[i][axis] >= low[axis] && points[i][axis] <= high[axis] {
                        test(i);
                    }
                });
            }
            between.sort_unstable_by(|(a, i), (b, j)| {
                a.total_cmp(b)
                    .then_with(|| points[*i][axis].total_cmp(&points[*j][axis]))
                    .then(i.cmp(j))
            });
            out.extend(between.into_iter().map(|(_, id)| id));
        }
        out
    }
}

pub fn triangles(points: &[P], ring: &[usize]) -> Vec<[usize; 3]> {
    let mut left = ring.to_vec();
    let mut out = Vec::with_capacity(ring.len());
    let quality = |[a, b, c]: [usize; 3]| {
        let sides = [(a, b), (b, c), (c, a)].map(|(i, j)| long(less(points[j], points[i])));
        let most = sides.into_iter().fold(0.0, f64::max);
        area(&[points[a], points[b], points[c]]) * 2.0 / (most * most)
    };
    while left.len() >= 3 {
        let n = left.len();
        let ears = (0..n).map(|i| {
            let ear = [left[(i + n - 1) % n], left[i], left[(i + 1) % n]];
            let rest: Vec<P> = (0..n)
                .filter(|&k| k != i)
                .map(|k| points[left[k]])
                .collect();
            let good = quality(ear);
            let sound = n == 3 || !sliver(&rest);
            (i, ear, if sound { good } else { good * 1e-6 })
        });
        let Some((i, ear, good)) = ears.max_by(|a, b| a.2.total_cmp(&b.2)) else {
            break;
        };
        if good > 1e-9 {
            out.push(ear);
        }
        left.remove(i);
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_hull_of_a_ramp_has_five_faces() {
        let ramp = Brush::hull(&[
            [0.0, 0.0, 0.0],
            [64.0, 0.0, 0.0],
            [0.0, 0.0, 128.0],
            [64.0, 0.0, 128.0],
            [0.0, 96.0, 128.0],
            [64.0, 96.0, 128.0],
        ])
        .unwrap();
        assert_eq!(ramp.faces.len(), 5);
        assert!(ramp.holds([32.0, 40.0, 100.0], 0.0));
        assert!(!ramp.holds([32.0, 90.0, 100.0], 0.0));
    }

    #[test]
    fn a_hull_of_rounded_points_has_no_hole() {
        let mound = Brush::hull(
            &[
                [1675.9184f32, 442.0, -2810.1176],
                [1825.0966, 442.0, -2794.4383],
                [1693.2941, 468.0, -2822.3684],
                [1806.6696, 468.0, -2810.4522],
                [1683.8625, 442.0, -2885.7013],
                [1833.0408, 442.0, -2870.022],
                [1698.3115, 468.0, -2870.1055],
                [1811.687, 468.0, -2858.1893],
            ]
            .map(|p| p.map(f64::from)),
        )
        .unwrap();
        assert!(mound.shut());
        assert_eq!(mound.faces.len(), 6);
        assert!(mound.holds([1750.0, 450.0, -2840.0], 0.0));
        assert!(!mound.holds([1760.0, 448.0, -2440.0], 0.0));
    }

    #[test]
    fn an_outline_with_a_notch_becomes_convex_parts() {
        let notch = [
            [0.0, 0.0],
            [512.0, 0.0],
            [512.0, 256.0],
            [256.0, 256.0],
            [256.0, 512.0],
            [0.0, 512.0],
        ];
        for corners in [notch.to_vec(), notch.iter().rev().copied().collect()] {
            let parts = convex_parts(&corners).unwrap();
            assert!(parts.len() <= 3, "{parts:?}");
            let sum: f64 = parts
                .iter()
                .map(|p| {
                    let flat: Vec<P> = p.iter().map(|c| [c[0], 0.0, c[1]]).collect();
                    area(&flat)
                })
                .sum();
            assert!((sum - 196_608.0).abs() < 1.0, "{sum}");
        }
        assert!(convex_parts(&[[0.0, 0.0], [64.0, 64.0], [64.0, 0.0], [0.0, 64.0]]).is_none());
    }

    #[test]
    fn a_ring_with_points_on_its_sides_has_no_flat_triangles() {
        let points: Vec<P> = [
            [0.0, 0.0],
            [32.0, 0.0],
            [64.0, 0.0],
            [128.0, 0.0],
            [0.0, 128.0],
        ]
        .iter()
        .map(|c| [c[0], 0.0, c[1]])
        .collect();
        let found = triangles(&points, &[0, 1, 2, 3, 4]);
        let areas: Vec<f64> = found.iter().map(|t| area(&t.map(|i| points[i]))).collect();
        assert_eq!(found.len(), 3);
        assert!(areas.iter().all(|a| *a > 1.0));
        assert!((areas.iter().sum::<f64>() - 8_192.0).abs() < 0.01);
    }
}
