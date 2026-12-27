use super::*;

const NOW: i64 = 1_798_300_000;
const DAY: i64 = 86_400;
const OWNER: u8 = 31;
const SITE: u8 = 32;
const NEXT_SITE: u8 = 33;
const ROSA: u8 = 34;
const OTTO: u8 = 35;
const SERIAL: u32 = 812;

fn key(seed: u8) -> [u8; 32] {
    pair(seed).1
}

fn whole(head: &str, domain: &[u8], signers: &[u8], body: &str) -> Vec<u8> {
    let lines: String = signers
        .iter()
        .map(|seed| sign_line_for(domain, &pair(*seed).0, body.as_bytes()))
        .collect();
    format!("{head}\n{lines}\n{body}").into_bytes()
}

fn open_text(signers: &[u8], body: &str) -> Vec<u8> {
    whole("NXOPEN1", OPEN_DOMAIN, signers, body)
}

fn owner_text(sites: &[(u8, i64)]) -> Vec<u8> {
    let sum = [7; 32];
    let release = Release {
        version: "1.1.0".parse().unwrap(),
        nextural: "1.1.0".parse().unwrap(),
        made: NOW - 40 * DAY,
        size: 9_567_986,
        unpacked: 14_272_797,
        files: 111,
        sha256: sum,
        tree: sum,
        manifest: sum,
        saves_from: Vec::new(),
        requires: Vec::new(),
        page: None,
        sign: None,
    };
    let packed = Packed {
        size: 1_843_200,
        sha256: sum,
    };
    let list = List {
        serial: 41,
        made: NOW - 5 * DAY,
        until: NOW + 175 * DAY,
        nextural: Some(Nextural {
            version: "1.1.0".parse().unwrap(),
            loader: packed,
            foehn: packed,
            news: News::new("Mods by everybody.").unwrap(),
        }),
        open: sites
            .iter()
            .map(|&(seed, until)| SiteKey {
                key: key(seed),
                until,
            })
            .collect(),
        mods: vec![Mod {
            id: "outposts".into(),
            title: "Outposts".into(),
            author: "Atmosphere Studios".into(),
            about: "Three outposts.".into(),
            key: None,
            releases: vec![release],
        }],
        ..Default::default()
    };
    whole("NXLIST1", DOMAIN, &[OWNER], &body(&list))
}

fn owner(sites: &[(u8, i64)]) -> List {
    read_list(&owner_text(sites), &[key(OWNER)]).unwrap()
}

fn manifest_of(id: &str, title: &str, version: &str) -> Vec<u8> {
    format!(
        "format = 1\nid = {id}\ntitle = {title}\nauthor = Rosa\nversion = {version}\nscript = scripts/main.luau\n"
    )
    .into_bytes()
}

fn yard(version: &str) -> Vec<u8> {
    zip(&[
        Raw::stored("yard/maps/map_one/a.png", b"a picture"),
        Raw::stored("yard/mod.txt", &manifest_of("yard", "Yard", version)),
        Raw::stored("yard/scripts/main.luau", version.as_bytes()),
    ])
}

fn program() -> Vec<u8> {
    zip(&[
        Raw::stored("lift/mod.txt", &manifest_of("lift", "Lift", "1.0.0")),
        Raw::stored("lift/scripts/helper.dll", b"MZ a program"),
        Raw::stored("lift/scripts/main.luau", b"return {}\n"),
    ])
}

fn sign(of: &mut Mod, seed: u8) {
    let (pair, key) = pair(seed);
    of.key = Some(key);
    let text = statement(&key, of, &of.releases[0]);
    of.releases[0].sign = Some(*pair.sk.sign(text, None));
}

fn made(id: &str, title: &str, author: &str, seed: u8, release: Release) -> Mod {
    let mut of = Mod {
        id: id.into(),
        title: title.into(),
        author: author.into(),
        about: "A small yard with a lift.".into(),
        key: None,
        releases: vec![release],
    };
    sign(&mut of, seed);
    of
}

fn yard_release(version: &str) -> Release {
    let mut release = release_from("yard", version, &yard(version));
    release.nextural = "1.1.0".parse().unwrap();
    release.made = NOW - 2 * DAY;
    let older = ["1.0.0", "1.0.1"].iter().filter(|old| **old < version);
    release.saves_from = older.map(|old| old.parse().unwrap()).collect();
    release
}

fn plain_release(files: u32) -> Release {
    Release {
        files,
        requires: vec!["yard >= 1.0".into(), "outposts".into()],
        ..yard_release("1.0.0")
    }
}

