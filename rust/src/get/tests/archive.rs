use super::*;

fn verdict(files: &[Raw]) -> Result<Contents, Error> {
    check_archive("ember", &zip(files))
}

#[test]
fn from_disk_needs_one_mod_at_the_top() {
    let good = zip(&sample("1.0.0"));
    let check = |data: &[u8]| {
        crate::get::archive::unlisted(data, &mut String::new(), |_| Ok(())).map(|a| a.about.id)
    };
    assert_eq!(check(&good).as_deref(), Ok("ember"));
    for cut in 0..good.len() {
        assert!(check(&good[..cut]).is_err());
    }
    for name in ["../mod.txt", "outer/ember/mod.txt", "con/mod.txt"] {
        assert!(check(&zip(&[Raw::stored(name, &manifest("1.0.0"))])).is_err());
    }
    let nested = zip(&[
        Raw::stored("ember/inside.zip", &good),
        Raw::stored("ember/mod.txt", &manifest("1.0.0")),
    ]);
    assert_eq!(check(&nested), Err(Error::Forbidden));
    assert_eq!(
        check(&zip(&[Raw::stored("inside.zip", &good)])),
        Err(Error::NoManifest)
    );
    assert_eq!(
        check(&zip(&[Raw::stored("mod.txt", b"format=3\n")])),
        Err(Error::NewFormat)
    );
    for other in [&b"Rar!\x1a\x07\x01\x00 and more"[..], b"<!DOCTYPE html>"] {
        assert_eq!(check(other), Err(Error::NotZip));
    }
    assert_eq!(check(&good[..good.len() / 2]), Err(Error::Incomplete));
    let mut locked = good.clone();
    let dir = locked.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
    locked[6] |= 1;
    locked[dir + 8] |= 1;
    assert_eq!(check(&locked), Err(Error::Locked));
}

#[test]
fn ordinary_archives_have_the_same_tree_with_or_without_the_folder() {
    let sample = sample("1.0.0");
    let tree = verdict(&sample).unwrap().tree;
    for top in ["", "ember/"] {
        let mut files = sample.clone();
        if top.is_empty() {
            for file in &mut files {
                file.name.drain(..6);
            }
        } else {
            files.push(Raw::stored("ember/", b""));
        }
        files.push(Raw::stored(&format!("{top}maps/"), b""));
        files.push(Raw::stored("__MACOSX/ember/._mod.txt", b"ignore"));
        files.push(Raw::stored(".DS_Store", b"ignore"));
        files.push(Raw::stored(&format!("{top}Thumbs.db"), b"ignore"));
        files.reverse();
        let data = zip(&files);
        let archive = crate::get::archive::unlisted(&data, &mut String::new(), |_| Ok(())).unwrap();
        assert_eq!(archive.contents.tree, tree);
        assert_eq!(archive.entries.len(), sample.len());
        assert!(check_open_archive("ember", &data).is_err());
    }
}

#[test]
fn ordinary_headers_and_descriptors_must_agree() {
    let check =
        |data: &[u8]| crate::get::archive::unlisted(data, &mut String::new(), |_| Ok(())).is_ok();
    for mut descriptor in [vec![], b"PK\x07\x08".to_vec()] {
        let mut z = zip(&[Raw::stored("mod.txt", &manifest("1.0.0"))]);
        let dir = z.len() - 22 - 46 - 7;
        z[6] = 8;
        z[dir + 8] = 8;
        z[dir + 4..dir + 6].copy_from_slice(&[30, 3]);
        z[dir + 36] = 1;
        z[dir + 41] = 0x81;
        descriptor.extend_from_slice(&z[14..26]);
        z[14..26].fill(0);
        let extra = b"UT\x05\0\x01\0\0\0\0";
        z[28] = extra.len() as u8;
        let start = dir + descriptor.len() + extra.len();
        z.splice(dir..dir, descriptor);
        z.splice(37..37, extra.iter().copied());
        let offset = z.len() - 6;
        z[offset..offset + 4].copy_from_slice(&(start as u32).to_le_bytes());
        assert!(check(&z));
        for (i, mask) in [
            (start - 1, 1),
            (37, 1),
            (6, 1),
            (30, 1),
            (start + 46, 1),
            (start + 41, 0x20),
            (start + 39, 4),
        ] {
            z[i] ^= mask;
            assert!(!check(&z), "{i}");
            z[i] ^= mask;
        }
    }
}

