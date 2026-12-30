use super::light::Fitted;
use super::skins::Skins;
use crate::look::{Tint, rgb};
use crate::paint::stage::{Corner, Cube, Grid, Mesh, Pass};
use crate::ui::Ui;
use nxmap::{Geometry, Vertex};

#[path = "scene_moving.rs"]
pub(super) mod moving;

const BARE: Tint = rgb(0x8a_90_94);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Material {
    pass: Pass,
    bright: bool,
    tint: Tint,
}

impl Material {
    fn surface(skin: &str, spec: &str) -> Self {
        let pass = Pass::surface(skin, spec);
        let mut tint = [255; 4];
        if matches!(skin, "fullblack" | "rembull") {
            tint = [0, 0, 0, 255];
        }
        if pass == Pass::Semi {
            tint[3] = 128;
        }
        Self {
            pass,
            bright: pass.bright(skin, spec),
            tint,
        }
    }

    fn mover(zone: &nxmap::Zone, mut tint: Tint) -> Self {
        let pass = match zone.kind.as_str() {
            "addmover" | "harddeco_add" => Pass::Add,
            "maskmover" | "maskdeco" => Pass::Mask,
            "glass" => Pass::Blend,
            "hardglass" => Pass::Add,
            "blendmover" | "harddeco_blend" | "harddeco_fade" => {
                let a = zone.text("alpha").parse::<f32>().unwrap_or(0.5);
                tint[3] = (a.clamp(0.0, 1.0) * 255.0) as u8;
                Pass::Blend
            }
            _ => Pass::Solid,
        };
        Self {
            pass,
            bright: !zone.text("extra").contains("vertlight"),
            tint,
        }
    }
}

pub struct Piece {
    material: Material,
    overlay: String,
    pub skin: String,
    pub first: usize,
    pub count: usize,
}

struct Beam {
    skin: String,
    vertices: Vec<Vertex>,
    bounds: [[f64; 3]; 2],
}

#[derive(Default)]
pub struct Draw {
    rays: Vec<Beam>,
    pools: moving::Pools,
    pub rooms: super::visibility::Rooms,
    pub corners: Vec<Corner>,
    pub pieces: Vec<Piece>,
    pub from: Vec<From>,
}