fn list(mods: Vec<Mod>) -> List {
    List {
        serial: SERIAL,
        made: NOW - DAY,
        until: NOW + 13 * DAY,
        log: Some((1290, [9; 32])),
        mods,
        ..Default::default()
    }
}

fn good() -> List {
    list(vec![
        made("yard", "Yard", "Rosa", ROSA, yard_release("1.0.1")),
        made("pond", "The Pond", "Otto 2", OTTO, plain_release(3)),
    ])
}

fn seen() -> Vec<([u8; 32], u32)> {
    vec![(key(SITE), SERIAL)]
}

fn sites() -> [(u8, i64); 1] {
    [(SITE, NOW + 85 * DAY)]
}

fn refused() -> Vec<(&'static str, Vec<u8>, Error)> {
    let text = body(&good());
    let ok = |body: &str| open_text(&[SITE], body);
    let with = |change: &dyn Fn(&mut List)| {
        let mut list = good();
        change(&mut list);
        ok(&body(&list))
    };
    let sum = "07".repeat(32);
    let packed = format!("loader = 10 {sum}\nfoehn = 10 {sum}\n");
    let other_archive = |list: &mut List| list.mods[0].releases[0].sha256[0] ^= 1;
    let cut = text.find("\n[release yard]").unwrap();
    let end = text.find("\n[mod pond]").unwrap();
    let older = text[cut..end].replacen("1.0.1", "1.0.0", 1);
    vec![
        (
            "signed-by-the-owner",
            open_text(&[OWNER], &text),
            Error::NotSigned,
        ),
        (
            "signed-by-another-site-key",
            open_text(&[NEXT_SITE], &text),
            Error::NotSigned,
        ),
        (
            "words-of-the-other-list",
            whole("NXOPEN1", DOMAIN, &[SITE], &text),
            Error::NotSigned,
        ),
        (
            "head-of-the-other-list",
            whole("NXLIST1", OPEN_DOMAIN, &[SITE], &text),
            Error::NotSigned,
        ),
        (
            "sixteen-days",
            with(&|list| list.until = list.made + 16 * DAY),
            Error::Damaged,
        ),
        (
            "over",
            with(&|list| (list.made, list.until) = (NOW - 15 * DAY, NOW)),
            Error::Stale,
        ),
        (
            "from-the-future",
            with(&|list| (list.made, list.until) = (NOW + 3 * DAY, NOW + 9 * DAY)),
            Error::Early,
        ),
        (
            "lower-serial",
            with(&|list| list.serial = SERIAL - 1),
            Error::OldList,
        ),
        (
            "with-nextural",
            ok(&text.replacen(
                "\n[mod yard]",
                &format!("\n[nextural 1.1.1]\n{packed}\n[mod yard]"),
                1,
            )),
            Error::Damaged,
        ),
        (
            "with-beta",
            ok(&format!("{text}\n[beta 1.1.1-beta.1]\n{packed}")),
            Error::Damaged,
        ),
        (
            "with-open",
            ok(&format!(
                "{text}\n[open {}]\nuntil = {}\n",
                super::text(&key(NEXT_SITE)),
                NOW + DAY
            )),
            Error::Damaged,
        ),
        (
            "two-releases",
            ok(&format!("{}{older}{}", &text[..end], &text[end..])),
            Error::Damaged,
        ),
        (
            "signature-of-another-id",
            with(&|list| list.mods[0].id = "yard2".into()),
            Error::NotSigned,
        ),
        (
            "signature-of-another-version",
            with(&|list| list.mods[0].releases[0].version = "1.0.2".parse().unwrap()),
            Error::NotSigned,
        ),
        (
            "signature-of-another-key",
            with(&|list| list.mods[0].key = Some(key(OTTO))),
            Error::NotSigned,
        ),
        (
            "signature-of-another-archive",
            with(&other_archive),
            Error::NotSigned,
        ),
        (
            "one-letter-in-the-title",
            with(&|list| list.mods[0].title = "Yerd".into()),
            Error::NotSigned,
        ),
        (
            "archive-too-large",
            with(&|list| {
                list.mods[0].releases[0].size = OPEN_ARCHIVE_MAX as u32 + 1;
                sign(&mut list.mods[0], ROSA);
            }),
            Error::Damaged,
        ),
        (
            "unpacked-too-large",
            with(&|list| {
                list.mods[0].releases[0].unpacked = OPEN_UNPACKED_MAX as u32 + 1;
                sign(&mut list.mods[0], ROSA);
            }),
            Error::Damaged,
        ),
        (
            "author-with-a-link",
            with(&|list| list.mods[0].author = "rosa/yard".into()),
            Error::Damaged,
        ),
    ]
}

