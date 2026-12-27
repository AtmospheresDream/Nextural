#![allow(clippy::unwrap_used, clippy::panic)]

use nxmap::{Map, Plan, Surface, Vertex, read_map, write_map};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const MARK: &str = "mark";

type Shown<'a> = (&'a str, &'a Value, &'a str, Vec<([i32; 3], i32)>);

fn folder(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("faces_{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn built(name: &str, plan: &Value) -> Map {
    let dir = folder(name);
    write_map(&Plan::from_json(plan).unwrap(), &dir).unwrap();
    let map = read_map(&dir).unwrap();
    assert!(map.faults.is_empty(), "{name}: {:?}", map.faults);
    map
}

fn hall() -> Value {
    json!({
        "draft": true,
        "sectors": false,
        "rooms": [{"name": "hall", "min": [-1024, 0, -1024], "max": [1024, 768, 1024]}],
        "start": {"at": [-900, 0, 900]},
        "exit": {"kind": "zone", "min": [800, 0, -1000], "max": [1000, 200, -800]},
        "lights": [{"at": [0, 700, 0], "radius": 3000}],
    })
}

fn with(list: &str, row: Value) -> Value {
    let mut plan = hall();
    plan[list] = json!([row]);
    plan
}

fn seen<'a>(
    map: &'a Map,
    wanted: impl Fn(&Surface) -> bool + 'a,
) -> impl Iterator<Item = [Vertex; 3]> + 'a {
    let chosen = map.surfaces.iter().filter(move |s| wanted(s));
    chosen.flat_map(|s| (s.first..s.first + s.count).map(|t| map.mesh.corners(t as usize)))
}

fn marked(map: &Map) -> Vec<[Vertex; 3]> {
    seen(map, |s| s.skin == MARK).collect()
}

fn normal(t: &[Vertex; 3]) -> [f32; 3] {
    let [a, b, c] = t.map(|v| v.at);
    let (p, q) = (
        [0, 1, 2].map(|i| b[i] - a[i]),
        [0, 1, 2].map(|i| c[i] - a[i]),
    );
    let n = [
        p[1] * q[2] - p[2] * q[1],
        p[2] * q[0] - p[0] * q[2],
        p[0] * q[1] - p[1] * q[0],
    ];
    let long = n.iter().map(|v| v * v).sum::<f32>().sqrt();
    n.map(|v| v / long)
}

fn area(triangles: &[[Vertex; 3]]) -> f32 {
    let one = |t: &[Vertex; 3]| {
        let [a, b, c] = t.map(|v| v.at);
        let (p, q) = (
            [0, 1, 2].map(|i| b[i] - a[i]),
            [0, 1, 2].map(|i| c[i] - a[i]),
        );
        let n = [
            p[1] * q[2] - p[2] * q[1],
            p[2] * q[0] - p[0] * q[2],
            p[0] * q[1] - p[1] * q[0],
        ];
        n.iter().map(|v| v * v).sum::<f32>().sqrt() / 2.0
    };
    triangles.iter().map(one).sum()
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.002
}

fn facing(list: &str, row: &Value, side: &str) -> Vec<([i32; 3], i32)> {
    let mut row = row.clone();
    row["faces"] = json!({side: {"texture": MARK}});
    let map = built(&format!("facing_{list}_{side}"), &with(list, row));
    let mut out: BTreeMap<[i32; 3], f32> = BTreeMap::new();
    for t in marked(&map) {
        let way = normal(&t).map(|v| (v * 100.0).round() as i32);
        *out.entry(way).or_default() += area(&[t]);
    }
    out.into_iter()
        .map(|(n, a)| (n, a.round() as i32))
        .collect()
}

const NORTH: [i32; 3] = [0, 0, -100];
const SOUTH: [i32; 3] = [0, 0, 100];
const EAST: [i32; 3] = [100, 0, 0];
const WEST: [i32; 3] = [-100, 0, 0];
const UP: [i32; 3] = [0, 100, 0];
const DOWN: [i32; 3] = [0, -100, 0];

