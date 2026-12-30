use super::{abi::*, *};

const BASE: &[u8] = b"format = 1\nid = alpha\ntitle = Alpha\nversion = 1.2.3\n";
fn manifest_code(folder: &str, data: &[u8]) -> E {
    Lines::new(data)
        .and_then(|lines| manifest::parse(&lines, folder, |_, _| {}))
        .err()
        .map_or(E::Ok, |e| e.code)
}
#[test]
fn manifest_cases() {
    let cases:&[(bool,&[u8],E)]=&[
(true,b"",E::Ok),
(true,b"author = A # B\nunknown = value\n[custom a]\nfuture=1\n",E::Ok),
(true,b"bad line\n",E::Syntax),
(true,b"Bad = x\n",E::Syntax),
(true,b"[campaign]\n",E::Syntax),
(true,b"[map a] garbage\n",E::Syntax),
(false,b"format=1\nid=alpha\ntitle=Alpha\n",E::Required),
(false,b"format=2\nid=alpha\ntitle=Alpha\nversion=1.0.0\n",E::Ok),
(false,b"format=1\nid=a__b\ntitle=Alpha\nversion=1.0.0\n",E::Value),
(false,b"format=1\nid=alpha\ntitle=\nversion=1.0.0\n",E::Value),
(false,b"format=1\nid=alpha\ntitle=Bad\"Title\nversion=1.0.0\n",E::Value),
(false,b"format=1\nid=alpha\ntitle=Bad\\Title\nversion=1.0.0\n",E::Value),
(false,b"format=1\nid=alpha\ntitle=\xc3\xa9\nversion=1.0.0\n",E::Value),
(false,b"format=1\nid=alpha\ntitle=Alpha\nversion=65536.0.0\n",E::Value),
(false,b"format=1\nid=alpha\ntitle=Alpha\nversion=1.0\n",E::Value),
(false,b"format=1\nid=alpha\ntitle=Alpha\nversion=-1.0.0\n",E::Value),
(true,b"scope = other\n",E::Value),
(true,b"players = 1\n",E::Value),
(true,b"players = 26\n",E::Value),
(true,b"net = udp\n",E::Value),
(true,b"title = Again\n",E::DupKey),
(true,b"other = X\nother = Y\n",E::Ok),
(true,b"[future Thing]\nx = 1\n",E::Ok),
(true,b"[compat some_really_long_mod_identifier]\n",E::Ok),
(true,b"[future a]\n[future a]\n",E::Ok),
(true,b"[future a b]\n",E::Syntax),
(true,b"[campaign nul]\ntitle=N\nepisode=e\n[episode e]\ntitle=E\nmaps=x ending\n",E::Syntax),
(true,b"[campaign c]\ntitle=C\nepisode=e\n[episode e]\ntitle=E\nmaps=aux ending\n",E::Value),
(true,b"[campaign c]\ntitle=C\nepisode=e\n[episode e]\ntitle=E\nmaps=ending\n",E::Value),
(true,b"[map a]\n[map a]\n",E::DupSection),
(true,b"[map ending]\n",E::Value),
(true,b"[campaign a]\ntitle=A\nendless=2\nepisode=b\n[episode b]\ntitle=B\nmaps=x ending\n",E::Value),
(true,b"[campaign a]\nepisode=b\n",E::Required),
(true,b"[campaign a]\ntitle=A\nepisode=b\n",E::Reference),
(true,b"[episode b]\ntitle=B\nmaps = x ending\n",E::Reference),
(true,b"[campaign a]\ntitle=A\nepisode=b,b\n[episode b]\ntitle=B\nmaps=x ending\n",E::Reference),
(true,b"[campaign a]\ntitle=A\nepisode=b,c\n[episode b]\ntitle=B\nmaps=x ending\n[episode c]\ntitle=C\nmaps=x ending\n",E::Reference),
(true,b"[campaign a]\ntitle=A\nepisode=b\n[episode b]\ntitle=B\nmaps=x\n",E::Value),
(true,b"[campaign a]\ntitle=A\nepisode=b\n[episode b]\ntitle=B\nmaps=x ending y\n",E::Value),
(false,b"format=1\nid=other\ntitle=Alpha\nversion=1.0.0\n",E::IdMismatch),
(true,b"script = scripts/../a.luau\n",E::Value),
(true,b"script = scripts/./a.luau\n",E::Value),
(true,b"script = scripts/a.luauc\n",E::Value),
(true,b"script = scripts/a:stream.luau\n",E::Value),
(true,b"script = scripts/A~1.luau\n",E::Value),
(true,b"script = scripts/a .luau/x.luau\n",E::Ok),
(true,b"script = scripts/a /x.luau\n",E::Value),
(true,b"script = /scripts/a.luau\n",E::Value),
(true,b"script = \\\\server\\scripts\\a.luau\n",E::Value),
(true,b"script = scripts/\xc3\xa9.luau\n",E::Value),
(true,b"script = scripts/a?.luau\n",E::Value),
(true,b"script = scripts/a.dll\n",E::Value),
(true,b"script = assets/a.luau\n",E::Value),
(true,b"script = scripts/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a/x.luau\n",E::Value),
(true,b"gamedata = gamedata/con.gd\n",E::Value),
(true,b"gamedata = gamedata/a.gd,\n",E::Value),
(true,b"gamedata = save/a.gd\n",E::Value),
(true,b"[map a]\ndir = C:\\a\n",E::Value),
(true,b"[map a]\ndir = save/data\n",E::Value),
(true,b"[map a]\ndir = maps/a.\n",E::Value),
(true,b"[map a]\ndir = maps/x\n[map b]\ndir = maps/x/y\n",E::Value),
(true,b"memory_mb = 999999999999\n",E::Value),
(true,b"memory_mb = 0\n",E::Value),
(true,b"memory_mb = 65\n",E::Value),
(true,b"script_required = 0\n",E::Ok),
(true,b"script_required = yes\n",E::Value),
(true,b"game_build = -2147483648\n",E::Ok),
(true,b"game_build = 2147483648\n",E::Value),
(true,b"requires=bravo >= 1.2\n",E::Ok),
(true,b"requires=bravo = 2\n",E::Ok),
(true,b"requires=bravo >= 1.2.\n",E::Value),
(true,b"requires=bravo >= 1.2.3.4\n",E::Value),
(true,b"requires=bravo >=\n",E::Value),
(true,b"requires=bravo > 1.2.3\n",E::Value),
(true,b"requires=bravo,,delta\n",E::Value),
(true,b"saves_from = 1.0.0, 1.0.1\nsaves_from = 0.9.0\n",E::Ok),
(true,b"saves_from = 1.0\n",E::Value),
(true,b"saves_from = 1.0.0,\n",E::Value),
(true,b"saves_from = >= 1.0.0\n",E::Value),
(true,b"load_after = a\n",E::Value),
(true,b"conflicts = _internal\n",E::Value),
(true,b"[map a]\nsun = nan 2 3 4\n",E::Value),
(true,b"[map a]\nsun = 1e40 2 3 4\n",E::Value),
(true,b"[map a]\nsun = 1 2 3 -3.402824e38\n",E::Value),
(true,b"[map a]\nsun = 3.4028234663852886e38 2 3 4\n",E::Ok),
(true,b"[map a]\nsun = 1e999999 2 3 4\n",E::Value),
(true,b"[map a]\nsun = 1 2 3\n",E::Value),
(true,b"[map a]\nsun = 0x1p0 2 3 4\n",E::Value),
(true,b"[map a]\nsky = @sky/../a\n",E::Value),
(true,b"[map a]\nsky = sky plane extra\n",E::Value),
(true,b"[map a]\nbgm = @music/con\n",E::Value),
(true,b"[map a]\nbgm = bad-name\n",E::Value),
(true,b"# \xff\n",E::Syntax),
(true,b"# \xed\xa0\x80\n",E::Syntax),
(true,b"# \xc0\x80\n",E::Syntax),
(true,b"# \xf4\x90\x80\x80\n",E::Syntax),
(true,b"# \x7f\n",E::Syntax),
(true,b"# \x01\n",E::Syntax),
(true,b"# bad\rline\n",E::Syntax),
];
    for &(base, text, e) in cases {
        let data = [if base { BASE } else { &[] }, text].concat();
        assert_eq!(
            manifest_code("alpha", &data),
            e,
            "{}",
            String::from_utf8_lossy(text)
        );
    }
}

