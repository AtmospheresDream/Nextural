use super::{Image, Pixel, Surroundings, TEXTURES, Vec3};
use crate::probes::Anchor;
use crate::vector::{add, dot, scaled, sub};
use nxparse::content::reflection::{MASK_BANDS, MASK_SIDE as SIDE, MASK_WIDTH, MASKS};
use std::collections::BTreeMap;

const SAMPLE: usize = 3;
const EDGE: usize = 3;
const WIDTH: usize = (SIDE - 2 * EDGE) * SAMPLE;
type Tile = Vec<Pixel>;

#[derive(Default)]
pub(super) struct Atlas {
    tiles: BTreeMap<Tile, u8>,
    pixels: Vec<Pixel>,
    cached: Option<(String, Option<Image>)>,
}

fn peak(c: Vec3) -> f32 {
    c.into_iter().fold(0., f32::max)
}

fn blur(pixels: &[Vec3], stride: usize) -> Vec<Vec3> {
    let mut out = vec![[0.; 3]; pixels.len()];
    for j in 0..SIDE {
        let start = if stride == 1 { j * SIDE } else { j };
        for i in 1..SIDE - 1 {
            let k = start + i * stride;
            out[k] = add(
                scaled(pixels[k], 0.50),
                scaled(add(pixels[k - stride], pixels[k + stride]), 0.25),
            );
        }
    }
    out
}

fn filter(tile: &[Pixel], out: &mut Vec<Pixel>) {
    let mut light: Vec<_> = tile
        .iter()
        .map(|p| [0, 1, 2].map(|k| f32::from(p[k])))
        .collect();
    let start = out.len();
    out.resize(start + SIDE * MASK_WIDTH, [0, 0, 0, 255]);
    for (band, passes) in [1, 2, 5, 12].into_iter().enumerate().take(MASK_BANDS) {
        for _ in 0..passes {
            light = blur(&blur(&light, 1), SIDE);
        }
        let gain = (255. / light.iter().copied().map(peak).fold(1., f32::max)).min(2.);
        for y in 1..SIDE - 1 {
            for x in 1..SIDE - 1 {
                let i = y * SIDE + x;
                let at = start + y * MASK_WIDTH + band * SIDE + x;
                for k in 0..3 {
                    let c = light[i][k] * gain;
                    let detail = if band == 0 { 0.62 } else { 0. };
                    out[at][k] = (c + detail * (f32::from(tile[i][k]) - c)).round() as u8;
                }
            }
        }
    }
}

impl Atlas {
    fn insert(&mut self, tile: Tile) -> Result<u8, String> {
        if let Some(&index) = self.tiles.get(&tile) {
            return Ok(index);
        }
        if self.tiles.len() == MASKS {
            return Err(format!(
                "The map has more than {MASKS} different glowing pictures. Reuse the same texture and fit on more panels."
            ));
        }
        let index = self.tiles.len() as u8;
        filter(&tile, &mut self.pixels);
        self.tiles.insert(tile, index);
        Ok(index)
    }

    pub(super) fn write(self, out: &mut Vec<u8>) {
        out.extend((self.tiles.len() as u32).to_le_bytes());
        out.extend(self.pixels.as_flattened());
    }

    pub(super) fn spot(&mut self) -> Result<u8, String> {
        let mut tile = vec![[0, 0, 0, 255]; SIDE * SIDE];
        for (i, p) in tile.iter_mut().enumerate() {
            let [x, y] = [i % SIDE, i / SIDE].map(|v| (v as f32 + 0.5) * (2. / SIDE as f32) - 1.);
            p[..3].fill((255. * (1. - x * x - y * y).max(0.).powi(2)) as u8);
        }
        self.insert(tile)
    }

    fn image(&mut self, world: &Surroundings<'_>, name: &str) -> Option<&Image> {
        if self.cached.as_ref().is_none_or(|(key, _)| key != name) {
            let image = world
                .plan
                .pictures
                .iter()
                .find(|p| p.name == name)
                .map(crate::paint::paint)
                .or_else(|| {
                    TEXTURES.with_borrow(|f| {
                        let read = f.as_ref()?;
                        read(&format!("{name}_add")).or_else(|| read(name))
                    })
                });
            self.cached = Some((name.to_owned(), image));
        }
        self.cached.as_ref()?.1.as_ref()
    }