fn with(name: &str) -> Vec<Raw> {
    let mut files = vec![
        Raw::stored("ember/mod.txt", &manifest("1.0.0")),
        Raw::stored(&format!("ember/{name}"), b"x"),
    ];
    files.sort_by_key(|file| file.name.to_ascii_lowercase());
    files
}

#[test]
fn good_archives_are_read_whole() {
    let files = sample("1.0.0");
    let found = verdict(&files).unwrap();
    assert_eq!(found.files, 6);
    assert_eq!(found.unpacked, files.iter().map(|f| f.size).sum::<u32>());
    assert_eq!(found.manifest, manifest("1.0.0"));
    let plain: [(&str, Vec<u8>); 6] = [
        ("maps/map_one/a.png", b"a picture".to_vec()),
        ("maps/map_one/b.png", b"another picture".to_vec()),
        ("mod.txt", manifest("1.0.0")),
        ("readme.md", b"read me\n".to_vec()),
        ("scripts/main.luau", words()),
        ("scripts/part.luau", Vec::new()),
    ];
    let mut lines = Vec::new();
    for (path, data) in &plain {
        lines.extend(path.as_bytes());
        lines.push(0);
        lines.extend(hex(&sha256(data)));
        lines.push(b'\n');
    }
    assert_eq!(found.tree, sha256(&lines));
    assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
}

#[test]
fn the_order_is_that_of_the_lower_case_names() {
    let mut files = sample("1.0.0");
    assert_eq!(verdict(&files[1..]).unwrap().files, 5);
    let papers = files.remove(3);
    files.insert(0, papers);
    assert_eq!(verdict(&files), Err(Error::Archive));
}