#[test]
fn a_name_paints_one_side_and_no_other() {
    let block = json!({"min": [-64, 128, -96], "max": [64, 384, 96]});
    let corners =
        json!({"corners": [[-64, -96], [64, -96], [64, 96], [-64, 96]], "bottom": 128, "top": 384});
    let backwards =
        json!({"corners": [[-64, 96], [64, 96], [64, -96], [-64, -96]], "bottom": 128, "top": 384});
    let turned = json!({"min": [-64, 128, -96], "max": [64, 384, 96], "turn": 90});
    let ramp = json!({"from": [0, 64, 256], "to": [0, 64, -256], "width": 128, "thickness": 32});
    let wedge = json!({"from": [0, 0, 256], "to": [0, 256, 0], "width": 128});
    let falling = json!({"from": [0, 256, 0], "to": [0, 0, 256], "width": 128});
    let stairs = json!({"from": [0, 0, 0], "to": [0, 128, -256], "width": 100, "step": 32});
    let wall = json!({"from": [0, 0, 200], "to": [0, 0, -200], "height": 256, "thickness": 32,
        "openings": [{"at": 200, "width": 100, "height": 128, "sill": 64}]});
    let pillar = json!({"at": [0, 64, 0], "height": 256, "radius": 64, "sides": 4});
    let hull = json!({"points": [[-64, 64, -64], [64, 64, -64], [64, 64, 64], [-64, 64, 64], [0, 256, 0]]});
    let lamp = json!({"kind": "crate", "at": [0, 64, 0], "angle": 0, "size": [64, 96, 128]});
    let slope = 512 * 128;
    let shown: [Shown; 40] = [
        ("blocks", &block, "top", vec![(UP, 128 * 192)]),
        ("blocks", &block, "bottom", vec![(DOWN, 128 * 192)]),
        ("blocks", &block, "north", vec![(NORTH, 128 * 256)]),
        ("blocks", &block, "east", vec![(EAST, 192 * 256)]),
        ("blocks", &block, "south", vec![(SOUTH, 128 * 256)]),
        ("blocks", &block, "west", vec![(WEST, 192 * 256)]),
        ("blocks", &corners, "wall0", vec![(NORTH, 128 * 256)]),
        ("blocks", &corners, "wall1", vec![(EAST, 192 * 256)]),
        ("blocks", &corners, "wall3", vec![(WEST, 192 * 256)]),
        ("blocks", &backwards, "wall0", vec![(SOUTH, 128 * 256)]),
        ("blocks", &backwards, "wall1", vec![(EAST, 192 * 256)]),
        ("blocks", &turned, "north", vec![(WEST, 128 * 256)]),
        ("blocks", &turned, "east", vec![(NORTH, 192 * 256)]),
        ("ramps", &ramp, "top", vec![(UP, slope)]),
        ("ramps", &ramp, "bottom", vec![(DOWN, slope)]),
        ("ramps", &ramp, "start", vec![(SOUTH, 128 * 32)]),
        ("ramps", &ramp, "end", vec![(NORTH, 128 * 32)]),
        ("ramps", &ramp, "left", vec![(WEST, 512 * 32)]),
        ("ramps", &ramp, "right", vec![(EAST, 512 * 32)]),
        ("ramps", &wedge, "end", vec![(NORTH, 128 * 256)]),
        ("ramps", &wedge, "right", vec![(EAST, 128 * 256)]),
        ("ramps", &falling, "start", vec![(NORTH, 128 * 256)]),
        ("ramps", &falling, "left", vec![(EAST, 128 * 256)]),
        ("stairs", &stairs, "treads", vec![(UP, 100 * 256)]),
        ("stairs", &stairs, "risers", vec![(SOUTH, 100 * 128)]),
        ("stairs", &stairs, "end", vec![(NORTH, 100 * 128)]),
        ("stairs", &stairs, "left", vec![(WEST, 64 * 32 * 10)]),
        ("stairs", &stairs, "right", vec![(EAST, 64 * 32 * 10)]),
        ("walls", &wall, "right", vec![(EAST, 400 * 256 - 100 * 128)]),
        ("walls", &wall, "left", vec![(WEST, 400 * 256 - 100 * 128)]),
        ("walls", &wall, "top", vec![(UP, 400 * 32)]),
        ("walls", &wall, "start", vec![(SOUTH, 256 * 32)]),
        ("walls", &wall, "end", vec![(NORTH, 256 * 32)]),
        (
            "walls",
            &wall,
            "openings",
            vec![(DOWN, 3200), (NORTH, 4096), (SOUTH, 4096), (UP, 3200)],
        ),
        ("pillars", &pillar, "side0", vec![(EAST, 128 * 256)]),
        ("pillars", &pillar, "side3", vec![(SOUTH, 128 * 256)]),
        ("hulls", &hull, "0-1-2-3", vec![(DOWN, 128 * 128)]),
        ("hulls", &hull, "4-1-0", vec![([0, 32, -95], 12953)]),
        ("props", &lamp, "front", vec![(NORTH, 64 * 96)]),
        ("props", &lamp, "right", vec![(WEST, 128 * 96)]),
    ];
    for (list, row, side, wanted) in shown {
        assert_eq!(facing(list, row, side), wanted, "{list} {side} {row}");
    }
}

