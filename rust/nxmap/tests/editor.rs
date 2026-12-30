#![allow(clippy::unwrap_used, clippy::panic)]

use nxmap::{
    Geometry, Place, Plan, Problem, STOPPED, Stuff, Weight, geometry, inspect, map_files,
    map_files_watched, named, read_files, rewrite,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Mutex;

const PLANS: [&str; 5] = [
    "two_rooms/plan.json",
    "two_rooms/parts.json",
    "shapes/plan.json",
    "shapes/works.json",
    "outposts/plans/pit.json",
];

fn text(name: &str) -> String {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    std::fs::read_to_string(folder.join(name)).unwrap()
}

fn plan(name: &str) -> Value {
    serde_json::from_str(&text(name)).unwrap()
}

#[test]
fn preview_reuses_the_room_after_a_lamp_or_wall_edit() {
    let mut plan = json!({
        "lighting":"normal","lightmap":256,"floor":"tile157",
        "rooms":[{"name":"shop","min":[-384,0,-384],"max":[384,320,384]}],
        "blocks":[{"min":[-32,0,-384],"max":[32,288,96],"texture":"tile315"}],
        "lights":[{"at":[-160,256,0],"radius":600,"lamp":"lightsquare"}]
    });
    let mut cuts = nxmap::Cuts::default();
    for (power, end) in [(1., 96), (0.6, 96), (0.6, 224)] {
        plan["lights"][0]["power"] = json!(power);
        plan["blocks"][0]["max"][2] = json!(end);
        let (preview, room) = cuts.light_preview(&plan, &|_| true).unwrap();
        let fresh = nxmap::lit(&plan, true, &|_| true).unwrap();
        assert_eq!(room, geometry(&plan));
        assert_eq!(preview.mesh, fresh.mesh);
        assert_eq!(preview.image, fresh.image);
        assert!(preview.reflections == fresh.reflections);
    }
    assert!(matches!(cuts.light_preview(&plan, &|_| false), Err(e) if e == STOPPED));
}

fn add(plan: &mut Value, list: &str, item: Value) -> Place {
    let rows = plan
        .as_object_mut()
        .unwrap()
        .entry(list)
        .or_insert(json!([]));
    let rows = rows.as_array_mut().unwrap();
    rows.push(item);
    format!("{list}[{}]", rows.len() - 1).parse().unwrap()
}

fn less(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn clicked(made: &Geometry, from: [f64; 3], way: [f64; 3]) -> Option<Place> {
    let hit = |triangle: &[u32; 3]| {
        let [a, b, c] = triangle.map(|i| made.mesh.vertices[i as usize].at.map(f64::from));
        let (u, v) = (less(b, a), less(c, a));
        let normal = cross(u, v);
        let far = dot(normal, less(a, from)) / dot(normal, way);
        let at = less([0, 1, 2].map(|i| from[i] + way[i] * far), a);
        let whole = dot(normal, normal);
        let (s, t) = (
            dot(cross(at, v), normal) / whole,
            dot(cross(u, at), normal) / whole,
        );
        (far > 0.0 && s >= 0.0 && t >= 0.0 && s + t <= 1.0).then_some(far)
    };
    let hits = made.mesh.triangles.iter().enumerate();
    let near = hits
        .filter_map(|(i, t)| Some((hit(t)?, i)))
        .min_by(|a, b| a.0.total_cmp(&b.0))?;
    Some(made.face(near.1 as u32)?.place)
}

#[test]
fn the_geometry_is_the_level_without_its_light() {
    for name in PLANS {
        let mut plan = plan(name);
        plan["draft"] = json!(true);
        let made = geometry(&plan);
        assert_eq!(made.problems, [], "{name}");
        let files = map_files(&Plan::from_json(&plan).unwrap()).unwrap();
        let map = named(
            read_files(&files).unwrap(),
            &Plan::from_json(&plan).unwrap(),
        );
        assert_eq!(made.mesh.triangles, map.mesh.triangles, "{name}");
        assert_eq!(made.mesh.vertices.len(), map.mesh.vertices.len());
        for (a, b) in made.mesh.vertices.iter().zip(&map.mesh.vertices) {
            assert_eq!((a.at, a.uv), (b.at, b.uv), "{name}");
        }
        for surface in &map.surfaces {
            for triangle in [surface.first, surface.first + surface.count - 1] {
                let face = made.face(triangle).unwrap();
                assert_eq!((&face.texture, &face.spec), (&surface.skin, &surface.spec));
            }
        }
        assert_eq!(made.movers.len(), map.movers.len(), "{name}");
        for (moved, mover) in made.movers.iter().zip(&map.movers) {
            assert_eq!(moved.zone.name, mover.name);
            assert_eq!(moved.mesh, mover.mesh);
            let placed = map.zones.iter().find(|z| z.name == mover.name).unwrap();
            assert_eq!((moved.zone.at, moved.zone.turn), (placed.at, placed.turn));
            assert_eq!(moved.zone.place, placed.place);
        }
        let vis = |z: &&nxmap::Zone| z.place.is_some() && z.spec != "mover";
        let things: Vec<_> = map
            .zones
            .iter()
            .filter(vis)
            .map(|z| (z.at, z.place))
            .collect();
        let own: Vec<_> = made.things.iter().map(|z| (z.at, z.place)).collect();
        assert_eq!(own, things, "{name}");
    }
}

#[test]
fn every_piece_leads_back_to_its_row() {
    for name in PLANS {
        let plan = plan(name);
        let made = geometry(&plan);
        let row = |place: Place| plan.pointer(&place.pointer()).is_some();
        let mut next = 0;
        for face in &made.faces {
            assert!(row(face.place), "{name}: {}", face.place);
            assert_eq!(face.first, next);
            next += face.count;
            let corner = made.mesh.triangles[face.first as usize][0] as usize;
            let at = made.mesh.vertices[corner].at.map(f64::from);
            let own = made.solids.iter().filter(|s| s.place == face.place);
            let holds = |s: &nxmap::Solid| {
                (0..3).all(|a| at[a] >= s.min[a] - 0.1 && at[a] <= s.max[a] + 0.1)
            };
            assert!(own.into_iter().any(holds), "{name}: {}", face.place);
        }
        assert_eq!(next as usize, made.mesh.triangles.len());
        assert!(made.face(next).is_none());
        assert!(made.solids.iter().all(|s| row(s.place)), "{name}");
        let mut shafts = made.shafts.iter();
        for mover in &made.movers {
            if let Some(place) = mover.zone.place {
                assert!(row(place), "{name}: {place}");
            } else {
                assert_eq!(mover.zone.kind, "addmover");
                assert!(mover.zone.skin.starts_with("nxshaft"));
                let source = *shafts.next().unwrap();
                assert!(row(source), "{name}: {source}");
            }
        }
        assert!(shafts.next().is_none());
        for list in ["lights", "actors", "triggers", "movers"] {
            let count = plan[list].as_array().map_or(0, Vec::len);
            let moved = made.movers.iter().map(|m| &m.zone);
            let of = |z: &&nxmap::Zone| z.place.is_some_and(|p| p.list == list);
            let places: BTreeSet<Place> = made
                .things
                .iter()
                .chain(moved)
                .filter(of)
                .map(|z| z.place.unwrap())
                .collect();
            assert_eq!(places.len(), count, "{name}: {list}");
        }
    }
}

#[test]
fn a_click_finds_the_object() {
    let mut plan = json!({
        "start": {"at": [0, 0, 400]}, "exit": {"kind": "zone", "min": [-32, 0, -480], "max": [32, 64, -440]},
        "rooms": [{"name": "hall", "min": [-512, 0, -512], "max": [512, 512, 512]}],
        "lights": [{"at": [0, 400, 0]}],
        "blocks": [{"min": [200, 0, -64], "max": [264, 256, 64]}],
        "props": [{"kind": "table", "at": [-256, 0, 0]}],
        "movers": [{"kind": "harddeco", "parts": {"blocks": [{"min": [0, 0, -300], "max": [64, 64, -236]}], "pillars": [{"at": [32, 64, -268]}]}}],
    });
    let made = geometry(&plan);
    assert_eq!(made.problems, []);
    let eye = [0.0, 40.0, 0.0];
    let places = |way| clicked(&made, eye, way).unwrap().to_string();
    assert_eq!(places([1.0, 0.0, 0.0]), "blocks[0]");
    assert_eq!(places([0.0, 0.0, 1.0]), "rooms[0]");
    assert_eq!(
        clicked(&made, [-256.0, 300.0, 0.0], [0.0, -1.0, 0.0])
            .unwrap()
            .to_string(),
        "props[0]"
    );
    let moved = made.solids.iter().filter(|s| s.stuff == Stuff::Mover);
    let parts: Vec<String> = moved.map(|s| s.place.to_string()).collect();
    assert_eq!(
        parts,
        ["movers[0].parts.pillars[0]", "movers[0].parts.blocks[0]"]
            .map(str::to_owned)
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
    );
    plan["blocks"][0] = json!({"min": [200, 0, -64], "max": [100, 256, 64]});
    let made = geometry(&plan);
    assert_eq!(
        clicked(&made, eye, [1.0, 0.0, 0.0]).unwrap().to_string(),
        "rooms[0]"
    );
}

fn told(plan: &Value) -> String {
    let built = Plan::from_json(plan).and_then(|plan| map_files(&plan));
    built.unwrap_err()
}

#[test]
fn one_wrong_object_leaves_the_rest() {
    let sound = plan("shapes/plan.json");
    let whole = geometry(&sound);
    let wrong = [
        (
            "blocks",
            json!({"min": [0, 0, 0], "max": [0, 1, 1]}),
            "max",
            Some([0.0, 0.5, 0.5]),
        ),
        (
            "blocks",
            json!({"corners": [[0, 0], [9, 9], [9, 0], [0, 9]], "bottom": 7, "top": 9}),
            "corners",
            Some([0.0, 7.0, 0.0]),
        ),
        (
            "blocks",
            json!({"min": [0, 0, 0], "max": [9, 9, 9], "colour": 1}),
            "colour",
            Some([4.5; 3]),
        ),
        (
            "walls",
            json!({"from": [0, 0, 0], "to": [99, 0, 0], "openings": [{"at": "x"}]}),
            "openings[0].at",
            Some([0.0; 3]),
        ),
        (
            "walls",
            json!({"from": [0, 0, 0], "to": [99, 0, 0], "openings": [{"at": 90}]}),
            "openings[0].at",
            Some([0.0; 3]),
        ),
        (
            "ramps",
            json!({"from": [1, 2, 3], "to": [1, 2, 3]}),
            "to",
            Some([1.0, 2.0, 3.0]),
        ),
        (
            "props",
            json!({"kind": "sofa", "at": [4, 5, 6]}),
            "kind",
            Some([4.0, 5.0, 6.0]),
        ),
        (
            "lights",
            json!({"at": [30_000, 30_000, 30_000]}),
            "at",
            Some([30_000.0; 3]),
        ),
        (
            "actors",
            json!({"kind": "crate", "at": [1, 2, 3], "link": "nobody"}),
            "link",
            Some([1.0, 2.0, 3.0]),
        ),
        ("actors", json!({"kind": "crate", "at": [1, 2]}), "at", None),
        (
            "triggers",
            json!({"kind": "trig", "min": [0, 0, 0], "max": [2, 2, 2], "set": {"a b": 1}}),
            "set.a b",
            Some([1.0; 3]),
        ),
        (
            "movers",
            json!({"kind": "vator", "min": [0, 0, 0], "max": [2, 2, 2]}),
            "path",
            Some([1.0; 3]),
        ),
        (
            "doors",
            json!({"from": "nowhere", "to": "nothing"}),
            "from",
            None,
        ),
        ("trims", json!({"room": "nowhere"}), "room", None),
    ];
    for (list, row, key, at) in wrong {
        let mut plan = sound.clone();
        let place = add(&mut plan, list, row.clone());
        let made = geometry(&plan);
        let [problem] = made.problems.as_slice() else {
            panic!("{row}: {:?}", made.problems);
        };
        assert_eq!(
            (problem.place, problem.key.as_str()),
            (Some(place), key),
            "{row}"
        );
        assert_eq!((problem.weight, problem.at), (Weight::Error, at), "{row}");
        assert!(
            problem.message.starts_with(&place.to_string()),
            "{}",
            problem.message
        );
        assert_eq!(told(&plan).lines().next(), Some(problem.message.as_str()));
        let others = made.solids.iter().filter(|s| s.place != place);
        assert!(others.eq(&whole.solids), "{row}");
        if made.solids.len() == whole.solids.len() {
            assert_eq!(made.mesh, whole.mesh, "{row}");
            assert_eq!(made.faces, whole.faces, "{row}");
        }
        assert_eq!(inspect(&plan, &[]), made.problems);
    }
}

#[test]
fn a_wrong_row_in_the_middle_does_not_shift_the_others() {
    let mut plan = plan("shapes/plan.json");
    for x in [1, 2, 3] {
        add(
            &mut plan,
            "blocks",
            json!({"min": [x * 40, 0, 0], "max": [x * 40 + 9, 9, 9]}),
        );
    }
    let sound = geometry(&plan);
    plan["blocks"][1] = json!("oh");
    plan["rooms"][0]["max"] = plan["rooms"][0]["min"].clone();
    let made = geometry(&plan);
    let places: Vec<String> = made
        .problems
        .iter()
        .map(|p| p.place.unwrap().to_string())
        .collect();
    assert_eq!(places, ["rooms[0]", "blocks[1]"], "{:?}", made.problems);
    let boxes = |g: &Geometry, list: &str| -> Vec<(Place, [f64; 3])> {
        let own = g
            .solids
            .iter()
            .filter(|s| s.place.list == list && s.stuff == Stuff::Solid);
        own.map(|s| (s.place, s.min))
            .filter(|s| s.0.index != Some(1))
            .collect()
    };
    assert_eq!(boxes(&made, "blocks"), boxes(&sound, "blocks"));
    assert!(boxes(&made, "blocks").len() > 1);
}

#[test]
fn all_faults_are_told_as_data() {
    let mut plan = plan("two_rooms/plan.json");
    let had = plan["lights"].as_array().unwrap().len();
    for _ in 0..50 {
        add(&mut plan, "lights", json!({"at": [0, 0]}));
    }
    let problems = geometry(&plan).problems;
    assert_eq!(problems.len(), 50);
    assert_eq!(problems[49].place, Some(Place::row("lights", had + 49)));
    assert!(told(&plan).ends_with("and 30 more like these"));
    for broken in [
        json!(null),
        json!([]),
        json!({}),
        json!({"rooms": 1, "start": []}),
    ] {
        let made = geometry(&broken);
        assert!(
            !made.problems.is_empty() && made.mesh.triangles.is_empty(),
            "{broken}"
        );
        assert!(Plan::from_json(&broken).is_err());
    }
}

fn only(problems: &[Problem], code: &str) -> Problem {
    let mut own = problems.iter().filter(|p| p.code == code);
    let first = own.next().unwrap_or_else(|| panic!("{code}: {problems:?}"));
    assert!(own.next().is_none(), "{code}: {problems:?}");
    first.clone()
}

#[test]
fn what_the_check_finds_names_the_object() {
    let sound = plan("two_rooms/plan.json");
    assert_eq!(inspect(&sound, &[]), []);
    let finds = [
        (
            "actors",
            json!({"kind": "beast_skul", "at": [0, 0, 0]}),
            "unknown-kind",
        ),
        (
            "triggers",
            json!({"kind": "secrte", "min": [0, 0, 0], "max": [9, 9, 9]}),
            "unknown-kind",
        ),
        (
            "movers",
            json!({"kind": "harddecco", "min": [0, 0, 0], "max": [9, 9, 9]}),
            "unknown-kind",
        ),
        (
            "blocks",
            json!({"min": [30_000, 0, 0], "max": [30_100, 9, 9]}),
            "solid-outside",
        ),
        (
            "props",
            json!({"kind": "table", "at": [30_000, 0, 0]}),
            "solid-outside",
        ),
        (
            "actors",
            json!({"kind": "trigsound", "at": [0, 0, 0], "sends": 77}),
            "tag-unheard",
        ),
        (
            "movers",
            json!({"kind": "jumppad", "min": [0, 0, 0], "max": [9, 9, 9]}),
            "does-nothing",
        ),
    ];
    for (list, row, code) in finds {
        let mut plan = sound.clone();
        let place = add(&mut plan, list, row);
        let problem = only(&inspect(&plan, &[]), code);
        assert_eq!(
            (problem.place, problem.weight),
            (Some(place), Weight::Warning)
        );
        assert!(problem.at.is_some());
        assert!(
            problem.message.contains(&place.to_string()),
            "{}",
            problem.message
        );
        if matches!(code, "unknown-kind" | "solid-outside") {
            assert_eq!(only(&geometry(&plan).problems, code), problem);
        }
        assert!(
            map_files(
                &Plan::from_json(&{
                    plan["draft"] = json!(true);
                    plan
                })
                .unwrap()
            )
            .is_ok()
        );
    }
    let stock: Vec<String> = ["tile157", "tile514", "tile124"].map(str::to_owned).into();
    let mut plan = sound;
    plan["rooms"][1]["editor"] = json!({"texture": "nosuch"});
    plan["rooms"][1]["wall"] = json!("nosuch");
    plan["rooms"][0]["faces"] = json!({"north": {"texture": "wrong"}});
    let mover =
        json!({"kind": "harddeco", "texture": "none_such", "min": [0, 0, 0], "max": [9, 9, 9]});
    let mover = add(&mut plan, "movers", mover);
    let problems = inspect(&plan, &stock);
    for (skin, place, key) in [
        ("nosuch", Place::row("rooms", 1), "wall"),
        ("wrong", Place::row("rooms", 0), "faces.north.texture"),
        ("none_such", mover, "texture"),
    ] {
        let own = problems.iter().filter(|p| p.message.contains(skin));
        let problem = only(&own.cloned().collect::<Vec<_>>(), "texture");
        assert_eq!((problem.place, problem.key.as_str()), (Some(place), key));
    }
}

#[test]
fn notes_of_an_editor_change_nothing() {
    let sound = plan("two_rooms/parts.json");
    let mut noted = sound.clone();
    noted["draft"] = json!(true);
    let before = map_files(&Plan::from_json(&noted).unwrap()).unwrap();
    noted["editor"] = json!({"cameras": [{"at": [1, 2, 3]}], "hidden": ["blocks[0]"], "any": null});
    for list in ["rooms", "lights", "actors", "movers", "doors"] {
        if let Some(rows) = noted.get_mut(list).and_then(Value::as_array_mut) {
            rows.iter_mut()
                .for_each(|row| row["editor"] = json!({"group": 7, "note": "\u{fc}ber"}));
        }
    }
    assert_eq!(geometry(&noted).problems, []);
    assert_eq!(
        map_files(&Plan::from_json(&noted).unwrap()).unwrap(),
        before
    );
    let long = "x".repeat(300 << 10);
    for (pointer, notes) in [
        ("", json!({"note": long})),
        ("", json!("text")),
        ("/rooms/0", json!({"note": long[..5 << 10]})),
        ("/lights/0", json!([1])),
    ] {
        let mut plan = sound.clone();
        plan.pointer_mut(pointer).unwrap()["editor"] = notes;
        let problems = geometry(&plan).problems;
        assert_eq!(
            (problems.len(), problems[0].key.as_str()),
            (1, "editor"),
            "{pointer}"
        );
    }
    let mut plan = sound;
    plan["start"]["editor"] = json!({});
    assert!(told(&plan).contains("unknown key `editor`"));
}

#[test]
fn the_light_tells_how_far_it_is_and_stops() {
    let plan = Plan::from_json(&plan("two_rooms/parts.json")).unwrap();
    let parts = Mutex::new(Vec::new());
    let files = map_files_watched(&plan, &|part| {
        parts.lock().unwrap().push(part);
        true
    });
    assert_eq!(files, map_files(&plan));
    let parts = parts.into_inner().unwrap();
    assert!(parts.len() > 100 && parts[0] == 0.0, "{}", parts.len());
    assert!(parts.iter().all(|p| (0.0..=1.0).contains(p)));
    let most = parts.iter().copied().fold(0.0, f32::max);
    assert!(most > 0.999, "{most}");
    for until in [0.0, 0.2] {
        let calls = Mutex::new(0);
        let made = map_files_watched(&plan, &|part| {
            *calls.lock().unwrap() += 1;
            part < until
        });
        assert_eq!(made, Err(STOPPED.to_owned()));
        assert!(*calls.lock().unwrap() < parts.len() / 2);
    }
}

#[test]
fn a_room_that_glows_on_every_side_can_still_stop_the_light() {
    let value = json!({
        "rooms": [{"name": "hall", "min": [-512, 0, -512], "max": [512, 512, 512], "texture": "fullwhite"}],
        "start": {"at": [0, 0, 300]},
        "exit": {"kind": "zone", "min": [-100, 0, -500], "max": [100, 200, -300]}
    });
    let plan = Plan::from_json(&value).unwrap();
    let stopped = map_files_watched(&plan, &|_| false);
    assert_eq!(stopped.err().as_deref(), Some(STOPPED));
    let parts = Mutex::new(Vec::new());
    let files = map_files_watched(&plan, &|part| {
        parts.lock().unwrap().push(part);
        true
    });
    assert_eq!(files.unwrap(), map_files(&plan).unwrap());
    let parts = parts.into_inner().unwrap();
    assert_eq!(parts.first(), Some(&0.0));
    assert_eq!(parts.last(), Some(&1.0));
}

#[test]
fn a_plan_that_was_not_changed_stays_as_it_was_written() {
    for name in PLANS {
        let (text, mut plan) = (text(name), plan(name));
        assert_eq!(rewrite(&text, &plan).unwrap(), text, "{name}");
        plan["lights"][0]["power"] = json!(0.75);
        let new = rewrite(&text, &plan).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&new).unwrap(), plan);
        let changed = |a: &str, b: &str| a.lines().filter(|l| !b.lines().any(|m| m == *l)).count();
        assert!(changed(&new, &text) <= 1, "{name}\n{new}");
    }
}