#[test]
fn names_that_reach_outside_or_change_on_windows_are_refused() {
    assert!(verdict(&with("maps/map_one/a.png")).is_ok());
    assert!(verdict(&with("LICENSE.txt")).is_ok());
    for name in [
        "",
        "/",
        "/a.png",
        "../a.png",
        "maps/../../a.png",
        "maps/map_one/../a.png",
        "./maps/map_one/a.png",
        "maps/map_one/./a.png",
        "maps//map_one/a.png",
        "maps/map_one/a.png/",
        "maps/map_one/",
        "c:/a.png",
        "c:a.png",
        "maps/map_one/c:a.png",
        "maps/map_one/a.png:hidden",
        "\\\\server\\share\\a.png",
        "maps\\map_one\\a.png",
        "maps/map_one\\a.png",
        "maps/map_one/con.png",
        "maps/map_one/con",
        "maps/con/a.png",
        "maps/map_one/aux.png",
        "maps/map_one/nul.txt",
        "maps/map_one/COM1.png",
        "maps/map_one/lpt9.png",
        "maps/map_one/a.png.",
        "maps/map_one/a.png ",
        "maps/map_one./a.png",
        "maps/map_one /a.png",
        "maps/map_one/a?.png",
        "maps/map_one/a*.png",
        "maps/map_one/a<.png",
        "maps/map_one/a|.png",
        "maps/map_one/a\".png",
        "maps/map_one/a\u{1}.png",
        "maps/map_one/a\n.png",
        "maps/map_one/a\u{7f}.png",
        "maps/map_one/ä.png",
        "maps/map_one/\u{202e}gnp.a.png",
        "maps/map_one/a.exe",
        "maps/map_one/a.dll",
        "maps/map_one/a.bat",
        "maps/map_one/a.cmd",
        "maps/map_one/a.com",
        "maps/map_one/a.ps1",
        "maps/map_one/a.sh",
        "maps/map_one/a.so",
        "maps/map_one/a.lnk",
        "maps/map_one/a.url",
        "maps/map_one/a.scr",
        "maps/map_one/a.msi",
        "maps/map_one/a.jar",
        "maps/map_one/a.js",
        "maps/map_one/a.vbs",
        "maps/map_one/a.hta",
        "maps/map_one/desktop.ini",
        "maps/map_one/autorun.inf",
        "maps/map_one/a.zip",
        "maps/map_one/MICROS~1.PNG",
        "store.dat",
        "log.txt",
        "save/slot0.txt",
        "wsteam.dll",
        "steam_api.dll",
        "maps/map_ending/a.png",
        "readme",
        "readme.exe",
        "docs/readme.md",
        "MOD.TXT",
        "Mod.txt",
        "a.png",
        "scripts/a",
        "scripts/.luau",
    ] {
        assert_eq!(verdict(&with(name)), Err(Error::Archive), "{name:?}");
        assert!(
            crate::get::archive::unlisted(&zip(&with(name)), &mut String::new(), |_| Ok(()))
                .is_err(),
            "{name:?}"
        );
    }
    let long = format!("maps/map_one/{}.png", "a".repeat(240));
    assert_eq!(verdict(&with(&long)), Err(Error::Archive));
    let deep = format!("maps/map_one/{}a.png", "d/".repeat(DEPTH_MAX));
    assert_eq!(verdict(&with(&deep)), Err(Error::Archive));
}

#[test]
fn names_must_be_one_of_a_kind() {
    let all = |names: &[&str]| {
        let files: Vec<_> = names.iter().map(|n| Raw::stored(n, b"")).collect();
        let mut files = files;
        let at = files.partition_point(|f| f.name.to_ascii_lowercase() < b"ember/mod.txt".to_vec());
        files.insert(at, Raw::stored("ember/mod.txt", &manifest("1.0.0")));
        verdict(&files)
    };
    assert!(all(&["ember/maps/map_one/a.png", "ember/maps/map_one/b.png"]).is_ok());
    for names in [
        &["ember/maps/map_one/a.png", "ember/maps/map_one/a.png"][..],
        &["ember/maps/map_one/A.png", "ember/maps/map_one/a.png"],
        &["ember/maps/map_one/a.png", "ember/maps/MAP_one/b.png"],
        &["ember/maps/map_one/a.png", "ember/Maps/map_one/b.png"],
        &["ember/maps/map_one/a.png", "ember/maps/map_one/a.png/b.png"],
        &["ember/maps/map_one/a.png", "Ember/maps/map_one/b.png"],
        &["ember/maps/map_one/a.png", "other/maps/map_one/b.png"],
        &["ember/maps/map_one/a.png", "ember2/maps/map_one/b.png"],
        &["a.png"],
        &["embermaps/map_one/a.png"],
        &["ember"],
        &["ember/"],
    ] {
        assert_eq!(all(names), Err(Error::Archive), "{names:?}");
    }
}

#[test]
fn there_is_exactly_one_right_manifest() {
    let mut files = sample("1.0.0");
    let one = files.remove(2);
    assert_eq!(verdict(&files), Err(Error::Archive));
    files.insert(2, one.clone());
    files.insert(2, one);
    assert_eq!(verdict(&files), Err(Error::Archive));
    assert_eq!(
        check_archive("other", &zip(&sample("1.0.0"))),
        Err(Error::Archive)
    );
    for text in [
        "",
        "id = ember\n",
        "format = 1\nid = other\ntitle = A\nversion = 1.0.0\n",
    ] {
        let mut files = sample("1.0.0");
        files[2] = Raw::stored("ember/mod.txt", text.as_bytes());
        assert_eq!(verdict(&files), Err(Error::Manifest), "{text:?}");
    }
    for id in ["", "..", "con", "a/b", "EMBER", "ember/maps"] {
        assert_eq!(
            check_archive(id, &zip(&sample("1.0.0"))),
            Err(Error::Archive)
        );
    }
}