#[test]
fn a_room_and_a_pit_have_sides_too() {
    let mut plan = hall();
    plan["pits"] = json!([{"min": [-128, -256, -128], "max": [128, 0, 128], "faces": {"floor": {"texture": "deep"}, "south": {"texture": "bank"}}}]);
    plan["rooms"][0]["faces"] = json!({
        "floor": {"texture": "f"}, "ceiling": {"texture": "c"}, "north": {"texture": "n"},
        "east": {"texture": "e"}, "south": {"texture": "s"}, "west": {"texture": "w"},
    });
    let map = built("room", &plan);
    let wall = 2048.0 * 768.0;
    for (skin, way, wanted) in [
        ("f", [0.0, 1.0, 0.0], 2048.0 * 2048.0 - 256.0 * 256.0),
        ("c", [0.0, -1.0, 0.0], 2048.0 * 2048.0),
        ("n", [0.0, 0.0, 1.0], wall),
        ("e", [-1.0, 0.0, 0.0], wall),
        ("s", [0.0, 0.0, -1.0], wall),
        ("w", [1.0, 0.0, 0.0], wall),
        ("deep", [0.0, 1.0, 0.0], 65_536.0),
        ("bank", [0.0, 0.0, -1.0], 65_536.0),
    ] {
        let faces: Vec<_> = seen(&map, |s| s.skin == skin).collect();
        assert!(faces.iter().all(|t| normal(t) == way), "{skin}");
        assert!(
            (area(&faces) - wanted).abs() < 1.0,
            "{skin}: {}",
            area(&faces)
        );
    }
}

#[test]
fn a_side_that_only_repeats_the_usual_changes_nothing() {
    let blocks = json!([
        {"min": [-64, 37, -96], "max": [64, 384, 96], "turn": 33},
        {"corners": [[200, 200], [400, 190], [420, 400], [300, 300], [190, 420]], "bottom": 11, "top": 300},
    ]);
    let mut plain = hall();
    plain["blocks"] = blocks;
    plain["walls"] =
        json!([{"from": [-600, 0, -300], "to": [-300, 0, 100], "openings": [{"at": 200}]}]);
    plain["pillars"] = json!([{"at": [600, 0, 0], "sides": 7, "top": 30, "turn": 12}]);
    let mut same = plain.clone();
    let still = json!({"shift": [0, 0], "turn": 0});
    let sides = |names: &[&str]| -> Value {
        names
            .iter()
            .map(|n| ((*n).to_owned(), still.clone()))
            .collect::<serde_json::Map<_, _>>()
            .into()
    };
    let box_sides = ["top", "bottom", "north", "east", "south", "west"];
    same["blocks"][0]["faces"] = sides(&box_sides);
    same["blocks"][1]["faces"] =
        sides(&["top", "bottom", "wall0", "wall1", "wall2", "wall3", "wall4"]);
    same["walls"][0]["faces"] = sides(&["left", "right", "top", "start", "end", "openings"]);
    same["pillars"][0]["faces"] = sides(&[
        "side0", "side1", "side2", "side3", "side4", "side5", "side6", "top",
    ]);
    same["rooms"][0]["faces"] = sides(&["floor", "ceiling", "north", "east", "south", "west"]);
    let (a, b) = (built("usual", &plain), built("same", &same));
    let list = |map: &Map| {
        let mut all: Vec<_> = map
            .mesh
            .triangles
            .iter()
            .map(|t| {
                let mut t = t.map(|i| {
                    let v = map.mesh.vertices[i as usize];
                    let round = |v: f32| (v * 1000.0).round() as i64;
                    (
                        v.at.map(round),
                        v.uv.map(round),
                        v.light_uv.map(|v| (v * 100_000.0).round() as i64),
                    )
                });
                t.sort_unstable();
                t
            })
            .collect();
        all.sort_unstable();
        all
    };
    assert_eq!(list(&a).len(), list(&b).len());
    for (x, y) in list(&a).iter().zip(&list(&b)) {
        assert_eq!(x, y);
    }
    assert_eq!(
        a.lightmap.as_ref().unwrap().pixels,
        b.lightmap.as_ref().unwrap().pixels
    );
}

