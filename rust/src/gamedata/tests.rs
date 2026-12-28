use super::*;

fn row(key: &str, kind: Kind, max: f64, number: f64, hook: u32) -> Row<'_> {
    Row {
        section: "player",
        key,
        kind,
        min: 0.0,
        max,
        vanilla: Value {
            number,
            ..Value::default()
        },
        hook,
    }
}
fn game_mod<'a>(id: &'a str, campaign: bool, files: Vec<&'a [u8]>) -> Mod<'a> {
    Mod {
        id,
        campaign,
        files: Some(files.into_iter().map(Some).collect()),
    }
}

#[test]
fn composition_and_scope() {
    let rows = [
        row("speed", Kind::Float, 100.0, 10.0, 1),
        row("count", Kind::Int, 20.0, 3.0, 2),
        row("flag", Kind::Bool, 1.0, 0.0, 3),
        row("drops", Kind::Drops, 8.0, 0.0, 4),
    ];
    let mods=[
        game_mod("aa",false,vec![b"\xef\xbb\xbf[player]\r\nspeed *= 2 # ok\r\ncount *= 1.5\nflag = 1\ndrops = item_test:0.5\n"]),
        game_mod("bb",true,vec![b"[player]\nspeed *= 3\ncount = 44\nflag *= 0\ndrops = item_bad:0.2\nspeed=nan\nunknown=1\n"]),
    ];
    let mut warnings = Vec::new();
    let mut log = String::new();
    let plan = resolve(
        &rows,
        &mods,
        Some("bb"),
        &mut |s| s == "item_test",
        &mut |m, f, l, s| warnings.push((m, f, l, s.to_owned())),
        Some(&mut |line| {
            log.push_str(line);
            true
        }),
    );
    let Some(plan) = plan else {
        assert!(plan.is_some());
        return;
    };
    assert_eq!(
        plan.iter().map(|p| p.value.number).collect::<Vec<_>>(),
        [60., 20., 1., 0.]
    );
    assert_eq!(plan.last().map(|p| p.value.drop_count), Some(1));
    assert_eq!(
        log,
        "gamedata player.speed bb aa\ngamedata player.count bb aa\n"
    );
    assert_eq!(warnings.len(), 5);
    assert_eq!(
        warnings
            .last()
            .map(|(m, f, l, s)| (*m, *f, *l, s.as_c_str())),
        Some((
            Some(1),
            1,
            3,
            c"player.count is 44 and becomes 20: it can be 0 to 20"
        ))
    );
    let plan = resolve(
        &rows,
        &mods,
        None,
        &mut |_| true,
        &mut |_, _, _, _| {},
        None,
    );
    assert_eq!(
        plan.and_then(|p| p.get(1).map(|p| p.value.number)),
        Some(4.0)
    );
}

#[test]
fn the_active_campaign_comes_last() {
    let exercise = |active| {
        let k = v1::key(0)?;
        let rows = [Row {
            section: k.section.to_str().ok()?,
            key: k.name.to_str().ok()?,
            kind: k.kind,
            min: k.min,
            max: k.max,
            vanilla: Value {
                number: k.default,
                ..Value::default()
            },
            hook: 0,
        }];
        let own = format!("[{}]\n\n{} *= 3\n", rows[0].section, rows[0].key);
        let set = format!("[{}]\n{} = 2\n", rows[0].section, rows[0].key);
        let mods = [
            game_mod("aa", true, vec![own.as_bytes()]),
            game_mod("bb", false, vec![set.as_bytes()]),
        ];
        let program = compile(&rows, &mods, active, &mut |_, _, _, _| {})?;
        let plan = program.0.first()?;
        Some((plan.evaluate(k.default)?.0, plan.last))
    };
    assert_eq!(exercise(Some("aa")), Some((6.0, (0, (1, 3)))));
    assert_eq!(exercise(None), Some((2.0, (1, (1, 2)))));
}