#[test]
fn every_header_field_is_checked() {
    let good = zip(&sample("1.0.0"));
    let entry = good.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
    let end = good.len() - 22;
    let same = check_archive("ember", &good).unwrap();
    let both = |at: usize, bytes: &[u8]| {
        let mut data = good.clone();
        data[4 + at..4 + at + bytes.len()].copy_from_slice(bytes);
        data[entry + 6 + at..entry + 6 + at + bytes.len()].copy_from_slice(bytes);
        check_archive("ember", &data)
    };
    for (what, at, bytes) in [
        ("needs a newer unpacker", 0, &[45, 0][..]),
        ("made for encryption", 2, &[1, 0]),
        ("sizes behind the data", 2, &[8, 0]),
        ("other names", 2, &[0, 8]),
        ("bzip2", 4, &[12, 0]),
        ("lzma", 4, &[14, 0]),
        ("deflate64", 4, &[9, 0]),
        ("deflated without being so", 4, &[8, 0]),
        ("wrong sum", 10, &[0, 0, 0, 0]),
        ("smaller inside", 14, &[7, 0, 0, 0]),
        ("larger inside", 14, &[10, 0, 0, 0]),
        ("huge inside", 14, &[255, 255, 255, 255]),
        ("smaller", 18, &[7, 0, 0, 0]),
        ("huge", 18, &[255, 255, 255, 255]),
        ("no name", 22, &[0, 0]),
        ("long name", 22, &[255, 255]),
        ("extra field", 24, &[4, 0]),
    ] {
        assert_eq!(both(at, bytes), Err(Error::Archive), "{what}");
    }
    assert!(both(6, &[1, 2, 3, 4]).is_ok());
    for at in (0..46).chain(end - entry..good.len() - entry) {
        for value in [0u8, 1, 2, 8, 20, 45, 63, 127, 128, 255] {
            let mut data = good.clone();
            if data[entry + at] == value {
                continue;
            }
            data[entry + at] = value;
            assert_eq!(
                check_archive("ember", &data),
                Err(Error::Archive),
                "{at} {value}"
            );
        }
    }
    for at in 0..good.len() {
        for bit in 0..8 {
            let mut data = good.clone();
            data[at] ^= 1 << bit;
            if let Ok(found) = check_archive("ember", &data) {
                assert_eq!(found, same, "byte {at} bit {bit}");
            }
        }
    }
}

#[test]
fn nothing_hides_between_before_or_behind() {
    let files = sample("1.0.0");
    let good = zip(&files);
    let entry = good.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
    for length in 0..good.len() {
        assert_eq!(check_archive("ember", &good[..length]), Err(Error::Archive));
    }
    for at in [0, entry, good.len() - 22, good.len()] {
        for extra in [&b"\0"[..], b"PK", b"MZ and more", &[0; 22]] {
            let mut data = good.clone();
            data.splice(at..at, extra.iter().copied());
            assert_eq!(check_archive("ember", &data), Err(Error::Archive), "{at}");
        }
    }
    assert_eq!(
        check_archive("ember", &[good.clone(), good.clone()].concat()),
        Err(Error::Archive)
    );
    assert_eq!(check_archive("ember", &zip(&[])), Err(Error::Archive));
    let mut data = good.clone();
    let first = data
        .windows(4)
        .skip(1)
        .position(|w| w == b"PK\x03\x04")
        .unwrap()
        + 1;
    let second = entry + 46 + files[0].name.len();
    data[second + 42..second + 46].copy_from_slice(&0u32.to_le_bytes());
    assert_eq!(check_archive("ember", &data), Err(Error::Archive));
    data[second + 42..second + 46].copy_from_slice(&(first as u32).to_le_bytes());
    assert!(check_archive("ember", &data).is_ok());
}