fn picture(name: &str, plan: &Value, points: &[[f32; 3]]) -> Vec<[f32; 2]> {
    let map = built(name, plan);
    let corners: Vec<Vertex> = marked(&map).concat();
    let at = |p: &[f32; 3]| {
        let found = corners.iter().find(|v| (0..3).all(|a| near(v.at[a], p[a])));
        found
            .unwrap_or_else(|| panic!("{name}: no corner at {p:?}"))
            .uv
    };
    points.iter().map(at).collect()
}

fn south(name: &str, look: Value) -> [[f32; 2]; 4] {
    let mut look = look;
    look["texture"] = json!(MARK);
    let row = json!({"min": [100, 64, -96], "max": [356, 192, 96], "faces": {"south": look}});
    let corners = [
        [100.0, 64.0, 96.0],
        [356.0, 64.0, 96.0],
        [356.0, 192.0, 96.0],
        [100.0, 192.0, 96.0],
    ];
    picture(name, &with("blocks", row), &corners)
        .try_into()
        .unwrap()
}

fn same(a: [[f32; 2]; 4], b: [[f32; 2]; 4], what: &str) {
    let all = a.as_flattened().iter().zip(b.as_flattened());
    assert!(
        all.clone().all(|(a, b)| (a - b).abs() < 1e-4),
        "{what}: {a:?} {b:?}"
    );
}

#[test]
fn shift_scale_turn_and_fit_do_what_they_say() {
    let usual = south("plain", json!({}));
    let part = |x: f32, y: f32| [x / 512.0, -y / 512.0];
    same(
        usual,
        [
            part(100.0, 0.0),
            part(356.0, 0.0),
            part(356.0, 128.0),
            part(100.0, 128.0),
        ],
        "usual",
    );
    let shown = south("shift", json!({"shift": [64, -16.5]}));
    same(
        shown,
        [
            part(36.0, 16.5),
            part(292.0, 16.5),
            part(292.0, 144.5),
            part(36.0, 144.5),
        ],
        "shift",
    );
    let shown = south("scale", json!({"scale": 100.5}));
    same(
        shown,
        usual.map(|uv| uv.map(|v| v * 512.0 / 100.5)),
        "one scale",
    );
    let shown = south("scales", json!({"scale": [256, 128.25]}));
    same(
        shown,
        usual.map(|[u, v]| [u * 2.0, v * 512.0 / 128.25]),
        "two scales",
    );
    let shown = south("turn", json!({"turn": 90}));
    same(
        shown,
        [
            part(0.0, -100.0),
            part(0.0, -356.0),
            part(128.0, -356.0),
            part(128.0, -100.0),
        ],
        "turn",
    );
    let shown = south("turn_shift", json!({"turn": 90, "shift": [100, 0]}));
    same(
        shown,
        [
            part(0.0, 0.0),
            part(0.0, -256.0),
            part(128.0, -256.0),
            part(128.0, 0.0),
        ],
        "turn and shift",
    );
    let shown = south("fit", json!({"fit": 1}));
    same(
        shown,
        [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
        "fit",
    );
    let shown = south("fits", json!({"fit": [3, 0.5]}));
    same(
        shown,
        [[0.0, 0.5], [3.0, 0.5], [3.0, 0.0], [0.0, 0.0]],
        "fit three and a half",
    );
    let shown = south("fit_turn", json!({"fit": 1, "turn": 90}));
    same(
        shown,
        [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]],
        "fit and turn",
    );
    let shown = south("fit_shift", json!({"fit": 1, "shift": [64, 32]}));
    same(
        shown,
        [[-0.25, 1.25], [0.75, 1.25], [0.75, 0.25], [-0.25, 0.25]],
        "fit and shift",
    );
}

