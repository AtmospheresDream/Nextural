use super::*;
use crate::content::within;
use crate::get::{check_inside, check_names, check_open_archive, check_words, words};

type File<'a> = (&'a str, Vec<u8>);

fn told(manifest: &str, files: &[File<'_>]) -> Result<(), String> {
    let head = "format = 1\nid = yard\ntitle = Yard\nversion = 1.0.0\n";
    let mut all: Vec<_> = files
        .iter()
        .map(|(name, data)| Raw::stored(&format!("yard/{name}"), data))
        .collect();
    let manifest = format!("{head}{manifest}");
    all.push(Raw::stored("yard/mod.txt", manifest.as_bytes()));
    all.sort_by_key(|file| file.name.to_ascii_lowercase());
    let archive = zip(&all);
    let found = check_open_archive("yard", &archive).expect("an archive");
    check_inside(&found, |size, _| size == 77)
}

fn level(folder: &str) -> Vec<(String, Vec<u8>)> {
    vec![
        (format!("{folder}/map.mdx4"), vec![0; 80]),
        (format!("{folder}/map.surf"), b"<a/>".to_vec()),
        (format!("{folder}/map.zone"), b"<a/>".to_vec()),
    ]
}

fn wide(side: u32) -> Vec<u8> {
    let bytes = u64::from(side) * (u64::from(side) * 4 + 1);
    let mut stream = vec![(0u32, 1u32), (1, 2)];
    stream.push((0b0000_1100, 8));
    let mut left = bytes - 1;
    while left >= 258 {
        stream.extend([(0b1010_0011, 8), (0, 5)]);
        left -= 258;
    }
    stream.extend((0..left).map(|_| (0b0000_1100, 8)));
    stream.extend([(0, 7), (1, 1), (1, 2), (0, 7)]);
    let mut data = vec![0x78, 0x9c];
    let (mut hold, mut count) = (0u64, 0);
    for (value, size) in stream {
        hold |= u64::from(value) << count;
        count += size;
        while count >= 8 {
            data.push(hold as u8);
            hold >>= 8;
            count -= 8;
        }
    }
    data.push(hold as u8);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let side = side.to_be_bytes();
    let head = [&side[..], &side, &[8, 6, 0, 0, 0]].concat();
    for (kind, body) in [(b"IHDR", &head), (b"IDAT", &data), (b"IEND", &Vec::new())] {
        out.extend((body.len() as u32).to_be_bytes());
        out.extend(kind);
        out.extend(body);
        out.extend([0; 4]);
    }
    out
}

#[test]
fn a_file_that_the_mod_names_has_to_be_there() {
    let script = || ("scripts/yard.luau", b"return 1".to_vec());
    let data = || ("gamedata/yard.gd", b"[beast_brute]\nhealth = 5\n".to_vec());
    let both = "script = scripts/Yard.luau\ngamedata = gamedata/yard.gd\n";
    assert_eq!(told(both, &[script(), data()]), Ok(()));
    let missing = |path| {
        Err(format!(
            "mod.txt: it names {path}, but there is no such file in the mod"
        ))
    };
    assert_eq!(told(both, &[data()]), missing("scripts/Yard.luau"));
    assert_eq!(told(both, &[script()]), missing("gamedata/yard.gd"));
}

#[test]
fn a_level_needs_its_files() {
    let files = |folder: &str, without: &str| -> Vec<(String, Vec<u8>)> {
        let mut files = level(folder);
        files.retain(|(name, _)| without.is_empty() || !name.ends_with(without));
        files
    };
    let told = |manifest: &str, files: &[(String, Vec<u8>)]| {
        let files: Vec<File<'_>> = files.iter().map(|(n, d)| (n.as_str(), d.clone())).collect();
        told(manifest, &files)
    };
    for (manifest, folder) in [
        ("[map one]\n", "maps/map_one"),
        ("[map one]\ndir = maps/map_two\n", "maps/map_two"),
    ] {
        assert_eq!(told(manifest, &files(folder, "")), Ok(()));
        for (without, why) in [
            ("map.mdx4", "cannot be played"),
            ("map.zone", "has no start, no things and no exit"),
            ("map.surf", "has no pictures on its walls"),
        ] {
            let expected = format!("The level one {why}, {folder}/{without} is missing.");
            assert_eq!(told(manifest, &files(folder, without)), Err(expected));
        }
    }
    assert!(told("[map one]\n", &files("maps/map_two", "")).is_err());
    let endless = "[campaign a]\ntitle = A\nendless = 1\nepisode = b\n[episode b]\ntitle = B\nmaps = door one ending\n";
    assert_eq!(told(endless, &files("maps/map_one", "")), Ok(()));
    let endless = endless.replace("endless = 1", "endless = 0");
    assert!(told(&endless, &files("maps/map_one", "")).is_err_and(|why| why.contains("door")));
}

#[test]
fn one_file_has_one_place_in_the_game() {
    let picture = wide(8);
    let two = [
        ("mapskin/wall.png", picture.clone()),
        ("assets/data/custom/mapskin/Wall.png", picture.clone()),
    ];
    let expected = "mapskin/wall.png: the game takes assets/data/custom/mapskin/Wall.png for the same file, only one of them can be in the mod";
    assert_eq!(told("", &two), Err(expected.into()));
    let [one, _] = two;
    assert_eq!(told("", &[one]), Ok(()));
}

#[test]
fn scripts_and_values_that_the_game_does_not_read() {
    let script = |data: &[u8]| told("", &[("scripts/part.luau", data.to_vec())]);
    assert_eq!(script(&vec![b' '; 256 << 10]), Ok(()));
    assert!(script(&vec![b' '; (256 << 10) + 1]).is_err_and(|why| why.contains("256 KiB")));
    assert_eq!(script(b"\xef\xbb\xbf\tprint(1)"), Ok(()));
    assert!(script(b"\x03bytecode").is_err_and(|why| why.contains("text form")));
    let open = "scripts/part.luau: line 1: this function is never closed";
    assert_eq!(script(b"function f()"), Err(open.into()));
    let values = |data: &str| told("", &[("gamedata/a.gd", data.as_bytes().to_vec())]);
    assert_eq!(values(""), Ok(()));
    assert_eq!(values("# only a note\n"), Ok(()));
    assert_eq!(values("[beast_brute]\nhealth = 5\nnothing = 1\n"), Ok(()));
    assert_eq!(
        values("[beast_brute]\nhealht = 5\n"),
        Err("gamedata/a.gd: no line in it changes the game, the first fault is in line 2: unknown key, did you mean health?".into())
    );
    assert!(values("four words of garbage\n").is_err_and(|why| why.contains("line 1")));
    assert!(values(&"\n".repeat(20_001)).is_err_and(|why| why.contains("10000 lines")));
}

#[test]
fn the_pictures_of_a_level_have_room() {
    let picture = wide(8192);
    let names: Vec<_> = (0..5).map(|n| format!("maps/map_one/p{n}.png")).collect();
    let files = |count| -> Vec<File<'_>> {
        let names = names.iter().take(count);
        names.map(|name| (name.as_str(), picture.clone())).collect()
    };
    assert_eq!(told("", &files(4)), Ok(()));
    assert!(
        told("", &files(5))
            .is_err_and(|why| why.starts_with("maps/map_one/p4.png: the pictures of this level"))
    );
}