#[test]
fn integer_assignments_reject_fractions_before_rounding() {
    for text in ["199.99999999999999", "1e-400", "20000000000000001e-14"] {
        assert_eq!(
            ScalarOp::parse(Kind::Int, false, text).err(),
            Some(WHOLE),
            "{text}"
        );
    }
    for text in ["0.000", "-0e-400", "2e2", "200.00", "20.00e1", "20000e-2"] {
        assert!(ScalarOp::parse(Kind::Int, false, text).is_ok(), "{text}");
    }
}

#[test]
fn integer_products_drop_only_the_decimal_remainder() {
    let rows = [Row {
        section: "skill.dominator",
        min: 32.,
        ..row("maxCreep", Kind::Int, 270., 200., 33)
    }];
    for (factor, expected) in [
        ("1.15", 230.),
        ("115e-2", 230.),
        ("1.1499999999999999", 229.),
        ("1.154", 230.),
        ("1.1999999999999999999", 239.),
        ("1.999999999999999999999999999999999999999e-1", 39.),
        ("1\nmaxCreep = 9999999999999999\nmaxCreep *= 1e-14", 99.),
        ("1e100\nmaxCreep *= 1e-100", 200.),
        ("-1.159\nmaxCreep *= -1", 231.),
    ] {
        let data = format!("[skill.dominator]\nmaxCreep *= {factor}\n");
        let mods = [game_mod("aa", false, vec![data.as_bytes()])];
        let program = compile(&rows, &mods, None, &mut |_, _, _, _| {});
        assert_eq!(
            program.and_then(|p| p.0.first()?.evaluate(200.)),
            Some((expected, false, false)),
            "{factor}"
        );
        let plan = resolve(
            &rows,
            &mods,
            None,
            &mut |_| false,
            &mut |_, _, _, _| {},
            None,
        );
        assert_eq!(
            plan.and_then(|p| Some(p.first()?.value.number)),
            Some(expected)
        );
    }
}

#[test]
fn schema_capture_and_apply() {
    let exercise = || {
        let mut rows = [row("count", Kind::Int, 20., 3., 1)];
        capture(
            &mut rows,
            |_| {
                Some(Value {
                    number: 5.,
                    ..Value::default()
                })
            },
            |_, _| {},
        )?;
        let mut schema = String::new();
        write_schema(
            &rows,
            |n| Some(n.to_string()),
            |s| {
                schema.push_str(s);
                Some(())
            },
        )?;
        assert_eq!(
            schema,
            "# section.key type min max default\nplayer.count i32 0 20 5\n"
        );
        let mods = [game_mod(
            "alpha",
            true,
            vec![b"[player]\ncount*=2.5\ncount*=1.5\n"],
        )];
        let mut plan = resolve(
            &rows,
            &mods,
            Some("alpha"),
            &mut |_| false,
            &mut |_, _, _, _| {},
            None,
        )?;
        let mut writes = Vec::new();
        let mut ever = [0];
        apply(&rows, &plan, &mut ever, |r, v| {
            writes.push((r.hook, v.number));
            Some(())
        })?;
        assert_eq!(ever, [1]);
        apply(&rows, &plan, &mut ever, |r, v| {
            writes.push((r.hook, v.number));
            Some(())
        })?;
        assert_eq!(writes, [(1, 18.), (1, 5.), (1, 18.)]);
        plan.first_mut()?.hook = 2;
        assert!(apply(&rows, &plan, &mut ever, |_, _| Some(())).is_none());
        assert!(
            super::schema(&[
                row("x", Kind::Bool, 1., 0., 1),
                row("x", Kind::Int, 10., 1., 2)
            ])
            .is_none()
        );
        assert!(
            super::schema(&[
                row("x", Kind::Bool, 1., 0., 1),
                row("y", Kind::Int, 10., 1., 1)
            ])
            .is_none()
        );
        Some(())
    };
    assert!(exercise().is_some());
}

