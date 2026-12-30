use crate::brush::{
    Brush, P, Plane, TOUCH, cross, dot, less, long, plus, split, times, turning, unit,
};
use crate::face::uv64;
use crate::plan::{Dress, Faces, Hulk, Lay, Outline, Pillar, Prop, Ramp, Stair, Wall};
use crate::shape::{Texture, UP, centre, heading, size, turned, wide};
use std::collections::BTreeSet;

const SAME: f64 = 1e-6;
const LEVEL: f64 = 0.9999;
const COMPASS: [&str; 4] = ["north", "east", "south", "west"];

#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub name: String,
    pub normal: P,
    pub ring: Vec<P>,
    whole: Vec<P>,
}

impl Piece {
    fn new(name: impl Into<String>, normal: P, ring: Vec<P>) -> Self {
        Self {
            name: name.into(),
            normal,
            ring,
            whole: Vec::new(),
        }
    }

    pub fn flat(name: &str, normal: P, ring: Vec<P>) -> Self {
        Self::new(name, normal, ring)
    }

    pub fn lies(&self, normal: P, point: P) -> bool {
        !self.ring.is_empty()
            && long(less(self.normal, normal)) < SAME
            && dot(normal, less(self.ring[0], point)).abs() < 2.0 * TOUCH
    }

    pub fn over(&self, poly: Vec<P>) -> (Vec<P>, Vec<Vec<P>>) {
        let rim = Brush {
            planes: rim(&self.ring, self.normal),
            faces: Vec::new(),
            min: [0.0; 3],
            max: [0.0; 3],
        };
        rim.carve(poly, self.normal, 0.0)
    }
}

fn rim(ring: &[P], normal: P) -> Vec<Plane> {
    let count = ring.len();
    let middle = middle(ring);
    (0..count)
        .filter_map(|i| {
            let edge = less(ring[(i + 1) % count], ring[i]);
            let plane = Plane::through(cross(edge, normal), ring[i]);
            (long(edge) > TOUCH).then(|| {
                if plane.height(middle) > 0.0 {
                    Plane {
                        normal: times(plane.normal, -1.0),
                        at: -plane.at,
                    }
                } else {
                    plane
                }
            })
        })
        .collect()
}

pub fn middle(ring: &[P]) -> P {
    let sum = ring.iter().fold([0.0; 3], |sum, &p| plus(sum, p));
    times(sum, 1.0 / ring.len().max(1) as f64)
}

pub fn holds(ring: &[P], normal: P, point: P) -> bool {
    !ring.is_empty()
        && dot(normal, less(ring[0], point)).abs() < 2.0 * TOUCH
        && rim(ring, normal)
            .iter()
            .all(|r| r.height(point) < 2.0 * TOUCH)
}

fn split_off(ring: &[P], normal: P, point: P) -> Vec<P> {
    split(ring, &Plane::through(normal, point)).0
}

fn from_parts(parts: &[Brush], name: impl Fn(usize, P, &[P]) -> (String, Vec<P>)) -> Vec<Piece> {
    let mut out = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        for (plane, face) in part.planes.iter().zip(&part.faces) {
            let (name, ring) = name(i, plane.normal, face);
            out.push(Piece::new(name, plane.normal, ring));
        }
    }
    out
}

fn also(mut pieces: Vec<Piece>, names: &[&str]) -> Vec<Piece> {
    for name in names {
        if pieces.iter().all(|p| p.name != *name) {
            pieces.push(Piece::new(*name, UP, Vec::new()));
        }
    }
    pieces
}

