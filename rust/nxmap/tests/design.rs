#![allow(clippy::unwrap_used)]

use nxmap::{Plan, check, guide_faults, measure, read_map, write_map};
use std::fs;
use std::path::{Path, PathBuf};

fn pages() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/design")
}

#[test]
fn the_design_pages_have_no_faults() {
    assert_eq!(guide_faults(&pages()).unwrap(), [""; 0]);
}

#[test]
fn every_plan_on_the_design_pages_builds_clean() {
    let mut built = 0;
    for entry in fs::read_dir(pages()).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let plan = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("map_{name}"));
        let _ = fs::remove_dir_all(&dir);
        write_map(&Plan::from_json(&plan).unwrap(), &dir).unwrap();
        let map = read_map(&dir).unwrap();
        assert!(map.faults.is_empty(), "{name}: {:?}", map.faults);
        assert_eq!(check(&map), [], "{name}");
        let stats = measure(&map);
        assert!(stats["walk"]["route_seconds"].as_f64().unwrap() > 1.0);
        assert_eq!(stats["secrets"]["count"], stats["counts"]["secrets"]);
        built += 1;
    }
    assert!(built >= 4, "{built}");
}