fn copied() -> List {
    let more = [
        ("outp0sts", "Another One", "Rosa", ROSA),
        ("out_posts", "Another Two", "Rosa", ROSA),
        ("wide_yard", "0utposts", "Rosa", ROSA),
        ("deep_yard", "Deep Yard", "Atm0sphere-Studi0s", OTTO),
        ("nextural", "A Tool", "Rosa", ROSA),
        ("foehn", "A Wind", "Rosa", ROSA),
        ("ou7posts", "Another Three", "Rosa", ROSA),
        ("loud_yard", "Outposts!", "Rosa", ROSA),
        ("near_yard", "Near Yard", "Atrnosphere Studios", OTTO),
        ("new_yard", "Nextural 1.3.0", "Rosa", ROSA),
        ("our_yard", "Our Yard", "nextural.dev", OTTO),
    ];
    let mut list = good();
    for (id, title, author, seed) in more {
        list.mods
            .push(made(id, title, author, seed, plain_release(3)));
    }
    list
}

#[test]
fn the_examples_are_current() {
    let mut lift = release_from("yard", "1.0.0", &yard("1.0.0"));
    let zip = program();
    (lift.size, lift.sha256) = (zip.len() as u32, sha256(&zip));
    lift.made = NOW - 2 * DAY;
    let lift = made("lift", "Lift", "Rosa", ROSA, lift);
    let good = good();
    let new = List {
        serial: 1,
        ..good.clone()
    };
    let mut update = good.clone();
    update.serial += 1;
    update.mods[0] = made("yard", "Yard", "Rosa", ROSA, yard_release("1.0.2"));
    let mut taken_over = update.clone();
    taken_over.mods[0] = made("yard", "Yard", "Otto 2", OTTO, yard_release("1.0.2"));
    let about = format!(
        "now = {NOW}\nserial = {SERIAL}\nowner = {}\nsite = {}\nnext_site = {}\nrosa = {}\notto = {}\n",
        text(&key(OWNER)),
        text(&key(SITE)),
        text(&key(NEXT_SITE)),
        text(&key(ROSA)),
        text(&key(OTTO)),
    );
    let of = &good.mods[0];
    let two = [(SITE, NOW + 5 * DAY), (NEXT_SITE, NOW + 90 * DAY)];
    let list = |list: &List| open_text(&[SITE], &body(list));
    let mut files: Vec<(String, Vec<u8>)> = [
        ("about.txt", about.into_bytes()),
        ("owner.txt", owner_text(&sites())),
        ("owner-two-keys.txt", owner_text(&two)),
        ("owner-next-key.txt", owner_text(&two[1..])),
        ("owner-withdrawn.txt", owner_text(&[])),
        ("owner-over.txt", owner_text(&[(SITE, NOW)])),
        ("open.txt", list(&good)),
        (
            "open-two-keys.txt",
            open_text(&[SITE, NEXT_SITE], &body(&good)),
        ),
        ("open-next-key.txt", open_text(&[NEXT_SITE], &body(&new))),
        ("open-update.txt", list(&update)),
        ("open-taken-over.txt", list(&taken_over)),
        ("open-copies.txt", list(&copied())),
        ("open-program.txt", list(&self::list(vec![lift]))),
        (
            "statement.txt",
            statement(&key(ROSA), of, &of.releases[0]).into_bytes(),
        ),
        ("yard-1.0.1.zip", yard("1.0.1")),
        ("yard-1.0.2.zip", yard("1.0.2")),
        ("lift.zip", zip),
    ]
    .map(|(name, data)| (name.to_owned(), data))
    .into();
    for (name, data, _) in refused() {
        files.push((format!("refused/{name}.txt"), data));
    }
    on_disk("open/", &files);
}

#[test]
fn the_good_pair_is_taken() {
    let owner = owner(&sites());
    assert_eq!(owner.open[0].key, key(SITE));
    let data = open_text(&[SITE], &body(&good()));
    let open = check_open(&data, &owner, NOW, &seen()).unwrap();
    assert_eq!((open.list, open.keys), (good(), vec![key(SITE)]));
    let lines = statement(&key(ROSA), &good().mods[1], &good().mods[1].releases[0]);
    assert_eq!(lines.lines().count(), 16);
    assert!(lines.contains("\n\nyard >= 1.0,outposts\nThe Pond\n"));
    let bare = body(&good()).replace("log = 1290 ", "log = many ");
    let open = check_open(&open_text(&[SITE], &bare), &owner, NOW, &[]).unwrap();
    assert_eq!(open.list.log, None);
}

