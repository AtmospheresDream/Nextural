use super::scene::{Draw, From};
use crate::paint::stage::Grid;
use nxmap::{Geometry, Place, Stuff};
use std::collections::{BTreeMap, VecDeque};
use std::ops::Range;

type Point = [f64; 3];
type Rect = [f64; 4];
const SCREEN: Rect = [-1.01, -1.01, 1.01, 1.01];
const MAX_ROOMS: usize = 2048;

#[derive(Clone, Copy)]
struct Bounds(Point, Point);

impl Bounds {
    fn extend(&mut self, other: Self) {
        for i in 0..3 {
            self.0[i] = self.0[i].min(other.0[i]);
            self.1[i] = self.1[i].max(other.1[i]);
        }
    }

    fn contact(self, other: Self) -> Option<Self> {
        let a = [0, 1, 2].map(|i| self.0[i].max(other.0[i]) - 0.5);
        let b = [0, 1, 2].map(|i| self.1[i].min(other.1[i]) + 0.5);
        (0..3).all(|i| a[i] <= b[i]).then_some(Self(a, b))
    }

    fn distance(self, eye: Point) -> f64 {
        (0..3)
            .map(|i| (eye[i] - eye[i].clamp(self.0[i], self.1[i])).powi(2))
            .sum()
    }

