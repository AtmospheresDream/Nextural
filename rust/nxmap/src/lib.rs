mod brush;
mod build;
mod check;
mod deflate;
pub mod endless;
mod face;
mod ffi;
mod field;
mod guide;
mod light;
mod map;
mod measure;
mod paint;
pub mod plan;
mod png;
mod progress;
mod route;
mod sector;
mod shape;
mod trace;
mod vector;
mod walk;
mod zip;

pub use build::{UNSEEN, map_files, write_map};
pub use check::{Problem, UNHEARD, Weight, check, check_finish, check_textures};
pub use guide::{guide_faults, write_guide};
pub use map::{
    Fault, Frame, Map, Mesh, Mover, MoverPath, Source, StockMap, Surface, Vec3, Vertex, Zone,
    read_files, read_map, stock_files, stock_maps, stock_shades, stock_textures,
};
pub use measure::{AMMUNITION, Stats, given, measure, measure_rooms, measure_stock, table};
pub use plan::Plan;
pub use png::Image;
pub use route::{Barrier, By, Hop, Need, Routes, feeders, senders};

use serde_json::{Value, json};

pub fn describe(map: &Map) -> Value {
    let mut skins: Vec<&str> = map.surfaces.iter().map(|s| s.skin.as_str()).collect();
    skins.sort_unstable();
    skins.dedup();
    let mut things: serde_json::Map<String, Value> = serde_json::Map::new();
    for zone in &map.zones {
        let count = things
            .entry(format!("{}/{}", zone.spec, zone.kind))
            .or_insert(json!(0));
        *count = json!(count.as_u64().unwrap_or(0) + 1);
    }
    json!({
        "name": map.name,
        "files": map.files,
        "min": map.mesh.min,
        "max": map.mesh.max,
        "triangles": map.mesh.triangles.len(),
        "vertices": map.mesh.vertices.len(),
        "surfaces": map.surfaces.len(),
        "textures": skins,
        "things": things,
        "movers": map.movers.len(),
        "paths": map.paths.len(),
        "lightmap": map.lightmap.as_ref().map(|l| [l.width, l.height]),
        "source": map.source.as_ref().map(|s| json!({
            "file": s.file,
            "sky": s.sky,
            "ambient": s.ambient,
            "meshes": s.meshes,
            "quads": s.quads,
            "vertices": s.vertices,
            "paths": s.paths,
            "entities": s.entities,
        })),
        "faults": map.faults.iter().map(|f| json!({"file": f.file, "line": f.line, "reason": f.reason})).collect::<Vec<_>>(),
    })
}
