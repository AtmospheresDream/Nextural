#![allow(clippy::unwrap_used, clippy::panic)]

use nxmap::{Flank, Geometry, Lie, Place, Tailor, cut, geometry, wrap};
use serde_json::{Value, json};

type P = [f64; 3];

fn hall(lists: &Value) -> Value {
    let mut plan = json!({
        "draft": true,
        "sectors": false,
        "rooms": [{"name": "hall", "min": [-1024, 0, -1024], "max": [1024, 768, 1024]}],
        "start": {"at": [-900, 0, 900]},
        "exit": {"kind": "zone", "min": [800, 0, -1000], "max": [1000, 200, -800]},
        "lights": [{"at": [0, 700, 0], "radius": 3000}],
    });
    for (list, rows) in lists.as_object().unwrap() {
        plan[list] = rows.clone();
    }
    plan
}

fn place(text: &str) -> Place {
    text.parse().unwrap()
}

fn built(plan: &Value) -> Geometry {
    let made = geometry(plan);
    assert!(made.problems.is_empty(), "{:?}\n{plan}", made.problems);
    made
}

fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn less(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: P, b: P) -> P {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn long(a: P) -> f64 {
    dot(a, a).sqrt()
}

struct Seen {
    texture: String,
    spec: String,
    uv: [f64; 2],
}

fn look(made: &Geometry, of: impl Fn(Place) -> bool, at: P, normal: P) -> Option<Seen> {
    for face in made.faces.iter().filter(|f| of(f.place)) {
        let own = face.normal.map(f64::from);
        if long(less(own, normal)) > 0.002 {
            continue;
        }
        for t in face.first..face.first + face.count {
            let corners = made.mesh.corners(t as usize);
            let [a, b, c] = corners.map(|v| v.at.map(f64::from));
            let up = cross(less(b, a), less(c, a));
            let whole = dot(up, up);
            if whole < 1e-9 || (dot(less(at, a), up) / whole.sqrt()).abs() > 0.05 {
                continue;
            }
            let part = [
                dot(cross(less(c, b), less(at, b)), up) / whole,
                dot(cross(less(a, c), less(at, c)), up) / whole,
                dot(cross(less(b, a), less(at, a)), up) / whole,
            ];
            if part.iter().any(|p| *p < -1e-3) {
                continue;
            }
            let uv = [0, 1].map(|k| (0..3).map(|i| part[i] * f64::from(corners[i].uv[k])).sum());
            return Some(Seen {
                texture: face.texture.clone(),
                spec: face.spec.clone(),
                uv,
            });
        }
    }
    None
}

fn alike(a: [f64; 2], b: [f64; 2]) -> bool {
    (0..2).all(|i| {
        let off = a[i] - b[i];
        (off - off.round()).abs() < 2e-3
    })
}

fn row(plan: &mut Value, place: Place) -> &mut Value {
    plan.pointer_mut(&place.pointer()).unwrap()
}

fn run_on(plan: &Value, from: (&str, &str), to: (&str, &str)) -> (Value, Value) {
    let entry = wrap(plan, (place(from.0), from.1), (place(to.0), to.1)).unwrap();
    let mut next = plan.clone();
    let own = row(&mut next, place(to.0)).as_object_mut().unwrap();
    let faces = own.entry("faces").or_insert(json!({}));
    faces[to.1] = entry.clone();
    (next, entry)
}

fn flank<'a>(made: &'a Geometry, of: &str, name: &str) -> &'a Flank {
    let place = place(of);
    let mut own = made.flanks.iter().filter(|f| f.place == place);
    own.find(|f| f.name == name).unwrap()
}

fn unbroken(plan: &Value, from: (&str, &str), to: (&str, &str)) {
    let made = built(plan);
    let (one, two) = (flank(&made, from.0, from.1), flank(&made, to.0, to.1));
    let edge: Vec<P> = one
        .ring
        .iter()
        .filter(|p| two.ring.iter().any(|q| long(less(**p, *q)) < 0.02))
        .copied()
        .collect();
    assert_eq!(edge.len(), 2, "{from:?} {to:?}");
    for part in [0.02, 0.3, 0.77, 0.98] {
        let on = [0, 1, 2].map(|i| edge[0][i] + (edge[1][i] - edge[0][i]) * part);
        let seen = |f: &Flank| {
            look(&made, |p| p == f.place, on, f.normal).unwrap_or_else(|| panic!("{on:?} {f:?}"))
        };
        let (a, b) = (seen(one), seen(two));
        assert_eq!(a.texture, b.texture);
        assert!(
            alike(a.uv, b.uv),
            "{from:?} {to:?} {:?} {:?}\n{plan}",
            a.uv,
            b.uv
        );
    }
}