#[derive(Clone, Copy)]
pub enum From {
    Level(usize),
    Mover(usize),
    Water,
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
    let mut all: Vec<(&str, Material, From, [Corner; 3])> = vec![];
    let mut put = |skin,
                   material: Material,
                   from,
                   corners: [Vertex; 3],
                   at: &dyn Fn([f32; 3]) -> [f32; 3]| {
        let spots = corners.map(|c| at(c.at));
        let tint = if material.bright {
            [255; 4]
        } else {
            shade(normal(spots))
        };
        let made = [0, 1, 2].map(|i| Corner {
            at: spots[i],
            from: corners[i].uv,
            tint,
        });
        all.push((skin, material, from, made));
    };
    for face in &geometry.faces {
        if face.spec.contains("novis") {
            continue;
        }
        let material = Material::surface(&face.texture, &face.spec);
        for i in face.first..face.first + face.count {
            let i = i as usize;
            put(
                &face.texture,
                material,
                From::Level(i),
                geometry.mesh.corners(i),
                &|p| p,
            );
        }
    }
    let mut rays = Vec::new();
    for (n, moved) in geometry.movers.iter().enumerate() {
        let zone = &moved.zone;
        let at = |p| {
            let p = turned(zone.turn, p);
            [0, 1, 2].map(|i| p[i] + zone.at[i])
        };
        if zone.place.is_none()
            && zone.skin.starts_with("nxshaft")
            && moved
                .mesh
                .vertices
                .first()
                .is_some_and(|v| v.light_uv == [0.3125, 0.78125])
        {
            let mut vertices = moved.mesh.vertices.clone();
            for v in &mut vertices {
                v.at = at(v.at);
            }
            rays.push(Beam {
                skin: zone.skin.clone(),
                vertices,
                bounds: [moved.mesh.min, moved.mesh.max].map(|p| at(p).map(f64::from)),
            });
            continue;
        }
        for i in 0..moved.mesh.triangles.len() {
            let corners = moved.mesh.corners(i);
            put(
                &zone.skin,
                Material::mover(zone, corners[0].color),
                From::Mover(n),
                corners,
                &at,
            );
        }
    }
    for zone in &geometry.things {
        let Some(top) = nxmap::material::water(&zone.kind, zone.min, zone.max) else {
            continue;
        };
        let [r, g, b] = ["rc", "gc", "bc"].map(|key| (32. * zone.number(key).clamp(0., 1.)) as u8);
        let alpha = (255. * zone.number("alpha").clamp(0., 1.)) as u8;
        let tint = [r, g, b, alpha];
        let water = Material {
            pass: Pass::Blend,
            bright: true,
            tint,
        };
        for points in top {
            let corners = points.map(|at| Corner {
                at,
                from: [at[0] / 256., at[2] / 256.],
                tint: [255; 4],
            });
            all.push(("", water, From::Water, corners));
        }
    }
    all.sort_by_key(|a| (a.1.pass, a.0, a.1));
    let mut out = Draw::default();
    for (skin, material, from, corners) in all {
        if out
            .pieces
            .last()
            .is_none_or(|p| p.skin != skin || p.material != material)
        {
            out.pieces.push(Piece {
                skin: skin.into(),
                material,
                overlay: format!("{skin}_add"),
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
    out.rays = rays;
    out.pools = moving::pools(geometry);
    out.rooms = super::visibility::Rooms::new(geometry, &out);
    out
}

struct Page {
    key: u64,
    mesh: Mesh,
    corners: Vec<Corner>,
    version: u64,
    lit: Option<u64>,
}

impl Page {
    fn update(&mut self, version: u64, corners: &[Corner], light: Option<(u64, &[[f32; 3]])>) {
        if self.version != version || self.corners.is_empty() {
            if self.corners != corners {
                self.mesh.set_faces(corners);
                self.corners.clear();
                self.corners.extend_from_slice(corners);
            }
            self.version = version;
            self.lit = None;
        }
        if let Some((id, colours)) = light
            && self.lit != Some(id)
        {
            self.mesh.set_lit(colours);
            self.lit = Some(id);
        }
    }
}

#[derive(Default)]
pub struct Scene {
    ray_mesh: Option<Mesh>,
    sprites: Vec<nxmap::rays::RayCorner>,
    rays: Vec<Corner>,
    start: Option<std::time::Instant>,
    pools: Option<Mesh>,
    mirrors: Option<crate::paint::stage::reflections::Mirrors>,
    pub view: super::visibility::View,
    pages: Vec<Option<Page>>,
    version: Option<u64>,
    lit: u64,
}

pub fn light_helper(skin: &str) -> bool {
    matches!(skin, "moonglass" | "moonbeam" | "daybeam") || skin.starts_with("nxshaft")
}

impl Scene {
    pub fn show(
        &mut self,
        ui: &Ui,
        grid: &Grid,
        (version, draw, eye, shown): (u64, &Draw, [f64; 3], crate::desk::Shown),
        skins: Option<&mut Skins>,
        sky: Option<([f64; 3], &Cube)>,
        light: Option<&Fitted>,
    ) {
        if self.version != Some(version) {
            let mut previous: std::collections::HashMap<_, _> =
                self.pages.drain(..).flatten().map(|p| (p.key, p)).collect();
            self.pages
                .extend(draw.rooms.keys().map(|key| previous.remove(&key)));
            if !draw.pools.corners.is_empty() {
                if self.pools.is_none() {
                    self.pools = Mesh::faces(&ui.gl).ok();
                }
                if let Some(m) = &mut self.pools {
                    m.set_faces(&draw.pools.corners);
                    m.set_lit(&draw.pools.falloff);
                }
            }
            self.version = Some(version);
        }
        if let Some(light) = light.filter(|l| l.version != self.lit) {
            self.mirrors = if light.reflections.rooms.is_empty() {
                None
            } else {
                crate::paint::stage::reflections::Mirrors::new(&ui.gl, &light.reflections).ok()
            };
            self.lit = light.version;
        }
        let glow = light.map(|l| l.image.raw());
        let mut skins = skins;
        ui.stage.solid(true);
        self.view = draw.rooms.view(grid, eye);
        self.view.batches.sort_by_cached_key(|&id| {
            let b = draw.rooms.batch(id);
            let pass = draw.pieces[b.piece].material.pass;
            (
                pass,
                if pass == Pass::Solid {
                    b.distance(eye) as u64
                } else {
                    0
                },
            )
        });
        for &id in &self.view.batches {
            let batch = draw.rooms.batch(id);
            let piece = &draw.pieces[batch.piece];
            if shown.clean_lights
                && light_helper(&piece.skin)
                && (!shown.beams || !shown.textures || piece.skin == "moonglass")
            {
                continue;
            }
            let slot = &mut self.pages[id];
            if slot.is_none() {
                *slot = Mesh::faces(&ui.gl).ok().map(|mesh| Page {
                    key: batch.key,
                    mesh,
                    corners: vec![],
                    version: 0,
                    lit: None,
                });
            }
            let Some(page) = slot else {
                continue;
            };
            let range = batch.corners.clone();
            let colours = light.and_then(|l| l.corners.get(range.clone()).map(|v| (l.version, v)));
            page.update(version, &draw.corners[range], colours);
            let mesh = &page.mesh;
            let range = 0..mesh.count;
            if let Some((eye, cube)) = sky.filter(|_| piece.skin == "sky") {
                ui.stage.sky(grid, eye, mesh, range, cube);
                continue;
            }
            let image = skins
                .as_mut()
                .filter(|_| !piece.skin.is_empty())
                .and_then(|s| {
                    if piece.skin == "lava" && s.own.binary_search(&piece.skin).is_err() {
                        s.surface("liquid:lava")
                    } else {
                        s.surface(&piece.skin)
                    }
                });
            let Material { pass, bright, tint } = piece.material;
            if image.is_none() && pass >= Pass::Blend && !piece.skin.is_empty() {
                continue;
            }
            let water = matches!(draw.from[piece.first / 3], From::Water);
            let tint = match piece.skin.as_str() {
                "" if water => {
                    let [r, g, b, a] = tint;
                    if light.is_some_and(|l| l.unlit) {
                        [r + 72, g + 72, b + 72, a]
                    } else {
                        [r + 40, g + 48, b + 48, a]
                    }
                }
                "" => tint,
                "fullwhite" => [255; 4],
                "rembull" | "fullblack" => [0, 0, 0, 255],
                _ if image.is_some() => tint,
                _ => skins
                    .as_ref()
                    .and_then(|s| s.colour(&piece.skin))
                    .unwrap_or(BARE),
            };
            ui.stage.lit_faces(
                grid,
                mesh,
                range.clone(),
                image,
                tint,
                (
                    glow.filter(|_| !bright),
                    pass,
                    pass == Pass::Add && piece.skin.starts_with("nxshaft"),
                ),
            );
            if water && let Some(waves) = skins.as_mut().and_then(|s| s.surface("liquid:water")) {
                let alpha = if light.is_some_and(|l| l.unlit) {
                    tint[3]
                } else {
                    tint[3] / 2
                };
                ui.stage.lit_faces(
                    grid,
                    mesh,
                    range,
                    Some(waves),
                    [255, 255, 255, alpha],
                    (None, Pass::Add, false),
                );
            } else if let Some(s) = skins.as_mut()
                && (s.stock.binary_search(&piece.overlay).is_ok()
                    || s.own.binary_search(&piece.overlay).is_ok())
                && let Some(extra) = s.get(&piece.overlay)
            {
                ui.stage.lit_faces(
                    grid,
                    mesh,
                    range,
                    Some(extra),
                    [255; 4],
                    (None, Pass::Add, false),
                );
            }
        }
        if shown.textures && (!shown.clean_lights || shown.beams) && !draw.rays.is_empty() {
            let time = self
                .start
                .get_or_insert_with(std::time::Instant::now)
                .elapsed()
                .as_secs_f32();
            if self.ray_mesh.is_none() {
                self.ray_mesh = Mesh::faces(&ui.gl).ok();
            }
            ui.stage.one_side(false);
            for beam in &draw.rays {
                if !draw
                    .rooms
                    .model(&self.view, grid, beam.bounds[0], beam.bounds[1])
                {
                    continue;
                }
                let Some(image) = skins.as_mut().and_then(|s| s.surface(&beam.skin)) else {
                    continue;
                };
                let Some(mesh) = &mut self.ray_mesh else {
                    continue;
                };
                nxmap::rays::project(
                    &beam.vertices,
                    eye.map(|v| v as f32),
                    [grid[3], grid[7], grid[11]],
                    time,
                    3,
                    &mut self.sprites,
                );
                self.rays.clear();
                self.rays.extend(self.sprites.iter().map(|p| Corner {
                    at: p.at,
                    from: p.uv,
                    tint: p.colour,
                }));
                if self.rays.is_empty() {
                    continue;
                }
                mesh.set_faces(&self.rays);
                ui.stage.lit_faces(
                    grid,
                    mesh,
                    0..mesh.count,
                    Some(image),
                    [255; 4],
                    (None, Pass::Add, true),
                );
            }
            ui.stage.one_side(true);
        }
        if let (Some(pool), Some(image)) = (&self.pools, glow) {
            for (skin, range) in &draw.pools.runs {
                let Some(texture) = skins.as_mut().and_then(|s| s.get(skin)) else {
                    continue;
                };
                ui.stage.lit_faces(
                    grid,
                    pool,
                    range.clone(),
                    Some(texture),
                    [255; 4],
                    (Some(image), Pass::Add, false),
                );
            }
        }
        if let (Some(mirrors), Some(light)) = (&mut self.mirrors, light) {
            mirrors.draw(grid, eye, &light.reflections);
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
    fn materials_keep_masks_and_beams_apart_even_on_one_skin() {
        let mut plan = json!({"rooms":[{"name":"a","min":[-512,0,-512],"max":[512,512,512]}]});
        for (i, kind) in ["addmover", "maskmover", "glass", "harddeco"]
            .iter()
            .enumerate()
        {
            let x = i * 64;
            if i == 0 {
                plan["movers"] = json!([]);
            }
            plan["movers"]
                .as_array_mut()
                .unwrap()
                .push(json!({"kind":kind,"min":[x,0,0],"max":[x+32,128,32],"texture":"test"}));
        }
        let draw = draw(&nxmap::geometry(&plan));
        let passes: Vec<_> = draw
            .pieces
            .iter()
            .filter(|p| p.skin == "test")
            .map(|p| p.material.pass)
            .collect();
        assert_eq!(passes, [Pass::Solid, Pass::Mask, Pass::Blend, Pass::Add]);
        assert_eq!(
            Material::surface("fence", "semi_alpha_mask_nobul_nodecal").pass,
            Pass::Mask
        );
        assert!(Material::surface("panel", "unlit").bright);
        assert!(Material::surface("unlit7", "none").bright);
        assert!(Material::surface("fullwhite", "none").bright);
        assert_eq!(Material::surface("fullblack", "none").tint, [0, 0, 0, 255]);
        assert_eq!(Material::surface("leaf", "none").pass, Pass::Mask);
        assert_eq!(Material::surface("semiwater", "none").pass, Pass::Semi);
    }

    #[test]
    fn water_has_one_visible_top_and_no_bottom() {
        let plan = json!({
            "rooms":[{"name":"a","min":[-512,0,-512],"max":[512,512,512]}],
            "triggers":[
                {"kind":"topwater","min":[-256,0,-256],"max":[256,48,0]},
                {"kind":"water","min":[-256,0,0],"max":[256,96,256]}
            ]
        });
        let made = draw(&nxmap::geometry(&plan));
        let tops: Vec<_> = made
            .from
            .iter()
            .zip(made.corners.as_chunks::<3>().0)
            .filter(|(from, _)| matches!(from, From::Water))
            .collect();
        assert_eq!(tops.len(), 2);
        for (_, triangle) in tops {
            let spots = triangle.map(|c| c.at);
            assert!(spots.iter().all(|p| p[1] == 48.));
            assert!(normal(spots)[1] > 0.);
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
