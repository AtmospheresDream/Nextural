use crate::map::{Mesh, Vec3};
use crate::trace::Scene;
use crate::vector::{add, cross, dot, scaled, sub};

#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct Light {
    pub at: Vec3,
    pub reach: f32,
    pub colour: Vec3,
    pub direction: Vec3,
    pub cone: f32,
}

#[derive(Clone, Copy)]
#[repr(C)]
pub struct Corner {
    pub at: Vec3,
    pub uv: [f32; 2],
    pub face: u32,
    pub colour: Vec3,
}

pub struct World {
    mesh: Mesh,
    scene: Scene,
    image: Option<crate::Image>,
    corners: Vec<Corner>,
    faces: Vec<([Vec3; 3], Vec3, f32, u32)>,
    shadows: Vec<Shadow>,
    parts: Vec<Polygon>,
    next: Vec<Polygon>,
    last_quality: u8,
    last_lights: Vec<Light>,
    facing: Vec<Facing>,
}

struct Facing {
    light: Vec3,
    normal: Vec3,
    distance: f32,
    hidden: bool,
}

impl Facing {
    fn behind(&self, eye: Vec3) -> bool {
        (dot(sub(eye, self.light), self.normal) - self.distance) * self.distance > 0.
    }
}

fn unit(v: Vec3) -> Vec3 {
    scaled(v, 1.0 / dot(v, v).sqrt().max(1e-12))
}

fn closest([a, b, c]: [Vec3; 3], p: Vec3, n: Vec3) -> Vec3 {
    let mut best = a;
    let mut distance = f32::INFINITY;
    let mut inside = true;
    for (start, end) in [(a, b), (b, c), (c, a)] {
        let way = sub(end, start);
        let offset = sub(p, start);
        inside &= dot(cross(way, offset), n) >= 0.0;
        let point = add(
            start,
            scaled(
                way,
                (dot(way, offset) / dot(way, way).max(1e-12)).clamp(0.0, 1.0),
            ),
        );
        let d = sub(point, p);
        if dot(d, d) < distance {
            best = point;
            distance = dot(d, d);
        }
    }
    if inside {
        sub(p, scaled(n, dot(sub(p, a), n)))
    } else {
        best
    }
}
#[derive(Clone, Copy)]
struct Plane(Vec3, f32);

impl Plane {
    fn side(self, p: Vec3) -> f32 {
        dot(self.0, p) - self.1
    }
}

#[derive(Clone, Copy, Default)]
struct Polygon {
    points: [Vec3; 24],
    len: usize,
}

impl Polygon {
    fn push(&mut self, p: Vec3) {
        if self.len < self.points.len() {
            self.points[self.len] = p;
            self.len += 1;
        }
    }
    fn all(&self) -> &[Vec3] {
        &self.points[..self.len]
    }
    fn split(&self, plane: Plane) -> (Self, Self) {
        let mut halves = [Self::default(); 2];
        if self.len < 3 || self.len >= 24 {
            return (halves[0], halves[1]);
        }
        let mut a = self.points[self.len - 1];
        let mut da = plane.side(a);
        for &b in self.all() {
            let db = plane.side(b);
            if (da < 0.0) != (db < 0.0) {
                let cut = add(a, scaled(sub(b, a), da / (da - db)));
                for half in &mut halves {
                    half.push(cut);
                }
            }
            halves[usize::from(db < 0.0)].push(b);
            a = b;
            da = db;
        }
        (halves[0], halves[1])
    }
}

struct Shadow([Plane; 4]);
impl Shadow {
    fn new([a, b, c]: [Vec3; 3]) -> Option<Self> {
        let n = unit(cross(sub(b, a), sub(c, a)));
        let depth = dot(n, a);
        if depth.abs() < 0.01 {
            return None;
        }
        let edge = |a, b, c| {
            let n = unit(cross(a, b));
            Plane(scaled(n, dot(n, c).signum()), 0.0)
        };
        Some(Self([
            Plane(scaled(n, depth.signum()), depth.abs() + 0.05),
            edge(a, b, c),
            edge(b, c, a),
            edge(c, a, b),
        ]))
    }

