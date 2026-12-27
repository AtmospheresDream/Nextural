use super::light::Fitted;
use super::skins::Skins;
use crate::look::{Tint, rgb};
use crate::paint::stage::{Corner, Cube, Grid, Mesh};
use crate::ui::Ui;
use nxmap::{Geometry, Vertex};

const BARE: Tint = rgb(0x8a_90_94);

pub struct Piece {
    pub skin: String,
    pub first: usize,
    pub count: usize,
}

#[derive(Default)]
pub struct Draw {
    pub corners: Vec<Corner>,
    pub pieces: Vec<Piece>,
    pub from: Vec<From>,
}

#[derive(Clone, Copy)]
pub enum From {
    Level(usize),
    Mover(usize),
}

fn less(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i] - b[i])
}

pub fn normal([a, b, c]: [[f32; 3]; 3]) -> [f32; 3] {
    let (u, v) = (less(b, a), less(c, a));
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let long = n.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-9);
    n.map(|v| v / long)
}

fn shade(n: [f32; 3]) -> Tint {
    let light = 0.84 + n[1] * 0.16 + n[0].abs() * 0.08 - n[2].abs() * 0.06;
    let v = (light.clamp(0.0, 1.0) * 255.0) as u8;
    [v, v, v, 255]
}

pub fn turned([x, y, z, w]: [f32; 4], p: [f32; 3]) -> [f32; 3] {
    let cross = |a: [f32; 3], b: [f32; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let q = [x, y, z];
    let t = cross(q, p).map(|v| v * 2.0);
    let u = cross(q, t);
    [0, 1, 2].map(|i| p[i] + t[i] * w + u[i])
}

pub fn draw(geometry: &Geometry) -> Draw {
    let mut all: Vec<(&str, From, [Corner; 3])> = vec![];
    let mut put = |skin, from, corners: [Vertex; 3], at: &dyn Fn([f32; 3]) -> [f32; 3]| {
        let spots = corners.map(|c| at(c.at));
        let tint = shade(normal(spots));
        let made = [0, 1, 2].map(|i| Corner {
            at: spots[i],
            from: corners[i].uv,
            tint,
        });
        all.push((skin, from, made));
    };
    for face in &geometry.faces {
        for i in face.first..face.first + face.count {
            let i = i as usize;
            put(
                &face.texture,
                From::Level(i),
                geometry.mesh.corners(i),
                &|p| p,
            );
        }
    }
    for (n, moved) in geometry.movers.iter().enumerate() {
        let zone = &moved.zone;
        let at = |p| {
            let p = turned(zone.turn, p);
            [0, 1, 2].map(|i| p[i] + zone.at[i])
        };
        for i in 0..moved.mesh.triangles.len() {
            put(&zone.skin, From::Mover(n), moved.mesh.corners(i), &at);
        }
    }
    all.sort_by_key(|a| a.0);
    let mut out = Draw::default();
    for (skin, from, corners) in all {
        if out.pieces.last().is_none_or(|p| p.skin != skin) {
            out.pieces.push(Piece {
                skin: skin.into(),
                first: out.corners.len(),
                count: 0,
            });
        }
        out.corners.extend(corners);
        out.from.push(from);
        if let Some(last) = out.pieces.last_mut() {
            last.count += 3;
        }
    }
    out
}

#[derive(Default)]
pub struct Scene {
    mesh: Option<Mesh>,
    version: u64,
    lit: u64,
}

impl Scene {
    pub fn show(
        &mut self,
        ui: &Ui,
        grid: &Grid,
        (version, draw): (u64, &Draw),
        skins: Option<&mut Skins>,
        sky: Option<([f64; 3], &Cube)>,
        light: Option<&Fitted>,
    ) {
        if self.mesh.is_none() {
            self.mesh = Mesh::faces(&ui.gl).ok();
            (self.version, self.lit) = (0, 0);
        }
        let Some(mesh) = &mut self.mesh else {
            return;
        };
        if self.version != version {
            mesh.set_faces(&draw.corners);
            self.version = version;
        }
        if let Some(light) = light.filter(|l| l.version != self.lit) {
            mesh.set_lit(&light.corners);
            self.lit = light.version;
        }
        let glow = light.map(|l| l.image.raw());
        let mut skins = skins;
        ui.stage.solid(true);
        for piece in &draw.pieces {
            if let Some((eye, cube)) = sky.filter(|_| piece.skin == "sky") {
                let range = piece.first..piece.first + piece.count;
                ui.stage.sky(grid, eye, mesh, range, cube);
                continue;
            }
            let image = skins.as_mut().and_then(|s| s.get(&piece.skin));
            let tint = if image.is_some() { [255; 4] } else { BARE };
            let range = piece.first..piece.first + piece.count;
            ui.stage.lit_faces(grid, mesh, range, image, tint, glow);
        }
        ui.stage.solid(false);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn walls_of_a_room_look_into_the_room() {
        let plan = json!({"start": {"at": [0, 0, 0]}, "rooms": [{"name": "a", "min": [-256, 0, -256], "max": [256, 256, 256]}]});
        let made = draw(&nxmap::geometry(&plan));
        assert_eq!(
            made.pieces.iter().map(|p| p.count).sum::<usize>(),
            made.corners.len()
        );
        assert!(made.corners.len() >= 36);
        for corner in made.corners.as_chunks::<3>().0 {
            let spots = corner.map(|c| c.at);
            let n = normal(spots);
            let to_middle: f32 = (0..3)
                .map(|i| n[i] * ([0.0, 128.0, 0.0][i] - spots[0][i]))
                .sum();
            assert!(to_middle > 0.0, "{spots:?} {n:?}");
        }
    }

    #[test]
    fn a_quarter_turn_goes_the_right_way() {
        let half = std::f32::consts::FRAC_1_SQRT_2;
        let got = turned([0.0, half, 0.0, half], [0.0, 5.0, -10.0]);
        assert!(
            less(got, [-10.0, 5.0, 0.0]).iter().all(|v| v.abs() < 1e-4),
            "{got:?}"
        );
    }
}
