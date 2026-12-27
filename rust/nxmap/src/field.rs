use crate::map::{Map, Mesh, Vec3};
use crate::vector::{add, cross, dot, scaled, sub};

pub const COLUMN: f32 = 128.0;
pub const FLOOR: f32 = 0.63;
const PLACED_MAX: usize = 1 << 20;
const ENTRIES_MAX: usize = 1 << 24;

#[derive(Clone, Copy)]
pub struct Triangle {
    pub corners: [Vec3; 3],
    pub normal: Vec3,
    pub index: usize,
}

impl Triangle {
    pub(crate) fn new(corners: [Vec3; 3], index: usize) -> Option<Self> {
        let normal = cross(sub(corners[1], corners[0]), sub(corners[2], corners[0]));
        let size = length(normal);
        (size > 0.01).then(|| Self {
            corners,
            normal: scaled(normal, 1.0 / size),
            index,
        })
    }
}

pub struct Field {
    pub triangles: Vec<Triangle>,
    pub min: Vec3,
    pub max: Vec3,
    wide: usize,
    deep: usize,
    columns: Vec<Vec<u32>>,
    boxes: Vec<(Vec3, Vec3)>,
}

pub fn length(v: Vec3) -> f32 {
    dot(v, v).sqrt()
}

pub fn turned([x, y, z, w]: [f32; 4], v: Vec3) -> Vec3 {
    let axis = [x, y, z];
    let t = scaled(cross(axis, v), 2.0);
    add(v, add(scaled(t, w), cross(axis, t)))
}

pub fn placed_box(mesh: &Mesh, at: Vec3, turn: [f32; 4]) -> (Vec3, Vec3) {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for vertex in &mesh.vertices {
        let v = add(at, turned(turn, vertex.at));
        for axis in 0..3 {
            min[axis] = min[axis].min(v[axis]);
            max[axis] = max[axis].max(v[axis]);
        }
    }
    (min, max)
}

pub fn placed_triangles(mesh: &Mesh, at: Vec3, turn: [f32; 4], out: &mut Vec<Triangle>) {
    if out.len() + mesh.triangles.len() > PLACED_MAX {
        return;
    }
    for index in 0..mesh.triangles.len() {
        let corners = mesh.corners(index).map(|v| add(at, turned(turn, v.at)));
        out.extend(Triangle::new(corners, usize::MAX));
    }
}

pub fn passable(skin: &str, spec: &str) -> bool {
    skin.contains("nocol") || spec.contains("nocol")
}

impl Field {
    pub fn new(map: &Map) -> Self {
        let mut triangles = Vec::new();
        for s in &map.surfaces {
            if passable(&s.skin, &s.spec) {
                continue;
            }
            let end = s.first.saturating_add(s.count) as usize;
            for index in s.first as usize..end.min(map.mesh.triangles.len()) {
                let corners = map.mesh.corners(index).map(|v| v.at);
                triangles.extend(Triangle::new(corners, index));
            }
        }
        Self::sorted(triangles, map.mesh.min, map.mesh.max)
    }

    pub fn sealed(map: &Map) -> Self {
        let mut triangles = Self::new(map).triangles;
        for zone in map.zones_of("mover") {
            if let Some(mover) = map.mover(&zone.name)
                && !passable(&zone.skin, zone.text("extra"))
            {
                placed_triangles(&mover.mesh, zone.at, zone.turn, &mut triangles);
            }
        }
        Self::sorted(triangles, map.mesh.min, map.mesh.max)
    }

    pub fn sorted(triangles: Vec<Triangle>, min: Vec3, max: Vec3) -> Self {
        let cells = |axis: usize| (((max[axis] - min[axis]) / COLUMN) as usize + 1).max(1);
        let mut out = Self {
            wide: cells(0),
            deep: cells(2),
            columns: Vec::new(),
            boxes: triangles.iter().map(|t| bounds(&t.corners, 1.0)).collect(),
            triangles,
            min,
            max,
        };
        out.columns = vec![Vec::new(); out.wide * out.deep];
        let mut entries = 0;
        for i in 0..out.triangles.len() {
            let c = out.triangles[i].corners;
            let low = [0, 2].map(|a| c[0][a].min(c[1][a]).min(c[2][a]));
            let high = [0, 2].map(|a| c[0][a].max(c[1][a]).max(c[2][a]));
            let (x0, z0) = out.column(low[0], low[1]);
            let (x1, z1) = out.column(high[0], high[1]);
            entries += (x1 - x0 + 1) * (z1 - z0 + 1);
            if entries > ENTRIES_MAX {
                break;
            }
            for z in z0..=z1 {
                for x in x0..=x1 {
                    out.columns[z * out.wide + x].push(i as u32);
                }
            }
        }
        out
    }