#[test]
fn every_wrong_list_is_refused_whole() {
    let owner = owner(&sites());
    for (name, data, error) in refused() {
        let found = check_open(&data, &owner, NOW, &seen());
        assert_eq!(found.map(|_| ()), Err(error), "{name}");
    }
    let data = open_text(&[SITE], &body(&good()));
    for at in 0..data.len() {
        let mut data = data.clone();
        data[at] ^= 1;
        assert!(read_open(&data, &[key(SITE)]).is_err(), "byte {at}");
    }
}

#[test]
fn a_site_key_can_end_be_withdrawn_and_be_changed() {
    let data = open_text(&[SITE], &body(&good()));
    let check = |sites: &[(u8, i64)], data: &[u8], seen: &[([u8; 32], u32)]| {
        check_open(data, &owner(sites), NOW, seen).map(|open| open.keys.len())
    };
    assert_eq!(check(&[], &data, &[]), Err(Error::NotSigned));
    assert_eq!(check(&[(SITE, NOW)], &data, &[]), Err(Error::NotSigned));
    let (old, next) = ((SITE, NOW + DAY), (NEXT_SITE, NOW + 90 * DAY));
    let both = open_text(&[SITE, NEXT_SITE], &body(&good()));
    assert_eq!(check(&[old, next], &both, &seen()), Ok(2));
    assert_eq!(check(&[old], &both, &seen()), Ok(1));
    let half = [data.as_slice(), b"# more\n"].concat();
    assert_eq!(check(&[old, next], &half, &[]), Err(Error::NotSigned));
    let mut first = good();
    first.serial = 1;
    let first = open_text(&[NEXT_SITE], &body(&first));
    let thief = [(key(SITE), u32::MAX)];
    assert_eq!(check(&[next], &first, &thief), Ok(1));
    let thief = [(key(NEXT_SITE), u32::MAX)];
    assert_eq!(check(&[next], &first, &thief), Err(Error::OldList));
}

#[test]
fn the_section_for_a_site_key_is_strict() {
    let good = body(&owner(&sites()));
    let site = text(&key(SITE));
    let made = NOW - 5 * DAY;
    let until = format!("until = {}\n", NOW + 85 * DAY);
    let section = format!("[open {site}]\n{until}");
    let read = |body: &str| {
        let data = whole("NXLIST1", DOMAIN, &[OWNER], body);
        read_list(&data, &[key(OWNER)]).map(|list| list.open.len())
    };
    let change = |to: &str| read(&good.replacen(&section, to, 1));
    let other = |seed| section.replace(&site, &text(&key(seed)));
    assert!(good.contains(&section));
    assert_eq!(read(&good), Ok(1));
    let last = format!("until = {}\n", made + 100 * DAY);
    assert_eq!(change(&section.replace(&until, &last)), Ok(1));
    assert_eq!(change(&section.replace(&until, "until = 5\n")), Ok(1));
    assert_eq!(change(&format!("{section}{}", other(1))), Ok(2));
    assert_eq!(read(&format!("{good}\n{}", other(1))), Ok(2));
    for wrong in [
        section.replace(&until, &format!("until = {}\n", made + 100 * DAY + 1)),
        section.replace(&until, ""),
        section.replace(&until, "until = soon\n"),
        format!("{section}{until}"),
        format!("{section}{section}"),
        format!("{section}{}{}", other(1), other(2)),
        section.replace(&site, &site.to_uppercase()),
        section.replace(&site, &site[2..]),
        section.replace(&site, ""),
    ] {
        assert_eq!(change(&wrong), Err(Error::Damaged), "{wrong}");
    }
}

