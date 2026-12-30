use super::rows::{number, numbers};
use serde_json::{Value, json};

pub type Limits = ([f64; 3], [f64; 3]);
pub type Flat = [f64; 2];

pub fn around(points: impl IntoIterator<Item = [f64; 3]>) -> Option<Limits> {
    let pairs = points.into_iter().map(|p| (p, p));
    pairs.reduce(|(min, max), (p, _)| {
        (
            [0, 1, 2].map(|i| min[i].min(p[i])),
            [0, 1, 2].map(|i| max[i].max(p[i])),
        )
    })
}

pub fn middle((min, max): Limits) -> [f64; 3] {
    [0, 1, 2].map(|i| f64::midpoint(min[i], max[i]))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub mid: [f64; 3],
    pub half: [f64; 3],
    pub turn: f64,
}

impl Frame {
    pub fn of((min, max): Limits) -> Frame {
        Frame {
            mid: middle((min, max)),
            half: [0, 1, 2].map(|i| (max[i] - min[i]) / 2.0),
            turn: 0.0,
        }
    }

    pub fn limits(&self) -> Limits {
        let at = |way: f64| [0, 1, 2].map(|i| self.mid[i] + self.half[i] * way);
        (at(-1.0), at(1.0))
    }

    pub fn size(&self) -> [f64; 3] {
        self.half.map(|v| v * 2.0)
    }

    pub fn axis(&self, i: usize) -> [f64; 3] {
        let mut way = [0.0; 3];
        way[i] = 1.0;
        spun(way, self.turn)
    }

    fn about(&self, p: [f64; 3], turn: f64) -> [f64; 3] {
        let q = spun([0, 1, 2].map(|i| p[i] - self.mid[i]), turn);
        [0, 1, 2].map(|i| self.mid[i] + q[i])
    }

    pub fn grown(&self, ways: [i8; 3], size: [f64; 3], both: bool) -> Frame {
        let old = self.size();
        let mut slip = [0.0; 3];
        for i in 0..3 {
            let way = if i == 1 && ways[i] == 0 { 1 } else { ways[i] };
            if !both {
                slip[i] = (size[i] - old[i]) / 2.0 * f64::from(way);
            }
        }
        let slip = spun(slip, self.turn);
        Frame {
            mid: [0, 1, 2].map(|i| self.mid[i] + slip[i]),
            half: size.map(|v| v / 2.0),
            turn: self.turn,
        }
    }
}

pub const ROOM_POWER: f64 = 1.7;

pub fn fades_evenly(plan: &Value) -> bool {
    matches!(
        plan["lighting"].as_str(),
        Some("game" | "zlightmap" | "old" | "off")
    )
}

pub fn room_light((min, max): Limits) -> (f64, f64) {
    let [x, height, z] = [0, 1, 2].map(|i| max[i] - min[i]);
    let high = (x.max(z) * 0.25)
        .max(96.0)
        .min((height - 64.0).max(height * 0.5));
    let corner = high.hypot((x / 2.0).hypot(z / 2.0));
    let radius = (corner * 1.2).round().clamp(32.0, 32000.0);
    (min[1] + high.round(), radius)
}

pub fn value(row: &Value, key: &str, usual: f64) -> f64 {
    row.get(key).and_then(Value::as_f64).unwrap_or(usual)
}

pub fn list(all: &[f64]) -> Value {
    all.iter().copied().map(number).collect()
}

pub fn set(row: &mut Value, key: &str, to: f64) {
    row[key] = number(to);
}

pub fn point(row: &Value, key: &str) -> Option<[f64; 3]> {
    numbers(row.get(key))
}

pub fn corners(row: &Value) -> Option<Vec<Flat>> {
    let all = row.get("corners")?.as_array()?;
    all.iter().map(|c| numbers(Some(c))).collect()
}

pub fn points(row: &Value) -> Option<Vec<[f64; 3]>> {
    let all = row.get("points")?.as_array()?;
    all.iter().map(|c| numbers(Some(c))).collect()
}

fn quarter(angle: f64) -> bool {
    angle.rem_euclid(90.0) == 0.0
}

fn lies_deep(angle: f64) -> bool {
    angle.rem_euclid(180.0) != 0.0
}

fn along(row: &Value) -> Option<(usize, [f64; 3], [f64; 3])> {
    let (from, to) = (point(row, "from")?, point(row, "to")?);
    match (from[0] != to[0], from[2] != to[2]) {
        (true, false) => Some((0, from, to)),
        (false, true) => Some((2, from, to)),
        _ => None,
    }
}

fn shape(row: &Value) -> Option<Limits> {
    if let Some(corners) = corners(row) {
        let (bottom, top) = (row.get("bottom")?.as_f64()?, row.get("top")?.as_f64()?);
        let (min, mut max) = around(corners.iter().map(|c| [c[0], bottom, c[1]]))?;
        max[1] = top;
        return Some((min, max));
    }
    Some((point(row, "min")?, point(row, "max")?))
}

fn crossed((min, max): Limits) -> Limits {
    let [x, _, z] = middle((min, max));
    let half = [(max[2] - min[2]) / 2.0, (max[0] - min[0]) / 2.0];
    (
        [x - half[0], min[1], z - half[1]],
        [x + half[0], max[1], z + half[1]],
    )
}