    fn misses(&self, poly: &Polygon) -> bool {
        self.0
            .iter()
            .any(|p| poly.all().iter().all(|&v| p.side(v) <= 0.0))
    }
    fn remove(&self, mut poly: Polygon, out: &mut Vec<Polygon>) {
        if self.misses(&poly) {
            out.push(poly);
            return;
        }
        for &plane in &self.0 {
            let (inside, outside) = poly.split(plane);
            if outside.len >= 3 {
                out.push(outside);
            }
            if inside.len < 3 {
                break;
            }
            poly = inside;
        }
    }
}

fn axis(direction: Vec3) -> Vec3 {
    unit(cross(
        direction,
        if direction[1].abs() < 0.9 {
            [0., 1., 0.]
        } else {
            [1., 0., 0.]
        },
    ))
}

impl World {
    pub fn new(mesh: Mesh) -> Self {
        let scene = Scene::coloured(
            (0..mesh.triangles.len()).map(|i| (mesh.corners(i).map(|v| v.at), false, [1.0; 3])),
            false,
        );
        Self {
            mesh,
            scene,
            image: None,
            corners: Vec::with_capacity(16384),
            faces: Vec::with_capacity(1024),
            shadows: Vec::with_capacity(1024),
            parts: Vec::with_capacity(128),
            next: Vec::with_capacity(128),
            last_quality: 0,
            last_lights: Vec::new(),
            facing: Vec::new(),
        }
    }

    pub fn draw(&mut self, lights: &[Light], quality: u8) -> &[Corner] {
        self.view(lights, quality, None)
    }