const PLACED: &str = r#"{"texture": "sign", "shift": [13, -7.5], "scale": [96, 160], "turn": 25}"#;

#[test]
fn a_picture_runs_on_round_every_corner_of_a_block() {
    let look: Value = serde_json::from_str(PLACED).unwrap();
    for shape in [
        json!({"min": [-64, 128, -96], "max": [70, 384, 96]}),
        json!({"min": [-64, 128, -96], "max": [70, 384, 96], "turn": 33}),
    ] {
        for (one, two) in [
            ("south", "east"),
            ("east", "north"),
            ("south", "west"),
            ("south", "top"),
            ("top", "east"),
            ("west", "bottom"),
            ("bottom", "north"),
        ] {
            let mut own = shape.clone();
            own["faces"] =
                json!({one: look, two: {"glows": true, "roughness": 35, "reflection": 12}});
            let plan = hall(&json!({"blocks": [own]}));
            let (next, entry) = run_on(&plan, ("blocks[0]", one), ("blocks[0]", two));
            assert_eq!(entry["reflection"], json!(12));
            assert_eq!(entry["roughness"], json!(35));
            assert_eq!(entry["glows"], json!(true));
            unbroken(&next, ("blocks[0]", one), ("blocks[0]", two));
            let (_, back) = run_on(&next, ("blocks[0]", two), ("blocks[0]", one));
            for key in ["texture", "scale"] {
                assert_eq!(back[key], look[key], "{one} {two}: {back}");
            }
            assert!(
                (back["turn"].as_f64().unwrap() - 25.0).abs() < 0.001,
                "{back}"
            );
        }
    }
}

#[test]
fn a_picture_runs_on_in_a_room_and_from_one_thing_to_another() {
    let look: Value = serde_json::from_str(PLACED).unwrap();
    let mut plan = hall(&json!({
        "blocks": [
            {"min": [0, 0, 0], "max": [128, 128, 128], "faces": {"south": look}},
            {"min": [128, 0, 0], "max": [300, 128, 128]},
            {"corners": [[-400, 0], [-300, 0], [-250, 90], [-400, 200]], "bottom": 0, "top": 100, "faces": {"wall1": look}},
        ],
        "ramps": [{"from": [600, 0, 400], "to": [600, 200, 100], "width": 200, "faces": {"top": look}}],
        "stairs": [{"from": [-600, 0, 0], "to": [-600, 128, -256], "faces": {"risers": look}}],
        "hulls": [{"points": [[500, 0, -500], [700, 0, -500], [700, 0, -300], [500, 0, -300], [600, 200, -400]], "faces": {"0-1-4": look}}],
        "pillars": [{"at": [-700, 0, -700], "sides": 9, "top": 30, "faces": {"side2": look}}],
    }));
    plan["rooms"][0]["faces"] = json!({"north": look});
    for (from, to) in [
        (("rooms[0]", "north"), ("rooms[0]", "west")),
        (("rooms[0]", "north"), ("rooms[0]", "ceiling")),
        (("blocks[0]", "south"), ("blocks[1]", "south")),
        (("blocks[2]", "wall1"), ("blocks[2]", "wall2")),
        (("blocks[2]", "wall1"), ("blocks[2]", "top")),
        (("ramps[0]", "top"), ("ramps[0]", "end")),
        (("ramps[0]", "top"), ("ramps[0]", "left")),
        (("stairs[0]", "risers"), ("stairs[0]", "treads")),
        (("hulls[0]", "0-1-4"), ("hulls[0]", "1-2-4")),
        (("pillars[0]", "side2"), ("pillars[0]", "side3")),
    ] {
        let (next, _) = run_on(&plan, from, to);
        if from.0 == "stairs[0]" {
            let made = built(&next);
            let near = |y: f64| [-550.0, 32.0, -y];
            let own = |p: Place| p == place("stairs[0]");
            let riser = look_at(&made, own, near(0.0), [0.0, 0.0, 1.0]);
            let tread = look_at(&made, own, near(0.0), [0.0, 1.0, 0.0]);
            assert!(alike(riser, tread), "{riser:?} {tread:?}");
        } else {
            unbroken(&next, from, to);
        }
    }
}

fn look_at(made: &Geometry, of: impl Fn(Place) -> bool, at: P, normal: P) -> [f64; 2] {
    look(made, of, at, normal).unwrap().uv
}