fn leaves(value: &Value, at: &str, out: &mut Vec<String>) {
    out.push(at.to_owned());
    match value {
        Value::Array(rows) => {
            for (i, row) in rows.iter().enumerate() {
                leaves(row, &format!("{at}/{i}"), out);
            }
        }
        Value::Object(fields) => {
            for (key, value) in fields {
                leaves(value, &format!("{at}/{key}"), out);
            }
        }
        _ => {}
    }
}

#[test]
fn no_plan_stops_the_program() {
    let mut seed = 11u32;
    let mut roll = |most: usize| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 12) as usize % most
    };
    let odd = [
        json!(null),
        json!(true),
        json!(0),
        json!(-1),
        json!(0.001),
        json!(64),
        json!(-20_000),
        json!(1e18),
        json!(-1e308),
        json!(""),
        json!("hall"),
        json!([]),
        json!({}),
        json!([0, 0, 0]),
        json!([[1, 1], [1, 1], [1, 1]]),
        json!(u64::MAX),
    ];
    let rounds = std::env::var("NX_ROUNDS").map_or(150, |n| n.parse().unwrap());
    let mut faults = 0;
    for name in PLANS {
        let mut sound = plan(name);
        sound["draft"] = json!(true);
        let lights = sound["lights"].as_array_mut().unwrap();
        lights.iter_mut().for_each(|l| l["radius"] = json!(1));
        let mut places = Vec::new();
        leaves(&sound, "", &mut places);
        for _ in 0..rounds {
            let mut plan = sound.clone();
            for _ in 0..=roll(3) {
                let place = &places[roll(places.len())];
                if let Some(value) = plan.pointer_mut(place) {
                    *value = odd[roll(odd.len())].clone();
                }
            }
            let made = geometry(&plan);
            let errors = made.problems.iter().filter(|p| p.weight == Weight::Error);
            let sum = errors.count();
            faults += sum;
            assert_eq!(
                made.faces.last().map_or(0, |f| f.first + f.count) as usize,
                made.mesh.triangles.len()
            );
            assert!(
                made.mesh
                    .vertices
                    .iter()
                    .all(|v| v.at.iter().chain(&v.uv).all(|n| n.is_finite()))
            );
            for problem in &made.problems {
                let place = problem.place.unwrap();
                assert!(
                    place.list == "start"
                        || place.list == "exit"
                        || plan.pointer(&place.pointer()).is_some(),
                    "{problem:?}"
                );
            }
            let built = Plan::from_json(&plan).and_then(|plan| map_files(&plan));
            assert_eq!(sum == 0, built.is_ok(), "{built:?}: {plan}");
        }
    }
    assert!(faults > 100);
}

