#![allow(clippy::unwrap_used)]

use nxmap::{Place, Plan, Weight, geometry, inspect, jump_nodes};
use serde_json::{Value, json};

fn yard() -> Value {
    json!({
        "rooms":[{"name":"yard","min":[-1024,0,-1024],"max":[1024,1024,1024]}],
        "start":{"at":[0,0,800]},
        "exit":{"at":[0,0,-960],"angle":180},
        "actors":[]
    })
}

fn problems(plan: &Value) -> Vec<&'static str> {
    inspect(plan, &[]).iter().map(|p| p.code).collect()
}

#[test]
fn waiting_changes_only_the_intended_fields() {
    let mut plan = yard();
    plan["actors"] = json!([
        {"kind":"item_redkey","at":[0,0,0],"sends":11},
        {"kind":"beast_brute","at":[640,0,0],"wait":"hidden","tag":11,"skill":252,"sends":77},
        {"kind":"beast_brute","at":[-640,0,0],"wait":"asleep","tag":11,"skill":252},
        {"kind":"beast_brute","at":[-320,0,0],"tag":11},
        {"kind":"beast_brute","at":[-120,0,0],"set":{"value":-9}}
    ]);
    let shape = geometry(&plan);
    let at = |i| {
        shape
            .things
            .iter()
            .find(|z| z.place == Some(Place::row("actors", i)))
            .unwrap()
    };
    assert_eq!(at(0).sends, at(1).tag);
    assert_eq!(
        (at(1).skill, at(1).sends, at(1).number("value")),
        (252, 77, 7.0)
    );
    assert!(at(1).hidden_enemy());
    assert_eq!(at(2).skill, 124);
    assert!(at(2).waiting_enemy() && !at(2).hidden_enemy());
    assert!(!at(3).waiting_enemy());
    assert!(!at(4).opponent());
    assert!(!problems(&plan).iter().any(|c| c.starts_with("enemy-")));
    plan["actors"][1]["wait"] = json!("now");
    assert!(Plan::from_json(&plan).is_err());
    plan["actors"][1]["wait"] = json!("hidden");
    plan["actors"][1]["set"] = json!({"value":-9});
    assert!(Plan::from_json(&plan).is_err());
}

#[test]
fn the_player_must_be_able_to_start_the_fight() {
    let mut plan = yard();
    plan["actors"] = json!([
        {"kind":"beast_brute","at":[512,0,256],"wait":"hidden","tag":11,"sends":20},
        {"kind":"beast_hollow","at":[-512,0,256],"wait":"hidden","tag":11,"sends":20},
        {"kind":"toastcounter","at":[0,0,0],"tag":20,"sends":21},
        {"kind":"item_redkey","at":[0,0,0],"sends":11}
    ]);
    plan["exit"]["tag"] = json!(21);
    let found = inspect(&plan, &[]);
    assert!(
        !found
            .iter()
            .any(|p| p.weight == Weight::Error || p.code.starts_with("enemy-")),
        "{found:?}"
    );
    plan["actors"][3]["at"] = json!([3000, 0, 3000]);
    assert!(problems(&plan).contains(&"enemy-unreached"));
    plan["actors"].as_array_mut().unwrap().pop();
    assert!(problems(&plan).contains(&"enemy-uncalled"));
    plan["actors"][2]["sends"] = json!(11);
    assert!(problems(&plan).contains(&"enemy-unreached"));
}

#[test]
fn the_caller_cannot_be_locked_behind_its_own_enemy() {
    let mut plan = yard();
    plan["rooms"]
        .as_array_mut()
        .unwrap()
        .push(json!({"name":"store","min":[-512,0,-2112],"max":[512,512,-1088]}));
    plan["doors"] = json!([{"from":"yard","to":"store","kind":"destpathvator_trig","tag":52}]);
    plan["actors"] = json!([
        {"kind":"beast_brute","at":[0,0,0],"wait":"hidden","tag":51,"sends":52},
        {"kind":"item_redkey","at":[0,0,-1700],"sends":51}
    ]);
    plan["exit"]["at"] = json!([0, 0, -1984]);
    assert!(problems(&plan).contains(&"enemy-unreached"));
    plan["actors"].as_array_mut().unwrap().push(json!({
        "kind":"switch_1","angle":270,"at":[-960,0,0],"sends":51,"set":{"exarg":3}
    }));
    assert!(problems(&plan).contains(&"enemy-unreached"));
    assert!(nxmap::check_finish(&built(&plan)).is_err());
    plan["doors"][0] = json!({"from":"yard","to":"store","sends":51});
    let shape = geometry(&plan);
    assert_eq!(shape.movers[0].zone.sends, 51);
    assert!(!problems(&plan).contains(&"enemy-unreached"));
    plan["windows"] = plan.as_object_mut().unwrap().remove("doors").unwrap();
    let pane = geometry(&plan);
    assert_eq!(pane.movers[0].zone.kind, "glass");
    assert_eq!(pane.movers[0].zone.sends, 51);
    plan["windows"][0]["glass"] = json!("none");
    assert!(Plan::from_json(&plan).is_err());
}