#[test]
fn malformed_lines_and_file_limits() {
    let rows = [row("value", Kind::Float, 10., 1., 1)];
    let run = |files| {
        let mut warnings = Vec::new();
        let plan = resolve(
            &rows,
            &[game_mod("alpha", false, files)],
            None,
            &mut |_| false,
            &mut |_, f, l, m| warnings.push((f, l, m.to_owned())),
            None,
        )?;
        Some((plan.first()?.value.number, warnings.len()))
    };
    let large = vec![b'\n'; FILE_MAX + 1];
    let lines = vec![b'\n'; LINES_MAX + 1];
    assert_eq!(
        run(vec![
            &large,
            &lines,
            b"[player]\nvalue=7\0x",
            b"[player]\nvalue=7\n#\xc0\xaf"
        ]),
        Some((1., 4))
    );
    assert_eq!(run(vec![b""; FILES_MAX + 1]), Some((1., 1)));
    assert_eq!(run(vec![b"[player]\nvalue=0x1p2\nvalue=1e9999\nvalue=inf\nvalue=3.5junk\nvalue=7\n[broken\nvalue=9\n"]),Some((7.,6)));
    assert_eq!(
        run(vec![
            b"[player]\nvalue=4\nbad\x0bline\n",
            b"[player]\nvalue*=2\rbad\nvalue*=2\n[unknown]\na=1\nb=2"
        ]),
        Some((8., 3))
    );
    assert_eq!(run(vec![b"[player]\nvalue=4\r"]), Some((1., 1)));
    let narrow = [row("value", Kind::Float, 0.1, 0., 1)];
    let value = resolve(
        &narrow,
        &[game_mod("alpha", false, vec![b"[player]\nvalue=2"])],
        None,
        &mut |_| false,
        &mut |_, _, _, _| {},
        None,
    )
    .and_then(|p| p.first().map(|e| e.value.number));
    assert!(value.is_some_and(|v| v > 0.09 && v <= 0.1));
}

#[test]
fn fixed_seed_gameplay_mutations() {
    let sample = b"[player]\nvalue=7\nvalue *= 1.5\n";
    let rows = [row("value", Kind::Int, 10.0, 2.0, 1)];
    let mut seed = 0xa7821u32;
    for _ in 0..2048 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let mut data = *sample;
        if let Some(b) = data.get_mut(seed as usize % sample.len()) {
            *b ^= (seed >> 16) as u8;
        }
        let plan = resolve(
            &rows,
            &[game_mod("alpha", false, vec![&data])],
            None,
            &mut |_| false,
            &mut |_, _, _, _| {},
            None,
        );
        assert!(
            plan.as_ref()
                .and_then(|p| p.first())
                .is_some_and(|p| (0.0..=10.0).contains(&p.value.number)
                    && p.value.number.trunc() == p.value.number)
        );
    }
}

#[test]
fn full_schema_and_file_order() {
    let names: Vec<_> = (0..ROWS_MAX).map(|n| format!("s{n}")).collect();
    let rows: Vec<_> = names
        .iter()
        .enumerate()
        .map(|(i, name)| Row {
            section: name,
            ..row("k", Kind::Int, 9., 1., i as u32)
        })
        .collect();
    let text = format!("[s0]\n{}", "zz=1\n".repeat(LINES_MAX - 1));
    let mut warnings = 0usize;
    let plan = resolve(
        &rows,
        &[game_mod("alpha", false, vec![text.as_bytes(); FILES_MAX])],
        None,
        &mut |_| false,
        &mut |_, _, _, _| warnings = warnings.saturating_add(1),
        None,
    );
    assert!(plan.is_some_and(|p| p.iter().all(|e| e.changed == 0)));
    assert_eq!(warnings, FILES_MAX * (LINES_MAX - 1));
    let plan = resolve(
        &rows,
        &[game_mod(
            "alpha",
            false,
            vec![b"[s4095]\nk=7\n[s12]\nk*=3\n"],
        )],
        None,
        &mut |_| false,
        &mut |_, _, _, _| {},
        None,
    );
    assert_eq!(
        plan.as_ref().and_then(|p| p.last()).map(|e| e.value.number),
        Some(7.)
    );
    assert_eq!(
        plan.as_ref()
            .and_then(|p| p.get(12))
            .map(|e| e.value.number),
        Some(3.)
    );
}