pub fn around(o: &Outline, turn: f64, solid: bool) -> Vec<Piece> {
    let corners: Vec<[f64; 2]> = o.corners.iter().map(|c| c.map(f64::from)).collect();
    let [x, z] = centre(&corners);
    let (low, high) = (f64::from(o.bottom), f64::from(o.top));
    let at = |c: [f64; 2], y: f64| {
        let [dx, _, dz] = turned([c[0] - x, 0.0, c[1] - z], turn);
        [dx + x, y, dz + z]
    };
    let out = turning(&corners) * if solid { 1.0 } else { -1.0 };
    let flat = |y: f64| corners.iter().map(|&c| at(c, y)).collect::<Vec<P>>();
    let mut pieces = if solid {
        vec![
            Piece::new("top", UP, flat(high)),
            Piece::new("bottom", times(UP, -1.0), flat(low)),
        ]
    } else {
        vec![
            Piece::new("floor", UP, flat(low)),
            Piece::new("ceiling", times(UP, -1.0), flat(high)),
        ]
    };
    for (i, &a) in corners.iter().enumerate() {
        let b = corners[(i + 1) % corners.len()];
        let name = if o.boxed {
            COMPASS[i % 4].to_owned()
        } else {
            format!("wall{i}")
        };
        let normal = turned(unit([(b[1] - a[1]) * out, 0.0, (a[0] - b[0]) * out]), turn);
        let ring = vec![at(a, low), at(b, low), at(b, high), at(a, high)];
        pieces.push(Piece::new(name, normal, ring));
    }
    pieces
}

pub fn ramp(r: &Ramp, parts: &[Brush]) -> Vec<Piece> {
    let Some((ahead, right, _)) = heading(wide(r.from), wide(r.to)) else {
        return Vec::new();
    };
    let named = from_parts(parts, |_, normal, ring| {
        let name = match (dot(normal, right), normal[1], dot(normal, ahead)) {
            (side, ..) if side > 0.5 => "right",
            (side, ..) if side < -0.5 => "left",
            (_, up, on) if up.abs() < SAME => {
                if on > 0.0 {
                    "end"
                } else {
                    "start"
                }
            }
            (_, up, _) if up > 0.0 => "top",
            _ => "bottom",
        };
        (name.to_owned(), ring.to_vec())
    });
    also(named, &["top", "bottom", "left", "right", "start", "end"])
}

pub fn stair(s: &Stair, parts: &[Brush]) -> Vec<Piece> {
    let (from, to) = (wide(s.from), wide(s.to));
    let Some((ahead, right, run)) = heading(from, to) else {
        return Vec::new();
    };
    let steps = parts.len() as f64;
    from_parts(parts, |i, normal, ring| {
        let ring = ring.to_vec();
        let (name, ring) = if dot(normal, right) > 0.5 {
            ("right", ring)
        } else if dot(normal, right) < -0.5 {
            ("left", ring)
        } else if normal[1] > 0.5 {
            let end = plus(from, times(ahead, run * (i + 1) as f64 / steps));
            ("treads", split_off(&ring, ahead, end))
        } else if normal[1] < -0.5 {
            ("bottom", ring)
        } else if dot(normal, ahead) > 0.0 {
            ("end", ring)
        } else {
            let foot = [
                from[0],
                from[1] + (to[1] - from[1]) * i as f64 / steps,
                from[2],
            ];
            ("risers", split_off(&ring, times(UP, -1.0), foot))
        };
        (name.to_owned(), ring)
    })
}

pub fn wall(w: &Wall, parts: &[Brush]) -> Vec<Piece> {
    let from = wide(w.from);
    let Some((ahead, right, run)) = heading(from, wide(w.to)) else {
        return Vec::new();
    };
    let named = from_parts(parts, |_, normal, ring| {
        let up = ring[0][1] - from[1];
        let on = dot(less(ring[0], from), ahead);
        let near = |a: f64, b: f64| (a - b).abs() < 2.0 * TOUCH;
        let name = if dot(normal, right) > LEVEL {
            "right"
        } else if dot(normal, right) < -LEVEL {
            "left"
        } else if normal[1] > LEVEL && near(up, f64::from(w.height)) {
            "top"
        } else if normal[1] < -LEVEL && near(up, 0.0) {
            "bottom"
        } else if dot(normal, ahead) > LEVEL && near(on, run) {
            "end"
        } else if dot(normal, ahead) < -LEVEL && near(on, 0.0) {
            "start"
        } else {
            "openings"
        };
        (name.to_owned(), ring.to_vec())
    });
    let names = ["left", "right", "start", "end", "top", "bottom", "openings"];
    also(named, &names)
}