#[test]
fn limits_and_example() {
    let check = |data: &[u8], e| assert_eq!(manifest_code("alpha", data), e);
    check(&[BASE, b"# a\0b"].concat(), E::Syntax);
    check(&vec![b'#'; 65537], E::Limit);
    check(&vec![b'#'; 1025], E::Limit);
    check(&vec![b'\n'; 2001], E::Limit);
    let mut bytes = BASE.to_vec();
    while bytes.len() < FILE_MAX {
        let n = FILE_MAX.saturating_sub(bytes.len()).min(1025);
        bytes.extend(std::iter::repeat_n(b'#', n.saturating_sub(1)));
        bytes.push(b'\n')
    }
    check(&bytes, E::Ok);
    check(&[BASE, &vec![b'\n'; 1996]].concat(), E::Ok);
    check(&[BASE, &b"saves_from=1.0.0\n".repeat(16)].concat(), E::Ok);
    check(
        &[BASE, &b"saves_from=1.0.0\n".repeat(17)].concat(),
        E::Limit,
    );
    for n in [512, 513] {
        check(
            &[BASE, b"description=", &vec![b'x'; n]].concat(),
            if n == 512 { E::Ok } else { E::Value },
        )
    }
    for n in [64, 65] {
        let maps = (0..n).map(|i| format!("m{i} ")).collect::<String>();
        check(
            &[
                BASE,
                b"[campaign c]\ntitle=C\nepisode=b\n[episode b]\ntitle=B\nmaps=",
                maps.as_bytes(),
                b"ending",
            ]
            .concat(),
            if n == 64 { E::Ok } else { E::Limit },
        )
    }
    for (section, max) in [("campaign", 64), ("episode", 256)] {
        for n in [max, max + 1] {
            let (campaigns, episodes) = if section == "campaign" {
                (n, n)
            } else {
                (1, n)
            };
            let mut data = String::from_utf8_lossy(BASE).into_owned();
            for c in 0..campaigns {
                data.push_str(&format!("[campaign c{c}]\ntitle=C\n"));
                for e in (c..episodes).step_by(campaigns) {
                    data.push_str(&format!("episode=e{e}\n"));
                }
            }
            for e in 0..episodes {
                data.push_str(&format!("[episode e{e}]\ntitle=E\nmaps=m{e} ending\n"));
            }
            check(data.as_bytes(), if n == max { E::Ok } else { E::Limit });
        }
    }
    check(
        &[BASE, &b"gamedata=gamedata/a.gd\n".repeat(17)].concat(),
        E::Limit,
    );
    let spec = include_str!("../../../docs/spec/manifest.md");
    let example = spec
        .split_once("```\n# mods/ember_station")
        .and_then(|(_, s)| s.split_once("\n```"))
        .map(|(s, _)| format!("# mods/ember_station{s}"))
        .unwrap_or_default();
    assert_eq!(manifest_code("ember_station", example.as_bytes()), E::Ok);
}
#[test]
fn wide_sections() {
    let ids = (0..256).map(|i| format!("e{i:03}")).collect::<Vec<_>>();
    let mut data = String::from_utf8_lossy(BASE).into_owned();
    data.push_str("[campaign c]\ntitle=C\n");
    for group in ids.chunks(100) {
        data.push_str(&format!("episode={}\n", group.join(",")))
    }
    for (i, id) in ids.iter().enumerate() {
        data.push_str(&format!("[episode {id}]\ntitle=t\nmaps=m{i:03} ending\n"))
    }
    assert_eq!(manifest_code("alpha", data.as_bytes()), E::Ok);
}
#[test]
fn config_roundtrip() -> Parsed<()> {
    let data=b"\xef\xbb\xbfformat = 1\r\n# comment\r\nenabled = alpha, bravo\r\nenabled = delta\nlast_campaign=alpha:camp\r\nallow_hash_mismatch=1";
    let selection = config::active(&Lines::new(data)?, |_, _| {})?;
    let ids = vec![Id::new("alpha"), Id::new("bravo"), Id::new("delta")];
    assert_eq!(selection.ids, ids);
    assert_eq!(selection.last.text(), "alpha:camp");
    assert_eq!(selection.mismatch, 1);
    let encoded = config::write_active(&ids, "alpha:camp", 1, true, 0)
        .map_err(|e| Diagnostic::new(e, 0, "write"))?;
    assert!(!selection.trace_vfs);
    for lighting in 0..=4 {
        let text = config::write_active(&ids, "", 0, false, lighting)
            .map_err(|e| Diagnostic::new(e, 0, "write"))?;
        assert_eq!(
            config::active(&Lines::new(text.as_bytes())?, |_, _| {})?.lighting,
            lighting
        );
    }
    assert!(config::write_active(&ids, "", 0, false, 5).is_err());
    assert!(config::active(&Lines::new(encoded.as_bytes())?, |_, _| {})?.trace_vfs);
    assert_eq!(
        config::active(&Lines::new(encoded.as_bytes())?, |_, _| {})?.ids,
        ids
    );
    assert!(matches!(
        config::active(&Lines::new(b"enabled=alpha\nformat=2")?, |_, _| {}),
        Err(Diagnostic { code: E::Value, .. })
    ));
    for (s, bad) in [
        ("format=1\nenabled=alpha,bravo\nlast_campaign=alpha:con", 3),
        ("format=1\nenabled=alpha\nenabled=bravo\ntrace_vfs=2", 4),
        ("format=1\nallow_hash_mismatch=2\nenabled=alpha,bravo", 2),
        ("format=1\nenabled=alpha,Heavy-Boots,bravo,", 2),
        ("format=1\nenabled=alpha\nenabled bravo\nenabled=bravo", 3),
        ("format=1\nformat=1\nenabled=alpha,bravo", 2),
        ("enabled=alpha,bravo", 0),
        (
            "format=1\nenabled=alpha\nenabled=br\x01vo\nenabled=bravo",
            3,
        ),
        (
            "format=1\r\nenabled=alpha\r\nenabled=br\rvo\r\nenabled=bravo",
            3,
        ),
        (
            "format=1\nenabled=alpha\nenabled=../bravo\nenabled=bravo",
            3,
        ),
    ] {
        let mut lines = Vec::new();
        let text = config::readable(s.as_bytes());
        let kept = config::active(&Lines::new(text.as_bytes())?, |n, _| lines.push(n))?;
        assert_eq!(kept.ids, [Id::new("alpha"), Id::new("bravo")], "{s}");
        assert_eq!(
            (lines, kept.last.text(), kept.mismatch, kept.trace_vfs),
            (vec![bad], "", 0, false)
        );
    }
    let ansi = config::readable(b"format=1\n# Bj\xf6rn\nenabled=alpha\n");
    let mut lines = 0;
    let kept = config::active(&Lines::new(ansi.as_bytes())?, |_, _| lines += 1)?;
    assert_eq!((kept.ids, lines), (vec![Id::new("alpha")], 0));
    assert_eq!(
        config::active(
            &Lines::new(b"format=1\nfuture=a\nfuture=b\nenabled=alpha")?,
            |_, _| {}
        )?
        .ids
        .len(),
        1
    );
    let order = config::order(
        &Lines::new(b"# comment\r\n bravo \r\n\r\nalpha\r\nunknown\r\nbravo\r\nINVALID\n")?,
        |_, _| {},
    );
    assert_eq!(
        config::write_order(&order).ok().as_deref(),
        Some("bravo\nalpha\nunknown\nbravo\n")
    );
    Ok(())
}
#[test]
fn active_line_limit_counts_original_bytes() -> Parsed<()> {
    let mut data = b"format=1\nenabled=alpha\n#\xef\xbf\xbd".to_vec();
    data.extend(std::iter::repeat_n(b'x', LINE_MAX - 4));
    let text = config::readable(&data);
    assert_eq!(
        config::active(&Lines::new(text.as_bytes())?, |_, _| {})?
            .ids
            .len(),
        1
    );
    data.push(b'x');
    let text = config::readable(&data);
    assert_eq!(
        Lines::new(text.as_bytes()).err().map(|d| (d.code, d.line)),
        Some((E::Limit, 3))
    );
    Ok(())
}
#[test]
fn dependencies_cycles_and_conflicts() -> Parsed<()> {
    let data = [
        ("alpha", ""),
        ("bravo", "conflicts=delta"),
        ("charlie", "requires=alpha>=1"),
        ("delta", ""),
        ("echo", "requires=delta"),
        ("foxtrot", "load_after=golf"),
        ("golf", "requires=foxtrot"),
        ("hotel", "load_after=foxtrot"),
        ("india", "requires=foxtrot"),
        ("juliet", "requires=alpha=1.2.4"),
    ];
    let mut models = Vec::new();
    for (id, extra) in data {
        let text = format!("format=1\nid={id}\ntitle=t\nversion=1.2.3\n{extra}");
        models.push(manifest::parse(
            &Lines::new(text.as_bytes())?,
            id,
            |_, _| {},
        )?);
    }
    let mut nodes = models
        .iter()
        .map(|m| resolve::Node {
            id: m.header.id,
            version: m.header.version,
            requires: &m.requires,
            after: &m.after,
            conflicts: &m.conflicts,
            enabled: true,
            rank: if m.header.id.text() == "bravo" {
                0
            } else {
                usize::MAX
            },
        })
        .collect::<Vec<_>>();
    let mut issues = vec![E::Ok; nodes.len()];
    let order = resolve::resolve(&mut nodes, |i, e, _| {
        if let Some(slot) = issues.get_mut(i) {
            *slot = e
        }
    })
    .map_err(|e| Diagnostic::new(e, 0, "resolve"))?;
    assert_eq!(order, [1, 0, 2, 7]);
    assert_eq!(
        issues,
        [
            E::Ok,
            E::Ok,
            E::Ok,
            E::Conflict,
            E::Dependency,
            E::Cycle,
            E::Cycle,
            E::Ok,
            E::Dependency,
            E::Version
        ]
    );
    Ok(())
}
#[test]
fn broken_dependency_chain_cannot_block_another_mod() -> Parsed<()> {
    let blocked = [Id::new("bravo")];
    let independent = [Id::new("echo")];
    let needs_bravo = [Dependency {
        id: blocked[0],
        ..Default::default()
    }];
    let needs_charlie = [Dependency {
        id: Id::new("charlie"),
        ..Default::default()
    }];
    let mut nodes = ["alpha", "bravo", "charlie", "delta", "echo"].map(|id| resolve::Node {
        id: Id::new(id),
        version: Version::default(),
        requires: match id {
            "charlie" => &needs_bravo,
            "delta" => &needs_charlie,
            _ => &[],
        },
        after: if id == "echo" { &blocked } else { &[] },
        conflicts: match id {
            "alpha" => &blocked,
            "delta" => &independent,
            _ => &[],
        },
        enabled: true,
        rank: 0,
    });
    let mut issues = Vec::new();
    let order = resolve::resolve(&mut nodes, |i, e, _| issues.push((i, e)))
        .map_err(|e| Diagnostic::new(e, 0, "resolve"))?;
    assert_eq!(order, [0, 4]);
    assert_eq!(
        issues,
        [(1, E::Conflict), (2, E::Dependency), (3, E::Dependency)]
    );
    Ok(())
}
#[test]
fn hash_and_discovery() {
    let bytes = b"format=1\nid=alpha\ntitle=alpha\nversion=1.2.3\n";
    let r = Record {
        folder: Id::new("alpha"),
        manifest: Manifest {
            version: Version {
                major: 1,
                minor: 2,
                patch: 3,
            },
            ..Default::default()
        },
        manifest_hash: crate::crypto::sha256(bytes),
        manifest_size: bytes.len(),
        ..Default::default()
    };
    let files = vec![
        discovery::IndexedFile {
            path: c"scripts/main.luau",
            size: 8,
        },
        discovery::IndexedFile {
            path: c"assets/data/Foo.TXT",
            size: 10,
        },
    ];
    let mut hash = crate::crypto::Sha256::new();
    assert!(
        discovery::hash_mod(&mut hash, &r, files, |p, _| Ok(match p.to_bytes() {
            b"mod.txt" => bytes.as_slice(),
            b"scripts/main.luau" => b"return 1",
            _ => b"alpha data",
        }))
        .is_ok()
    );
    let mut records = Vec::new();
    for (path, body) in [
        ("assets/data/foo.txt", b"alpha data".as_slice()),
        ("mod.txt", bytes),
        ("scripts/main.luau", b"return 1"),
    ] {
        records.extend_from_slice(b"alpha\x001.2.3\x00");
        records.extend_from_slice(path.as_bytes());
        records.push(0);
        records.extend_from_slice(&crate::crypto::hex(&crate::crypto::sha256(body)));
        records.push(b'\n')
    }
    assert_eq!(hash.finish(), crate::crypto::sha256(&records));
    assert!(matches!(
        discovery::hash_mod(
            &mut crate::crypto::Sha256::new(),
            &r,
            Vec::new(),
            |_, _| Ok(b"changed")
        ),
        Err(discovery::HashError::File(E::Io, _))
    ));
    let mut mf = Manifest {
        script: Path::new("Scripts/MAIN.luau"),
        ..Default::default()
    };
    assert!(discovery::missing_file(&mf, 0).is_some());
    let mask = discovery::match_files(&mut mf, "scripts/main.luau");
    assert!(discovery::missing_file(&mf, mask).is_none());
    assert_eq!(mf.script.text(), "scripts/main.luau");
    let mut ranks: Vec<_> = (0..257)
        .map(|i| {
            discovery::rank(&Record {
                folder: Id::new(&format!("m{i:03}")),
                requested: i32::from(i == 1 || i == 256),
                ..Default::default()
            })
        })
        .collect();
    ranks.sort_unstable();
    ranks.truncate(MOD_MAX);
    assert!(!ranks.iter().any(|(_, id)| id.text() == "m255"));
}
#[test]
fn fixed_seed_mutations() {
    let mut seed = 0x45d9_f3b1u32;
    let mut next = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed
    };
    for base in [BASE, b"format=1\nenabled=alpha,bravo\n", b"alpha\nbravo\n"] {
        for _ in 0..1024 {
            let mut data = base.to_vec();
            for _ in 0..=next() % 4 {
                if let Some(b) = data.get_mut(
                    (next() as usize)
                        .checked_rem(base.len())
                        .unwrap_or_default(),
                ) {
                    *b = next() as u8
                }
            }
            let _ = manifest_code("alpha", &data);
            if let Ok(lines) = Lines::new(&data) {
                if let Ok(a) = config::active(&lines, |_, _| {}) {
                    assert!(
                        config::write_active(
                            &a.ids,
                            a.last.text(),
                            a.mismatch,
                            a.trace_vfs,
                            a.lighting
                        )
                        .is_ok()
                    )
                }
                assert!(config::write_order(&config::order(&lines, |_, _| {})).is_ok())
            }
        }
    }
}