#[test]
fn a_picture_keeps_its_size_between_a_block_and_a_prop() {
    let plan = hall(&json!({
        "blocks": [{"min": [-96, 32, -48], "max": [0, 128, 48]}],
        "props": [{"kind": "crate", "at": [48, 32, 0], "angle": 180}],
    }));
    let block = ("blocks[0]", "south");
    let prop = ("props[0]", "front");
    let (next, _) = run_on(&plan, block, prop);
    unbroken(&next, block, prop);
}

#[test]
fn running_a_picture_onto_a_hull_keeps_the_glow_of_the_old_side() {
    let plan = hall(&json!({"hulls": [{
        "points": [[0, 32, 0], [200, 32, 0], [200, 32, 200], [0, 32, 200], [100, 160, 100]],
        "faces": {"0-1-2": {"glows": true}}
    }]}));
    let underside = |plan: &Value| {
        look(
            &built(plan),
            |p| p == place("hulls[0]"),
            [50.0, 32.0, 100.0],
            [0.0, -1.0, 0.0],
        )
        .unwrap()
        .spec
    };
    assert_eq!(underside(&plan), "unlit");
    let (next, _) = run_on(&plan, ("hulls[0]", "0-1-4"), ("hulls[0]", "0-1-2-3"));
    assert_eq!(underside(&next), "unlit");
}

#[test]
fn a_side_without_values_hands_on_what_is_seen_on_it() {
    let mut plan = hall(&json!({"blocks": [{"min": [0, 0, 0], "max": [128, 128, 128]}]}));
    plan["rooms"][0]["wall"] = json!("brick");
    let (next, entry) = run_on(&plan, ("blocks[0]", "south"), ("blocks[0]", "top"));
    assert_eq!(entry["texture"], json!("brick"));
    unbroken(&next, ("blocks[0]", "south"), ("blocks[0]", "top"));
    let (_, entry) = run_on(&plan, ("rooms[0]", "north"), ("rooms[0]", "north"));
    assert_eq!(entry, json!({"texture": "brick"}));
    let skew = hall(
        &json!({"hulls": [{"points": [[0, 0, 0], [200, 0, 40], [150, 0, 250], [40, 0, 180], [90, 60, 100]]}]}),
    );
    let (next, _) = run_on(&skew, ("hulls[0]", "0-1-4"), ("hulls[0]", "1-2-4"));
    unbroken(&next, ("hulls[0]", "0-1-4"), ("hulls[0]", "1-2-4"));
}

#[test]
fn a_picture_cannot_run_on_to_the_far_side() {
    let plan = hall(
        &json!({"blocks": [{"min": [0, 0, 0], "max": [128, 128, 128]}], "actors": [{"kind": "zombie", "at": [0, 0, 500]}]}),
    );
    let told = |from: (&str, &str), to: (&str, &str)| {
        wrap(&plan, (place(from.0), from.1), (place(to.0), to.1)).unwrap_err()
    };
    assert!(told(("blocks[0]", "south"), ("blocks[0]", "north")).contains("look away"));
    assert!(
        told(("blocks[0]", "south"), ("blocks[0]", "roof")).contains("it has top, bottom, north")
    );
    assert!(told(("blocks[7]", "south"), ("blocks[0]", "north")).contains("no sides"));
    assert!(told(("actors[0]", "south"), ("blocks[0]", "north")).contains("no sides"));
    assert!(wrap(&json!(3), (place("blocks[0]"), "a"), (place("plan"), "b")).is_err());
}

fn parted(plan: &Value, of: &str, at: P, normal: P, grid: f64) -> Value {
    let own = place(of);
    let parts = cut(plan, own, at, normal, grid).unwrap_or_else(|e| panic!("{e}\n{plan}"));
    let mut next = plan.clone();
    let (list, index) = own.part.unwrap_or((own.list, own.index.unwrap()));
    let lists = match own.part {
        Some(_) => next.pointer_mut(&format!("/{}/{}/parts", own.list, own.index.unwrap())),
        None => Some(&mut next),
    };
    let lists = lists.unwrap();
    lists[list].as_array_mut().unwrap().remove(index);
    for (list, row) in parts {
        if lists.get(list).is_none() {
            lists[list] = json!([]);
        }
        lists[list].as_array_mut().unwrap().push(row);
    }
    next
}

fn hash(seed: &mut u64) -> f64 {
    *seed = seed
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    (*seed >> 40) as f64 / (1u64 << 24) as f64
}