    pub(super) fn panel(
        &mut self,
        world: &Surroundings<'_>,
        name: Option<&str>,
        triangles: &[usize],
        panel: &mut Anchor,
        [back, front]: [f32; 2],
    ) -> Result<Option<Vec3>, String> {
        let image = name.and_then(|n| self.image(world, n));
        let [u, v] = crate::directional::axes(panel.normal);
        let mut samples = vec![[0.; 3]; WIDTH * WIDTH];
        let offset = |i: usize| (i as f32 + 0.5) * (2. / WIDTH as f32) - 1.;
        let at = |x, y| {
            add(
                panel.at,
                add(
                    scaled(u, offset(x) * panel.radius),
                    scaled(v, offset(y) * panel.half_height),
                ),
            )
        };
        if triangles.is_empty() {
            samples.fill([255.; 3]);
        }
        for &t in triangles {
            let [a, b, c] = world.mesh.corners(t);
            let project = |p| {
                let d = sub(p, panel.at);
                [dot(d, u) / panel.radius, dot(d, v) / panel.half_height]
                    .map(|s| (s + 1.) * (WIDTH as f32 * 0.5))
            };
            let [pa, pb, pc] = [a.at, b.at, c.at].map(project);
            let edge = |a: [f32; 2], b: [f32; 2], p: [f32; 2]| {
                (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
            };
            let det = edge(pa, pb, pc);
            if det.abs() < 1e-6 {
                continue;
            }
            let [xs, ys] = [0, 1].map(|i| {
                let start = pa[i].min(pb[i]).min(pc[i]) as usize;
                let end = pa[i].max(pb[i]).max(pc[i]).ceil() as usize;
                start..end.min(WIDTH)
            });
            for y in ys {
                for x in xs.clone() {
                    let p = [x as f32 + 0.5, y as f32 + 0.5];
                    let s = edge(pc, pa, p) / det;
                    let t = edge(pa, pb, p) / det;
                    if s.min(t).min(1. - s - t) < -0.0001 {
                        continue;
                    }
                    let rgba = image.map_or([255; 4], |image| {
                        let uv = [0, 1].map(|i| {
                            let value = a.uv[i] + (b.uv[i] - a.uv[i]) * s + (c.uv[i] - a.uv[i]) * t;
                            ((value * 65536.).round() / 65536.).rem_euclid(1.)
                        });
                        image.near(uv)
                    });
                    samples[y * WIDTH + x] =
                        [0, 1, 2].map(|i| f32::from(rgba[i]) * f32::from(rgba[3]) / 255.);
                }
            }
        }
        let mut aim = panel.at;
        if front + back > 0. {
            let mut nearest = f32::INFINITY;
            let mut last = 0;
            for (i, c) in samples.iter_mut().enumerate() {
                if *c == [0.; 3] {
                    continue;
                }
                let p = at(i % WIDTH, i / WIDTH);
                if world.scene.blocked(
                    add(p, scaled(panel.normal, -back)),
                    add(p, scaled(panel.normal, front)),
                    &mut last,
                ) {
                    *c = [0.; 3];
                } else {
                    let delta = sub(p, panel.at);
                    let distance = dot(delta, delta);
                    if distance < nearest {
                        nearest = distance;
                        aim = p;
                    }
                }
            }
        }
        let top = samples.iter().copied().map(peak).fold(0., f32::max);
        if top < 8. {
            return Ok(None);
        }
        let mut light = vec![[0.; 3]; SIDE * SIDE];
        for (i, c) in samples.into_iter().enumerate() {
            let value = peak(c) / top;
            let gain =
                ((value - 0.26) * 2.4).clamp(0., 1.) * (255. / top) / (SAMPLE * SAMPLE) as f32;
            let j = (EDGE + i / WIDTH / SAMPLE) * SIDE + EDGE + i % WIDTH / SAMPLE;
            light[j] = add(light[j], scaled(c, gain));
        }
        let tile = light
            .iter()
            .map(|&c| {
                let [r, g, b] = c.map(|n| n.round() as u8);
                [r, g, b, 255]
            })
            .collect();
        if image.is_some() {
            let intensity = peak(panel.colour).sqrt().clamp(0.52, 1.);
            panel.colour = [intensity; 3];
        }
        panel.shape = self.insert(tile)?;
        Ok(Some(aim))
    }
}

#[cfg(test)]
mod tests {
    use crate::probes::Field;
    use serde_json::json;

    #[test]
    fn daylight_carries_the_bars_across_a_window_and_skylight() -> Result<(), String> {
        let plan = json!({
            "lighting":"normal","lightmap":256,"sky":{"sun":[0.4,0.6,1.]},
            "rooms":[{"name":"inside","min":[-256,0,-256],"max":[256,384,256]},
                     {"name":"outside","min":[384,0,-256],"max":[896,384,256],"sky":0},
                     {"name":"above","min":[-128,384,-128],"max":[128,460,128],"sky":0}],
            "windows":[{"from":"inside","to":"outside","width":192,"height":160,"sill":96}],
            "blocks":[{"min":[276,96,-16],"max":[300,256,16],"texture":"dirt"},
                      {"min":[-20,408,-128],"max":[20,430,128],"texture":"dirt"}]
        });
        let lit = crate::lit(&plan, false, &|_| true)?;
        let field = Field::read(&lit.reflections).ok_or("missing field")?;
        for normal in [[-1., 0., 0.], [0., -1., 0.]] {
            let a = field.rooms[0]
                .anchors
                .iter()
                .find(|a| a.normal == normal && a.at[0] < 350.)
                .ok_or("missing opening")?;
            let middle = (usize::from(a.shape) * 32 + 16) * 128;
            let value = |x: usize| field.masks[middle + x][2];
            assert!(value(8) > 180 && value(23) > 180 && value(16) < 48);
        }
        Ok(())
    }

    #[test]
    fn the_same_panel_on_both_sides_uses_one_picture() -> Result<(), String> {
        let face = json!({"texture":"signal","fit":[1,1],"glows":true});
        let plan = json!({
            "lighting":"normal","lightmap":256,
            "rooms":[{"name":"room","min":[-256,0,-256],"max":[256,384,256]}],
            "blocks":[{"min":[-156,76,-14],"max":[156,232,14],"texture":"dirt",
              "faces":{"north":face,"south":face}}]
        });
        let read = |name: &str| {
            (name == "signal").then(|| crate::Image {
                width: 128,
                height: 128,
                pixels: (0..16384)
                    .map(|i| [(i % 128 * 2) as u8, (i / 128 * 2) as u8, 48, 255])
                    .collect(),
            })
        };
        let lit = crate::reflection::with_textures(read, || crate::lit(&plan, false, &|_| true))?;
        let field = Field::read(&lit.reflections).ok_or("missing field")?;
        assert_eq!(field.rooms[0].anchors.len(), 2);
        assert_eq!(field.masks.len(), 4096);
        Ok(())
    }
}