#[test]
fn manifest_fields_and_diagnostics() -> Parsed<()> {
    let text=b"\xef\xbb\xbfformat=1\r\nid=alpha\r\ntitle=Alpha\r\nversion=65535.0.12\r\nauthor=\xc3\xa9 # name\r\ngame_build=-12\nrequires=bravo,charlie>=1.2\nrequires=delta=2\nconflicts=echo\nload_after=bravo,delta\nnet=host_authority\nplayers=17\nmemory_mb=64\nscript=scripts\\Main.LUAU\nscript_required=1\ngamedata=gamedata/a.gd,gamedata/b.gd\n[campaign camp]\ntitle=Camp\nepisode=ep\n[episode ep]\ntitle=Episode\nmaps=zeta beta ending\n[map beta]\ndir=levels/beta\nbgm=@music/track\nsky=@sky/cloud plane\nsun=.5 -2e2 +3.0 4\ntitle=Beta";
    let m = manifest::parse(&Lines::new(text)?, "alpha", |_, _| {})?;
    assert_eq!(
        (
            m.header.version.major,
            m.header.version.patch,
            m.header.game_build
        ),
        (65535, 12, -12)
    );
    assert_eq!(
        (
            m.header.scope,
            m.header.net,
            m.header.players,
            m.header.memory_mb
        ),
        (1, 1, 17, 64)
    );
    assert_eq!(m.header.author.text(), "é # name");
    assert_eq!(m.header.script.text(), "scripts/Main.LUAU");
    assert_eq!(m.header.script_required, 1);
    assert_eq!(
        (
            m.requires.len(),
            m.after.len(),
            m.conflicts.len(),
            m.header.gamedata_count
        ),
        (3, 2, 1, 2)
    );
    assert_eq!(
        m.requires
            .get(1)
            .map(|d| (d.compare, d.version.to_string())),
        Some((2, "1.2.0".into()))
    );
    assert_eq!(
        m.requires
            .get(2)
            .map(|d| (d.compare, d.version.to_string())),
        Some((1, "2.0.0".into()))
    );
    assert_eq!(
        (m.campaigns.len(), m.episodes.len(), m.maps.len()),
        (1, 1, 2)
    );
    assert!(m.maps.first().is_some_and(|m| m.custom_bgm == 1
        && m.custom_sky == 1
        && m.plane == 1
        && m.explicit_dir == 1
        && m.has_sun == 1
        && m.sun == [0.5, -200.0, 3.0, 4.0]));
    assert!(
        m.maps
            .get(1)
            .is_some_and(|m| m.dir.text() == "maps/map_zeta" && m.title.text() == "zeta")
    );

    let data = [
        BASE,
        b"future=1\n[future X]\nx=y\n[map m]\nsun=1.79769313486231571e308 0 0 1\n",
    ]
    .concat();
    let mut warnings = Vec::new();
    let result = manifest::parse(&Lines::new(&data)?, "alpha", |line, s| {
        warnings.push((line, s.to_owned()))
    });
    assert_eq!(
        warnings,
        [
            (5, "unknown key ignored".into()),
            (6, "unknown section kind ignored".into())
        ]
    );
    assert!(matches!(
        result,
        Err(Diagnostic {
            code: E::Value,
            line: 9,
            ..
        })
    ));
    Ok(())
}