#[test]
fn stated_sizes_are_never_exceeded() {
    let bomb = |size: u32, packed: &[u8], crc: u32| {
        let mut files = sample("1.0.0");
        files[4] = Raw {
            method: 8,
            packed: packed.to_vec(),
            crc,
            size,
            name: b"ember/scripts/main.luau".to_vec(),
        };
        verdict(&files)
    };
    let real = words();
    let (size, crc) = (real.len() as u32, crc32(&real));
    assert!(bomb(size, WORDS, crc).is_ok());
    assert_eq!(bomb(size - 1, WORDS, crc), Err(Error::Archive));
    assert_eq!(bomb(size + 1, WORDS, crc), Err(Error::Archive));
    assert_eq!(
        bomb(size, &[WORDS, b"\0"].concat(), crc),
        Err(Error::Archive)
    );
    assert_eq!(
        bomb(size, &WORDS[..WORDS.len() - 1], crc),
        Err(Error::Archive)
    );
    assert_eq!(bomb(0, &[], 0), Err(Error::Archive));
    assert_eq!(bomb(FILE_MAX + 1, WORDS, crc), Err(Error::Archive));
    let fixed = [
        0x4b, 0x54, 0x28, 0xce, 0x4d, 0xcc, 0xc9, 0x51, 0x28, 0x49, 0xad, 0x28, 0xd1, 0x51, 0x48,
        0xc4, 0xc9, 0xe3, 0x02, 0x00,
    ];
    let small = b"a small text, a small text, a small text\n";
    assert!(bomb(small.len() as u32, &fixed, crc32(small)).is_ok());
    let far = [0x4b, 0x04, 0x42, 0x00];
    assert_eq!(bomb(4, &far, 0), Err(Error::Archive));

    let heavy = |n: usize| {
        let mut files = vec![Raw::stored("ember/mod.txt", &manifest("1.0.0"))];
        files.extend((0..n).map(|n| Raw {
            size: FILE_MAX,
            method: 8,
            ..Raw::stored(&format!("ember/scripts/{n}.luau"), b"x")
        }));
        verdict(&files)
    };
    assert_eq!(heavy(1), Err(Error::Archive));
    assert_eq!(heavy(4), Err(Error::Archive));
    let many: Vec<_> = (0..=FILES_MAX)
        .map(|n| Raw::stored(&format!("ember/scripts/{n:05}.luau"), b""))
        .collect();
    let mut files = vec![Raw::stored("ember/mod.txt", &manifest("1.0.0"))];
    files.extend_from_slice(&many[2..]);
    assert_eq!(verdict(&files).unwrap().files as usize, FILES_MAX);
    files.push(Raw::stored("ember/scripts/zz.luau", b""));
    assert_eq!(verdict(&files), Err(Error::Archive));
    assert_eq!(
        check_archive("ember", &vec![0; ARCHIVE_MAX + 1]),
        Err(Error::Archive)
    );
}

#[test]
fn the_archive_must_be_the_one_in_the_list() {
    let data = zip(&sample("1.0.0"));
    let release = release_of("1.0.0", &data);
    assert!(check_release("ember", &release, &data).is_ok());
    let refused = |change: &dyn Fn(&mut Release)| {
        let mut other = release.clone();
        change(&mut other);
        check_release("ember", &other, &data).unwrap_err()
    };
    assert_eq!(refused(&|r| r.size += 1), Error::Size);
    assert_eq!(refused(&|r| r.sha256[31] ^= 1), Error::Hash);
    assert_eq!(refused(&|r| r.unpacked += 1), Error::Archive);
    assert_eq!(refused(&|r| r.files -= 1), Error::Archive);
    assert_eq!(refused(&|r| r.tree[0] ^= 1), Error::Archive);
    assert_eq!(refused(&|r| r.manifest[0] ^= 1), Error::Manifest);
    assert_eq!(refused(&|r| r.version.patch = 1), Error::Manifest);
    let mut other = data.clone();
    other[40] ^= 1;
    assert_eq!(check_release("ember", &release, &other), Err(Error::Hash));
}