#[test]
fn a_call_checks_the_space_and_the_sight_line() {
    let mut plan = yard();
    plan["actors"] = json!([
        {"kind":"beast_brute","at":[0,0,0],"wait":"hidden","tag":8},
        {"kind":"timed_trig","at":[640,0,0],"tag":7,"sends":8}
    ]);
    plan["triggers"] = json!([{"kind":"trig","min":[-320,0,-64],"max":[320,192,64],"sends":7}]);
    assert!(problems(&plan).contains(&"enemy-overlap"));
    plan["actors"][0]["at"] = json!([512, 0, 0]);
    assert!(problems(&plan).contains(&"enemy-close"));
    plan["blocks"] = json!([{"min":[384,0,-200],"max":[416,384,200]}]);
    assert!(!problems(&plan).contains(&"enemy-close"));
    plan["actors"][0]["at"] = json!([1016, 0, 0]);
    assert!(problems(&plan).contains(&"enemy-wall"));
    plan["actors"].as_array_mut().unwrap().remove(0);
    assert!(problems(&plan).contains(&"tag-unheard"));
}

#[test]
fn a_ledge_gets_landings_on_both_sides_once() {
    let mut plan = yard();
    assert!(jump_nodes(&plan).unwrap().is_empty());
    plan["blocks"] = json!([{"min":[64,0,-832],"max":[960,128,832]}]);
    plan["actors"] = json!([{"kind":"jumpnode","at":[80,0,-944],"lift":192}]);
    let mut placed = jump_nodes(&plan).unwrap();
    plan["actors"].as_array_mut().unwrap().append(&mut placed);
    assert!(!problems(&plan).contains(&"jump-overlap"));
    plan["actors"] = json!([]);
    let nodes = jump_nodes(&plan).unwrap();
    for h in [0.0, 128.0] {
        assert!(nodes.iter().any(|r| r["at"][1] == h), "{nodes:?}");
    }
    plan["actors"] = json!(nodes);
    assert!(jump_nodes(&plan).unwrap().is_empty());
    let found = inspect(&plan, &[]);
    assert!(
        !found.iter().any(|p| p.code.starts_with("jump-")),
        "{found:?}"
    );
    plan["rooms"][0]["max"][1] = json!(400);
    plan["actors"] = json!([]);
    assert!(jump_nodes(&plan).unwrap().is_empty());
}

#[test]
fn a_gap_must_allow_the_player_and_the_jumper_through() {
    let mut plan = yard();
    plan["blocks"] = json!([
        {"min":[-1024,0,-1024],"max":[-192,256,1024]},
        {"min":[192,0,-1024],"max":[1024,256,1024]}
    ]);
    plan["start"]["at"] = json!([-640, 256, 0]);
    plan["exit"]["at"] = json!([640, 256, -960]);
    let nodes = jump_nodes(&plan).unwrap();
    for sign in [-1.0, 1.0] {
        assert!(
            nodes
                .iter()
                .any(|r| r["at"][1] == 256.0 && r["at"][0].as_f64().unwrap() * sign >= 192.0),
            "{nodes:?}"
        );
    }
    plan["rooms"][0]["max"][1] = json!(580);
    assert!(jump_nodes(&plan).unwrap().is_empty());
}

#[test]
fn a_hand_placed_node_needs_a_floor_a_clear_arc_and_room() {
    let mut plan = yard();
    plan["actors"] = json!([
        {"kind":"jumpnode","at":[0,0,0],"lift":96},
        {"kind":"jumpnode","at":[64,0,0],"lift":96},
        {"kind":"jumpnode_autolink","at":[640,600,0]}
    ]);
    let found = problems(&plan);
    assert!(found.contains(&"jump-overlap") && found.contains(&"jump-space"));
    plan["rooms"][0]["max"][1] = json!(304);
    plan["actors"].as_array_mut().unwrap().truncate(1);
    assert!(problems(&plan).contains(&"jump-nowhere"));
}