#[test]
fn reference_errors_name_the_line_and_the_maps() {
    let head = "format=1\nid=alpha\ntitle=A\nversion=1.0.0\n[campaign c]\ntitle=C\n";
    let episode = "[episode e]\ntitle=E\n";
    let cases = [
        (
            format!("{head}episode=e\n{episode}maps=yard yard ending\n"),
            10,
            "map yard is used twice",
        ),
        (
            format!(
                "{head}episode=e\n{episode}maps=day night ending\n\
                 [map day]\ndir=maps/yard\n[map night]\ntitle=N\ndir=maps/yard\n"
            ),
            12,
            "maps day and night share the folder maps/yard",
        ),
        (
            format!("{head}episode=e\nepisode=ghost\n{episode}maps=yard ending\n"),
            8,
            "episode ghost has no [episode] section",
        ),
        (
            "format=1\nid=alpha\ntitle=A\nversion=one\n".to_owned(),
            4,
            "version: bad value, expected three numbers such as 1.2.3",
        ),
        ("format=3\n".to_owned(), 1, "format: this mod needs a newer"),
    ];
    for (text, line, reason) in &cases {
        let error = Lines::new(text.as_bytes())
            .and_then(|lines| manifest::parse(&lines, "alpha", |_, _| ()))
            .err();
        assert!(
            error
                .as_ref()
                .is_some_and(|d| d.line == *line && d.reason.starts_with(reason)),
            "{error:?}"
        );
    }
}