fn same_look(before: &Value, after: &Value, what: &str) {
    let (old, new) = (built(before), built(after));
    let solid = |p: Place| p.list != "rooms";
    let mut seed = 7;
    let mut met = 0;
    for face in old.faces.iter().filter(|f| solid(f.place)) {
        for t in face.first..face.first + face.count {
            let corners = old.mesh.corners(t as usize).map(|v| v.at.map(f64::from));
            for _ in 0..4 {
                let (a, b) = (0.05 + 0.6 * hash(&mut seed), 0.05 + 0.25 * hash(&mut seed));
                let at = [0, 1, 2]
                    .map(|i| corners[0][i] * a + corners[1][i] * b + corners[2][i] * (1.0 - a - b));
                let normal = face.normal.map(f64::from);
                let one = look(&old, solid, at, normal).unwrap();
                let two = look(&new, solid, at, normal)
                    .unwrap_or_else(|| panic!("{what}: nothing at {at:?} {normal:?}\n{after}"));
                assert_eq!(
                    (&one.texture, &one.spec),
                    (&two.texture, &two.spec),
                    "{what}"
                );
                assert!(
                    alike(one.uv, two.uv),
                    "{what} {at:?} {normal:?}: {:?} {:?}\n{after}",
                    one.uv,
                    two.uv
                );
                met += 1;
            }
        }
    }
    assert!(met > 12, "{what}: {met}");
    let area = |made: &Geometry| {
        let own = made.faces.iter().filter(|f| solid(f.place));
        let triangles = own.flat_map(|f| f.first..f.first + f.count);
        let one = |t: u32| {
            let [a, b, c] = made.mesh.corners(t as usize).map(|v| v.at.map(f64::from));
            long(cross(less(b, a), less(c, a))) / 2.0
        };
        triangles.map(one).sum::<f64>()
    };
    let (one, two) = (area(&old), area(&new));
    assert!(
        (one - two).abs() < one * 1e-3,
        "{what}: {one} {two}\n{after}"
    );
}

fn dressed(names: &[&str]) -> Value {
    let looks = [
        json!({"texture": "one", "shift": [5, 3.5], "turn": 30, "glows": true}),
        json!({"texture": "two", "fit": 1}),
        json!({"texture": "three", "scale": [100, 40.5]}),
        json!({"texture": "four"}),
        json!({"fit": [2, 3], "turn": 45, "shift": [10, 0]}),
        json!({"texture": "six", "scale": 77}),
    ];
    let faces = names.iter().zip(looks.iter().cycle());
    faces
        .map(|(n, l)| ((*n).to_owned(), l.clone()))
        .collect::<serde_json::Map<_, _>>()
        .into()
}

#[test]
fn a_cut_block_looks_as_before() {
    let names = ["top", "bottom", "north", "east", "south", "west"];
    let block = json!({"min": [-64, 100, -96], "max": [64, 400, 96], "faces": dressed(&names), "texture": "plain", "editor": {"group": "a"}});
    let plan = hall(&json!({"blocks": [block]}));
    let parts = cut(
        &plan,
        place("blocks[0]"),
        [0.0, 203.0, 0.0],
        [0.0, 1.0, 0.0],
        16.0,
    )
    .unwrap();
    for ((list, row), y) in parts.iter().zip([[100, 208], [208, 400]]) {
        assert_eq!(*list, "blocks");
        assert_eq!(row["min"], json!([-64, y[0], -96]));
        assert_eq!(row["max"], json!([64, y[1], 96]));
        assert_eq!(
            (&row["texture"], &row["editor"]),
            (&json!("plain"), &json!({"group": "a"}))
        );
    }
    assert!(
        parts[0].1["faces"].get("top").is_none() && parts[1].1["faces"].get("bottom").is_none()
    );
    assert_eq!(parts[1].1["faces"]["top"], block_top());
    for (at, normal) in [
        ([0.0, 203.0, 0.0], [0.0, 1.0, 0.0]),
        ([11.0, 0.0, 0.0], [1.0, 0.0, 0.0]),
        ([11.0, 0.0, 5.0], [1.0, 0.0, 0.7]),
        ([0.0, 230.0, 5.0], [0.0, 1.0, 0.4]),
        ([0.0, 230.0, 5.0], [0.3, 1.0, 0.4]),
        ([60.0, 390.0, 90.0], [1.0, 1.0, 1.0]),
    ] {
        for grid in [0.0, 1.0, 16.0] {
            let next = parted(&plan, "blocks[0]", at, normal, grid);
            same_look(&plan, &next, &format!("{at:?} {normal:?} {grid}"));
        }
    }
}