#[test]
fn the_plans_own_scale_counts_until_a_side_has_one() {
    let mut plan = with(
        "blocks",
        json!({"min": [0, 0, 0], "max": [128, 128, 128], "faces": {"top": {"texture": MARK, "shift": [16, 0]}}}),
    );
    plan["scales"] = json!({MARK: 128});
    let shown = picture(
        "own_scale",
        &plan,
        &[[0.0, 128.0, 0.0], [128.0, 128.0, 128.0]],
    );
    assert_eq!(shown, [[-0.125, 0.0], [0.875, 1.0]]);
}

#[test]
fn a_picture_fits_a_whole_wall_and_every_single_step() {
    let wall = json!({"from": [0, 0, 200], "to": [0, 0, -200], "height": 256, "thickness": 32,
        "openings": [{"at": 200, "width": 100, "height": 128, "sill": 0}],
        "faces": {"right": {"texture": MARK, "fit": 1}}});
    let corners = [
        [16.0, 0.0, 200.0],
        [16.0, 256.0, -200.0],
        [16.0, 128.0, 50.0],
    ];
    let shown = picture("fit_wall", &with("walls", wall), &corners);
    assert_eq!(shown, [[0.0, 1.0], [1.0, 0.0], [0.375, 0.5]]);
    let stairs = json!({"from": [0, 0, 0], "to": [0, 128, -256], "width": 100, "step": 32,
        "faces": {"risers": {"texture": MARK, "fit": 1}}});
    let foot = |n: f32| [-50.0, 32.0 * n, -64.0 * n];
    let head = |n: f32| [50.0, 32.0 * (n + 1.0), -64.0 * n];
    let shown = picture(
        "fit_steps",
        &with("stairs", stairs),
        &[foot(0.0), head(0.0), foot(3.0), head(3.0)],
    );
    assert_eq!(shown, [[0.0, 1.0], [1.0, 0.0], [0.0, 1.0], [1.0, 0.0]]);
    let shelf = json!({"kind": "shelf", "at": [0, 0, 0], "angle": 180, "faces": {"front": {"texture": MARK, "fit": 1}}});
    let map = built("fit_shelf", &with("props", shelf));
    let corners: Vec<Vertex> = marked(&map).concat();
    for v in corners {
        let wanted = [(v.at[0] + 80.0) / 160.0, 1.0 - v.at[1] / 208.0];
        assert!(
            near(v.uv[0], wanted[0]) && near(v.uv[1], wanted[1]),
            "{v:?}"
        );
    }
}

#[test]
fn a_slope_shows_a_placed_picture_in_its_true_size() {
    let ramp = json!({"from": [0, 0, 0], "to": [0, 300, -400], "width": 128, "faces": {"top": {"texture": MARK, "fit": [1, 4], "shift": [0, 0]}}});
    let foot = [-64.0, 0.0, 0.0];
    let head = [64.0, 300.0, -400.0];
    let shown = picture("fit_ramp", &with("ramps", ramp.clone()), &[foot, head]);
    assert_eq!(shown, [[0.0, 4.0], [1.0, 0.0]]);
    let mut scaled = ramp;
    scaled["faces"]["top"] = json!({"texture": MARK, "scale": 100});
    let shown = picture("scale_ramp", &with("ramps", scaled), &[foot, head]);
    assert!(near(shown[1][0] - shown[0][0], 1.28), "{shown:?}");
    assert!(near(shown[0][1] - shown[1][1], 5.0), "{shown:?}");
}