#[test]
fn resource_names_match_registry() {
    for value in [
        "bgm=nul",
        "sky=other__cloud",
        "bgm=@music/_theme",
        "sky=@sky/a__b",
    ] {
        let mut manifest = BASE.to_vec();
        manifest.extend(format!("[map room]\n{value}\n").bytes());
        assert_eq!(manifest_code("alpha", &manifest), E::Value, "{value}");
    }
}

#[test]
fn hash_reads_index_once() {
    let mut visits = 0;
    let mut mods = ["aa", "bb", "cc"].map(|id| Record {
        folder: Id::new(id),
        enabled: 1,
        manifest_hash: crate::crypto::sha256(&[]),
        ..Default::default()
    });
    for (slot, m) in (0..).zip(&mut mods) {
        m.slot = slot;
    }
    assert!(
        discovery::hash_set(
            &mut mods,
            3,
            |slot| {
                visits += 1;
                Ok((
                    slot as i32,
                    discovery::IndexedFile {
                        path: c"mapskin/a.txt",
                        size: 0,
                    },
                ))
            },
            |_, _, _| Ok(&[][..]),
            |_, _, _| {}
        )
        .is_ok()
    );
    assert_eq!(visits, 3);
}

#[test]
fn hash_skips_entries_of_runtime_disabled_slots() {
    let mut mods = ["aa", "bb", "cc"].map(|id| Record {
        folder: Id::new(id),
        manifest_hash: crate::crypto::sha256(&[]),
        ..Default::default()
    });
    mods[0].enabled = 1;
    mods[0].slot = 0;
    mods[1].slot = -1;
    mods[2].enabled = 1;
    mods[2].slot = 2;
    let mut reads = Vec::new();
    let digest = discovery::hash_set(
        &mut mods,
        3,
        |i| {
            Ok((
                i as i32,
                discovery::IndexedFile {
                    path: c"mapskin/a.txt",
                    size: 0,
                },
            ))
        },
        |m, _, _| {
            reads.push(m.slot);
            Ok(&[][..])
        },
        |_, _, _| {},
    );
    assert!(digest.is_ok());
    assert_eq!(reads, [0, 0, 2, 2]);
    mods[2].slot = 0;
    assert_eq!(
        discovery::hash_set(
            &mut mods,
            0,
            |_| Err(E::Value),
            |_, _, _| Ok(&[][..]),
            |_, _, _| {}
        ),
        Err(E::Value)
    );
}