pub fn limits(kind: &str, row: &Value) -> Option<Limits> {
    match kind {
        "rooms" | "pits" | "triggers" | "exit" => shape(row),
        "blocks" => {
            let turn = value(row, "turn", 0.0);
            let own = shape(row).filter(|_| quarter(turn))?;
            Some(if lies_deep(turn) { crossed(own) } else { own })
        }
        "movers" => match row.get("parts").and_then(Value::as_object) {
            Some(parts) => {
                let mut all = vec![];
                for (kind, list) in parts {
                    for part in list.as_array()? {
                        let (min, max) = limits(kind, part)?;
                        all.extend([min, max]);
                    }
                }
                around(all)
            }
            None => limits("blocks", row),
        },
        "hulls" => around(points(row)?),
        "tunnels" => {
            let (mut min, mut max) = around(points(row)?)?;
            let half = value(row, "width", 256.0) / 2.0;
            for i in [0, 2] {
                (min[i], max[i]) = (min[i] - half, max[i] + half);
            }
            max[1] += value(row, "height", 256.0);
            Some((min, max))
        }
        "stairs" | "ramps" | "walls" => {
            let (axis, from, to) = along(row)?;
            beam(kind, row, axis, from, to)
        }
        "pillars" => {
            let at = point(row, "at")?;
            let foot = value(row, "radius", 64.0);
            let half = foot.max(value(row, "top", foot));
            let high = value(row, "height", 256.0);
            Some((
                [at[0] - half, at[1], at[2] - half],
                [at[0] + half, at[1] + high, at[2] + half],
            ))
        }
        "props" => {
            let (at, [wide, high, deep]) = (point(row, "at")?, prop_size(row)?);
            let angle = value(row, "angle", 0.0);
            let own = (
                [at[0] - wide / 2.0, at[1], at[2] - deep / 2.0],
                [at[0] + wide / 2.0, at[1] + high, at[2] + deep / 2.0],
            );
            quarter(angle).then(|| if lies_deep(angle) { crossed(own) } else { own })
        }
        _ => None,
    }
}

fn prop_size(row: &Value) -> Option<[f64; 3]> {
    let usual = || nxmap::prop_size(row.get("kind")?.as_str()?);
    point(row, "size").or_else(usual)
}

fn beam(kind: &str, row: &Value, axis: usize, from: [f64; 3], to: [f64; 3]) -> Option<Limits> {
    let side = 2 - axis;
    let (mut min, mut max) = around([from, to])?;
    let wide = if kind == "walls" {
        max[1] = min[1] + value(row, "height", 256.0);
        value(row, "thickness", 32.0)
    } else {
        min[1] -= value(row, "thickness", 0.0);
        value(row, "width", 256.0)
    };
    min[side] -= wide / 2.0;
    max[side] += wide / 2.0;
    Some((min, max))
}

pub fn frame(kind: &str, row: &Value) -> Option<Frame> {
    if let Some(limits) = limits(kind, row) {
        return Some(Frame::of(limits));
    }
    let (own, turn) = match kind {
        "blocks" | "movers" if row.get("parts").is_none() => (shape(row)?, value(row, "turn", 0.0)),
        "props" => {
            let (at, [wide, high, deep]) = (point(row, "at")?, prop_size(row)?);
            let own = (
                [at[0] - wide / 2.0, at[1], at[2] - deep / 2.0],
                [at[0] + wide / 2.0, at[1] + high, at[2] + deep / 2.0],
            );
            (own, value(row, "angle", 0.0))
        }
        "stairs" | "ramps" | "walls" => {
            let (from, to) = (point(row, "from")?, point(row, "to")?);
            let (x, z) = (to[0] - from[0], to[2] - from[2]);
            let half = x.hypot(z) / 2.0;
            if half < 0.5 {
                return None;
            }
            let mid = [0, 1, 2].map(|i| f64::midpoint(from[i], to[i]));
            let own = beam(
                kind,
                row,
                0,
                [mid[0] - half, from[1], mid[2]],
                [mid[0] + half, to[1], mid[2]],
            )?;
            (own, (-z).atan2(x).to_degrees())
        }
        _ => return None,
    };
    Some(Frame {
        turn,
        ..Frame::of(own)
    })
}

pub fn bounds(kind: &str, row: &Value) -> Limits {
    let (mut least, mut most) = ([1.0; 3], [64_000.0; 3]);
    match kind {
        "stairs" | "ramps" | "walls" => {
            let axis = along(row).map_or(0, |a| a.0);
            let side = 2 - axis;
            least[axis] = 2.0;
            if kind == "walls" {
                most[side] = 4096.0;
                most[1] = 32_000.0;
                let holes = row.get("openings").and_then(Value::as_array);
                let tops = holes.into_iter().flatten();
                let top = |hole| value(hole, "sill", 0.0) + value(hole, "height", 208.0);
                least[1] = tops.map(top).fold(1.0, f64::max);
            } else {
                (least[side], most[side]) = (8.0, 8192.0);
                least[1] = value(row, "thickness", 0.0).max(1.0);
            }
        }
        "pillars" => (least, most) = ([2.0, 1.0, 2.0], [16_384.0, 32_000.0, 16_384.0]),
        "props" => (least, most) = ([8.0; 3], [4096.0; 3]),
        _ => {}
    }
    (least, most)
}