#[test]
fn a_pasted_header_cannot_change_the_previous_monster() {
    let rows = [
        Row {
            section: "beast_brute",
            ..row("health", Kind::Float, 100000., 170., 71)
        },
        Row {
            section: "beast_wasp",
            ..row("health", Kind::Float, 100000., 13., 99)
        },
    ];
    for prefix in ["\u{feff}", "\u{200b}", "\u{a0}", "\x0c"] {
        let data = format!(
            "[beast_brute]\nhealth=220\n{prefix}[beast_wasp]\nhealth=7\n[beast_wasp]\nhealth=18"
        );
        let mut warned = Vec::new();
        let plan = resolve(
            &rows,
            &[game_mod("aa", false, vec![data.as_bytes()])],
            None,
            &mut |_| false,
            &mut |_, _, line, _| warned.push(line),
            None,
        );
        assert_eq!(
            plan.map(|p| p.iter().map(|e| e.value.number).collect::<Vec<_>>()),
            Some(vec![220., 18.])
        );
        assert_eq!(warned, [3, 4]);
    }
}

#[test]
fn invalid_section_does_not_reuse_previous_row() {
    let rows = [row("speed", Kind::Float, 100., 4., 1)];
    let mods = [game_mod(
        "aa",
        false,
        vec![b"[player]\n [new\x7f]\nspeed=8\n"],
    )];
    let plan = resolve(
        &rows,
        &mods,
        None,
        &mut |_| false,
        &mut |_, _, _, _| {},
        None,
    );
    assert_eq!(plan.and_then(|p| p.first().map(|e| e.changed)), Some(0));
}

#[test]
fn failed_capture_keeps_snapshot() {
    let mut rows = [
        row("x", Kind::Int, 20., 2., 1),
        row("y", Kind::Int, 20., 3., 2),
    ];
    let mut saved = Vec::new();
    let ok = capture(
        &mut rows,
        |r| {
            (r.hook == 1).then_some(Value {
                number: 8.,
                ..Default::default()
            })
        },
        |i, _| saved.push(i),
    );
    assert!(ok.is_none() && saved.is_empty());
}