#[test]
fn hash_allocation_failure_preserves_selection() {
    let mut mods = [Record {
        enabled: 1,
        slot: 0,
        folder: Id::new("aa"),
        ..Default::default()
    }];
    let result = discovery::hash_set(
        &mut mods,
        0,
        |_| Err(E::Value),
        |_, _, _| Err::<&[u8], _>((E::Memory, "out of memory".into())),
        |m, _, _| m.enabled = 0,
    );
    assert_eq!(
        (result, mods.first().map(|m| m.enabled)),
        (Err(E::Memory), Some(1))
    );
}

#[test]
fn directory_overlap_work_and_diagnostic_order() {
    let dirs: Vec<_> = (0..64).map(|n| format!("maps/map_{n}")).collect();
    let visits = std::cell::Cell::new(0);
    let inputs = dirs
        .iter()
        .map(String::as_str)
        .inspect(|_| visits.set(visits.get() + 1));
    assert_eq!(manifest::overlapping_dir(inputs, 64), None);
    assert!(
        visits.get() <= 2 * dirs.len(),
        "{} directory visits",
        visits.get()
    );
    for paths in [["a/b", "a-x", "a"], ["a", "a-x", "a/b"], ["a", "b", "a"]] {
        assert_eq!(
            manifest::overlapping_dir(paths.into_iter(), 1),
            Some((0, 2))
        );
    }
}