#[derive(Clone, Copy)]
struct Stretch {
    old: Limits,
    new: Limits,
}

impl Stretch {
    fn to(&self, axis: usize, v: f64) -> f64 {
        let ((min, max), (low, high)) = (self.old, self.new);
        if (min[axis] - low[axis]).abs() < 1e-6 && (max[axis] - high[axis]).abs() < 1e-6 {
            return v;
        }
        let long = max[axis] - min[axis];
        if long <= 0.0 {
            return v + low[axis] - min[axis];
        }
        for (end, to) in [(min[axis], low[axis]), (max[axis], high[axis])] {
            if (v - end).abs() < 1e-3 {
                return to;
            }
        }
        (low[axis] + (v - min[axis]) / long * (high[axis] - low[axis])).round()
    }

    fn point(&self, p: [f64; 3]) -> [f64; 3] {
        [0, 1, 2].map(|i| self.to(i, p[i]))
    }

    fn limits(&self, (min, max): Limits) -> Limits {
        let (low, high) = (self.point(min), self.point(max));
        (low, [0, 1, 2].map(|i| high[i].max(low[i] + 1.0)))
    }

    fn per(&self) -> [f64; 3] {
        let long = |(min, max): Limits, i: usize| max[i] - min[i];
        [0, 1, 2].map(|i| match long(self.old, i) {
            old if old > 0.0 => long(self.new, i) / old,
            _ => 1.0,
        })
    }
}

fn put_box(row: &mut Value, (min, max): Limits) {
    row["min"] = list(&min);
    row["max"] = list(&max);
}

fn fit_shape(row: &mut Value, to: &Stretch) {
    if let Some(corners) = corners(row) {
        let moved = corners
            .iter()
            .map(|c| list(&[to.to(0, c[0]), to.to(2, c[1])]));
        row["corners"] = moved.collect();
        set(row, "bottom", to.new.0[1]);
        set(row, "top", to.new.1[1]);
    } else {
        put_box(row, to.new);
    }
}

fn fit_pillar(row: &mut Value, old: Limits, new: Limits) {
    let (min, max) = new;
    let was = [0, 2].map(|i| old.1[i] - old.0[i]);
    let now = [0, 2].map(|i| max[i] - min[i]);
    let moved = [0, 1].map(|i| (now[i] - was[i]).abs() > 1e-9);
    let wide = match moved {
        [true, false] => now[0],
        [false, true] => now[1],
        [false, false] => was[0],
        [true, true] => now[0].min(now[1]),
    };
    let more = wide / was[0].max(1.0);
    if let Some(top) = row.get("top").and_then(Value::as_f64) {
        set(row, "top", (top * more).round().min(8192.0));
    }
    let foot = (value(row, "radius", 64.0) * more).clamp(1.0, 8192.0);
    set(row, "radius", foot);
    set(row, "height", max[1] - min[1]);
    let at = [0, 2].map(|i| {
        let still = !moved[i / 2] && min[i] == old.0[i];
        if still {
            f64::midpoint(old.0[i], old.1[i])
        } else if min[i] == old.0[i] {
            min[i] + wide / 2.0
        } else if max[i] == old.1[i] {
            max[i] - wide / 2.0
        } else {
            f64::midpoint(min[i], max[i])
        }
    });
    row["at"] = list(&[at[0], min[1], at[1]]);
}

pub fn fit(kind: &str, row: &mut Value, old: Limits, new: Limits) {
    let to = Stretch { old, new };
    let (min, max) = new;
    let size = [0, 1, 2].map(|i| max[i] - min[i]);
    let mid = middle(new);
    match kind {
        "blocks" if lies_deep(value(row, "turn", 0.0)) => {
            let (old, new) = (crossed(old), crossed(new));
            fit_shape(row, &Stretch { old, new });
        }
        "movers" => {
            if let Some(parts) = row.get_mut("parts").and_then(Value::as_object_mut) {
                for (kind, list) in parts {
                    for part in list.as_array_mut().into_iter().flatten() {
                        if let Some(own) = limits(kind, part) {
                            fit(kind, part, own, to.limits(own));
                        }
                    }
                }
            } else {
                fit("blocks", row, old, new);
            }
            if let Some(pivot) = point(row, "pivot") {
                row["pivot"] = list(&to.point(pivot));
            }
        }
        "hulls" | "tunnels" => {
            if let Some(points) = points(row) {
                row["points"] = points.iter().map(|p| list(&to.point(*p))).collect();
            }
        }
        "stairs" | "ramps" | "walls" => {
            let Some((axis, mut from, mut end)) = along(row) else {
                return;
            };
            let side = 2 - axis;
            for p in [&mut from, &mut end] {
                p[axis] = to.to(axis, p[axis]);
                p[side] = mid[side];
            }
            if kind == "walls" {
                (from[1], end[1]) = (min[1], min[1]);
                set(row, "height", size[1]);
                set(row, "thickness", size[side].min(4096.0));
            } else {
                let foot = (min[1] + value(row, "thickness", 0.0)).min(max[1]);
                (from[1], end[1]) = if from[1] <= end[1] {
                    (foot, max[1])
                } else {
                    (max[1], foot)
                };
                set(row, "width", size[side].clamp(8.0, 8192.0));
            }
            row["from"] = list(&from);
            row["to"] = list(&end);
        }
        "pillars" => fit_pillar(row, old, new),
        "props" => {
            let [wide, long] = if lies_deep(value(row, "angle", 0.0)) {
                [size[2], size[0]]
            } else {
                [size[0], size[2]]
            };
            put_prop(row, mid, [wide, size[1], long]);
        }
        _ => fit_shape(row, &to),
    }
}