fn block_top() -> Value {
    json!({"texture": "one", "shift": [5, 3.5], "turn": 30, "glows": true})
}

#[test]
fn other_things_can_be_cut_and_cut_again() {
    let walls = ["wall0", "wall1", "wall2", "wall3", "wall4", "top"];
    let things = [
        (
            "blocks",
            json!({"min": [-64, 0, -96], "max": [64, 256, 96], "turn": 33, "faces": dressed(&["north", "top", "west"])}),
        ),
        (
            "blocks",
            json!({"corners": [[0, 0], [200, -40], [300, 100], [180, 260], [-20, 200]], "bottom": 20, "top": 220, "faces": dressed(&walls)}),
        ),
        (
            "ramps",
            json!({"from": [0, 0, 200], "to": [0, 200, -200], "width": 200, "faces": dressed(&["left", "end"])}),
        ),
        (
            "ramps",
            json!({"from": [200, 200, 0], "to": [-200, 50, 0], "width": 200, "thickness": 40, "faces": dressed(&["top", "left", "right"])}),
        ),
        (
            "hulls",
            json!({"points": [[0, 0, 0], [200, 0, 40], [150, 0, 250], [40, 0, 180], [90, 160, 100]], "faces": dressed(&["0-1-4", "1-2-4", "2-3-4"])}),
        ),
    ];
    let mut seed = 99;
    for (i, (list, thing)) in things.into_iter().enumerate() {
        let plan = hall(&json!({list: [thing]}));
        let made = built(&plan);
        let own = |p: Place| p.list == list;
        let solid = made.solids.iter().find(|s| own(s.place)).unwrap();
        let (min, max) = (solid.min, solid.max);
        let corners: Vec<P> = solid.faces.concat();
        let middle =
            [0, 1, 2].map(|a| corners.iter().map(|p| p[a]).sum::<f64>() / corners.len() as f64);
        for turn in 0..24 {
            let at =
                [0, 1, 2].map(|a| middle[a] + (max[a] - min[a]) * 0.2 * (hash(&mut seed) - 0.5));
            let mut way = || hash(&mut seed) - 0.5;
            let normal = match turn % 4 {
                0 => [1.0, 0.0, 0.0],
                1 => [0.0, 1.0, 0.0],
                2 => [way(), 0.0, way()],
                _ => [way(), way(), way()],
            };
            let what = format!("{i} {turn} {at:?} {normal:?}");
            let grid = [0.0, 8.0, 16.0][turn % 3];
            let next = parted(&plan, &format!("{list}[0]"), at, normal, grid);
            same_look(&plan, &next, &what);
            let first = next["blocks"].as_array().is_some_and(|b| !b.is_empty());
            let first = if first { "blocks[0]" } else { "hulls[0]" };
            let normal = [normal[2], normal[1], -normal[0]];
            let made = built(&next);
            let solid = made
                .solids
                .iter()
                .find(|s| s.place == place(first))
                .unwrap();
            let middle = [0, 1, 2].map(|a| f64::midpoint(solid.min[a], solid.max[a]));
            if cut(&next, place(first), middle, normal, grid).is_ok() {
                let again = parted(&next, first, middle, normal, grid);
                same_look(&plan, &again, &format!("{what}, again"));
            }
        }
    }
}

#[test]
fn new_corners_lie_on_the_grid_and_old_ones_stay() {
    let plan = hall(&json!({"blocks": [{"min": [3, 5, 7], "max": [131, 261, 135]}]}));
    let parts = cut(
        &plan,
        place("blocks[0]"),
        [50.0, 100.0, 60.0],
        [1.0, 0.0, 0.31],
        16.0,
    )
    .unwrap();
    assert_eq!(
        parts[0].1["corners"],
        json!([[64, 7], [3, 7], [3, 135], [32, 135]]),
        "{}",
        parts[0].1
    );
    for (_, row) in &parts {
        for corner in row["corners"].as_array().unwrap() {
            let x = corner[0].as_i64().unwrap();
            assert!([3, 131].contains(&x) || x % 16 == 0, "{row}");
        }
        assert_eq!((&row["bottom"], &row["top"]), (&json!(5), &json!(261)));
    }
}