fn number(angle: f64, sides: usize) -> String {
    let part = 360.0 / sides as f64;
    let count = (angle / part).round() as i64 - 1;
    format!("side{}", count.rem_euclid(sides as i64))
}

pub fn pillar(p: &Pillar, parts: &[Brush]) -> Vec<Piece> {
    let named = from_parts(parts, |_, normal, ring| {
        let name = match normal[1] {
            up if up > LEVEL => "top".to_owned(),
            up if up < -LEVEL => "bottom".to_owned(),
            _ => {
                let angle = normal[0].atan2(normal[2]).to_degrees();
                number(angle - f64::from(p.turn), p.sides)
            }
        };
        (name, ring.to_vec())
    });
    also(named, &["top", "bottom"])
}

pub fn prop(p: &Prop, parts: &[Brush]) -> Vec<Piece> {
    let size = size(p);
    let (at, turn) = (wide(p.at), f64::from(p.angle) + 180.0);
    let half = [size[0] / 2.0, size[1], size[2] / 2.0];
    let hull: Vec<P> = (0..8)
        .map(|i| {
            let sign = |bit: usize| if i & bit == 0 { -1.0 } else { 1.0 };
            let up = if i & 2 == 0 { 0.0 } else { half[1] };
            plus(turned([half[0] * sign(1), up, half[2] * sign(4)], turn), at)
        })
        .collect();
    let mut named = from_parts(parts, |_, normal, ring| {
        let [x, y, z] = turned(normal, -turn);
        let name = match p.kind.as_str() {
            "barrel" if y.abs() < LEVEL => number(x.atan2(z).to_degrees(), 10),
            "pipe" if x.abs() < LEVEL => number(y.atan2(z).to_degrees(), 8),
            _ => {
                let name = if y > LEVEL {
                    "top"
                } else if y < -LEVEL {
                    "bottom"
                } else if x.abs() > LEVEL {
                    if x > 0.0 { "right" } else { "left" }
                } else if z < 0.0 {
                    "back"
                } else if y > SAME {
                    "screen"
                } else {
                    "front"
                };
                name.to_owned()
            }
        };
        (name, ring.to_vec())
    });
    for piece in &mut named {
        let whole = matches!(
            piece.name.as_str(),
            "top" | "bottom" | "left" | "right" | "front" | "back"
        );
        if whole && !matches!(p.kind.as_str(), "barrel" | "pipe" | "console") {
            piece.whole.clone_from(&hull);
        }
    }
    named
}

pub fn numbers(name: &str) -> Option<BTreeSet<usize>> {
    let set: BTreeSet<usize> = name
        .split('-')
        .map(|n| n.trim().parse().ok())
        .collect::<Option<_>>()?;
    (set.len() >= 3).then_some(set)
}

pub fn hull(h: &Hulk, parts: &[Brush]) -> Vec<Piece> {
    from_parts(parts, |_, normal, ring| {
        let on = h.points.iter().enumerate().filter(|(_, p)| {
            let height = dot(normal, less(wide(**p), ring[0]));
            height.abs() < TOUCH
        });
        let names: Vec<String> = on.map(|(i, _)| i.to_string()).collect();
        (names.join("-"), ring.to_vec())
    })
}