pub fn grows(old: Limits, new: Limits) -> [f64; 3] {
    Stretch { old, new }.per()
}

pub fn moved_to(old: Limits, new: Limits, p: [f64; 3]) -> [f64; 3] {
    Stretch { old, new }.point(p)
}

fn put_prop(row: &mut Value, mid: [f64; 3], size: [f64; 3]) {
    row["size"] = list(&size.map(|v| v.clamp(8.0, 4096.0)));
    row["at"] = list(&[mid[0], mid[1] - size[1] / 2.0, mid[2]]);
}

pub fn reshape(kind: &str, row: &mut Value, old: Frame, new: Frame) {
    let (was, now) = (old.limits(), new.limits());
    if old.turn == 0.0 {
        fit(kind, row, was, now);
        return;
    }
    let to = Stretch { old: was, new: now };
    match kind {
        "stairs" | "ramps" | "walls" => {
            for key in ["from", "to"] {
                if let Some(p) = point(row, key) {
                    let own = old.about(p, -old.turn);
                    row[key] = list(&[own[0], own[1], old.mid[2]]);
                }
            }
            fit(kind, row, was, now);
            for key in ["from", "to"] {
                if let Some(p) = point(row, key) {
                    row[key] = list(&new.about(p, new.turn));
                }
            }
        }
        "props" => put_prop(row, new.mid, new.size()),
        _ => {
            fit_shape(row, &to);
            if let Some(pivot) = point(row, "pivot") {
                let own = to.point(old.about(pivot, -old.turn));
                row["pivot"] = list(&new.about(own, new.turn));
            }
        }
    }
}

pub fn stretch(kind: &str, row: &mut Value, old: Limits, new: Limits) {
    let to = Stretch { old, new };
    if let Some(own) = limits(kind, row) {
        fit(kind, row, own, to.limits(own));
        return;
    }
    if let Some(own) = frame(kind, row) {
        let (per, (least, most)) = (to.per(), bounds(kind, row));
        let long = |i: usize| {
            let way = own.axis(i);
            let more = (0..3).map(|k| (way[k] * per[k]).powi(2)).sum::<f64>();
            (own.half[i] * 2.0 * more.sqrt())
                .round()
                .clamp(least[i], most[i])
        };
        let next = Frame {
            mid: to.point(own.mid),
            half: [0, 1, 2].map(|i| long(i) / 2.0),
            turn: own.turn,
        };
        reshape(kind, row, own, next);
        return;
    }
    if let Some(parts) = row.get_mut("parts").and_then(Value::as_object_mut) {
        for (kind, list) in parts {
            for part in list.as_array_mut().into_iter().flatten() {
                stretch(kind, part, old, new);
            }
        }
        if let Some(pivot) = point(row, "pivot") {
            row["pivot"] = list(&to.point(pivot));
        }
        return;
    }
    if let Some(at) = point(row, "at").or_else(|| point(row, "from")) {
        let next = to.point(at);
        super::rows::shift(row, [0, 1, 2].map(|i| next[i] - at[i]));
    }
}

const STRAIGHT: f64 = 0.6;
const EDGE: f64 = 8.0;

fn push_corner(row: &mut Value, i: usize, out: [f64; 3], by: f64) -> bool {
    let Some(mut all) = corners(row).filter(|c| i < c.len()) else {
        return false;
    };
    let less = |a: Flat, b: Flat| [a[0] - b[0], a[1] - b[1]];
    let dot = |a: Flat, b: Flat| a[0] * b[0] + a[1] * b[1];
    let n = all.len();
    let j = (i + 1) % n;
    let (a, b) = (all[i], all[j]);
    let (edge, push) = (less(b, a), [out[0], out[2]]);
    let walls = [less(a, all[(i + n - 1) % n]), less(b, all[(j + 1) % n])];
    let slide = |wall: Flat| {
        let cross = edge[0] * wall[1] - edge[1] * wall[0];
        let long = edge[0].hypot(edge[1]) * wall[0].hypot(wall[1]);
        if cross.abs() < long * STRAIGHT {
            return push;
        }
        let part = dot(push, push) / dot(wall, push);
        wall.map(|v| v * part)
    };
    let ways = walls.map(slide);
    let (mut low, mut high) = (f64::NEG_INFINITY, f64::INFINITY);
    let spans = [
        (walls[0], ways[0]),
        (walls[1], ways[1]),
        (edge, less(ways[1], ways[0])),
    ];
    for (side, way) in spans {
        let long = side[0].hypot(side[1]);
        let grows = dot(side, way) / long.max(1e-9);
        let most = (EDGE.min(long / 2.0) - long) / grows;
        if grows > 1e-9 {
            low = low.max(most);
        } else if grows < -1e-9 {
            high = high.min(most);
        }
    }
    let by = by.max(low).min(high);
    for (at, way) in [(i, ways[0]), (j, ways[1])] {
        all[at] = [0, 1].map(|k| all[at][k] + way[k] * by);
    }
    row["corners"] = all.iter().map(|c| list(&c.map(f64::round))).collect();
    true
}