#[test]
fn a_part_of_a_mover_can_be_cut() {
    let plan = hall(&json!({"movers": [{"kind": "rotate", "parts": {"blocks": [
        {"min": [200, 0, 0], "max": [300, 20, 20]}, {"min": [0, 0, 0], "max": [100, 100, 100]}]}}]}));
    let next = parted(
        &plan,
        "movers[0].parts.blocks[1]",
        [40.0, 40.0, 0.0],
        [1.0, 1.0, 0.0],
        8.0,
    );
    assert_eq!(
        next["movers"][0]["parts"]["blocks"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        next["movers"][0]["parts"]["hulls"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    built(&next);
}

fn striped_wall() -> Value {
    hall(&json!({"blocks": [{
        "corners": [[0, 0], [8, 0], [960, 0], [960, 128], [0, 128]],
        "bottom": 0, "top": 256, "texture": "tile514"
    }]}))
}

#[test]
fn a_cut_keeps_a_picture_run_onto_a_narrow_strip_of_wall() {
    let (mut plan, entry) = run_on(
        &striped_wall(),
        ("blocks[0]", "wall1"),
        ("blocks[0]", "wall0"),
    );
    assert_eq!(entry, json!({"texture": "tile514"}));
    let check = |plan: &Value| {
        let next = parted(plan, "blocks[0]", [0.0, 128.0, 0.0], [0.0, 1.0, 0.0], 8.0);
        same_look(plan, &next, "same picture");
    };
    check(&plan);
    plan["scales"] = json!({"tile514": 192});
    plan["blocks"][0]["faces"]["wall0"] = json!({"shift": [192, 0], "glows": false});
    check(&plan);
}

#[test]
fn a_cut_cannot_paint_over_a_narrow_strip_of_wall() {
    let mut plan = striped_wall();
    for faces in [
        json!({"wall0": {"texture": "stripe"}, "wall1": {"texture": "brick"}}),
        json!({"wall0": {"texture": "stripe"}}),
        json!({"wall0": {"glows": true}}),
        json!({"wall0": {"reflection": 50}}),
        json!({"wall0": {"roughness": 20}}),
        json!({"wall0": {"shift": [128, 0]}}),
    ] {
        plan["blocks"][0]["faces"] = faces;
        built(&plan);
        let result = cut(
            &plan,
            place("blocks[0]"),
            [0.0, 128.0, 0.0],
            [0.0, 1.0, 0.0],
            8.0,
        );
        let why = result.unwrap_err();
        assert!(why.contains("wall0") && why.contains("wall1"), "{why}");
    }
}

#[test]
fn what_cannot_be_cut_is_told() {
    let bent = json!([[0, 0], [100, 0], [100, 100], [50, 20], [0, 100]]);
    let even = json!([[0, 0], [100, 0], [200, 0], [200, 100], [0, 100]]);
    let plan = hall(&json!({
        "blocks": [
            {"min": [0, 0, 0], "max": [64, 64, 64]},
            {"corners": bent, "bottom": 0, "top": 50},
            {"corners": even, "bottom": 0, "top": 50, "faces": {"wall0": {"texture": "a"}, "wall1": {"texture": "b"}}},
            {"min": [0, 0], "max": [64, 64, 64]},
        ],
        "pillars": [{"at": [0, 0, 0]}],
    }));
    let told = |of: &str, at: P, normal: P| cut(&plan, place(of), at, normal, 8.0).unwrap_err();
    let (at, way) = ([32.0; 3], [1.0, 0.0, 0.0]);
    assert!(told("blocks[0]", [70.0, 0.0, 0.0], way).contains("does not go through"));
    assert!(told("blocks[0]", [64.0, 0.0, 0.0], way).contains("does not go through"));
    assert!(told("blocks[0]", [63.6, 0.0, 0.0], way).contains("splinter"));
    assert!(told("blocks[0]", [63.7, 63.7, 63.7], [1.0; 3]).contains("splinter"));
    assert!(told("blocks[0]", at, [0.0; 3]).contains("a direction"));
    assert!(told("blocks[0]", at, [f64::NAN, 0.0, 0.0]).contains("a direction"));
    assert!(told("blocks[0]", [f64::INFINITY; 3], way).contains("a direction"));
    assert!(told("blocks[0]", [1e300; 3], [1e300; 3]).contains("does not go through"));
    assert!(told("blocks[1]", at, way).contains("bends inwards"));
    let text = told("blocks[2]", [0.0, 0.0, 50.0], [0.0, 0.0, 1.0]);
    assert!(text.contains("`wall0` and `wall1`"), "{text}");
    assert!(cut(&plan, place("blocks[2]"), [100.0, 0.0, 0.0], way, 4.0).is_ok());
    assert!(
        told("blocks[3]", at, way).starts_with("blocks[3]: `min`"),
        "{}",
        told("blocks[3]", at, way)
    );
    for wrong in ["pillars[0]", "blocks[9]", "blocks", "rooms[0]", "plan"] {
        assert!(told(wrong, at, way).contains("only a block, a ramp or a hull"));
    }
    for grid in [-1.0, f64::NAN, f64::INFINITY, 1e30, 1e-30] {
        assert!(cut(&plan, place("blocks[0]"), at, way, grid).is_ok());
    }
    assert!(cut(&json!([]), place("blocks[0]"), at, way, 1.0).is_err());
}

#[test]
fn a_hull_that_is_called_flat_has_one_side_for_points_that_nearly_lie_in_a_plane() {
    let sides = |off: [f64; 5], flat: bool| {
        let points = json!([
            [off[0], 0, 0],
            [64, off[1], 0],
            [64, 0, 64.0 + off[2]],
            [0, 0, 64],
            [0, 64.0 + off[3], 0],
            [64.0 + off[4], 64, 0],
            [64, 64, 64],
            [0, 64, 64.0 + off[3]],
        ]);
        let plan = hall(&json!({"hulls": [{"points": points, "flat": flat}]}));
        let made = built(&plan);
        let own = |f: &&Flank| f.place.list == "hulls";
        made.flanks.iter().filter(own).count()
    };
    assert_eq!(sides([0.004, 0.003, 0.004, 0.003, 0.004], true), 6);
    let few = [0.005, 0.0, 0.0, 0.0, 0.006];
    assert_eq!(sides(few, true), 6);
    assert!(sides(few, false) > 6);
}

#[test]
fn wild_plans_and_places_end_in_an_answer() {
    let mut seed = 5;
    let numbers = [
        json!(0),
        json!(-1),
        json!(64),
        json!(0.5),
        json!(1e30),
        json!(-1e300),
        json!(null),
        json!("x"),
        json!([1, 2]),
        json!({}),
        json!(true),
        json!([1e30, 0]),
        json!([0, 0, 0]),
    ];
    let keys = [
        "min", "max", "corners", "points", "from", "to", "bottom", "top", "turn", "faces",
        "texture", "width", "flat",
    ];
    let inner = ["texture", "shift", "scale", "turn", "fit", "glows", "x"];
    let names = ["top", "north", "wall0", "left", "0-1-2", "side0", ""];
    let mut pick = |n: usize| (hash(&mut seed) * n as f64) as usize;
    for _ in 0..3000 {
        let mut plan = hall(&json!({
            "blocks": [{"min": [0, 0, 0], "max": [64, 64, 64], "faces": {"north": {"fit": 1}}}, {"corners": [[0, 0], [50, 0], [0, 50]], "bottom": 0, "top": 9}],
            "ramps": [{"from": [0, 0, 0], "to": [0, 100, 100]}],
            "hulls": [{"points": [[0, 0, 0], [64, 0, 0], [0, 64, 0], [0, 0, 64]]}],
            "walls": [{"from": [0, 0, 0], "to": [0, 0, 100]}],
        }));
        for _ in 0..=pick(3) {
            let list = ["blocks", "ramps", "hulls", "walls", "rooms"][pick(5)];
            let row = &mut plan[list][0];
            if pick(2) == 0 {
                row[keys[pick(keys.len())]] = numbers[pick(numbers.len())].clone();
            } else if row["faces"].is_null() || row["faces"].is_object() {
                row["faces"][names[pick(names.len())]] =
                    json!({inner[pick(inner.len())]: numbers[pick(numbers.len())].clone()});
            }
        }
        let made = geometry(&plan);
        for v in &made.mesh.vertices {
            assert!(v.uv.iter().chain(&v.at).all(|v| v.is_finite()), "{plan}");
        }
        let at = [pick(70) as f64, pick(70) as f64, pick(70) as f64];
        let way = [
            [1.0, 0.0, 0.0],
            [0.3, 1.0, 0.2],
            [0.0, 0.0, -1.0],
            [f64::MAX; 3],
        ][pick(4)];
        for of in ["blocks[0]", "blocks[1]", "ramps[0]", "hulls[0]"] {
            for (_, row) in cut(&plan, place(of), at, way, 8.0).into_iter().flatten() {
                assert!(row.is_object());
            }
            let _ = wrap(
                &plan,
                (place(of), names[pick(names.len())]),
                (place("rooms[0]"), "north"),
            );
        }
    }
}

fn put_on(plan: &mut Value, of: Place, name: &str, laid: &Value) {
    let own = row(plan, of).as_object_mut().unwrap();
    let faces = own.entry("faces").or_insert(json!({}));
    let face = faces.as_object_mut().unwrap().entry(name.to_owned());
    let face = face.or_insert(json!({})).as_object_mut().unwrap();
    for key in ["shift", "scale", "turn", "fit"] {
        face.remove(key);
    }
    face.extend(laid.as_object().unwrap().clone());
}

fn shifted(row: &mut Value, by: P) {
    for key in ["at", "min", "max", "from", "to"] {
        if let Some(point) = row.get_mut(key).and_then(Value::as_array_mut) {
            for (v, by) in point.iter_mut().zip(by) {
                *v = json!(v.as_f64().unwrap() + by);
            }
        }
    }
}

fn middle(ring: &[P]) -> P {
    let sum = ring
        .iter()
        .fold([0.0; 3], |s, p| [0, 1, 2].map(|i| s[i] + p[i]));
    sum.map(|v| v / ring.len() as f64)
}

#[test]
fn a_picture_stays_on_a_thing_that_moves() {
    let look: Value = serde_json::from_str(PLACED).unwrap();
    let by = [40.0, 24.0, -72.0];
    for (list, own) in [
        (
            "blocks",
            json!({"min": [-64, 128, -96], "max": [70, 384, 96]}),
        ),
        (
            "blocks",
            json!({"min": [-64, 128, -96], "max": [70, 384, 96], "turn": 33, "faces": {"south": look, "top": {"fit": 2}}}),
        ),
        (
            "pillars",
            json!({"at": [0, 0, 0], "radius": 64, "height": 256, "sides": 8}),
        ),
        (
            "walls",
            json!({"from": [-256, 32, 0], "to": [256, 32, 64], "bottom": 0, "top": 200, "thickness": 32}),
        ),
        (
            "ramps",
            json!({"from": [0, 0, 300], "to": [0, 128, -212], "width": 128, "thickness": 32}),
        ),
        (
            "props",
            json!({"kind": "crate", "at": [0, 40, 0], "angle": 20}),
        ),
    ] {
        let plan = hall(&json!({ list: [own] }));
        let of = Place::row(if list == "blocks" { "blocks" } else { list }, 0);
        let tailor = Tailor::new(&plan);
        let mut next = plan.clone();
        shifted(row(&mut next, of), by);
        let names = tailor.names(of);
        assert!(names.len() > 4, "{list} {names:?}");
        let moved = Tailor::new(&next);
        for name in &names {
            let old = tailor.sheets(of, name).unwrap().remove(0);
            let new = moved.sheets(of, name).unwrap().remove(0);
            let lie = old.lie.moved(by);
            if !new.shows(&lie) {
                put_on(&mut next, of, name, &moved.laid(&new, &lie).unwrap());
            }
        }
        let (before, after) = (geometry(&plan), geometry(&next));
        let mut seen = 0;
        for name in &names {
            let side = flank(&before, &of.to_string(), name);
            let at = middle(&side.ring);
            let to = [0, 1, 2].map(|i| at[i] + by[i]);
            let one = look_all(&before, of, at, side.normal);
            let two = look_all(&after, of, to, side.normal);
            if let (Some(one), Some(two)) = (one, two) {
                assert!(alike(one, two), "{list} {name} {one:?} {two:?}\n{next}");
                seen += 1;
            }
        }
        assert!(seen > 2, "{list} {seen}");
    }
}

fn look_all(made: &Geometry, of: Place, at: P, normal: P) -> Option<[f64; 2]> {
    look(made, |p| p == of, at, normal).map(|s| s.uv)
}

#[test]
fn a_picture_can_be_put_where_it_shall_lie() {
    let plan = hall(&json!({"blocks": [{"min": [-64, 128, -96], "max": [70, 384, 96]}]}));
    let of = place("blocks[0]");
    let tailor = Tailor::new(&plan);
    let sheet = tailor.sheets(of, "south").unwrap().remove(0);
    let none = tailor.laid(&sheet, &sheet.lie).unwrap();
    assert_eq!(none, json!({}));
    let lie = Lie {
        at: [sheet.lie.at[0] - 17.0, sheet.lie.at[1] + 9.0],
        size: [128.0, 64.0],
        ..sheet.lie
    };
    let laid = tailor.laid(&sheet, &lie).unwrap();
    assert_eq!(laid["scale"], json!([128, 64]));
    let mut next = plan.clone();
    put_on(&mut next, of, "south", &laid);
    let again = Tailor::new(&next).sheets(of, "south").unwrap().remove(0);
    for p in &sheet.ring {
        assert!(alike(again.lie.uv(*p), lie.uv(*p)), "{laid}");
    }
}