    fn view(&mut self, lights: &[Light], quality: u8, eye: Option<Vec3>) -> &[Corner] {
        let cap = match quality {
            1 => 2,
            2 => 4,
            3 => 8,
            _ => return &[],
        };
        let lights = &lights[..lights.len().min(cap)];
        if let Some(eye) = eye
            && self.last_quality == quality
            && self.last_lights == lights
            && self
                .facing
                .iter()
                .all(|face| face.behind(eye) == face.hidden)
        {
            return &self.corners;
        }
        self.last_quality = if eye.is_some() { quality } else { 0 };
        self.last_lights.clear();
        self.last_lights.extend_from_slice(lights);
        self.facing.clear();
        self.corners.clear();
        for light in lights {
            let p = light.at;
            let r = light.reach;
            if !(1.0..=4096.0).contains(&r)
                || !p.iter().chain(&light.direction).all(|v| v.is_finite())
                || !light.colour.iter().all(|v| (0.0..=16.0).contains(v))
            {
                continue;
            }
            self.faces.clear();
            self.shadows.clear();
            let mut budget = 4096;
            self.scene.nearby(p, r, |i| {
                budget -= 1;
                let points = self.mesh.corners(i).map(|v| sub(v.at, p));
                let [a, b, c] = points;
                let n = unit(cross(sub(b, a), sub(c, a)));
                let d = dot(n, a);
                if d.abs() > 0.01 && d.abs() < r {
                    let near = closest(points, [0.; 3], n);
                    if dot(near, near) < r * r {
                        self.faces.push((points, n, d, i as u32));
                        if let Some(shadow) = Shadow::new(points) {
                            self.shadows.push(shadow);
                        }
                    }
                }
                budget > 0 && self.faces.len() < 1024
            });
            if budget == 0 || self.faces.len() == 1024 {
                continue;
            }
            let mut cuts = if quality == 3 { 262144 } else { 65536 };
            let aim = unit(light.direction);
            let side = axis(aim);
            let up = cross(side, aim);
            let cone = if light.cone > 0.0 && dot(aim, aim) > 0.9 {
                light.cone.clamp(5.0, 85.0).to_radians().tan()
            } else {
                0.0
            };
            for &(points, n, d, index) in &self.faces {
                if let Some(eye) = eye {
                    let mut face = Facing {
                        light: p,
                        normal: n,
                        distance: d,
                        hidden: false,
                    };
                    let hidden = face.behind(eye);
                    face.hidden = hidden;
                    self.facing.push(face);
                    if hidden {
                        continue;
                    }
                }
                let u = axis(n);
                let v = cross(n, u);
                let left = 1.0 - d * d / (r * r);
                let width = (r * left.sqrt()).max(0.001);
                let scale = 0.5 / width;
                let mut face = Polygon::default();
                for a in points {
                    face.push(a);
                }
                for way in [u, v, scaled(u, -1.), scaled(v, -1.)] {
                    if face.all().iter().any(|&point| dot(point, way) < -width) {
                        face = face.split(Plane(way, -width)).0;
                    }
                }
                if face.len >= 4 && quality < 3 {
                    for way in [add(u, v), sub(u, v), sub(v, u), scaled(add(u, v), -1.)] {
                        let edge = -width * 1.305;
                        if face.all().iter().any(|&point| dot(point, way) < edge) {
                            face = face.split(Plane(way, edge)).0;
                        }
                    }
                }
                if cone > 0.0 {
                    for i in 0..8 {
                        let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                        face = face
                            .split(Plane(
                                add(scaled(aim, cone), add(scaled(side, s), scaled(up, c))),
                                0.,
                            ))
                            .0;
                    }
                }
                if face.len < 3 {
                    continue;
                }
                if quality < 3 {
                    for shadow in &self.shadows {
                        if cuts == 0 || face.len < 3 {
                            break;
                        }
                        cuts -= 1;
                        if shadow.misses(&face) {
                            continue;
                        }
                        let depth = shadow.0[0];
                        if face.all().iter().any(|&p| {
                            depth.side(p) > 0.
                                && shadow.0[1..].iter().all(|way| way.side(p) >= -0.02)
                        }) {
                            if face.all().iter().all(|&q| depth.side(q) > 0.) {
                                let mut blocker = usize::MAX;
                                let centre = scaled(
                                    face.all().iter().copied().fold([0.; 3], add),
                                    0.999 / face.len as f32,
                                );
                                if self.scene.blocked(p, add(p, centre), &mut blocker)
                                    || face.all().iter().all(|&q| {
                                        shadow.0[1..].iter().all(|way| way.side(q) >= -0.02)
                                    })
                                {
                                    face.len = 0;
                                }
                            } else {
                                face = face.split(depth).1;
                            }
                        }
                    }
                    if face.len < 3 {
                        continue;
                    }
                }
                self.parts.clear();
                self.parts.push(face);
                if quality == 3 {
                    for shadow in &self.shadows {
                        if cuts == 0 {
                            break;
                        }
                        cuts -= 1;
                        if shadow.misses(&face) {
                            continue;
                        }
                        self.next.clear();
                        for poly in self.parts.drain(..) {
                            if cuts == 0 || self.next.len() > 120 {
                                break;
                            }
                            cuts -= 1;
                            shadow.remove(poly, &mut self.next);
                        }
                        std::mem::swap(&mut self.parts, &mut self.next);
                        if self.parts.is_empty() {
                            break;
                        }
                    }
                }
                if cuts == 0 {
                    break;
                }
                let colour = scaled(light.colour, left * left);
                for poly in &self.parts {
                    for tri in poly.all()[1..].windows(2) {
                        if self.corners.len() + 3 > 16384 {
                            return &self.corners;
                        }
                        self.corners
                            .extend([poly.points[0], tri[0], tri[1]].map(|q| Corner {
                                at: add(q, p),
                                face: index,
                                uv: [0.5 + dot(q, u) * scale, 0.5 + dot(q, v) * scale],
                                colour,
                            }));
                    }
                }
            }
        }
        &self.corners
    }
}