#[test]
fn cascading_requirements_bound_lookup_work() {
    let ids: Vec<_> = (0..13).map(|i| Id::new(&format!("m{i}"))).collect();
    let deps: Vec<_> = ids
        .iter()
        .skip(1)
        .map(|&id| Dependency {
            id,
            ..Default::default()
        })
        .collect();
    let mut nodes: Vec<_> = ids
        .iter()
        .zip(&deps)
        .map(|(&id, dep)| resolve::Node {
            id,
            version: Version::default(),
            requires: std::slice::from_ref(dep),
            after: &[],
            conflicts: &[],
            enabled: true,
            rank: 0,
        })
        .collect();
    let mut lookups = 0;
    resolve::dependency_errors(
        &mut nodes,
        |id| {
            lookups += 1;
            ids.iter().position(|k| k == id).filter(|&i| i < deps.len())
        },
        &mut |_, e, _| assert_eq!(e, E::Dependency),
    );
    assert!(nodes.iter().all(|n| !n.enabled));
    assert!(lookups <= 2 * nodes.len(), "{lookups} dependency lookups");
}

#[test]
fn summary_lists_campaign_maps() {
    let text = b"format = 1\nid = ember\ntitle = Ember\nversion = 1.0.0\nrequires = base\n\
        [campaign c]\ntitle = C\nepisode = e\n[episode e]\ntitle = E\nmaps = a b ending\n";
    let s = summary("ember", text).ok();
    let s = s.as_ref();
    assert_eq!(s.map(|s| s.requires.concat()).as_deref(), Some("base"));
    let episodes = s.and_then(|s| s.campaigns.first()).map(|c| &c.episodes);
    assert_eq!(
        episodes
            .and_then(|e| e.first())
            .map(|e| e.1.join(" "))
            .as_deref(),
        Some("a b ending")
    );
    assert_eq!(
        s.and_then(|s| s.maps.first()),
        Some(&("a".to_owned(), "maps/map_a".to_owned()))
    );
    assert!(summary("other", text).is_err_and(|e| e.contains("line 2")));
}