#[test]
fn a_texture_stays_on_its_side_when_the_thing_grows_or_moves() {
    let ways = |points: &Value, name: &str| {
        let row = json!({"points": points, "faces": {"0-1-4-5": {"texture": MARK}}});
        let map = built(name, &with("hulls", row));
        let faces = marked(&map);
        assert!(!faces.is_empty(), "{name}");
        faces.iter().map(normal).collect::<Vec<_>>()
    };
    let hull = |x: [i32; 2], y: [i32; 2], z: [i32; 2]| {
        json!([
            [x[0], y[0], z[0]],
            [x[1], y[0], z[0]],
            [x[1], y[0], z[1]],
            [x[0], y[0], z[1]],
            [x[0], y[1], z[0]],
            [x[1], y[1], z[0]],
            [x[1], y[1], z[1]],
            [x[0], y[1], z[1]]
        ])
    };
    for (i, points) in [
        hull([0, 64], [64, 128], [0, 64]),
        hull([0, 900], [64, 128], [0, 64]),
        hull([-500, -436], [8, 700], [-900, 64]),
    ]
    .iter()
    .enumerate()
    {
        assert!(
            ways(points, &format!("grown{i}"))
                .iter()
                .all(|n| *n == [0.0, 0.0, -1.0])
        );
    }
    let mut bent = hull([0, 64], [64, 128], [0, 64]);
    bent[4] = json!([0, 128, 20]);
    let bent = ways(&bent, "bent");
    assert!(
        bent.len() == 2 && bent.iter().all(|n| n[2] < -0.9),
        "{bent:?}"
    );
    for (from, to, way) in [
        ([0, 0, 0], [0, 256, -300], [0.0, 0.0, -1.0]),
        ([0, 300, 0], [0, 0, -300], [0.0, 0.0, 1.0]),
    ] {
        let side = if from[1] == 0 { "end" } else { "start" };
        let row = json!({"from": from, "to": to, "faces": {side: {"texture": MARK}}});
        let map = built("ramp_flipped", &with("ramps", row));
        assert!(marked(&map).iter().all(|t| normal(t) == way) && !marked(&map).is_empty());
    }
}

#[test]
fn two_sides_in_one_plane_keep_their_own_textures() {
    let corners = json!([
        [-200, -200],
        [0, -200],
        [200, -200],
        [200, 200],
        [100, 200],
        [100, 0],
        [-100, 0],
        [-100, 200],
        [-200, 200]
    ]);
    let row = json!({"corners": corners, "bottom": 64, "top": 164, "faces": {
        "wall0": {"texture": "one"}, "wall1": {"texture": "two"},
        "wall3": {"texture": "three"}, "wall7": {"texture": "seven", "glows": true},
    }});
    let map = built("one_plane", &with("blocks", row));
    for (skin, low, high) in [
        ("one", -200.0, 0.0),
        ("two", 0.0, 200.0),
        ("three", 100.0, 200.0),
        ("seven", -200.0, -100.0),
    ] {
        let faces: Vec<_> = seen(&map, |s| s.skin == skin).collect();
        assert!(
            (area(&faces) - (high - low) * 100.0).abs() < 0.5,
            "{skin}: {}",
            area(&faces)
        );
        assert!(
            faces
                .concat()
                .iter()
                .all(|v| (low..=high).contains(&v.at[0])),
            "{skin}"
        );
    }
}