#[test]
fn files_of_the_game_and_damaged_papers_are_refused() {
    assert!(
        told("", &[("scripts/a.luau", vec![b' '; 77])])
            .is_err_and(|why| why.contains("file of the game"))
    );
    assert!(told("", &[("readme.txt", vec![0xff])]).is_err_and(|why| why.contains("UTF-8")));
    assert_eq!(told("", &[("readme.txt", "\u{e4}".into())]), Ok(()));
}

#[test]
fn what_lies_beside_a_level_has_a_size() {
    let zone = || ("maps/map_one/map.zone", b"<a/>".to_vec());
    let movers = |size| ("maps/map_one/moverData.mdv4", vec![0; size]);
    let told = |size| told("", &[zone(), movers(size)]).unwrap_err();
    assert!(told(16 << 20).contains("another kind"));
    assert!(told((16 << 20) + 1).contains("larger than any"));
}

#[test]
fn words_with_links_or_hidden_characters() {
    for good in [
        "Two rooms. Online play works too.",
        "Version 1.2, e.g. this one.",
        "A caf\u{e9} \u{1f3e0}",
        "Version 1.0.1",
        "The end. A new day",
        "map_one.zone",
        "a...b",
        "me.",
        "\u{c4} \u{df} \u{732b}\tb",
        "",
    ] {
        assert_eq!(check_words("It", good), Ok(()), "{good}");
    }
    for (bad, part) in [
        ("Two rooms.Online play works too.", "rooms.Online. Links"),
        ("see example.com/yard", "example.com/yard. Links"),
        ("https://x", "https://x. Links"),
        ("www.x", "www.x. Links"),
        ("(discord.gg/abc)", "discord.gg/abc. Links"),
        ("mail me@example.org.", "me@example.org. Links"),
        ("a.b.io?x", "a.b.io?x. Links"),
        ("[Sign in](//example.com)", "//example.com. Links"),
        ("/\\example.com", "/\\example.com. Links"),
        ("a\u{200b}b", "U+200B."),
        ("a\nb", "U+000A."),
        ("a family \u{1f468}\u{200d}\u{1f469}", "U+200D. It joins"),
        ("a\u{202e}b", "U+202E."),
    ] {
        let why = check_words("It", bad).expect_err(bad);
        assert!(why.starts_with("It has ") && why.contains(part), "{why}");
    }
    let about = |text: &str| crate::mods::summary("yard", text.as_bytes()).expect("a manifest");
    let of = "format = 1\nid = yard\ntitle = Nextural Hut\nauthor = Rosa\ndescription = Rooms\nversion = 1.0.0\n[campaign a]\ntitle = A\nepisode = b\n[episode b]\ntitle = B\nmaps = one ending\n[map one]\ntitle = One\n";
    let titles: Vec<_> = words(&about(of))
        .iter()
        .map(|(_, text)| (*text).to_owned())
        .collect();
    assert_eq!(titles, ["Nextural Hut", "Rosa", "Rooms", "A", "B", "One"]);
    assert!(check_names(&about(of)).is_err_and(|why| why.contains("title Nextural Hut")));
    assert_eq!(check_names(&about(&of.replace("Nextural ", ""))), Ok(()));
}

#[test]
fn work_has_an_end() {
    let door = b"[beast_brute]\nhealth = 5\n".repeat(100);
    let look = |work| within(work, || told("", &[("gamedata/a.gd", door.clone())]));
    assert_eq!(look(1 << 30), Some(Ok(())));
    assert_eq!(look(100), None);
    assert_eq!(told("", &[("gamedata/a.gd", door.clone())]), Ok(()));
}
