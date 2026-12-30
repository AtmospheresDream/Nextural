use super::*;
use nxmap::moving::{Light, World};
use nxmap::objects::Fixture;

#[derive(Default)]
pub(super) struct Pools {
    pub(super) corners: Vec<Corner>,
    pub(super) falloff: Vec<[f32; 3]>,
    pub(super) runs: Vec<(String, std::ops::Range<usize>)>,
}

fn uv([a, b, c]: [Vertex; 3], at: [f32; 3]) -> [f32; 2] {
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let ab = less(b.at, a.at);
    let ac = less(c.at, a.at);
    let p = less(at, a.at);
    let (xx, xy, yy) = (dot(ab, ab), dot(ab, ac), dot(ac, ac));
    let area = (xx * yy - xy * xy).max(1e-12);
    let u = (yy * dot(p, ab) - xy * dot(p, ac)) / area;
    let v = (xx * dot(p, ac) - xy * dot(p, ab)) / area;
    [0, 1].map(|j| a.uv[j] * (1. - u - v) + b.uv[j] * u + c.uv[j] * v)
}

pub(in crate::view) fn centre(z: &nxmap::Zone) -> [f32; 3] {
    let mut at = z.at;
    if nxmap::objects::native_body(&z.kind) {
        at[1] += if z.kind == "beachball" { 60. } else { 48. };
    }
    at
}

pub(in crate::view) fn sources(geometry: &Geometry) -> (u8, Vec<Light>) {
    let zones = geometry
        .things
        .iter()
        .chain(geometry.movers.iter().map(|m| &m.zone));
    let mut quality = 2;
    let lights: Vec<Light> = zones
        .filter_map(|z| {
            let f = Fixture::read(z)?;
            if f.flags & 64 != 0 || f.power == 0. || f.light.colour == [0.; 3] {
                return None;
            }
            quality = z.text("nxquality").parse::<u8>().unwrap_or(2);
            let mut l = f.light;
            l.colour = l.colour.map(|c| c * f.power);
            l.at = centre(z);
            Some(l)
        })
        .take(8)
        .collect();
    (quality, lights)
}

pub(super) fn pools(geometry: &Geometry) -> Pools {
    let mut out = Pools::default();
    let (quality, lights) = sources(geometry);
    if lights.is_empty() || quality == 0 {
        return out;
    }
    let mut world = World::new(geometry.mesh.clone());
    let mut batches = std::collections::BTreeMap::new();
    for tri in world.draw(&lights, quality).as_chunks::<3>().0 {
        let Some(face) = geometry.face(tri[0].face) else {
            continue;
        };
        if face.texture == "sky" || face.spec.contains("novis") {
            continue;
        }
        let batch = batches.entry(&face.texture).or_insert_with(Vec::new);
        let src = geometry.mesh.corners(tri[0].face as usize);
        for corner in tri {
            let gain = corner.colour.iter().fold(1.0f32, |a, &b| a.max(b));
            let [r, g, b] = corner.colour.map(|v| (255. * v / gain).round() as u8);
            batch.push((
                Corner {
                    at: corner.at,
                    from: uv(src, corner.at),
                    tint: [r, g, b, 255],
                },
                [corner.uv[0], corner.uv[1], -1. - gain],
            ));
        }
    }
    for (skin, batch) in batches {
        let start = out.corners.len();
        for (c, t) in batch {
            out.corners.push(c);
            out.falloff.push(t);
        }
        out.runs.push((skin.clone(), start..out.corners.len()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn moving_an_actor_moves_the_lit_floor() {
        let mut plan = serde_json::json!({"lighting":"normal","rooms":[{"name":"store","min":[-512,0,-512],"max":[512,320,512]}],"actors":[{"kind":"beachball","at":[-260,0,0],"glow":"on","glow_radius":180}]});
        for x in [-260, 260] {
            plan["actors"][0]["at"][0] = x.into();
            let lit = pools(&nxmap::geometry(&plan));
            assert!(!lit.runs.is_empty());
            assert_eq!(lit.corners.len(), lit.falloff.len());
            assert!(lit.corners.iter().all(|v| v.at[0] * x as f32 > 0.));
        }
        plan["lighting"] = "off".into();
        assert!(pools(&nxmap::geometry(&plan)).runs.is_empty());
    }
}