    fn project(self, grid: &Grid) -> Option<Rect> {
        let mut rect = [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        let mut front = false;
        let mut behind = false;
        for bits in 0..8 {
            let at = [0, 1, 2].map(|i| {
                if bits & (1 << i) == 0 {
                    self.0[i]
                } else {
                    self.1[i]
                }
            });
            let dot = |k: usize| {
                f64::from(grid[12 + k])
                    + (0..3)
                        .map(|i| at[i] * f64::from(grid[4 * i + k]))
                        .sum::<f64>()
            };
            let w = dot(3);
            if w <= 0.0 {
                behind = true;
                continue;
            }
            front = true;
            if w < 1.0 {
                behind = true;
            }
            for i in 0..2 {
                let v = dot(i) / w;
                rect[i] = rect[i].min(v - 0.005);
                rect[i + 2] = rect[i + 2].max(v + 0.005);
            }
        }
        if !front {
            None
        } else if behind {
            Some(SCREEN)
        } else {
            intersect(SCREEN, rect)
        }
    }
}

fn intersect(a: Rect, b: Rect) -> Option<Rect> {
    let r = [
        a[0].max(b[0]),
        a[1].max(b[1]),
        a[2].min(b[2]),
        a[3].min(b[3]),
    ];
    (r[0] <= r[2] && r[1] <= r[3]).then_some(r)
}

struct Room {
    bounds: Bounds,
    links: Vec<(usize, Bounds)>,
}

pub struct Batch {
    pub piece: usize,
    pub key: u64,
    pub corners: Range<usize>,
    bounds: Bounds,
    room: Option<usize>,
}

#[derive(Default)]
pub struct Rooms {
    rooms: Vec<Room>,
    batches: Vec<Batch>,
    walls: Vec<Bounds>,
    movers: Vec<Bounds>,
    pub busiest: Option<Place>,
}

#[derive(Default)]
pub struct View {
    seen: Vec<Option<Rect>>,
    pub batches: Vec<usize>,
}

impl Rooms {
    pub fn new(geometry: &Geometry, draw: &Draw) -> Self {
        let mut bounds = BTreeMap::<Place, Bounds>::new();
        for s in geometry.solids.iter().filter(|s| s.stuff == Stuff::Air) {
            let b = Bounds(s.min, s.max);
            bounds
                .entry(s.place)
                .and_modify(|old| old.extend(b))
                .or_insert(b);
        }
        let mut counts = BTreeMap::<Place, u32>::new();
        for face in &geometry.faces {
            if face.air.list == "rooms" && !face.spec.contains("novis") {
                *counts.entry(face.air).or_default() += face.count;
            }
        }
        let busiest = counts
            .into_iter()
            .max_by_key(|&(_, n)| n)
            .filter(|&(_, n)| n >= 2500)
            .map(|(place, _)| place);
        let mut out = Self {
            busiest,
            ..Self::default()
        };
        let mut ids = BTreeMap::new();
        for part in geometry.mesh.triangles.chunks(64) {
            let mut b = Bounds([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
            for &k in part.iter().flatten() {
                let at = geometry.mesh.vertices[k as usize].at.map(f64::from);
                b.extend(Bounds(at, at));
            }
            out.walls.push(b);
        }
        for moved in &geometry.movers {
            let mut b = Bounds([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
            for vertex in &moved.mesh.vertices {
                let p = super::scene::turned(moved.zone.turn, vertex.at);
                let at = [0, 1, 2].map(|k| f64::from(p[k] + moved.zone.at[k]));
                b.extend(Bounds(at, at));
            }
            out.movers.push(b);
        }
        let open_boundary = geometry
            .faces
            .iter()
            .any(|face| face.spec.contains("novis") && face.place == face.air);
        if !open_boundary && bounds.len() <= MAX_ROOMS {
            let mut links = 0;
            for (place, bounds) in bounds {
                let i = out.rooms.len();
                let mut room = Room {
                    bounds,
                    links: vec![],
                };
                for (j, other) in out.rooms.iter_mut().enumerate() {
                    if let Some(portal) = bounds.contact(other.bounds) {
                        room.links.push((j, portal));
                        other.links.push((i, portal));
                        links += 1;
                    }
                }
                if links > 32768 {
                    ids.clear();
                    out.rooms.clear();
                    break;
                }
                ids.insert(place, i);
                out.rooms.push(room);
            }
        }
        for (piece, p) in draw.pieces.iter().enumerate() {
            let mut first = p.first;
            while first < p.first + p.count {
                let owner = |i: usize| match draw.from[i / 3] {
                    From::Level(t) => geometry
                        .face(t as u32)
                        .and_then(|f| ids.get(&f.air))
                        .copied(),
                    _ => None,
                };
                let room = owner(first);
                let mut end = first + 3;
                while end < p.first + p.count
                    && owner(end) == room
                    && (room.is_some() || end - first < 768)
                {
                    end += 3;
                }
                let at = draw.corners[first].at.map(f64::from);
                let mut bounds = Bounds(at, at);
                for c in &draw.corners[first + 1..end] {
                    let at = c.at.map(f64::from);
                    bounds.extend(Bounds(at, at));
                }
                use std::hash::{DefaultHasher, Hasher};
                let mut fingerprint = DefaultHasher::new();
                fingerprint.write(crate::paint::bytes(&draw.corners[first..end]));
                out.batches.push(Batch {
                    key: fingerprint.finish(),
                    piece,
                    corners: first..end,
                    bounds,
                    room,
                });
                first = end;
            }
        }
        out
    }

    pub fn keys(&self) -> impl Iterator<Item = u64> + '_ {
        self.batches.iter().map(|b| b.key)
    }

    pub fn batch(&self, id: usize) -> &Batch {
        &self.batches[id]
    }

    pub fn hits(&self, moving: bool, id: usize, from: Point, ray: Point) -> bool {
        let bounds = if moving { &self.movers } else { &self.walls };
        let Some(b) = bounds.get(id) else {
            return true;
        };
        let min = b.0.map(|x| x - 0.01);
        let max = b.1.map(|x| x + 0.01);
        (0..3).all(|i| from[i] >= min[i] && from[i] <= max[i])
            || super::pick::through(min, max, from, ray).is_some()
    }

    fn through(&self, grid: &Grid, eye: Point) -> Vec<Option<Rect>> {
        let mut seen = vec![None; self.rooms.len()];
        let mut todo = VecDeque::new();
        for (i, r) in self.rooms.iter().enumerate() {
            if r.bounds.distance(eye) <= 1.0 {
                seen[i] = Some(SCREEN);
                todo.push_back(i);
            }
        }
        if todo.is_empty() {
            return vec![];
        }
        let mut work = 0;
        while let Some(i) = todo.pop_front() {
            for &(next, gate) in &self.rooms[i].links {
                work += 1;
                if work > 16384 {
                    return vec![];
                }
                if seen[next] == Some(SCREEN) {
                    continue;
                }
                let Some(open) = gate.project(grid).and_then(|r| intersect(seen[i]?, r)) else {
                    continue;
                };
                let union = seen[next].map_or(open, |r| {
                    [
                        r[0].min(open[0]),
                        r[1].min(open[1]),
                        r[2].max(open[2]),
                        r[3].max(open[3]),
                    ]
                });
                if seen[next] != Some(union) {
                    seen[next] = Some(union);
                    todo.push_back(next);
                }
            }
        }
        seen
    }

    pub fn view(&self, grid: &Grid, eye: Point) -> View {
        let seen = self.through(grid, eye);
        let batches = self
            .batches
            .iter()
            .enumerate()
            .filter_map(|(id, b)| {
                let clip = match b.room.and_then(|r| seen.get(r)) {
                    Some(Some(rect)) => *rect,
                    Some(None) => return None,
                    None => SCREEN,
                };
                intersect(clip, b.bounds.project(grid)?)?;
                Some(id)
            })
            .collect();
        View { seen, batches }
    }

    pub fn model(&self, view: &View, grid: &Grid, min: Point, max: Point) -> bool {
        let b = Bounds(min, max);
        let Some(rect) = b.project(grid) else {
            return false;
        };
        if rect[2] - rect[0] < 0.011 && rect[3] - rect[1] < 0.011 {
            return false;
        }
        view.seen.is_empty()
            || view.seen.iter().zip(&self.rooms).any(|(seen, r)| {
                seen.is_some_and(|s| intersect(s, rect).is_some() && r.bounds.contact(b).is_some())
            })
    }
}

impl Batch {
    pub fn distance(&self, eye: Point) -> f64 {
        self.bounds.distance(eye)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::area;
    use crate::parts::space::Shared;
    use serde_json::json;

    fn camera(at: Point) -> Grid {
        Shared {
            at,
            yaw: 0.,
            pitch: 0.,
        }
        .grid(area(0., 0., 1024., 768.))
    }

    #[test]
    fn the_view_reaches_through_a_door_but_not_a_separate_room() {
        let plan = json!({"rooms":[
            {"name":"a","min":[-512,0,128],"max":[512,256,512]},
            {"name":"b","min":[-512,0,-512],"max":[512,256,0]},
            {"name":"c","min":[-512,0,-1024],"max":[512,256,-640]}],
            "doors":[{"from":"a","to":"b","width":256}]});
        let g = nxmap::geometry(&plan);
        let d = super::super::scene::draw(&g);
        let rooms = &d.rooms;
        for at in [
            [0., 120., 400.],
            [0., 120., 128.],
            [0., 120., 64.],
            [0., 120., 0.],
        ] {
            let grid = camera(at);
            let v = rooms.view(&grid, at);
            assert!(!v.seen.is_empty());
            assert!(rooms.model(&v, &grid, [-10., 0., -300.], [10., 180., -200.]));
            assert!(!rooms.model(&v, &grid, [-10., 0., -900.], [10., 180., -800.]));
            assert!(!v.batches.is_empty());
            for &id in &v.batches {
                let batch = &rooms.batches[id];
                let s = &d.from[batch.corners.start / 3..batch.corners.end / 3];
                for origin in s {
                    if let From::Level(i) = origin {
                        assert_ne!(
                            g.face(*i as u32).map(|f| f.air),
                            Some(Place::row("rooms", 2))
                        );
                    }
                }
            }
        }
        let outside = [0., 120., 768.];
        let grid = camera(outside);
        let v = rooms.view(&grid, outside);
        assert!(v.seen.is_empty());
        assert!(rooms.model(&v, &grid, [-10., 0., -900.], [10., 180., -800.]));
    }

    #[test]
    fn an_invisible_wall_cannot_hide_the_room_beyond() {
        let plan = json!({"rooms":[
            {"name":"a","min":[-512,0,128],"max":[512,256,512]},
            {"name":"b","min":[-512,0,-512],"max":[512,256,0]}],
            "surfaces":[{"min":[-520,-10,120],"max":[520,266,136],"side":"wall","spec":"novis"}]});
        let g = nxmap::geometry(&plan);
        assert!(g.faces.iter().any(|f| f.spec.contains("novis")));
        let d = super::super::scene::draw(&g);
        let at = [0., 120., 400.];
        let grid = camera(at);
        let v = d.rooms.view(&grid, at);
        assert!(
            d.rooms
                .model(&v, &grid, [-10., 0., -300.], [10., 180., -200.])
        );
    }

    #[test]
    fn a_second_opening_outside_the_first_cannot_be_seen() {
        let grid = camera([0.; 3]);
        let near = Bounds([-1., -1., -10.], [1., 1., -9.]);
        let far = Bounds([6., -1., -20.], [7., 1., -19.]);
        assert!(
            near.project(&grid)
                .zip(far.project(&grid))
                .is_some_and(|(a, b)| intersect(a, b).is_none())
        );
        assert_eq!(Bounds([-2.; 3], [2.; 3]).project(&grid), Some(SCREEN));
        assert_eq!(Bounds([1.; 3], [2.; 3]).project(&grid), None);
    }

    #[test]
    fn indexed_selection_preserves_the_original_hits() {
        use crate::live::Shape;
        let plan = json!({"rooms":[{"name":"a","min":[-512,0,-512],"max":[512,384,512]}],
            "pillars":[{"at":[0,0,-100],"height":288,"radius":64,"sides":16}]});
        let g = nxmap::geometry(&plan);
        let indexed = Shape {
            draw: super::super::scene::draw(&g),
            geometry: g.clone(),
            ..Shape::default()
        };
        let plain = Shape {
            geometry: g,
            ..Shape::default()
        };
        for i in -30..31 {
            let hit =
                |s| super::super::pick::wall(s, [0., 150., 256.], [f64::from(i) / 10., 0., -1.]);
            assert_eq!(hit(&indexed), hit(&plain));
        }
    }
}
