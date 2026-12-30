#![allow(clippy::unwrap_used)]

use nxmap::Image;
use nxparse::content::reflection;
use serde_json::json;
use std::fs;
use std::process::Command;

#[test]
fn the_builder_samples_the_picture_as_placed() {
    let root = std::env::temp_dir().join(format!("nxmap-panel-{}", std::process::id()));
    let skins = root.join("mapskin");
    let source = root.join("plan.json");
    let level = root.join("maps/map_entry");
    fs::create_dir_all(&skins).unwrap();
    let paint = |file: &str, reverse: bool| {
        let pixels = (0..256)
            .map(|i| {
                if i % 16 < 5 {
                    if reverse {
                        [0, 255, 0, 255]
                    } else {
                        [255, 0, 0, 255]
                    }
                } else if i / 16 > 11 {
                    [0, 255, 0, 255]
                } else {
                    [0, 0, 0, 255]
                }
            })
            .collect();
        let image = Image {
            width: 16,
            height: 16,
            pixels,
        };
        fs::write(skins.join(file), image.encode()).unwrap();
    };
    let build = |turn: i32, repeat: i32, shift: i32| {
        let plan = json!({
            "lighting":"normal","lightmap":256,"floor":"tile157","wall":"dirt","ceiling":"dirt",
            "start":{"at":[0,0,192]},"exit":{"at":[0,0,-224],"label":"Leave","angle":180},
            "rooms":[{"name":"a","min":[-384,0,-384],"max":[384,320,384]}],
            "blocks":[{"min":[-128,96,-360],"max":[128,256,-344],"texture":"tile315",
                "faces":{"south":{"texture":"signal","emission":120,"glows":true,"fit":[repeat,1],"turn":turn,"shift":[shift,0]}}}]
        });
        fs::write(&source, plan.to_string()).unwrap();
        let result = Command::new(env!("CARGO_BIN_EXE_nxmap"))
            .arg("build")
            .arg(&source)
            .arg(&level)
            .arg("--mod")
            .arg(&root)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let bytes = fs::read(level.join("map.nxr")).unwrap();
        reflection::read(&bytes).unwrap().masks.to_vec()
    };
    let missing = build(0, 1, 0);
    assert!(!missing.is_empty());
    assert!(missing.iter().all(|p| p[0] == p[1] && p[1] == p[2]));
    paint("signal.png", false);
    let original = build(0, 1, 0);
    assert!(original.iter().any(|p| p[0] > 180 && p[1] < 80));
    assert!(original.iter().any(|p| p[1] > 180 && p[0] < 80));
    assert!(original != build(90, 1, 0));
    assert!(original != build(0, 2, 0));
    assert!(original != build(0, 1, 64));
    assert!(original == build(0, 1, 256));
    paint("signal.png", true);
    assert!(original != build(0, 1, 0));
    paint("signal_add.png", false);
    assert!(original == build(0, 1, 0));
    fs::rename(skins.join("signal.png"), level.join("signal.png")).unwrap();
    fs::remove_file(skins.join("signal_add.png")).unwrap();
    paint("signal.png", false);
    assert!(original != build(0, 1, 0));
    fs::remove_dir_all(root).unwrap();
}