#[test]
fn v1_catalog_and_deferred_operands() {
    let exercise = || {
        let keys: Vec<_> = (0..).map_while(v1::key).collect();
        let rows: Vec<_> = keys
            .iter()
            .enumerate()
            .map(|(i, k)| {
                Some(Row {
                    section: k.section.to_str().ok()?,
                    key: k.name.to_str().ok()?,
                    kind: k.kind,
                    min: k.min,
                    max: k.max,
                    vanilla: Value {
                        number: k.default,
                        ..Value::default()
                    },
                    hook: u32::try_from(i).ok()?,
                })
            })
            .collect::<Option<_>>()?;
        let catalog = schema(&rows)?;
        assert_eq!(rows.len(), 145 + numbers::NUMBERS.len());
        assert_eq!(
            rows.iter()
                .filter(|r| r.key == "health" && r.section.starts_with("beast_"))
                .count(),
            73
        );
        assert_eq!(rows.iter().filter(|r| v1::boss(r.section)).count(), 5);
        assert_eq!(
            keys.iter()
                .filter_map(|k| k.class)
                .collect::<BTreeSet<_>>()
                .len(),
            68
        );
        for preset in [
            "visitor",
            "pushover",
            "warrior",
            "dominator",
            "subjugator",
            "maxed",
            "not_that_maxed",
        ] {
            assert_eq!(catalog.get(format!("skill.{preset}").as_str())?.len(), 10);
        }
        let mut output = String::new();
        write_schema(
            &rows,
            |n| Some(n.to_string()),
            |line| {
                output.push_str(line);
                Some(())
            },
        )?;
        for line in [
            "player.jump_speed f32 0 25 13.5",
            "skill.visitor.burnDamage f32 0.3 0.6 0.3",
            "skill.not_that_maxed.maxCreep i32 32 270 270",
            "skill.maxed.autoRespawn bool 0 1 1",
            "beast_brute.damage f32 0 90 31",
            "beast_hunter.health f32 1 100000 13000 * bossHealthRatio",
        ] {
            assert!(output.lines().any(|s| {
                s.split_once(" # ")
                    .is_some_and(|(k, about)| k == line && !about.is_empty())
            }));
        }
        let mods = [game_mod("aa",false,vec![b"[player]\njump_speed *= 2\nrun_speed=1\n[beast_hunter]\nhealth *= 2\n[beast_brute]\ndamage = 102\n[skill.visitor]\nmaxCreep *= 1.5\nmaxCreep *= 1.5\nautoRespawn *= 1\nautoRespawn = 2\nplayerDmg = NaN\n[nonexistent]\ndamage=1\n"]),
                    game_mod("bb",true,vec![b"[player]\njump_speed *= 0.5\n[beast_hunter]\nhealth=230\n"])];
        let mut warnings = 0usize;
        let program = compile(&rows, &mods, None, &mut |_, _, _, _| {
            warnings = warnings.saturating_add(1)
        })?;
        assert_eq!(warnings, 5);
        let at = |section: &str, key: &str| catalog.get(section)?.get(key).copied();
        let eval = |section, key, operand| program.0.get(at(section, key)?)?.evaluate(operand);
        assert_eq!(
            eval("player", "jump_speed", 13.5),
            Some((25.0, true, false))
        );
        assert_eq!(
            eval("beast_hunter", "health", 19500.0),
            Some((39000.0, false, false))
        );
        assert_eq!(
            eval("beast_brute", "damage", 31.0),
            Some((90.0, true, false))
        );
        assert_eq!(
            eval("skill.visitor", "maxCreep", 33.0),
            Some((73.0, false, false))
        );
        assert_eq!(eval("skill.visitor", "autoRespawn", 0.0), None);
        let program = compile(&rows, &mods, Some("bb"), &mut |_, _, _, _| {})?;
        assert_eq!(
            program.0.get(at("player", "jump_speed")?)?.evaluate(13.5),
            Some((13.5, false, false))
        );
        assert_eq!(
            program
                .0
                .get(at("beast_hunter", "health")?)?
                .evaluate(19500.0),
            Some((230.0, false, false))
        );
        Some(())
    };
    assert!(exercise().is_some());
}

#[test]
fn keys_lists_the_whole_v1_schema() {
    let keys: Vec<_> = keys().collect();
    assert_eq!(keys.len(), 145 + numbers::NUMBERS.len());
    assert!(keys.iter().all(|k| !k.section.is_empty()
        && !k.about.is_empty()
        && k.min <= k.vanilla
        && k.vanilla <= k.max));
}