pub fn spun(p: [f64; 3], degrees: f64) -> [f64; 3] {
    spun_about(p, 1, degrees)
}

pub fn spun_about(p: [f64; 3], axis: usize, degrees: f64) -> [f64; 3] {
    let quarters = degrees.rem_euclid(360.0) / 90.0;
    let (sin, cos) = match quarters {
        0.0 => (0.0, 1.0),
        1.0 => (1.0, 0.0),
        2.0 => (0.0, -1.0),
        3.0 => (-1.0, 0.0),
        _ => degrees.to_radians().sin_cos(),
    };
    let (i, j) = ((axis + 1) % 3, (axis + 2) % 3);
    let mut out = p;
    out[i] = p[i] * cos - p[j] * sin;
    out[j] = p[j] * cos + p[i] * sin;
    out
}

fn push_box(row: &mut Value, side: &str, by: f64) -> bool {
    let (Some(mut min), Some(mut max)) = (point(row, "min"), point(row, "max")) else {
        return false;
    };
    let (axis, up) = match side {
        "west" => (0, false),
        "east" => (0, true),
        "north" => (2, false),
        "south" => (2, true),
        "floor" | "bottom" => (1, false),
        "ceiling" | "top" => (1, true),
        _ => return false,
    };
    let by = by.max(1.0 - (max[axis] - min[axis]));
    let mut slip = [0.0; 3];
    if up {
        max[axis] += by;
        slip[axis] = by / 2.0;
    } else {
        min[axis] -= by;
        slip[axis] = -by / 2.0;
    }
    let turned = spun(slip, value(row, "turn", 0.0));
    for i in 0..3 {
        min[i] += turned[i] - slip[i];
        max[i] += turned[i] - slip[i];
    }
    put_box(row, (min, max));
    true
}

fn grow(row: &mut Value, key: &str, usual: f64, by: f64, least: f64) -> f64 {
    let now = value(row, key, usual);
    let next = (now + by).max(least);
    set(row, key, next);
    next - now
}

pub fn push(kind: &str, row: &mut Value, side: &str, out: [f64; 3], by: f64) -> bool {
    let shift = |row: &mut Value, key: &str, far: f64| {
        if let Some(p) = point(row, key) {
            row[key] = list(&[0, 1, 2].map(|i| p[i] + out[i] * far));
        }
    };
    let low = ["floor", "bottom"].contains(&side);
    match kind {
        "rooms" | "pits" | "blocks" | "triggers" | "movers" => {
            if let Some(i) = side.strip_prefix("wall").and_then(|i| i.parse().ok()) {
                return push_corner(row, i, out, by);
            }
            if row.get("corners").is_none() {
                return push_box(row, side, by);
            }
            let (bottom, top) = (value(row, "bottom", 0.0), value(row, "top", 0.0));
            let by = by.max(1.0 - (top - bottom));
            if low {
                set(row, "bottom", bottom - by);
            } else {
                set(row, "top", top + by);
            }
        }
        "stairs" | "ramps" | "walls" => match side {
            "left" | "right" => {
                let (key, usual) = if kind == "walls" {
                    ("thickness", 32.0)
                } else {
                    ("width", 256.0)
                };
                let done = grow(row, key, usual, by, 8.0);
                shift(row, "from", done / 2.0);
                shift(row, "to", done / 2.0);
            }
            "start" => shift(row, "from", by),
            "end" => shift(row, "to", by),
            "top" if kind == "walls" => {
                grow(row, "height", 256.0, by, 1.0);
            }
            "top" | "treads" => {
                if let Some(mut to) = point(row, "to") {
                    to[1] += by;
                    row["to"] = list(&to);
                }
            }
            "bottom" if kind == "walls" => {
                let done = grow(row, "height", 256.0, by, 1.0);
                shift(row, "from", done);
                shift(row, "to", done);
            }
            "bottom" => shift(row, "from", by),
            _ => return false,
        },
        "pillars" => match side {
            "top" => {
                grow(row, "height", 256.0, by, 1.0);
            }
            "bottom" => {
                let done = grow(row, "height", 256.0, by, 1.0);
                shift(row, "at", done);
            }
            _ => {
                let done = grow(row, "radius", 64.0, by, 1.0);
                if row.get("top").is_some() {
                    grow(row, "top", 0.0, done, 0.0);
                }
            }
        },
        "hulls" => {
            let Some(mut all) = points(row) else {
                return false;
            };
            for i in side.split('-').filter_map(|i| i.parse::<usize>().ok()) {
                if let Some(p) = all.get_mut(i) {
                    *p = [0, 1, 2].map(|k| p[k] + out[k] * by);
                }
            }
            row["points"] = all.iter().map(|p| list(p)).collect();
        }
        "props" => {
            let axis = match side {
                "left" | "right" => 0,
                "top" | "bottom" => 1,
                "front" | "back" => 2,
                _ => return false,
            };
            let Some(mut size) = prop_size(row) else {
                return false;
            };
            let next = (size[axis] + by).clamp(8.0, 4096.0);
            let done = next - size[axis];
            size[axis] = next;
            row["size"] = list(&size);
            match axis {
                1 if low => shift(row, "at", done),
                1 => {}
                _ => shift(row, "at", done / 2.0),
            }
        }
        _ => return false,
    }
    true
}

