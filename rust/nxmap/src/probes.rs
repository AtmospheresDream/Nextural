use crate::Vec3;

const A: f32 = 0.5257311;
const B: f32 = 0.8506508;
pub const DIRECTIONS: [Vec3; 12] = [
    [0., A, B],
    [0., A, -B],
    [0., -A, B],
    [0., -A, -B],
    [A, B, 0.],
    [A, -B, 0.],
    [-A, B, 0.],
    [-A, -B, 0.],
    [B, 0., A],
    [B, 0., -A],
    [-B, 0., A],
    [-B, 0., -A],
];

#[derive(Clone, Debug, Default)]
pub struct Field {
    pub rooms: Vec<Grid>,
    pub masks: Vec<[u8; 4]>,
}

#[derive(Clone, Debug, Default)]
pub struct Grid {
    pub min: Vec3,
    pub max: Vec3,
    pub dims: [usize; 3],
    pub anchors: Vec<Anchor>,
    pub probes: Vec<Probe>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Anchor {
    pub at: Vec3,
    pub radius: f32,
    pub half_height: f32,
    pub softness: f32,
    pub shape: u8,
    pub colour: Vec3,
    pub normal: Vec3,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Probe {
    pub rgb: [[u8; 3]; 12],
    pub visible: u32,
}

use nxparse::content::reflection;

impl Field {
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let picture = reflection::read(bytes)?;
        (picture.quality >= 2 && bytes.starts_with(b"NXR3"))
            .then(|| Self::from_grids(picture.grids, picture.masks))
    }

    pub(crate) fn from_grids(grids: Vec<reflection::Grid<'_>>, masks: &[[u8; 4]]) -> Self {
        let rooms = grids
            .into_iter()
            .map(|grid| {
                let anchors = grid
                    .anchors
                    .iter()
                    .map(|record| {
                        let words = record.as_chunks::<4>().0;
                        let v = |n: usize| f32::from_le_bytes(words[n]);
                        let xyz = |start: usize| [0usize, 1, 2].map(|i| v(start + i));
                        Anchor {
                            at: xyz(0),
                            radius: v(3),
                            half_height: v(10),
                            softness: f32::from(record[44]) / 255.,
                            shape: record[45],
                            colour: xyz(4),
                            normal: xyz(7),
                        }
                    })
                    .collect();
                let probes = grid
                    .probes
                    .iter()
                    .map(|record| {
                        let (bytes, bits) = record.split_at(36);
                        let rgb = std::array::from_fn(|i| bytes.as_chunks::<3>().0[i]);
                        Probe {
                            rgb,
                            visible: u32::from_le_bytes(bits.as_chunks::<4>().0[0]),
                        }
                    })
                    .collect();
                Grid {
                    min: grid.min,
                    max: grid.max,
                    dims: grid.dims,
                    anchors,
                    probes,
                }
            })
            .collect();
        Self {
            rooms,
            masks: masks.to_vec(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vector::{add, dot};
    use serde_json::json;

    #[test]
    fn a_distant_panel_can_reflect_beyond_its_pool_of_light() -> Result<(), String> {
        let plan = json!({
            "lighting":"normal","floor":"tile157","wall":"dirt","ceiling":"dirt",
            "lightmap":256,
            "rooms":[{"name":"room","min":[-256,0,-640],"max":[256,320,640]}],
            "lights":[{"at":[0,224,-480],"lamp":"light19","radius":320,"size":96}]
        });
        let lit = crate::lit(&plan, false, &|_| true)?;
        let field = Field::read(&lit.reflections).ok_or("missing light field")?;
        let grid = &field.rooms[0];
        assert_eq!(grid.anchors.len(), 1);
        assert_eq!(field.masks.len(), 32 * 128);
        let last = grid.probes.last().ok_or("missing sample")?;
        assert_eq!(last.visible, 1);
        let none =
            crate::reflection::Reflections::read(&lit.reflections, 1).ok_or("missing fallback")?;
        assert!(none.field.rooms.is_empty());
        Ok(())
    }

    #[test]
    fn too_many_lamps_only_warns_for_directional_maps() {
        let mut plan = json!({
            "rooms":[{"name":"room","min":[-512,0,-512],"max":[512,320,512]}],
            "floor":"dirt","wall":"dirt","ceiling":"dirt",
            "lights": (0..33).map(|i|json!({"at":[-480+30*i,224,0],"radius":512})).collect::<Vec<_>>()
        });
        let hints = |p: &serde_json::Value| {
            crate::inspect(p, &[])
                .iter()
                .filter(|x| x.code == "reflection-sources")
                .count()
        };
        for mode in ["old", "quarry", "high", "normal"] {
            plan["lighting"] = json!(mode);
            assert_eq!(hints(&plan), usize::from(matches!(mode, "high" | "normal")));
        }
        plan["lights"][0]["power"] = json!(0.);
        assert_eq!(hints(&plan), 0);
    }

    #[test]
    fn samples_are_balanced_and_equally_spaced() {
        let mut sum = [0.; 3];
        for d in DIRECTIONS {
            sum = add(sum, d);
            let neighbours = DIRECTIONS
                .into_iter()
                .filter(|&v| (dot(v, d) - 1. / 5f32.sqrt()).abs() < 1e-5)
                .count();
            assert_eq!(neighbours, 5);
            assert!((dot(d, d) - 1.).abs() < 1e-5);
        }
        assert!(dot(sum, sum) < 1e-8);
    }

    #[test]
    fn dry_rooms_also_light_things_and_walls_stop_lamps() -> Result<(), String> {
        let mut plan = json!({
            "lighting":"normal","floor":"dirt","wall":"dirt","ceiling":"dirt",
            "lightmap":256, "ambient":[0.05,0.05,0.05],
            "rooms":[{"name":"a","min":[-512,0,-256],"max":[512,320,256]}],
            "blocks":[{"min":[-8,0,-256],"max":[8,320,256],"texture":"dirt"}],
            "lights":[{"at":[-220,214,30],"radius":1200,"color":[1.,0.,0.]}]
        });
        let grid = |plan: &serde_json::Value, quick| -> Result<Grid, String> {
            let lit = crate::lit(plan, quick, &|_| true)?;
            let mut picture = crate::reflection::Reflections::read(&lit.reflections, 3)
                .ok_or("missing reflection data")?;
            assert!(picture.rooms.is_empty());
            picture
                .field
                .rooms
                .pop()
                .ok_or_else(|| "missing colours".into())
        };
        let preview = grid(&plan, true)?;
        let normal = grid(&plan, false)?;
        plan["lighting"] = json!("high");
        let high = grid(&plan, false)?;
        assert!(preview.probes.len() < normal.probes.len());
        assert!(normal.probes.len() < high.probes.len());
        for g in [preview, normal, high] {
            assert_eq!(g.anchors.len(), 1);
            let n = g.dims[0];
            for row in g.probes.chunks_exact(n) {
                assert!(row[..n / 2].iter().all(|p| p.visible == 1));
                assert!(row[n.div_ceil(2)..].iter().all(|p| p.visible == 0));
            }
            assert!(
                g.probes
                    .iter()
                    .any(|p| p.rgb.iter().any(|&[r, g, b]| r > g && r > b))
            );
        }
        Ok(())
    }
}