#[test]
fn suggestions_stay_in_the_section() {
    let rows = [
        Row {
            section: "gun_shotgun",
            ..row("pellets", Kind::Int, 20., 8., 1)
        },
        row("armor", Kind::Int, 10., 0., 2),
    ];
    let mods = [game_mod("aa",false,vec![b"[gun_shotgn]\npellets=2\n[gun_shotgun]\npellet=2\n[player]\narmour=2\npellets=2\n[xyz]\n"])];
    let mut messages = Vec::new();
    assert!(
        parse_files(
            &rows,
            &mods,
            None,
            &mut |_, _, _, msg| messages.push(msg.to_string_lossy().into_owned()),
            &mut |_, _, _, _, _| Ok(())
        )
        .is_some()
    );
    assert_eq!(
        messages,
        [
            "unknown section, did you mean [gun_shotgun]?",
            "unknown key, did you mean pellets?",
            "unknown key, did you mean armor?",
            "unknown key",
            "unknown section",
        ]
    );
    assert_eq!(
        unknown("color", ["colour"].into_iter(), false).to_bytes(),
        b"unknown key, did you mean colour?"
    );
}

#[test]
fn number_operands_and_timing() {
    let check = || {
        let mut places = BTreeMap::new();
        for line in include_str!("../../../addr/17658549.tbl").lines() {
            let Some(fields) = line.strip_prefix("num = ") else {
                continue;
            };
            let mut fields = fields.split_whitespace();
            let id = fields.next()?;
            let factor = decimal(fields.nth(3)?)?;
            let addend = decimal(fields.next()?)?;
            assert!(places.insert(id.to_owned(), (factor, addend)).is_none());
        }
        for &(section, key, _, low, high, _, count, _) in numbers::NUMBERS {
            let id = format!("{}.{}", section.to_str().ok()?, key.to_str().ok()?);
            let mut parts = Vec::new();
            for i in 1..=count {
                let name = if i == 1 {
                    id.clone()
                } else {
                    format!("{id}.{i}")
                };
                parts.push(places.remove(&name)?);
            }
            match key.to_bytes() {
                b"reload" | b"fuse" => {
                    for steps in low as i32..=high as i32 {
                        let part = |i: usize| {
                            let &(factor, addend) = parts.get(i)?;
                            Some((f64::from(steps) * factor + addend).round() as i32)
                        };
                        if key.to_bytes() == b"reload" {
                            assert!(part(0)? > 2 && part(0)? < part(1)?);
                            assert_eq!(part(1)?.checked_sub(3)?.checked_add(part(2)?)?, steps);
                        } else {
                            assert_eq!(part(0)?.checked_sub(12)?.checked_add(part(1)?)?, steps);
                        }
                    }
                }
                _ => {}
            }
        }
        assert!(places.is_empty());
        Some(())
    };
    assert!(check().is_some());
}

#[test]
fn documented_numbers() {
    let page = include_str!("../../../docs/spec/gamedata.md");
    for k in keys().filter(|k| {
        k.section == "player"
            || !(k.section.starts_with("skill.") || k.section.starts_with("beast_"))
    }) {
        let prefix = format!("| `{}.{}` |", k.section, k.key);
        let lines: Vec<_> = page
            .lines()
            .filter_map(|s| s.strip_prefix(&prefix))
            .collect();
        assert_eq!(lines.len(), 1, "{prefix}");
        let cells: Vec<_> = lines
            .iter()
            .flat_map(|s| s.split_terminator('|'))
            .map(|s| s.trim().trim_matches('`'))
            .collect();
        assert_eq!(
            cells,
            [
                k.about,
                k.kind,
                &k.vanilla.to_string(),
                &format!("{}–{}", k.min, k.max)
            ],
            "{prefix}"
        );
    }
}

#[test]
fn only_the_first_unknown_names_get_a_guess() {
    let rows = [row("speed", Kind::Float, 100.0, 10.0, 1)];
    let text = format!("[player]\n{}", "sped = 1\n".repeat(300));
    let mods = [game_mod("aa", false, vec![text.as_bytes()])];
    let mut told = Vec::new();
    resolve(
        &rows,
        &mods,
        None,
        &mut |_| false,
        &mut |_, _, _, why| told.push(why.to_string_lossy().contains("did you mean speed?")),
        None,
    );
    assert_eq!(
        (told.len(), told.iter().filter(|guess| **guess).count()),
        (300, 99)
    );
}