#[test]
fn a_side_glows_alone_and_the_light_around_it_stays() {
    let row = |look: Value| {
        with(
            "blocks",
            json!({"min": [-64, 0, -64], "max": [64, 256, 64], "faces": {"north": look}}),
        )
    };
    let dark = built("dull", &row(json!({"texture": MARK})));
    let bright = built("glows", &row(json!({"texture": MARK, "glows": true})));
    let spec = |map: &Map| {
        map.surfaces
            .iter()
            .filter(|s| s.skin == MARK)
            .map(|s| s.spec.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        (spec(&dark), spec(&bright)),
        (vec!["none".to_owned()], vec!["unlit".to_owned()])
    );
    assert!(
        bright
            .surfaces
            .iter()
            .filter(|s| s.skin != MARK)
            .all(|s| s.spec == "none")
    );
    let lamp = json!({"kind": "lamp", "at": [0, 0, 0], "faces": {"front": {"glows": false}}});
    let map = built("lamp_off", &with("props", lamp));
    let off: Vec<_> = seen(&map, |s| s.skin == "lightsquare" && s.spec == "none").collect();
    assert!(
        (area(&off) - 48.0 * 208.0 / 6.0).abs() < 0.5,
        "{}",
        area(&off)
    );
}

#[test]
fn a_surface_with_a_texture_or_a_scale_wins_over_the_side() {
    let mut plan = with(
        "blocks",
        json!({"min": [0, 0, 0], "max": [512, 256, 64], "faces": {"south": {"texture": MARK, "fit": 1}}}),
    );
    let patch = |more: Value| {
        let mut patch = json!({"min": [0, 0, 60], "max": [256, 256, 70]});
        patch
            .as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        json!([patch])
    };
    let corner = |map: &Map, skin: &str| {
        let all: Vec<Vertex> = seen(map, |s| s.skin == skin).collect::<Vec<_>>().concat();
        all.iter()
            .find(|v| v.at == [256.0, 256.0, 64.0])
            .unwrap()
            .uv
    };
    plan["surfaces"] = patch(json!({"texture": "sign"}));
    assert_eq!(corner(&built("patch_skin", &plan), "sign"), [0.5, -0.5]);
    plan["surfaces"] = patch(json!({"spec": "nocol"}));
    let map = built("patch_spec", &plan);
    assert!(
        map.surfaces
            .iter()
            .any(|s| s.skin == MARK && s.spec == "nocol")
    );
    assert_eq!(corner(&map, MARK), [0.5, 0.0]);
    plan["surfaces"] = patch(json!({"scale": 128}));
    let map = built("patch_scale", &plan);
    let all: Vec<Vertex> = marked(&map).concat();
    assert!(
        all.iter()
            .any(|v| v.at == [256.0, 256.0, 64.0] && v.uv == [2.0, -2.0])
    );
}

#[test]
fn a_wrong_side_or_value_is_told_with_its_place() {
    let told = |list: &str, mut row: Value, faces: Value| {
        row["faces"] = faces;
        let plan = Plan::from_json(&with(list, row)).map_err(|e| e.to_string());
        plan.and_then(|p| nxmap::map_files(&p).map(|_| ()))
            .unwrap_err()
    };
    let block = json!({"min": [0, 0, 0], "max": [64, 64, 64]});
    let hull = json!({"points": [[0, 0, 0], [64, 0, 0], [0, 64, 0], [0, 0, 64]]});
    for (faces, words) in [
        (
            json!({"nrth": {}}),
            "there is no side `nrth`; it has top, bottom, north, east, south, west",
        ),
        (json!({"floor": {}}), "there is no side `floor`"),
        (json!({"wall0": {}}), "there is no side `wall0`"),
        (json!({"North": {}}), "has a name such as"),
        (json!({"": {}}), "has a name such as"),
        (json!({"a\n<b>": {}}), "has a name such as"),
        (json!([1]), "`faces` must be an object"),
        (json!({"north": 3}), "expected an object"),
        (json!({"north": {"shfit": [0, 0]}}), "unknown key `shfit`"),
        (
            json!({"north": {"shift": 3}}),
            "`shift` must be two numbers [right, up]",
        ),
        (json!({"north": {"shift": [1, 2, 3]}}), "`shift` must be"),
        (json!({"north": {"shift": [1e300, 0]}}), "`shift` must be"),
        (
            json!({"north": {"scale": 0}}),
            "`scale` must be a number or two numbers",
        ),
        (json!({"north": {"scale": [128, -1]}}), "`scale` must be"),
        (json!({"north": {"scale": 1e-30}}), "`scale` must be"),
        (json!({"north": {"fit": 0}}), "`fit` must be"),
        (json!({"north": {"fit": [1, 1e9]}}), "`fit` must be"),
        (
            json!({"north": {"fit": 1, "scale": 128}}),
            "leave one of them out",
        ),
        (json!({"north": {"turn": 361}}), "`turn` must be"),
        (json!({"north": {"turn": "x"}}), "`turn` must be"),
        (
            json!({"north": {"glows": 1}}),
            "`glows` must be true or false",
        ),
        (
            json!({"north": {"texture": "a\"b"}}),
            "`texture` must be plain text",
        ),
    ] {
        let text = told("blocks", block.clone(), faces.clone());
        assert!(text.contains(words), "{faces}: {text}");
        assert!(text.starts_with("blocks[0]"), "{text}");
    }
    for name in [
        "0-1",
        "0-1-9",
        "0-1-1",
        "99999999999999999999-1-2",
        "--",
        "top",
    ] {
        let text = told("hulls", hull.clone(), json!({name: {}}));
        assert!(text.contains("no side"), "{name}: {text}");
    }
    let many: serde_json::Map<String, Value> =
        (0..300).map(|i| (format!("wall{i}"), json!({}))).collect();
    assert!(told("blocks", block.clone(), many.into()).contains("at most 256"));
    let mut plan = hall();
    plan["movers"] = json!([{"kind": "rotate", "parts": {"blocks": [{"min": [0, 0, 0], "max": [64, 64, 64], "faces": {"top": {}}}]}}]);
    let text = nxmap::map_files(&Plan::from_json(&plan).unwrap()).unwrap_err();
    assert!(
        text.starts_with("movers[0].parts.blocks[0]: a mover has one `texture`"),
        "{text}"
    );
}

#[test]
fn a_moved_a_turned_and_a_fitted_picture_take_the_same_light() {
    let mut plain = hall();
    plain["blocks"] = json!([
        {"min": [-300, 0, -600], "max": [300, 400, -560]},
        {"min": [-100, 0, -300], "max": [0, 200, -200], "turn": 20},
    ]);
    plain["ramps"] = json!([{"from": [400, 0, 300], "to": [400, 200, 0], "width": 200}]);
    plain["hulls"] = json!([{"points": [[-500, 0, 0], [-300, 0, 0], [-300, 0, 200], [-500, 0, 200], [-400, 150, 100]]}]);
    let looks = [
        json!({"texture": "a", "shift": [40, 25]}),
        json!({"texture": "b", "turn": 37}),
        json!({"texture": "c", "fit": [2, 1]}),
        json!({"scale": [33, 200.5], "turn": -80, "shift": [3, 4]}),
    ];
    let mut dressed = plain.clone();
    let mut next = looks.iter().cycle();
    let mut wear = |row: &mut Value, names: &[&str]| {
        for name in names {
            row["faces"][*name] = next.next().unwrap().clone();
        }
    };
    let around = ["north", "east", "south", "west"];
    wear(&mut dressed["rooms"][0], &around);
    wear(&mut dressed["rooms"][0], &["floor", "ceiling"]);
    wear(&mut dressed["blocks"][0], &around);
    wear(&mut dressed["blocks"][1], &around);
    wear(&mut dressed["ramps"][0], &["top", "left", "right", "end"]);
    wear(
        &mut dressed["hulls"][0],
        &["0-1-4", "1-2-4", "2-3-4", "0-3-4"],
    );
    let (a, b) = (
        built("light_plain", &plain),
        built("light_dressed", &dressed),
    );
    let (one, two) = (a.lightmap.as_ref().unwrap(), b.lightmap.as_ref().unwrap());
    assert_eq!((one.width, one.height), (two.width, two.height));
    assert_eq!(one.pixels, two.pixels);
    let list = |map: &Map| {
        let round = |v: f32, by: f32| (v * by).round() as i64;
        let corners = map.mesh.vertices.iter();
        let mut all: Vec<_> = corners
            .map(|v| {
                (
                    v.at.map(|v| round(v, 100.0)),
                    v.light_uv.map(|v| round(v, 10_000.0)),
                )
            })
            .collect();
        all.sort_unstable();
        all.dedup();
        all
    };
    assert_eq!(list(&a), list(&b));
    let sum = |map: &Map| {
        map.mesh
            .vertices
            .iter()
            .map(|v| f64::from(v.uv[0]).abs())
            .sum::<f64>()
    };
    assert!((sum(&a) - sum(&b)).abs() > 1.0);
}