#[unsafe(no_mangle)]
extern "C" fn nx_moving_world(data: *const u8, len: usize) -> *mut World {
    if data.is_null() || len > 32 << 20 {
        return std::ptr::null_mut();
    }
    let Ok(mesh) = nxparse::content::level_mesh(unsafe { std::slice::from_raw_parts(data, len) })
    else {
        return std::ptr::null_mut();
    };
    Box::into_raw(Box::new(World::new(crate::map::mesh(&mesh))))
}

#[unsafe(no_mangle)]
extern "C" fn nx_moving_draw(
    world: &mut World,
    lights: *const Light,
    count: usize,
    quality: u8,
    eye: &Vec3,
    n: &mut usize,
) -> *const Corner {
    *n = 0;
    if lights.is_null() || count > 8 {
        return std::ptr::null();
    }
    let points = world.view(
        unsafe { std::slice::from_raw_parts(lights, count) },
        quality,
        Some(*eye),
    );
    *n = points.len();
    points.as_ptr()
}

#[unsafe(no_mangle)]
extern "C" fn nx_moving_free(world: *mut World) {
    if !world.is_null() {
        drop(unsafe { Box::from_raw(world) });
    }
}

fn receiver_tint(rgb: Vec3) -> Vec3 {
    let peak = rgb.into_iter().fold(0.04, f32::max);
    let gain = 1. / peak.sqrt().max(peak);
    rgb.map(|v| 0.16 + 0.68 * v * gain)
}

impl World {
    pub fn sample(&self, image: &crate::Image, at: Vec3, lights: &[Light]) -> [Vec3; 2] {
        self.sample_with(image, at, lights, None)
    }

    pub fn sample_with(
        &self,
        image: &crate::Image,
        at: Vec3,
        lights: &[Light],
        reflections: Option<&crate::reflection::Reflections>,
    ) -> [Vec3; 2] {
        let baked = reflections
            .filter(|map| map.quality >= 2)
            .and_then(|map| map.receiver(at));
        self.with_sources(at, lights, baked.unwrap_or_else(|| self.nearby(image, at)))
    }

    fn nearby(&self, image: &crate::Image, at: Vec3) -> [Vec3; 2] {
        let mut tint = [0.; 3];
        let mut direction = [0.; 3];
        let mut weight = 0.;
        for i in 0..6 {
            let mut dir = [0.; 3];
            dir[i % 3] = if i < 3 { 1. } else { -1. };
            let delta = scaled(dir, 4096.);
            let Some(hit) = self.scene.hit(at, add(at, delta)) else {
                continue;
            };
            let [a, b, c] = self.mesh.corners(hit.source);
            let ab = sub(b.at, a.at);
            let ac = sub(c.at, a.at);
            let ap = sub(add(at, scaled(delta, hit.part)), a.at);
            let normal = cross(ab, ac);
            let area = dot(normal, normal).max(1e-12);
            let u = dot(cross(ap, ac), normal) / area;
            let v = dot(cross(ab, ap), normal) / area;
            let uv = [0, 1]
                .map(|j| a.light_uv[j] * (1. - u - v) + b.light_uv[j] * u + c.light_uv[j] * v);
            let pixel = image.near(uv);
            let w = 1. / (0.075 + hit.part);
            let rgb = [0, 1, 2].map(|j| f32::from(pixel[j]) / 255.);
            direction = add(direction, scaled(dir, w * dot(rgb, [0.3, 0.59, 0.11])));
            tint = add(tint, scaled(rgb, w));
            weight += w;
        }
        if weight > 0. {
            tint = scaled(tint, 1. / weight);
            direction = scaled(direction, 1. / weight);
        }
        [tint, direction]
    }