#[test]
fn too_little_memory_is_not_a_damaged_archive() {
    let mut files = sample("1.0.0");
    files.push(Raw::deflated(
        "ember/scripts/z.luau",
        &vec![b'-'; 1_000_000],
    ));
    let data = zip(&files);
    assert!(check_archive("ember", &data).is_ok());
    short::MOST.set(999_999);
    let short = check_archive("ember", &data);
    short::MOST.set(usize::MAX);
    assert_eq!(short, Err(Error::Memory));
    files[6].packed[0] ^= 2;
    assert_eq!(verdict(&files), Err(Error::Archive));
}

#[test]
fn random_damage_never_gets_through() {
    let good = zip(&sample("1.0.0"));
    let same = check_archive("ember", &good).unwrap();
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
    let rounds = std::env::var("NX_GET_FUZZ")
        .ok()
        .and_then(|n| n.parse().ok());
    let mut passed = 0u32;
    for _ in 0..rounds.unwrap_or(20_000) {
        let mut data = good.clone();
        damage(&mut dice, &mut data);
        if let Ok(found) = check_archive("ember", &data) {
            assert_eq!(found, same);
            passed += 1;
        }
    }
    for _ in 0..rounds.unwrap_or(20_000) {
        let mut files = sample("1.0.0");
        let at = dice.below(files.len());
        damage(&mut dice, &mut files[at].packed);
        let _ = verdict(&files);
        let file = &mut files[at];
        if let Ok(data) = crate::content::inflated(&file.packed, file.size as usize) {
            assert_eq!(data.len(), file.size as usize);
        }
    }
    println!("{passed} harmless changes");
}

#[test]
fn an_archive_of_nextural_holds_one_program() {
    let check = |kind, files: &[Raw]| {
        let data = zip(files);
        let want = Packed {
            size: data.len() as u32,
            sha256: sha256(&data),
        };
        check_program(kind, &want, &data)
    };
    let (dll, elf) = (b"MZ the loader".as_slice(), b"\x7fELF foehn".as_slice());
    let loader = Raw::deflated("nextural/nextural.dll", dll);
    let foehn = Raw::stored("nextural/foehn", elf);
    assert_eq!(
        check(Program::Loader, std::slice::from_ref(&loader)).unwrap(),
        dll
    );
    assert_eq!(
        check(Program::Foehn, std::slice::from_ref(&foehn)).unwrap(),
        elf
    );
    for (kind, files) in [
        (Program::Foehn, vec![loader.clone()]),
        (Program::Loader, vec![foehn.clone()]),
        (Program::Loader, vec![foehn, loader.clone()]),
        (
            Program::Loader,
            vec![Raw::stored("nextural/nextural.dll", elf)],
        ),
        (
            Program::Loader,
            vec![Raw::stored("nextural/Nextural.dll", dll)],
        ),
        (
            Program::Loader,
            vec![Raw::stored("nextural/../nextural.dll", dll)],
        ),
        (
            Program::Loader,
            vec![Raw::stored("ember/nextural.dll", dll)],
        ),
        (Program::Loader, vec![]),
        (Program::Loader, sample("1.0.0")),
    ] {
        assert_eq!(check(kind, &files), Err(Error::Archive));
    }
    let data = zip(&[loader]);
    let mut want = Packed {
        size: data.len() as u32,
        sha256: [0; 32],
    };
    assert_eq!(
        check_program(Program::Loader, &want, &data),
        Err(Error::Hash)
    );
    want.size += 1;
    assert_eq!(
        check_program(Program::Loader, &want, &data),
        Err(Error::Size)
    );
    assert_eq!(
        check_archive(
            "nextural",
            &zip(&[Raw::stored("nextural/nextural.dll", dll)])
        ),
        Err(Error::Archive)
    );
}