pub fn of_box(kind: &str, (min, max): Limits, along: Flat) -> Value {
    let mid = middle((min, max));
    let size = [0, 1, 2].map(|i| max[i] - min[i]);
    match kind {
        "pillars" => json!({
            "at": list(&[mid[0], min[1], mid[2]]),
            "radius": number((size[0].min(size[2]) / 2.0).max(1.0)),
            "height": number(size[1]),
        }),
        "stairs" | "ramps" => {
            let i = usize::from(along[0].abs() < along[1].abs());
            let axis = i * 2;
            let half = size[axis] / 2.0 * if along[i] < 0.0 { -1.0 } else { 1.0 };
            let (mut from, mut to) = ([mid[0], min[1], mid[2]], [mid[0], max[1], mid[2]]);
            from[axis] -= half;
            to[axis] += half;
            json!({
                "from": list(&from),
                "to": list(&to),
                "width": number(size[2 - axis]),
            })
        }
        _ => json!({"min": list(&min), "max": list(&max)}),
    }
}

pub fn ring((min, max): Limits, sides: usize) -> Vec<Flat> {
    let mid = middle((min, max));
    let half = [0, 2].map(|i| (max[i] - min[i]) / 2.0);
    let part = std::f64::consts::TAU / sides as f64;
    let long = 1.0 / (part / 2.0).cos();
    let corner = |i: usize| {
        let (sin, cos) = ((i as f64 + 0.5) * part).sin_cos();
        let reach = |v: f64| (v * long).clamp(-1.0, 1.0);
        [
            (mid[0] + half[0] * reach(sin)).round(),
            (mid[2] + half[1] * reach(cos)).round(),
        ]
    };
    (0..sides).map(corner).collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use nxmap::{Flank, Geometry};

    fn made(kind: &str, row: &Value) -> Geometry {
        let mut plan = json!({});
        plan[kind] = json!([row]);
        let made = nxmap::geometry(&plan);
        let own = |p: &&nxmap::Problem| p.code == "plan" && p.place.is_some_and(|p| p.list == kind);
        let bad: Vec<_> = made.problems.iter().filter(own).collect();
        assert!(bad.is_empty(), "{row} {bad:?}");
        made
    }

    fn built(kind: &str, row: &Value) -> Limits {
        let made = made(kind, row);
        around(made.solids.iter().flat_map(|s| [s.min, s.max])).unwrap()
    }

    fn near(a: Limits, b: Limits) -> bool {
        (0..3).all(|i| (a.0[i] - b.0[i]).abs() < 0.6 && (a.1[i] - b.1[i]).abs() < 0.6)
    }

    fn turned() -> Vec<(&'static str, Value)> {
        vec![
            (
                "blocks",
                json!({"min": [0, 0, 0], "max": [128, 64, 256], "turn": 30}),
            ),
            (
                "props",
                json!({"kind": "crate", "at": [64, 0, 128], "size": [128, 64, 256], "angle": -50}),
            ),
            (
                "props",
                json!({"kind": "couch", "at": [64, 0, 128], "angle": 20}),
            ),
            (
                "movers",
                json!({"kind": "vator", "min": [0, 0, 0], "max": [128, 64, 256], "turn": 30, "path": [{"by": [0, 128, 0]}]}),
            ),
            (
                "walls",
                json!({"from": [0, 0, 0], "to": [200, 0, 300], "height": 256, "thickness": 32}),
            ),
            (
                "stairs",
                json!({"from": [0, 0, 0], "to": [400, 128, 300], "width": 256}),
            ),
            (
                "ramps",
                json!({"from": [0, 0, 0], "to": [400, 128, 300], "width": 256, "thickness": 16}),
            ),
        ]
    }

    #[test]
    fn a_turned_thing_grows_along_its_own_sides_and_keeps_the_other_side() {
        for (kind, row) in turned() {
            let old = frame(kind, &row).unwrap();
            assert!(old.turn != 0.0, "{kind}");
            for (ways, both) in [
                ([1, 0, 0], false),
                ([-1, 0, 0], false),
                ([0, 1, 0], false),
                ([0, 0, 1], true),
            ] {
                let i = (0..3).find(|i| ways[*i] != 0).unwrap();
                let mut size = old.size();
                size[i] += 64.0;
                let new = old.grown(ways, size, both);
                let mut now = row.clone();
                reshape(kind, &mut now, old, new);
                let got = frame(kind, &now).unwrap();
                for k in 0..3 {
                    assert!(
                        (got.mid[k] - new.mid[k]).abs() < 1.6,
                        "{kind} {ways:?} {got:?} {new:?}"
                    );
                    assert!(
                        (got.half[k] - new.half[k]).abs() < 1.6,
                        "{kind} {ways:?} {got:?} {new:?}"
                    );
                }
                let end = |f: &Frame, way: f64| {
                    let axis = f.axis(i);
                    [0, 1, 2].map(|k| f.mid[k] + axis[k] * f.half[i] * way)
                };
                if !both {
                    let way = -f64::from(ways[i]);
                    let (p, q) = (end(&old, way), end(&got, way));
                    let far: f64 = (0..3).map(|k| (p[k] - q[k]).powi(2)).sum();
                    assert!(far.sqrt() < 2.0, "{kind} {ways:?} {p:?} {q:?}");
                }
                made(kind, &now);
            }
        }
    }

    #[test]
    fn turned_things_grow_with_a_group() {
        for (kind, row) in turned() {
            let own = frame(kind, &row).unwrap();
            let old = ([-512.0, 0.0, -512.0], [512.0, 256.0, 512.0]);
            let new = ([-512.0, 0.0, -512.0], [1536.0, 512.0, 1536.0]);
            let mut now = row.clone();
            stretch(kind, &mut now, old, new);
            let got = frame(kind, &now).unwrap();
            for k in 0..3 {
                let part = got.half[k] / own.half[k];
                assert!((part - 2.0).abs() < 0.05, "{kind} {own:?} {got:?}");
            }
            assert!((got.turn - own.turn).abs() < 0.5);
        }
    }

    #[test]
    fn a_group_never_makes_a_thing_flat() {
        let mut row = json!({"min": [0, 0, 0], "max": [4, 4, 4]});
        let old = ([0.0; 3], [512.0; 3]);
        stretch("blocks", &mut row, old, ([0.0; 3], [32.0; 3]));
        made("blocks", &row);
    }

    #[test]
    fn everything_with_a_size_takes_the_box_it_is_given() {
        let corners = json!([[0, 0], [512, 0], [512, 512], [0, 512]]);
        let parts = json!({
            "blocks": [{"min": [0, 0, 0], "max": [64, 16, 64]}],
            "pillars": [{"at": [32, 16, 32], "radius": 32, "height": 64, "sides": 4}]
        });
        let all = [
            (
                "rooms",
                json!({"name": "a", "min": [0, 0, 0], "max": [512, 256, 768]}),
            ),
            (
                "rooms",
                json!({"name": "a", "corners": corners, "bottom": 0, "top": 256}),
            ),
            (
                "blocks",
                json!({"min": [0, 0, 0], "max": [64, 64, 128], "turn": 90}),
            ),
            ("blocks", json!({"min": [0, 0, 0], "max": [64, 64, 128]})),
            (
                "stairs",
                json!({"from": [0, 0, 0], "to": [256, 128, 0], "width": 128}),
            ),
            (
                "stairs",
                json!({"from": [0, 0, 0], "to": [0, 128, -256], "width": 128}),
            ),
            (
                "ramps",
                json!({"from": [0, 0, 0], "to": [-256, 128, 0], "width": 128}),
            ),
            (
                "ramps",
                json!({"from": [0, 64, 0], "to": [-256, 128, 0], "width": 128, "thickness": 16}),
            ),
            ("walls", json!({"from": [0, 0, 0], "to": [0, 0, 512]})),
            (
                "pillars",
                json!({"at": [0, 0, 0], "radius": 64, "height": 256, "sides": 4}),
            ),
            (
                "props",
                json!({"kind": "crate", "at": [0, 0, 0], "size": [64, 32, 128], "angle": 90}),
            ),
            (
                "hulls",
                json!({"points": [[0, 0, 0], [64, 0, 0], [0, 64, 0], [0, 0, 64]]}),
            ),
            ("movers", json!({"kind": "harddeco", "parts": parts})),
        ];
        for (kind, row) in all {
            let old = limits(kind, &row).unwrap();
            assert!(near(old, built(kind, &row)), "{kind} {old:?}");
            let mut new = old;
            new.1[0] += 128.0;
            new.0[1] -= 32.0;
            let mut row = row.clone();
            fit(kind, &mut row, old, new);
            let got = built(kind, &row);
            if !matches!(kind, "pillars" | "movers") {
                assert!(near(got, new), "{kind} {row}");
            }
            assert!(near(got, limits(kind, &row).unwrap()), "{row}");
            assert!(
                (got.0[0] - old.0[0]).abs() < 0.01,
                "the other side stays: {row}"
            );
        }
    }

    fn sides(kind: &str, row: &Value) -> Vec<Flank> {
        made(kind, row).flanks
    }

    #[test]
    fn a_pushed_side_goes_out_and_the_others_stay() {
        let corners = json!([[0, 0], [256, 0], [256, 256], [0, 256]]);
        let points = json!([
            [0, 0, 0],
            [64, 0, 0],
            [64, 0, 64],
            [0, 0, 64],
            [0, 64, 0],
            [64, 64, 0],
            [64, 64, 64],
            [0, 64, 64]
        ]);
        let all: [(&str, Value, &[&str]); 7] = [
            (
                "blocks",
                json!({"min": [0, 0, 0], "max": [64, 64, 128], "turn": 30}),
                &["north", "east", "south", "west", "top", "bottom"],
            ),
            (
                "blocks",
                json!({"corners": corners, "bottom": 0, "top": 64}),
                &["wall0", "wall3", "top", "bottom"],
            ),
            (
                "stairs",
                json!({"from": [0, 0, 0], "to": [512, 128, 0], "width": 128}),
                &["left", "right", "end"],
            ),
            (
                "ramps",
                json!({"from": [0, 0, 0], "to": [512, 0, 0], "width": 128, "thickness": 16}),
                &["left", "right", "start", "end"],
            ),
            (
                "walls",
                json!({"from": [0, 0, 0], "to": [300, 0, 512]}),
                &["left", "right", "start", "end", "top", "bottom"],
            ),
            (
                "props",
                json!({"kind": "crate", "at": [0, 0, 0], "size": [64, 32, 128], "angle": 30}),
                &["left", "right", "front", "back", "top", "bottom"],
            ),
            (
                "hulls",
                json!({"points": points}),
                &["0-1-4-5", "0-1-2-3", "4-5-6-7"],
            ),
        ];
        let far = |n: [f64; 3], p: [f64; 3]| n[0] * p[0] + n[1] * p[1] + n[2] * p[2];
        for (kind, row, names) in all {
            let before = sides(kind, &row);
            for name in names {
                let pushed = before.iter().find(|f| f.name == *name).unwrap();
                let mut next = row.clone();
                assert!(push(kind, &mut next, name, pushed.normal, 16.0));
                let after = sides(kind, &next);
                let plain = |f: &&Flank| f.name != "treads" && f.name != "risers";
                for side in before.iter().filter(plain) {
                    let now = after.iter().find(|s| s.name == side.name).unwrap();
                    let moved = far(side.normal, now.ring[0]) - far(side.normal, side.ring[0]);
                    let want = if side.name == *name { 16.0 } else { 0.0 };
                    let words = format!("{kind} {name} moves {} by {moved}: {next}", side.name);
                    assert!((moved - want).abs() < 0.9, "{words}");
                }
            }
        }
    }

    #[test]
    fn a_wall_with_slanted_neighbours_slides_along_them() {
        let corners = json!([[0, 0], [400, 0], [300, 200], [100, 200]]);
        let mut room = json!({"corners": corners, "bottom": 0, "top": 256});
        assert!(push("rooms", &mut room, "wall2", [0.0, 0.0, 1.0], 50.0));
        assert_eq!(
            room["corners"],
            json!([[0, 0], [400, 0], [275, 250], [125, 250]])
        );
        assert!(push("rooms", &mut room, "ceiling", [0.0, 1.0, 0.0], 64.0));
        assert!(push("rooms", &mut room, "floor", [0.0, -1.0, 0.0], 64.0));
        assert_eq!((&room["bottom"], &room["top"]), (&json!(-64), &json!(320)));
    }

    #[test]
    fn a_wall_of_a_round_room_never_turns_the_room_inside_out() {
        let ring: Vec<Value> = (0..16)
            .map(|i| {
                let turn = (f64::from(i) + 0.5) * std::f64::consts::TAU / 16.0;
                json!([(turn.sin() * 500.0).round(), (turn.cos() * 500.0).round()])
            })
            .collect();
        let room = json!({"name": "a", "corners": ring, "bottom": 0, "top": 256});
        let area = |row: &Value| {
            let all = corners(row).unwrap();
            let next = all.iter().cycle().skip(1);
            let twice: f64 = all
                .iter()
                .zip(next)
                .map(|(p, q)| p[0] * q[1] - q[0] * p[1])
                .sum();
            (twice / 2.0).abs()
        };
        let whole = area(&room);
        for side in sides("rooms", &room)
            .iter()
            .filter(|s| s.name.starts_with("wall"))
        {
            for by in [-4000.0, -64.0, 64.0, 4000.0] {
                let mut next = room.clone();
                let out = side.normal.map(|v| -v);
                assert!(push("rooms", &mut next, &side.name, out, by));
                let all = corners(&next).unwrap();
                assert_eq!(all.len(), 16, "{} {by}", side.name);
                for (p, q) in all.iter().zip(all.iter().cycle().skip(1)) {
                    let long = (p[0] - q[0]).hypot(p[1] - q[1]);
                    assert!(long >= 4.0, "{} {by}: {next}", side.name);
                }
                let grown = area(&next) > whole;
                assert_eq!(grown, by > 0.0, "{} {by}: {next}", side.name);
            }
        }
    }

    #[test]
    fn many_things_are_stretched_together() {
        let old = ([0.0; 3], [512.0, 256.0, 512.0]);
        let new = ([0.0; 3], [1024.0, 256.0, 512.0]);
        let mut light = json!({"at": [256, 100, 100]});
        stretch("lights", &mut light, old, new);
        assert_eq!(light["at"], json!([512, 100, 100]));
        let mut block = json!({"min": [0, 0, 0], "max": [128, 64, 64]});
        stretch("blocks", &mut block, old, new);
        assert_eq!(block["max"], json!([256, 64, 64]));
    }

    #[test]
    fn a_drawn_box_becomes_any_shape() {
        let room = ([0.0, 0.0, 0.0], [512.0, 128.0, 256.0]);
        for (kind, along) in [
            ("blocks", [1.0, 0.0]),
            ("pillars", [1.0, 0.0]),
            ("stairs", [-1.0, 0.2]),
            ("ramps", [0.1, 1.0]),
        ] {
            let row = of_box(kind, room, along);
            let (min, max) = built(kind, &row);
            assert!(min[1] == 0.0 && max[1] == 128.0, "{kind} {row}");
            if kind != "pillars" {
                assert!(near((min, max), room), "{kind} {row}");
            }
        }
        let ring = ring(room, 8);
        let flat = around(ring.iter().map(|c| [c[0], 0.0, c[1]])).unwrap();
        assert_eq!(flat, ([0.0; 3], [512.0, 0.0, 256.0]));
    }
}