#[test]
fn entries_that_look_like_the_owners_stay_out() {
    let data = open_text(&[SITE], &body(&copied()));
    assert_eq!(read_open(&data, &[key(SITE)]).unwrap().list.mods.len(), 13);
    let open = check_open(&data, &owner(&sites()), NOW, &[]).unwrap();
    assert_eq!(open.list, good());
    for (a, b) in [
        ("Outposts", "0ut-P0st5"),
        ("ill 5", "L1LS"),
        ("a_b c.d-e", "ABCDE"),
        ("Outposts", "(Outposts)"),
        ("Outposts", "Outposts'"),
        ("Outposts", "Ou7posts:"),
        ("Atmosphere Studios", "Atrnosph3r3 5tudi0s"),
        ("cistern", "c1st3rn"),
        ("cistern", "cistem"),
        ("Ember Station", "Ember 5t4t1on"),
        ("Wall", "VVall"),
        ("M. Oduya", "R.N Oduya"),
        ("Türme", "TÜR.ME"),
    ] {
        assert_eq!(alike(a), alike(b));
    }
    for (a, b) in [
        ("Outposts 2", "Outposts"),
        ("Outskirts", "Outposts"),
        ("Yard 8", "Yard B"),
        ("Türme", "Turme"),
    ] {
        assert_ne!(alike(a), alike(b));
    }
    assert_eq!(alike("?!"), "");
}

#[test]
fn names_of_authors_are_plain() {
    for name in ["Rosa", "a.b", "Otto 2", "x_-", &"n".repeat(24)] {
        assert!(author_ok(name), "{name}");
    }
    for name in [
        "ab",
        "",
        " Rosa",
        "Rosa ",
        "R\u{f3}sa",
        "a/b",
        "a\tb",
        &"n".repeat(25),
    ] {
        assert!(!author_ok(name), "{name}");
    }
}

#[test]
fn a_program_is_refused_with_a_right_signature_too() {
    let data = program();
    assert_eq!(
        check_open_archive("lift", &data).err(),
        Some(Error::Archive)
    );
    let good = yard("1.0.1");
    let archive = check_open_archive("yard", &good).unwrap();
    let release = &self::good().mods[0].releases[0];
    assert_eq!(archive.contents.tree, release.tree);
    assert!(check_release("yard", release, &good).is_ok());
}

#[test]
fn open_archives_have_smaller_limits() {
    let large = |size: usize| {
        zip(&[
            Raw::deflated("yard/maps/map_one/a.png", &vec![0; size]),
            Raw::stored("yard/mod.txt", &manifest_of("yard", "Yard", "1.0.1")),
        ])
    };
    let data = large(OPEN_FILE_MAX as usize + 1);
    let mut release = release_from("yard", "1.0.1", &data);
    release.sign = Some([0; 64]);
    assert_eq!(
        check_open_archive("yard", &data).err(),
        Some(Error::Archive)
    );
    assert_eq!(check_release("yard", &release, &data), Err(Error::Archive));
    let data = large(OPEN_FILE_MAX as usize - 2_000_000);
    assert!(check_open_archive("yard", &data).is_ok());
}

#[test]
fn a_full_list_fits() {
    let mods = |n: usize| {
        (0..n)
            .map(|n| {
                let mut of = made(
                    &format!("m{n:031}"),
                    &format!("{n:048}"),
                    "An author with long name",
                    ROSA,
                    Release {
                        saves_from: vec!["10000.10000.10000".parse().unwrap(); 4],
                        ..plain_release(3)
                    },
                );
                of.about = "x".repeat(512);
                sign(&mut of, ROSA);
                of
            })
            .collect::<Vec<_>>()
    };
    let data = |n| open_text(&[SITE], &body(&list(mods(n))));
    let full = data(OPEN_MODS_MAX);
    println!("{} bytes", full.len());
    let start = std::time::Instant::now();
    let open = check_open(&full, &owner(&sites()), NOW, &[]).unwrap();
    println!("{:?}", start.elapsed());
    assert_eq!(open.list.mods.len(), OPEN_MODS_MAX);
    assert_eq!(
        read_open(&data(OPEN_MODS_MAX + 1), &[key(SITE)]).map(|_| ()),
        Err(Error::Damaged)
    );
}

#[test]
fn random_signed_open_lists_never_break_the_reader() {
    let good = body(&good()).into_bytes();
    let owner = owner(&sites());
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
    for _ in 0..1_000 {
        let mut text = good.clone();
        damage(&mut dice, &mut text);
        let line = sign_line_for(OPEN_DOMAIN, &pair(SITE).0, &text);
        let data = [b"NXOPEN1\n", line.as_bytes(), b"\n", &text].concat();
        if let Ok(open) = check_open(&data, &owner, NOW, &[]) {
            assert!(open.list.mods.iter().all(vouched));
            assert!(open.list.nextural.is_none() && open.list.open.is_empty());
        }
    }
}
