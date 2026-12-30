use quarry::{doc::Doc, live::bodies, view::scene};
use serde_json::Value;
use serde_json::json;
use std::{env, fs, path::PathBuf, time::Instant};

fn elapsed<T>(f: impl FnOnce() -> T) -> (T, f64) {
    let start = Instant::now();
    (f(), start.elapsed().as_secs_f64() * 1000.)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args_os().skip(1);
    let input = PathBuf::from(args.next().ok_or("plan")?);
    let root = PathBuf::from(args.next().ok_or("scratch")?);
    fs::create_dir_all(&root)?;
    if input == std::path::Path::new("--copies") {
        let plan: Value =
            serde_json::from_str(include_str!("../../examples/outposts/plans/drain.json"))?;
        for n in [5, 20] {
            let mut file = fs::File::create_new(root.join(format!("drain{n}.json")))?;
            serde_json::to_writer(&mut file, &copies(&plan, n))?;
        }
        return Ok(());
    }
    let path = root.join("plan.json");
    fs::File::create_new(&path)?;
    fs::copy(&input, &path)?;
    let mut doc = Doc::at(root.join("rescue"));
    let (ok, open) = elapsed(|| doc.open(&path));
    ok?;
    let plan = doc.plan().clone();
    let mode = args.next();
    if mode.as_deref() == Some(std::ffi::OsStr::new("--near")) {
        let (n, ms) = elapsed(|| {
            let plan = quarry::live::nearby(&plan, None).ok_or("small plan")?;
            let g = nxmap::geometry(&plan);
            let objects = bodies(&plan, &g);
            let draw = scene::draw(&g);
            Ok::<_, &str>((objects.len(), draw.corners.len() / 3))
        });
        let ((geometry, ready), full) = elapsed(|| nxmap::prepare(&plan, None));
        let (a, reuse) = elapsed(|| {
            nxmap::inspect_with(&plan, &[], &Default::default(), &geometry, Some(ready))
        });
        let (b, new) =
            elapsed(|| nxmap::inspect_geometry(&plan, &[], &Default::default(), &geometry));
        assert_eq!(a, b);
        println!("{n:?} {ms:.3} {full:.3} {reuse:.3} {new:.3}");
        return Ok(());
    }
    if let Some(pass @ ("--first" | "--reopen")) = mode.as_deref().and_then(|m| m.to_str()) {
        let mut cuts = nxmap::Cuts::default();
        let (made, ms) = elapsed(|| {
            if pass == "--reopen" {
                let file = args.next().ok_or("saved faces")?;
                cuts.restore(&fs::read(file)?);
            }
            Ok::<_, Box<dyn std::error::Error>>(nxmap::geometry_with(&plan, Some(&mut cuts)))
        });
        let made = made?;
        if pass == "--first" {
            fs::write(root.join("faces.qtri"), cuts.bytes())?;
        }
        let name = input.file_stem().ok_or("name")?.to_string_lossy();
        println!("{name}\t{pass}\t{ms:.3}\t{}", made.mesh.triangles.len());
        return Ok(());
    }
    if mode.as_deref() == Some(std::ffi::OsStr::new("--pieces")) {
        let mut cuts = nxmap::Cuts::default();
        let (cold, first) = elapsed(|| nxmap::geometry_with(&plan, Some(&mut cuts)));
        let bytes = cuts.bytes();
        let size = bytes.len();
        fs::write(root.join("faces.qtri"), bytes)?;
        let mut opened = nxmap::Cuts::default();
        let (again, warm) = elapsed(|| {
            let saved = fs::read(root.join("faces.qtri"))?;
            opened.restore(&saved);
            Ok::<_, std::io::Error>(nxmap::geometry_with(&plan, Some(&mut opened)))
        });
        assert_eq!(cold, again?);
        drop(cold);
        drop(cuts);
        let mut changed = Value::clone(&plan);
        changed["rooms"][0]["wall"] = json!("tile123");
        let (after, wall) = elapsed(|| nxmap::geometry_with(&changed, Some(&mut opened)));
        assert_eq!(after, nxmap::geometry(&changed));
        println!(
            "{}\t{first:.3}\t{warm:.3}\t{wall:.3}\t{size}",
            input.file_stem().ok_or("name")?.to_string_lossy()
        );
        return Ok(());
    }
    let (g, geometry) = elapsed(|| nxmap::geometry(&plan));
    let (b, wire) = elapsed(|| bodies(&plan, &g));
    let (d, draw) = elapsed(|| scene::draw(&g));
    let (_, edit) = elapsed(|| doc.change("Turn", |p| p["start"]["angle"] = json!(43)));
    let (undo_ok, undo) = elapsed(|| doc.undo());
    assert!(undo_ok.is_some());
    let (_, wall) = elapsed(|| doc.change("Wall", |p| p["rooms"][0]["wall"] = json!("tile123")));
    let (ok, save) = elapsed(|| doc.save());
    ok.map_err(|e| format!("{e:?}"))?;
    doc.end();
    let status = fs::read_to_string("/proc/self/status")?;
    let rss = status
        .lines()
        .find(|s| s.starts_with("VmHWM:"))
        .and_then(|s| s.split_whitespace().nth(1))
        .ok_or("rss")?;
    let draft = mode.as_deref() == Some(std::ffi::OsStr::new("--draft"));
    let (result, build) = elapsed(|| {
        nxmap::Plan::from_json(&plan).and_then(|mut p| {
            p.draft |= draft;
            nxmap::write_map(&p, &root.join("map"))
        })
    });
    let name = input.file_stem().ok_or("name")?.to_string_lossy();
    println!(
        "{name}\t{open:.3}\t{geometry:.3}\t{wire:.3}\t{draw:.3}\t{edit:.3}\t{undo:.3}\t{wall:.3}\t{save:.3}\t{rss}\t{build:.3}\t{}\t{}\t{}\t{}",
        g.mesh.triangles.len(),
        b.len(),
        d.pieces.len(),
        result
            .err()
            .unwrap_or_default()
            .lines()
            .next()
            .unwrap_or("ok")
    );
    Ok(())
}
fn shift(row: &mut Value, copy: usize) {
    let dx = [0, 1, -1, 2, -2][copy % 5] * 8192;
    let dy = (copy / 5) as i32 * 6144;
    let add = |v: &mut Value, by: i32| {
        if let Some(n) = v.as_f64() {
            let n = n + f64::from(by);
            *v = if n.fract() == 0.0 {
                json!(n as i64)
            } else {
                json!(n)
            };
        }
    };
    match row {
        Value::Array(rows) => rows.iter_mut().for_each(|r| shift(r, copy)),
        Value::Object(obj) => {
            for (key, value) in obj {
                match key.as_str() {
                    "at" | "min" | "max" | "from" | "to" | "pivot" if value.is_array() => {
                        add(&mut value[0], dx);
                        add(&mut value[1], dy);
                    }
                    "points" | "corners" => {
                        for p in value.as_array_mut().into_iter().flatten() {
                            add(&mut p[0], dx);
                            if key == "points" {
                                add(&mut p[1], dy);
                            }
                        }
                    }
                    "name" | "room" | "link" | "from" | "to" if value.is_string() => {
                        *value = json!(format!("{}_{copy}", value.as_str().unwrap_or_default()));
                    }
                    "bottom" | "top" => add(value, dy),
                    "across" if matches!(value.as_i64(), Some(0 | 3520 | 1792 | 5312)) => {
                        add(value, dx)
                    }
                    _ => shift(value, copy),
                }
            }
        }
        _ => (),
    }
}

fn copies(plan: &Value, n: usize) -> Value {
    let mut out = plan.clone();
    for list in [
        "actors",
        "blocks",
        "corridors",
        "doors",
        "hulls",
        "lights",
        "movers",
        "pillars",
        "pits",
        "props",
        "rooms",
        "stairs",
        "triggers",
        "trims",
    ] {
        if let Some(rows) = out[list].as_array_mut() {
            for copy in 1..n {
                let mut more = plan[list].clone();
                shift(&mut more, copy);
                if let Value::Array(more) = more {
                    rows.extend(more);
                }
            }
        }
    }
    out
}