#[test]
fn a_high_generator_still_opens_the_exit_with_a_waiting_enemy() {
    let mut plan = yard();
    plan["draft"] = json!(true);
    plan["exit"]["tag"] = json!(19);
    for (kind, y) in [("wgen", 896), ("xgen", 704)] {
        plan["blocks"] = json!([{"min":[-256,0,-256],"max":[256,y,256]}]);
        plan["actors"] = json!([
            {"kind":kind,"at":[0,y,0],"sends":19},
            {"kind":"beast_brute","at":[640,0,0],"tag":19,"wait":"hidden"}
        ]);
        let map = built(&plan);
        assert_eq!(nxmap::check_finish(&map), Ok(()), "{kind}");
        assert!(
            !nxmap::check(&map)
                .iter()
                .any(|p| p.code == "enemy-unreached")
        );
    }
}

#[test]
fn ammunition_found_before_the_call_counts_for_the_fight() {
    let mut plan = yard();
    plan["actors"] = json!([
        {"kind":"gun_subgun","at":[0,0,-896],"sends":19},
        {"kind":"ammo_mach","at":[0,0,-832]},
        {"kind":"beast_brute","at":[0,0,384],"set":{"value":-9}},
        {"kind":"beast_brute","at":[0,0,256],"set":{"exarg":10}}
    ]);
    for x in [-448, -256, -64, 128, 320, 512] {
        plan["actors"].as_array_mut().unwrap().push(json!({
            "kind":"beast_brute","at":[x,0,704],"wait":"hidden","tag":19
        }));
    }
    let files = nxmap::map_files(&Plan::from_json(&plan).unwrap()).unwrap();
    let mut map = nxmap::read_files(&files).unwrap();
    let stats = nxmap::measure(&map);
    let foes = &stats["enemies"];
    assert_eq!(foes["count"], 6);
    assert_eq!(foes["waiting"], 6);
    assert!(foes["first_seconds"].as_f64().unwrap() > 1.0);
    assert!(!nxmap::check(&map).iter().any(|p| p.code == "ammo-short"));
    for z in map.zones.iter_mut().filter(|z| z.waiting_enemy()) {
        z.tag = 0;
        z.attributes.remove("value");
    }
    assert!(nxmap::check(&map).iter().any(|p| p.code == "ammo-short"));
}

#[test]
fn the_jump_search_limit_is_local() {
    let mut plan = yard();
    plan["rooms"]
        .as_array_mut()
        .unwrap()
        .push(json!({"name":"far","min":[6000,0,0],"max":[8400,1024,2400]}));
    plan["blocks"] = json!([{"min":[64,0,-832],"max":[960,128,832]}]);
    let nodes: Vec<_> = (0..64)
        .map(|i| json!({"kind":"jumpnode","at":[6128+(i%8)*256,0,128+(i/8)*256],"lift":96}))
        .collect();
    plan["actors"] = json!(nodes);
    assert!(!jump_nodes(&plan).unwrap().is_empty());
    plan["actors"] = json!([]);
    for i in 0..64 {
        plan["actors"]
            .as_array_mut()
            .unwrap()
            .push(json!({"kind":"jumpnode","at":[-832+96*(i%8),0,-336+96*(i/8)],"lift":96}));
    }
    assert!(jump_nodes(&plan).unwrap().is_empty());
}

fn built(plan: &Value) -> nxmap::Map {
    let mut plan = plan.clone();
    plan["lightmap"] = json!(128);
    nxmap::read_files(&nxmap::map_files(&Plan::from_json(&plan).unwrap()).unwrap()).unwrap()
}

fn called() -> Value {
    let mut plan = yard();
    plan["actors"] = json!([
        {"kind":"beast_brute","at":[512,0,0],"wait":"hidden","tag":7,"sends":8},
        {"kind":"item_redkey","at":[-512,0,0],"sends":7}
    ]);
    plan["exit"]["tag"] = json!(8);
    plan
}

#[test]
fn the_caller_and_the_enemy_must_share_a_difficulty() {
    let mut plan = called();
    plan["actors"][0]["skill"] = json!(4);
    plan["actors"][1]["skill"] = json!(1);
    for timer in [false, true] {
        if timer {
            plan["actors"][1]["sends"] = json!(6);
            plan["actors"]
                .as_array_mut()
                .unwrap()
                .push(json!({"kind":"timed_trig","tag":6,"sends":7,"at":[0,0,0]}));
        }
        let map = built(&plan);
        assert!(problems(&plan).contains(&"enemy-unreached"));
        assert!(nxmap::check_finish(&map).is_err());
        assert!(nxmap::measure(&map)["enemies"]["first_seconds"].is_null());
    }
}

#[test]
fn not_that_maxed_can_have_a_fight_of_its_own() {
    let mut plan = called();
    plan["actors"][0]["skill"] = json!(128);
    plan["actors"][1]["skill"] = json!(128);
    let map = built(&plan);
    assert!(!problems(&plan).contains(&"enemy-unreached"));
    assert!(nxmap::check_finish(&map).is_ok());
    assert!(nxmap::measure(&map)["enemies"]["first_seconds"].is_number());
}