#[test]
fn store_levels_are_advisory_only_for_ordinary_zips() {
    let mut data = zip(&[Raw::stored("ember/mod.txt", &manifest("1.0.0"))]);
    let dir = data.len() - 22 - 46 - "ember/mod.txt".len();
    for flags in [2, 4, 6, 1, 16, 64] {
        data[6] = flags;
        data[dir + 8] = flags;
        let ok = crate::get::archive::unlisted(&data, &mut String::new(), |_| Ok(())).is_ok();
        assert_eq!(ok, flags & !6 == 0);
        assert!(check_archive("ember", &data).is_err());
        assert!(check_open_archive("ember", &data).is_err());
    }
}

#[test]
fn a_section_can_have_its_own_format() {
    let mut text = manifest("1.0.0");
    text.extend(b"[settings extra]\nformat=2\n");
    let data = zip(&[Raw::stored("mod.txt", &text)]);
    assert!(crate::get::archive::unlisted(&data, &mut String::new(), |_| Ok(())).is_ok());
}

#[test]
fn a_cut_end_record_or_comment_is_incomplete() {
    let mut data = zip(&sample("1.0.0"));
    let end = data.len();
    data[end - 2] = 3;
    data.extend(b"zip");
    for cut in end - 22..data.len() {
        let result = crate::get::archive::unlisted(&data[..cut], &mut String::new(), |_| Ok(()));
        assert_eq!(result.err(), Some(Error::Incomplete), "{cut}");
    }
}

#[test]
fn the_extra_file_beside_the_mod_is_named() {
    let mut files = sample("1.0.0");
    files.push(Raw::stored("desktop.ini", b"x"));
    let mut detail = String::new();
    let data = zip(&files);
    let result = crate::get::archive::unlisted(&data, &mut detail, |_| Ok(()));
    assert_eq!(result.err(), Some(Error::Forbidden));
    assert_eq!(detail, "desktop.ini");
}

#[test]
fn only_an_endless_entrance_can_lack_a_map_directory() {
    let header = "format=1\nid=ember\ntitle=Ember\nversion=1.0.1\n";
    let episode = "[episode first]\ntitle=First\nmaps=yard ending\n";
    let missing = |section: &str, paths: &[&str]| {
        let text = format!("{header}{section}");
        crate::mods::summary("ember", text.as_bytes()).unwrap();
        crate::mods::missing_path("ember", text.as_bytes(), paths.iter().copied())
    };
    let campaign = format!("[campaign main]\ntitle=Main\nepisode=first\n{episode}");
    for section in ["[map yard]\ntitle=Yard\n", &campaign] {
        assert_eq!(
            missing(section, &["maps/map_yard2/a.png"]).as_deref(),
            Some("maps/map_yard")
        );
        assert_eq!(missing(section, &["maps/map_yard/a.png"]), None);
    }
    let endless = format!("[campaign main]\ntitle=Main\nendless=1\nepisode=first\n{episode}");
    assert_eq!(missing(&endless, &[]), None);
}

#[test]
fn from_disk_allows_larger_zips_without_raising_the_open_list_limit() {
    let mut data = vec![0; ARCHIVE_MAX + 1];
    let error =
        |bytes: &[u8]| crate::get::archive::unlisted(bytes, &mut String::new(), |_| Ok(())).err();
    assert_eq!(error(&data), Some(Error::Size));
    data.pop();
    assert_eq!(error(&data), Some(Error::NotZip));
    assert_eq!(error(&data[..OPEN_ARCHIVE_MAX + 1]), Some(Error::NotZip));
}