#[test]
fn summary_tells_what_the_website_shows() {
    let text = b"format = 1\nid = ember\ntitle = Ember\nversion = 1.2.3\nauthor = A\n\
        description = D\nsaves_from = 1.0.0, 1.1.0\nrequires = base, core>=1.2, lib=2.0.1\n\
        net = host_authority\nscript = scripts/main.luau\n[campaign c]\ntitle = C\nepisode = e\n\
        [episode e]\ntitle = First\nmaps = a b ending\n[map b]\ntitle = Second Level\n";
    let found = summary("ember", text);
    assert!(found.is_ok());
    let Ok(s) = found else { return };
    assert_eq!((s.id.as_str(), s.author.as_str()), ("ember", "A"));
    assert_eq!(s.description, "D");
    assert_eq!(Ok(s.version), "1.2.3".parse());
    assert!(s.campaign && s.net && s.script);
    assert_eq!(
        Ok(s.saves_from),
        "1.0.0 1.1.0".split(' ').map(str::parse).collect()
    );
    assert_eq!(s.needs, ["base", "core>=1.2.0", "lib=2.0.1"]);
    assert_eq!(
        s.campaigns
            .first()
            .map(|c| c.episode_titles.concat())
            .as_deref(),
        Some("First")
    );
    assert_eq!(
        s.maps.iter().map(|m| m.0.as_str()).collect::<String>(),
        "ba"
    );
    assert_eq!(s.map_titles, ["Second Level", "a"]);
    for bad in [
        "1.2",
        "1.2.3.4",
        "",
        "1.2.x",
        "+1.2.3",
        "1.2.65536",
        " 1.2.3",
    ] {
        assert!(bad.parse::<Version>().is_err(), "{bad}");
    }
}