#[test]
fn the_light_fits_the_faces_and_can_be_stopped() {
    let plan = plan("two_rooms/plan.json");
    let lit = nxmap::lit(&plan, true, &|_| true).unwrap();
    let whole = geometry(&plan).mesh;
    assert_eq!(lit.mesh.triangles, whole.triangles);
    let at = |[u, v]: [f32; 2]| {
        let size = lit.image.width as f32;
        lit.image.at((u * size) as usize, (v * size) as usize)
    };
    let vertices = &lit.mesh.vertices;
    let bright = vertices.iter().map(|v| at(v.light_uv));
    let bright = bright.filter(|dot| dot[..3].iter().any(|v| *v > 30));
    assert!(bright.count() * 2 > vertices.len());
    let stopped = nxmap::lit(&plan, false, &|part| part < 0.5);
    assert_eq!(stopped.err().as_deref(), Some(nxmap::STOPPED));
}

#[test]
fn a_fault_does_not_hide_the_others() {
    let mut plan = plan("two_rooms/plan.json");
    let light = add(&mut plan, "lights", json!({"at": [30_000, 0, 0]}));
    let soda = json!({"kind": "food_soda", "at": [30_000, 0, 0]});
    let soda = add(&mut plan, "actors", soda);
    let places = |plan: &Value| -> Vec<Place> {
        let found = inspect(plan, &[]);
        found.iter().filter_map(|p| p.place).collect()
    };
    assert_eq!(places(&plan), [light, soda]);
    let far = json!({"at": [30_000, 0, 0], "angle": 0});
    let near = std::mem::replace(&mut plan["exit"], far);
    assert_eq!(places(&plan), [light, Place::whole("exit"), soda]);
    plan["exit"] = near;
    let door = add(
        &mut plan,
        "doors",
        json!({"from": "nowhere", "to": "nothing"}),
    );
    assert_eq!(places(&plan), [door, light, soda]);
    plan["rooms"][0]["max"] = plan["rooms"][0]["min"].clone();
    assert_eq!(places(&plan), [Place::row("rooms", 0)]);
}