    fn column(&self, x: f32, z: f32) -> (usize, usize) {
        let slot = |v: f32, axis: usize, n: usize| {
            (((v - self.min[axis]) / COLUMN).max(0.0) as usize).min(n - 1)
        };
        (slot(x, 0, self.wide), slot(z, 2, self.deep))
    }

    pub fn heights(&self, x: f32, z: f32) -> Vec<(f32, usize)> {
        let (cx, cz) = self.column(x, z);
        let mut out = Vec::new();
        for &i in &self.columns[cz * self.wide + cx] {
            let t = &self.triangles[i as usize];
            if t.normal[1].abs() < 0.02 {
                continue;
            }
            let [a, b, c] = t.corners;
            let side = |p: Vec3, q: Vec3| (q[0] - p[0]) * (z - p[2]) - (q[2] - p[2]) * (x - p[0]);
            let s = [side(a, b), side(b, c), side(c, a)];
            if s.iter().all(|&v| v >= 0.0) || s.iter().all(|&v| v <= 0.0) {
                let y = a[1] - (t.normal[0] * (x - a[0]) + t.normal[2] * (z - a[2])) / t.normal[1];
                out.push((y, i as usize));
            }
        }
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    }

    pub fn ray(&self, from: Vec3, to: Vec3) -> Option<f32> {
        let way = sub(to, from);
        let (low, high) = bounds(&[from, to], 0.0);
        let near =
            |(min, max): &(Vec3, Vec3)| (0..3).all(|a| min[a] <= high[a] && max[a] >= low[a]);
        let mut best: Option<f32> = None;
        let (mut x, mut z) = self.column(from[0], from[2]);
        let goal = self.column(to[0], to[2]);
        let steps = x.abs_diff(goal.0) + z.abs_diff(goal.1);
        for _ in 0..=steps {
            for &i in &self.columns[z * self.wide + x] {
                if near(&self.boxes[i as usize])
                    && let Some(part) = strike(&self.triangles[i as usize], from, way)
                    && best.is_none_or(|b| part < b)
                {
                    best = Some(part);
                }
            }
            let edge = |axis: usize, cell: usize| {
                if way[axis].abs() < 1e-6 {
                    return f32::INFINITY;
                }
                let next = cell as f32 + f32::from(way[axis] > 0.0);
                (self.min[axis] + next * COLUMN - from[axis]) / way[axis]
            };
            let (ex, ez) = (edge(0, x), edge(2, z));
            let near = ex.min(ez);
            if near > 1.0 || best.is_some_and(|b| b <= near) {
                break;
            }
            let moved = |cell: usize, axis: usize, n: usize| {
                if way[axis] > 0.0 {
                    (cell + 1).min(n - 1)
                } else {
                    cell.saturating_sub(1)
                }
            };
            if ex <= ez {
                x = moved(x, 0, self.wide);
            } else {
                z = moved(z, 2, self.deep);
            }
        }
        best
    }

    pub fn free(&self, from: Vec3, way: Vec3, range: f32) -> f32 {
        let to = add(from, scaled(way, range));
        self.ray(from, to).map_or(range, |part| part * range)
    }
}

fn bounds(points: &[Vec3], by: f32) -> (Vec3, Vec3) {
    let side =
        |a: usize, f: fn(f32, f32) -> f32, from: f32| points.iter().map(|p| p[a]).fold(from, f);
    (
        [0, 1, 2].map(|a| side(a, f32::min, f32::INFINITY) - by),
        [0, 1, 2].map(|a| side(a, f32::max, f32::NEG_INFINITY) + by),
    )
}

fn strike(t: &Triangle, from: Vec3, way: Vec3) -> Option<f32> {
    let slope = dot(t.normal, way);
    if slope >= -1e-9 {
        return None;
    }
    let part = dot(t.normal, sub(t.corners[0], from)) / slope;
    if !(-1e-4..=1.0).contains(&part) {
        return None;
    }
    let at = add(from, scaled(way, part));
    for i in 0..3 {
        let (p, q) = (t.corners[i], t.corners[(i + 1) % 3]);
        let edge = sub(q, p);
        if dot(cross(edge, sub(at, p)), t.normal) < -0.02 * length(edge) {
            return None;
        }
    }
    Some(part.max(0.0))
}