    fn with_sources(
        &self,
        at: Vec3,
        lights: &[Light],
        [mut tint, mut direction]: [Vec3; 2],
    ) -> [Vec3; 2] {
        let mut last = usize::MAX;
        for light in lights.iter().take(8) {
            let d = sub(light.at, at);
            let q = dot(d, d) / (light.reach * light.reach);
            if q >= 1. || self.scene.blocked(at, light.at, &mut last) {
                continue;
            }
            let way = unit(d);
            if light.cone > 0.
                && q > 0.002
                && -dot(light.direction, way) < light.cone.to_radians().cos()
            {
                continue;
            }
            let rgb = scaled(light.colour, (1. - q) * (1. - q));
            tint = add(tint, rgb);
            direction = add(direction, scaled(way, dot(rgb, [0.3, 0.59, 0.11])));
        }
        [receiver_tint(tint), unit(direction)]
    }
}

#[unsafe(no_mangle)]
extern "C" fn nx_moving_image(world: &mut World, data: *const u8, len: usize) {
    if data.is_null() || len > 64 << 20 {
        return;
    }
    let bytes = unsafe { std::slice::from_raw_parts(data, len) };
    if bytes
        .get(16..24)
        .is_some_and(|wh| wh.as_chunks::<4>().0.iter().all(|v| *v <= [0, 0, 16, 0]))
    {
        world.image = crate::Image::decode(bytes);
    }
}