#[test]
fn a_repeatable_box_can_count_twice() {
    let mut plan = called();
    plan["actors"][1] =
        json!({"kind":"trigcounter","tag":6,"sends":7,"at":[0,0,0],"set":{"value":2}});
    plan["triggers"] =
        json!([{"kind":"trig_multi","min":[-1024,0,320],"max":[1024,224,384],"sends":6}]);
    assert!(!problems(&plan).contains(&"enemy-unreached"));
    assert!(nxmap::check_finish(&built(&plan)).is_ok());
    plan["triggers"][0]["kind"] = json!("trig");
    assert!(problems(&plan).contains(&"enemy-unreached"));
}

#[test]
fn a_high_pane_can_be_shot_from_below() {
    let mut plan = called();
    plan["actors"].as_array_mut().unwrap().pop();
    plan["rooms"]
        .as_array_mut()
        .unwrap()
        .push(json!({"name":"store","min":[-512,0,-2112],"max":[512,1024,-1088]}));
    plan["exit"]["at"] = json!([512, 0, -960]);
    plan["windows"] = json!([{"from":"yard","to":"store","height":224,"sill":288,"sends":7}]);
    assert!(!problems(&plan).contains(&"enemy-unreached"));
    assert!(nxmap::check_finish(&built(&plan)).is_ok());
    plan["windows"] = json!([]);
    plan["movers"] = json!([{"kind":"glass","min":[-512,288,-4],"max":[-128,544,4],"sends":7}]);
    assert!(nxmap::check_finish(&built(&plan)).is_ok());
}

#[test]
fn a_door_cannot_have_two_destinations() {
    let mut plan = yard();
    plan["doors"] = json!([{"from":"yard","to":"store","kind":"closedoor","opens":"side","leaves":2,"set":{"dtag":12}}]);
    assert!(Plan::from_json(&plan).is_ok());
    plan["doors"][0]["sends"] = json!(7);
    assert!(Plan::from_json(&plan).is_err());
}

#[test]
fn a_sleeping_draft_needs_a_caller_and_a_difficulty() {
    let mut plan = called();
    plan["actors"][0]["wait"] = json!("asleep");
    plan["actors"][0].as_object_mut().unwrap().remove("tag");
    assert!(problems(&plan).contains(&"enemy-uncalled"));
    plan["actors"][0]["tag"] = json!(7);
    plan["actors"][0]["skill"] = json!(192);
    assert!(problems(&plan).contains(&"enemy-skill"));
    plan["actors"][0].as_object_mut().unwrap().remove("wait");
    plan["actors"][0].as_object_mut().unwrap().remove("tag");
    plan["actors"][0]["skill"] = json!(127);
    assert!(!problems(&plan).contains(&"enemy-uncalled"));
}

#[test]
fn a_key_on_another_difficulty_cannot_open_the_way_to_a_caller() {
    let mut plan = called();
    plan["rooms"]
        .as_array_mut()
        .unwrap()
        .push(json!({"name":"store","min":[-512,0,-2112],"max":[512,1024,-1088]}));
    plan["doors"] = json!([{"from":"yard","to":"store","kind":"keydoor_red"}]);
    plan["exit"]["at"] = json!([512, 0, -960]);
    plan["actors"][0]["skill"] = json!(4);
    plan["actors"][1] = json!({"kind":"item_redkey","at":[-512,0,0],"skill":1});
    plan["actors"]
        .as_array_mut()
        .unwrap()
        .push(json!({"kind":"item_greenkey","at":[0,0,-1600],"sends":7,"skill":4}));
    let map = built(&plan);
    assert!(problems(&plan).contains(&"enemy-unreached"));
    assert!(nxmap::check_finish(&map).is_err());
    assert!(nxmap::measure(&map)["enemies"]["first_seconds"].is_null());
    plan["actors"][1]["skill"] = json!(5);
    assert!(nxmap::check_finish(&built(&plan)).is_ok());
}

#[test]
fn every_switch_counts_and_only_a_death_counts_for_all_dead() {
    let mut plan = called();
    plan["actors"][1] = json!({"kind":"switch_1","angle":270,"at":[-960,0,0],"sends":6});
    plan["actors"]
        .as_array_mut()
        .unwrap()
        .push(json!({"kind":"trigcounter","at":[0,0,0],"tag":6,"sends":7}));
    assert!(!problems(&plan).contains(&"enemy-unreached"));
    plan["actors"][1]["set"] = json!({"exarg":"2"});
    assert!(!problems(&plan).contains(&"enemy-unreached"));
    plan["actors"][2]["kind"] = json!("toastcounter");
    assert!(problems(&plan).contains(&"enemy-unreached"));
}
