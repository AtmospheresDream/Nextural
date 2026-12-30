mod brush;
mod build;
mod calls;
pub mod catalogue;
mod check;
mod crew;
mod deflate;
pub mod directional;
pub mod endless;
mod face;
mod ffi;
mod field;
mod geometry;
mod guide;
mod jump;
pub mod letters;
mod light;
mod light_cache;
mod map;
pub mod material;
mod measure;
pub mod moving;
mod neighbours;
pub mod objects;
mod optimise;
mod paint;
mod pieces;
mod place;
pub mod plan;
mod png;
pub mod probes;
mod progress;
pub mod rays;
pub mod reflection;
mod route;
mod sector;
mod shaft;
mod shape;
mod side;
mod tailor;
mod text;
mod told;
mod trace;
mod track;
mod vector;
mod volume;
mod walk;
mod zip;
mod zlight;

pub use brush::convex_parts;
pub use build::{
    Lit, UNSEEN, lit, map_files, map_files_watched, map_files_with_light, pictures, write_map,
};
pub use catalogue::find;
pub use check::{Problem, UNHEARD, Weight, check, check_finish, check_textures};
pub use deflate::deflate;
pub use face::Cuts;
pub use geometry::{
    Face, Flank, Geometry, Moved, Prepared, Solid, Stuff, geometry, geometry_with, inspect,
    inspect_geometry, inspect_told, inspect_with, named, prepare,
};
pub use guide::{guide_faults, write_guide};
pub use jump::jump_nodes;
pub use light::{STOPPED, background_light, play_light};
pub use map::{
    Fault, Frame, Map, Mesh, Mover, MoverPath, Signal, Source, Stock, StockMap, Surface, Vec3,
    Vertex, Zone, read_files, read_map, read_zones, stock_files, stock_maps, stock_shades,
    stock_textures,
};
pub use measure::{AMMUNITION, Stats, given, measure, measure_rooms, measure_stock, table};
pub use place::Place;
pub use plan::Plan;
pub use png::Image;
pub use route::{Barrier, By, Hop, Need, Routes, feeders, senders};
pub use shaft::image as shaft_image;
pub use shape::{OWN_LIGHT, prop_size};
pub use tailor::{Lie, Sheet, Tailor, cut, wrap};
pub use text::rewrite;
pub use told::{check_told, told, told_in};
pub use track::{Act, Dot, Pace, airtime};
pub use zip::Archive;

use serde_json::{Value, json};

pub fn painted(plan: &Value) -> Vec<(String, Image)> {
    let small = json!({"pictures": plan.get("pictures")});
    let (plan, _) = Plan::open(&small);
    let paint = |p: &plan::Picture| (p.name.clone(), paint::paint(p));
    plan.pictures.iter().map(paint).collect()
}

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

fn decimal(value: impl Into<f64>) -> String {
    let text = format!("{:.2}", value.into());
    match text.trim_end_matches('0').trim_end_matches('.') {
        "-0" => "0".to_owned(),
        short => short.to_owned(),
    }
}