#[unsafe(no_mangle)]
extern "C" fn nx_moving_sample(
    world: &World,
    mirrors: Option<&crate::ffi::Mirrors>,
    at: &Vec3,
    lights: *const Light,
    count: usize,
    out: &mut [Vec3; 2],
) -> i32 {
    let Some(image) = &world.image else {
        return 0;
    };
    if count > 8 || lights.is_null() || !at.iter().all(|v| v.is_finite()) {
        return 0;
    }
    let lights = unsafe { std::slice::from_raw_parts(lights, count) };
    *out = world.sample_with(image, *at, lights, mirrors.map(|m| &m.map));
    1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Vertex;

    #[test]
    fn bright_rooms_keep_their_colour_on_moving_objects() {
        for rgb in [[0.74, 0.46, 0.43], [0.39, 0.49, 0.69], [1.5, 1., 2.]] {
            let tint = receiver_tint(rgb);
            assert!(tint.iter().all(|v| (0.16..=0.85).contains(v)));
            for i in 1..3 {
                assert!(((tint[i] - 0.16) / (tint[0] - 0.16) - rgb[i] / rgb[0]).abs() < 1e-5);
            }
        }
        assert!(receiver_tint([0.3; 3])[0] < receiver_tint([0.6; 3])[0]);
        assert_eq!(receiver_tint([0.; 3]), [0.16; 3]);
    }

    #[test]
    fn a_baked_receiver_keeps_moving_light_and_its_shadow() {
        let at = [15., 20., 0.];
        let baked = [[0.05, 0.09, 0.43], [0., 0.2, 0.]];
        let mut light = source();
        light.colour = [0.9, 0., 0.];
        let world = room(false);
        let base = world.with_sources(at, &[], baked);
        assert_eq!(base[0], receiver_tint(baked[0]));
        assert_eq!(base[1], [0., 1., 0.]);
        let lit = world.with_sources(at, &[light], baked);
        assert!(lit[0][0] > base[0][0]);
        assert!(lit[1][0] < 0. && lit[1][1] > 0.);
        assert_eq!(room(true).with_sources(at, &[light], baked), base);
    }

    #[test]
    fn absent_directions_keep_the_lightmap_sample() {
        let mut world = room(false);
        let image = crate::Image {
            width: 1,
            height: 1,
            pixels: vec![[184, 88, 47, 255]],
        };
        let at = [10., 20., 0.];
        let expected = world.sample(&image, at, &[]);
        assert!(expected[0][0] > expected[0][1]);
        let map = crate::reflection::Reflections::default();
        assert_eq!(world.sample_with(&image, at, &[], Some(&map)), expected);
        world.image = Some(image);
        let mut got = [[0.; 3]; 2];
        assert_eq!(
            nx_moving_sample(&world, None, &at, [].as_ptr(), 0, &mut got),
            1
        );
        assert_eq!(got, expected);
    }

    fn room(wall: bool) -> World {
        let mut m = Mesh::default();
        let mut quad = |points: [Vec3; 4]| {
            let i = m.vertices.len() as u32;
            m.vertices.extend(points.map(|at| Vertex {
                at,
                uv: [0.; 2],
                light_uv: [0.; 2],
                color: [255; 4],
            }));
            m.triangles.extend([[i, i + 1, i + 2], [i, i + 2, i + 3]]);
        };
        quad([
            [-100., 0., -100.],
            [100., 0., -100.],
            [100., 0., 100.],
            [-100., 0., 100.],
        ]);
        if wall {
            quad([
                [0., 0., -100.],
                [0., 0., 100.],
                [0., 100., 100.],
                [0., 100., -100.],
            ]);
        }
        World::new(m)
    }

    fn source() -> Light {
        Light {
            at: [-20., 20., 0.],
            reach: 80.,
            colour: [1.; 3],
            direction: [0.; 3],
            cone: 0.,
        }
    }

    #[test]
    fn reuse_lit_faces_only_while_the_eye_stays_on_the_same_side() {
        let mut map = room(false);
        let mut light = source();
        let above = Some([10., 50., 0.]);
        let below = Some([10., -50., 0.]);
        let n = map.view(&[light], 2, above).len();
        assert!(n > 0);
        assert_eq!(map.view(&[light], 2, Some([20., 60., 0.])).len(), n);
        assert!(map.view(&[light], 2, below).is_empty());
        assert_eq!(map.view(&[light], 2, above).len(), n);
        light.colour[0] = 0.;
        assert!(
            map.view(&[light], 2, above)
                .iter()
                .all(|v| v.colour[0] == 0.)
        );
        light.at[1] = -20.;
        assert!(map.view(&[light], 2, above).is_empty());
        assert!(!map.draw(&[light], 2).is_empty());
        assert!(map.view(&[light], 2, above).is_empty());
    }

    #[test]
    fn wall_cuts_a_single_floor_in_two() {
        let mut map = room(true);
        for s in [-1., 1.] {
            let light = Light {
                at: [20. * s, 20., 0.],
                ..source()
            };
            let v = map.draw(&[light], 2);
            assert!(!v.is_empty());
            assert!(v.iter().any(|v| v.at[1] > 5.));
            assert!(v.iter().any(|v| v.at[0] * s > 10.));
            assert!(v.iter().all(|v| v.at[0] * s >= -0.1));
        }
    }

    #[test]
    fn turning_a_cone_changes_the_floor() {
        let mut map = room(false);
        let mut l = Light {
            cone: 32.,
            direction: [0., -1., 0.],
            ..source()
        };
        let points = map.draw(&[l], 2);
        assert!(!points.is_empty());
        assert!(points.iter().all(|p| (p.at[0] + 20.).abs() < 14.));
        l.direction[1] = 1.;
        assert!(map.draw(&[l], 2).is_empty());
    }

    #[test]
    fn bounded_count_and_invalid_sources() {
        let mut map = room(false);
        for (quality, n) in [(0, 0), (1, 2), (2, 4), (3, 8)] {
            let one = map.draw(&[source()], quality).len();
            assert_eq!(one > 0, quality > 0);
            assert_eq!(map.draw(&[source(); 1000], quality).len(), one * n);
        }
        assert!(
            map.draw(
                &[Light {
                    reach: f32::INFINITY,
                    ..source()
                }],
                2
            )
            .is_empty()
        );
        assert!(map.draw(&[], 2).is_empty());
    }
}