fn wears(piece: &Piece, name: &str) -> bool {
    if piece.name == name {
        return true;
    }
    match (numbers(&piece.name), numbers(name)) {
        (Some(own), Some(given)) => own.is_subset(&given) || given.is_subset(&own),
        _ => false,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Print {
    pub u: P,
    pub v: P,
    pub at: [f64; 2],
    pub scale: Option<[f64; 2]>,
}

impl Print {
    pub fn plain(texture: &Texture, normal: P, point: P) -> Self {
        let own = turned(normal, -texture.turn);
        let flat = own[0].hypot(own[2]);
        let (u, v) = if own[1].abs() <= 0.5 {
            (
                [own[2] / flat, 0.0, -own[0] / flat],
                times(less(times(own, own[1]), UP), 1.0 / flat),
            )
        } else {
            let up = [0.0, own[1].signum(), 0.0];
            let axis = cross(up, own);
            let part = 1.0 / (1.0 + dot(up, own));
            let tip = |p: P| {
                let once = cross(axis, p);
                plus(p, plus(once, times(cross(axis, once), part)))
            };
            (tip([1.0, 0.0, 0.0]), tip([0.0, 0.0, own[1].signum()]))
        };
        let seen = if own[1].abs() <= 0.5 {
            let bare = Texture {
                fit: None,
                ..*texture
            };
            uv64(&bare, point, normal, 1.0)
        } else {
            let off = plus(
                turned(less(point, texture.about), -texture.turn),
                less(texture.about, [0.0, texture.base, 0.0]),
            );
            [dot(off, u), dot(off, v)]
        };
        let (u, v) = (turned(u, texture.turn), turned(v, texture.turn));
        Self {
            u,
            v,
            at: [seen[0] - dot(point, u), seen[1] - dot(point, v)],
            scale: None,
        }
    }

    pub fn lay(texture: &Texture, piece: &Piece, whole: &[P], lay: &Lay) -> Self {
        let plain = Self::plain(texture, piece.normal, piece.ring[0]);
        let (sin, cos) = lay.turn.to_radians().sin_cos();
        let mixed = |a: [f64; 2]| [a[0] * cos - a[1] * sin, a[0] * sin + a[1] * cos];
        let of = |axis: usize| {
            let [a, b] = [plain.u[axis], plain.v[axis]];
            mixed([a, b])
        };
        let (x, y, z) = (of(0), of(1), of(2));
        let moved = [plain.at[0] - lay.shift[0], plain.at[1] + lay.shift[1]];
        let mut out = Self {
            u: [x[0], y[0], z[0]],
            v: [x[1], y[1], z[1]],
            at: mixed(moved),
            scale: lay.scale,
        };
        if let Some(count) = lay.fit {
            let still = mixed(plain.at);
            let range = |way: P, at: f64| {
                let of = whole.iter().map(|&p| dot(p, way) + at);
                of.fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), v| {
                    (l.min(v), h.max(v))
                })
            };
            let (a, b) = (range(out.u, still[0]), range(out.v, still[1]));
            out.at = [out.at[0] - a.0, out.at[1] - b.0];
            out.scale = Some([
                (a.1 - a.0).max(1.0) / count[0],
                (b.1 - b.0).max(1.0) / count[1],
            ]);
        }
        out
    }

    pub fn usual(texture: &Texture, normal: P, point: P) -> Self {
        let seen = |p: P| uv64(texture, p, normal, 1.0);
        let start = seen(point);
        let step = [0, 1, 2].map(|axis| {
            let mut next = point;
            next[axis] += 1.0;
            let next = seen(next);
            [next[0] - start[0], next[1] - start[1]]
        });
        let way = |k: usize| {
            let way = step.map(|s| s[k]);
            less(way, times(normal, dot(way, normal)))
        };
        let (u, v) = (way(0), way(1));
        Self {
            u,
            v,
            at: [start[0] - dot(point, u), start[1] - dot(point, v)],
            scale: texture.fit.map(|_| [1.0; 2]),
        }
    }

    pub fn uv(&self, at: P, usual: f64) -> [f64; 2] {
        let [across, up] = self.scale.unwrap_or([usual; 2]);
        [
            (dot(at, self.u) + self.at[0]) / across,
            (dot(at, self.v) + self.at[1]) / up,
        ]
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Coat {
    pub emission: Option<u16>,
    pub name: String,
    pub skin: String,
    pub glows: Option<bool>,
    pub reflection: Option<u8>,
    pub roughness: Option<u8>,
    pub print: Option<Print>,
}

#[derive(Default)]
pub struct Coats {
    pub pieces: Vec<(Piece, Option<usize>)>,
    pub list: Vec<Coat>,
}

pub fn check(faces: &Faces, pieces: &[Piece]) -> Result<(), String> {
    let Some(name) = faces.keys().find(|n| !pieces.iter().any(|p| wears(p, n))) else {
        return Ok(());
    };
    let mut names: Vec<&str> = Vec::new();
    for piece in pieces {
        if !names.contains(&piece.name.as_str()) {
            names.push(&piece.name);
        }
    }
    Err(format!(
        "there is no side `{}`; it has {}",
        name.chars().take(40).collect::<String>(),
        names.join(", ")
    ))
}

pub fn worn<'a>(faces: &'a Faces, piece: &Piece) -> Option<(&'a String, &'a Dress)> {
    faces
        .get_key_value(&piece.name)
        .or_else(|| faces.iter().find(|(name, _)| wears(piece, name)))
}

impl Coats {
    pub fn named(&self) -> impl Iterator<Item = &Piece> {
        self.pieces.iter().map(|(piece, _)| piece)
    }

    pub fn new(faces: &Faces, texture: &Texture, pieces: &[Piece]) -> Self {
        let mut out = Self::default();
        for piece in pieces.iter().filter(|p| !p.ring.is_empty()) {
            let same = |(p, _): &&(Piece, Option<usize>)| {
                p.name == piece.name && p.lies(piece.normal, piece.ring[0])
            };
            let coat = if let Some((_, coat)) = out.pieces.iter().find(same) {
                *coat
            } else {
                worn(faces, piece).map(|(name, dress)| {
                    out.list.push(Coat {
                        emission: dress.emission,
                        name: name.clone(),
                        skin: dress.skin.clone(),
                        glows: dress.glows,
                        reflection: dress.reflection,
                        roughness: dress.roughness,
                        print: print(pieces, piece, texture, dress),
                    });
                    out.list.len() - 1
                })
            };
            out.pieces.push((piece.clone(), coat));
        }
        out
    }

    pub fn dressed(&self, poly: Vec<P>, normal: P) -> Vec<(Vec<P>, Option<usize>)> {
        let lies = |(p, _): &&(Piece, Option<usize>)| p.lies(normal, poly[0]);
        let on: Vec<&(Piece, Option<usize>)> = self.pieces.iter().filter(lies).collect();
        let Some((last, others)) = on.split_last() else {
            return vec![(poly, None)];
        };
        let last = last.1;
        let mut left = vec![poly];
        let mut out = Vec::new();
        if others.iter().any(|(_, coat)| *coat != last) {
            for (piece, coat) in others {
                for poly in std::mem::take(&mut left) {
                    let (inside, rest) = piece.over(poly);
                    if !inside.is_empty() {
                        out.push((inside, *coat));
                    }
                    left.extend(rest);
                }
            }
        }
        out.extend(left.into_iter().map(|poly| (poly, last)));
        out
    }
}

pub fn print(all: &[Piece], piece: &Piece, texture: &Texture, dress: &Dress) -> Option<Print> {
    let lay = dress.lay.as_ref()?;
    let mut whole = piece.whole.clone();
    if whole.is_empty() {
        let same = |p: &&Piece| p.name == piece.name && p.lies(piece.normal, piece.ring[0]);
        whole = all
            .iter()
            .filter(same)
            .flat_map(|p| p.ring.clone())
            .collect();
    }
    Some(Print::lay(texture, piece, &whole, lay))
}
