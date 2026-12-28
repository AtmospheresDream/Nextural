use super::*;

fn expect_norm(input: &[u8], flags: u32, error: Error, output: Option<&[u8]>) {
    match normalize(input, flags) {
        Ok(path) => {
            assert_eq!(error, Error::Ok, "{input:?}");
            if let Some(output) = output {
                assert_eq!(path.as_bytes(), output, "{input:?}");
            }
        }
        Err(got) => assert_eq!(got, error, "{input:?}"),
    }
}

const F: u32 = 1;
const KEEP_CASE: u32 = 2;

#[test]
fn normalize_cases() {
    expect_norm(
        b"Data/Textures/Foo.PNG",
        F,
        Error::Ok,
        Some(b"data/textures/foo.png"),
    );
    expect_norm(
        b"Data/Textures/Foo.PNG",
        F | KEEP_CASE,
        Error::Ok,
        Some(b"Data/Textures/Foo.PNG"),
    );
    expect_norm(b"a\\b\\c.png", F, Error::Ok, Some(b"a/b/c.png"));
    expect_norm(b"a//b.png", F, Error::Ok, Some(b"a/b.png"));
    expect_norm(b"a\\\\b.png", F, Error::Ok, Some(b"a/b.png"));
    expect_norm(b"a/\\/\\b.png", F, Error::Ok, Some(b"a/b.png"));
    expect_norm(b"my file.png", F, Error::Ok, Some(b"my file.png"));
    expect_norm(b"%2e%2e/x.png", F, Error::Ok, Some(b"%2e%2e/x.png"));
    expect_norm(b"a~b.png", F, Error::Ok, Some(b"a~b.png"));
    expect_norm(b"a~.png", F, Error::Ok, Some(b"a~.png"));
    expect_norm(b"con_fig.png", F, Error::Ok, Some(b"con_fig.png"));
    expect_norm(b"console.png", F, Error::Ok, Some(b"console.png"));
    expect_norm(b"com10.png", F, Error::Ok, Some(b"com10.png"));
    expect_norm(b"lpt.png", F, Error::Ok, Some(b"lpt.png"));
    expect_norm(b"nul_.png", F, Error::Ok, Some(b"nul_.png"));
    expect_norm(b"coms.png", F, Error::Ok, Some(b"coms.png"));
    expect_norm(b"conout.png", F, Error::Ok, Some(b"conout.png"));
    expect_norm(b"xcon.png", F, Error::Ok, Some(b"xcon.png"));
    expect_norm(b".hidden.png", F, Error::Ok, Some(b".hidden.png"));
    expect_norm(b"a..b.png", F, Error::Ok, Some(b"a..b.png"));
    expect_norm(b"..a/x.png", F, Error::Ok, Some(b"..a/x.png"));
    expect_norm(b" lead.png", F, Error::Ok, Some(b" lead.png"));
    expect_norm(b"maps/foo", 0, Error::Ok, Some(b"maps/foo"));
    expect_norm(b"Music", 0, Error::Ok, Some(b"music"));
    expect_norm(b"x.Script", F, Error::Ok, Some(b"x.script"));
    expect_norm(b"", F, Error::Empty, None);
    expect_norm(b"x.png/", F, Error::Empty, None);
    expect_norm(b"maps/", 0, Error::Empty, None);
    expect_norm(b"x.png\\", F, Error::Empty, None);
    expect_norm(b"..", 0, Error::Dot, None);
    expect_norm(b".", 0, Error::Dot, None);
    expect_norm(b"../x.png", F, Error::Dot, None);
    expect_norm(b"..\\x.png", F, Error::Dot, None);
    expect_norm(b"a/../x.png", F, Error::Dot, None);
    expect_norm(b"a\\..\\..\\x.png", F, Error::Dot, None);
    expect_norm(b"a/./x.png", F, Error::Dot, None);
    expect_norm(b"./x.png", F, Error::Dot, None);
    expect_norm(b"a/..", 0, Error::Dot, None);
    expect_norm(
        b"assets/data/../../../../etc/passwd.txt",
        F,
        Error::Dot,
        None,
    );
    expect_norm(b"/x.png", F, Error::Absolute, None);
    expect_norm(b"\\x.png", F, Error::Absolute, None);
    expect_norm(b"/", 0, Error::Absolute, None);
    expect_norm(b"/etc/passwd.txt", F, Error::Absolute, None);
    expect_norm(b"\\??\\C:\\x.png", F, Error::Absolute, None);
    expect_norm(b"\\Windows\\win.ini.txt", F, Error::Absolute, None);
    expect_norm(b"\\\\server\\share\\x.png", F, Error::Unc, None);
    expect_norm(b"//server/share/x.png", F, Error::Unc, None);
    expect_norm(b"\\/server/x.png", F, Error::Unc, None);
    expect_norm(b"\\\\?\\C:\\x.png", F, Error::Unc, None);
    expect_norm(b"\\\\.\\PhysicalDrive0", 0, Error::Unc, None);
    expect_norm(b"\\\\.\\pipe\\x.png", F, Error::Unc, None);
    expect_norm(b"//?/c:/x.png", F, Error::Unc, None);
    expect_norm(b"\\\\?\\UNC\\server\\share\\x.png", F, Error::Unc, None);
    expect_norm(b"C:x.png", F, Error::Drive, None);
    expect_norm(b"c:\\x.png", F, Error::Drive, None);
    expect_norm(b"C:/Windows/x.png", F, Error::Drive, None);
    expect_norm(b"z:", 0, Error::Drive, None);
    expect_norm(b"x.png::$DATA", F, Error::Colon, None);
    expect_norm(b"x.png:stream", F, Error::Colon, None);
    expect_norm(b"x.png:stream:$DATA", F, Error::Colon, None);
    expect_norm(b"a/b:c/x.png", F, Error::Colon, None);
    expect_norm(b"1:x.png", F, Error::Colon, None);
    expect_norm(b"dir::$INDEX_ALLOCATION/x.png", F, Error::Colon, None);
    expect_norm(b"x\0.png", F, Error::Byte, None);
    expect_norm(b"x.png\0.exe", F, Error::Byte, None);
    expect_norm(b"\0", 0, Error::Byte, None);
    expect_norm(b"x\x01.png", F, Error::Byte, None);
    expect_norm(b"x\x1f.png", F, Error::Byte, None);
    expect_norm(b"x\x7f.png", F, Error::Byte, None);
    expect_norm(b"x\t.png", F, Error::Byte, None);
    expect_norm(b"x\r\n.png", F, Error::Byte, None);
    expect_norm(b"\xc0\xae\xc0\xae/x.png", F, Error::Byte, None);
    expect_norm(b"\xc0\xaf..\xc0\xafx.png", F, Error::Byte, None);
    expect_norm(b"\xe0\x80\xae\xe0\x80\xae/x.png", F, Error::Byte, None);
    expect_norm(b"\xef\xbc\x8e\xef\xbc\x8e/x.png", F, Error::Byte, None);
    expect_norm(b"a\xef\xbc\x8f..\xef\xbc\x8fx.png", F, Error::Byte, None);
    expect_norm(b"caf\xc3\xa9.png", F, Error::Byte, None);
    expect_norm(b"\xef\xbb\xbfx.png", F, Error::Byte, None);
    expect_norm(b"x\xe2\x80\xae\x67np.txt", F, Error::Byte, None);
    expect_norm(b"com\xc2\xb9.png", F, Error::Byte, None);
    expect_norm(b"\xff\xfe.png", F, Error::Byte, None);
    expect_norm(b"x<.png", F, Error::Char, None);
    expect_norm(b"x>.png", F, Error::Char, None);
    expect_norm(b"x\".png", F, Error::Char, None);
    expect_norm(b"x|.png", F, Error::Char, None);
    expect_norm(b"x?.png", F, Error::Char, None);
    expect_norm(b"x*.png", F, Error::Char, None);
    expect_norm(b"*", 0, Error::Char, None);
    expect_norm(b"a./x.png", F, Error::Trailing, None);
    expect_norm(b"a /x.png", F, Error::Trailing, None);
    expect_norm(b"x.png.", F, Error::Trailing, None);
    expect_norm(b"x.png ", F, Error::Trailing, None);
    expect_norm(b"x.png. . .", F, Error::Trailing, None);
    expect_norm(b"...", 0, Error::Trailing, None);
    expect_norm(b"... /x.png", F, Error::Trailing, None);
    expect_norm(b".. /x.png", F, Error::Trailing, None);
    expect_norm(b"../ /x.png", F, Error::Dot, None);
    expect_norm(b" ", 0, Error::Trailing, None);
    expect_norm(b"con ", 0, Error::Trailing, None);
    expect_norm(b"PROGRA~1/x.png", F, Error::Shortname, None);
    expect_norm(b"x~1.png", F, Error::Shortname, None);
    expect_norm(b"ABCDEF~9.PNG", F, Error::Shortname, None);
    expect_norm(b"a/b~0c/x.png", F, Error::Shortname, None);
    expect_norm(b"con.png", F, Error::Device, None);
    expect_norm(b"CON.png", F, Error::Device, None);
    expect_norm(b"con", 0, Error::Device, None);
    expect_norm(b"a/nul.txt", F, Error::Device, None);
    expect_norm(b"nul/x.png", F, Error::Device, None);
    expect_norm(b"con .png", F, Error::Device, None);
    expect_norm(b"con  .png", F, Error::Device, None);
    expect_norm(b"nul.tar.png", F, Error::Device, None);
    expect_norm(b"con..png", F, Error::Device, None);
    expect_norm(b"CONIN$.txt", F, Error::Device, None);
    expect_norm(b"conout$.png", F, Error::Device, None);
    expect_norm(b"Lpt9.ogg", F, Error::Device, None);
    expect_norm(b"x.exe", F, Error::Ext, None);
    expect_norm(b"x.dll", F, Error::Ext, None);
    expect_norm(b"x.bat", F, Error::Ext, None);
    expect_norm(b"x.cmd", F, Error::Ext, None);
    expect_norm(b"x.lnk", F, Error::Ext, None);
    expect_norm(b"x.luauc", F, Error::Ext, None);
    expect_norm(b"x.png.exe", F, Error::Ext, None);
    expect_norm(b"x", F, Error::Ext, None);
    expect_norm(b".png", F, Error::Ext, None);
    expect_norm(b"a/.png", F, Error::Ext, None);
    expect_norm(b"data.dat", F, Error::Ext, None);
    expect_norm(b"data3.dat", F, Error::Ext, None);
    expect_norm(b"x.zip", F, Error::Ext, None);
    expect_norm(b"x.pngx", F, Error::Ext, None);
    expect_norm(b"x.pn", F, Error::Ext, None);
    expect_norm(b"png", F, Error::Ext, None);
    expect_norm(b"x.png/y", F, Error::Ext, None);
}

#[test]
fn name_cases() {
    assert!(valid_mod_id(b"ember_station"));
    assert!(valid_mod_id(b"ab"));
    assert!(valid_mod_id(b"a1_"));
    assert!(valid_mod_id(b"abcdefghijklmnopqrstuvwxyz012345"));
    assert!(!valid_mod_id(b"abcdefghijklmnopqrstuvwxyz0123456"));
    assert!(!valid_mod_id(b"a"));
    assert!(!valid_mod_id(b""));
    assert!(!valid_mod_id(b"_tainted"));
    assert!(!valid_mod_id(b"1abc"));
    assert!(!valid_mod_id(b"Ember"));
    assert!(!valid_mod_id(b"a__b"));
    assert!(!valid_mod_id(b"a-b"));
    assert!(!valid_mod_id(b"a.b"));
    assert!(!valid_mod_id(b"a/b"));
    assert!(!valid_mod_id(b"ab\0c"));
    assert!(valid_local_name(b"a"));
    assert!(valid_local_name(b"1"));
    assert!(valid_local_name(b"ember_a"));
    assert!(valid_local_name(b"abcdefghijklmnopqrstuvwx"));
    assert!(!valid_local_name(b"abcdefghijklmnopqrstuvwxy"));
    assert!(!valid_local_name(b"_a"));
    assert!(!valid_local_name(b"a__b"));
    assert!(!valid_local_name(b""));
    assert!(!valid_local_name(b"A"));
    assert!(!valid_local_name(b"a b"));
}

fn expect_map(path: &[u8], error: Error, output: Option<&[u8]>, loader: bool) {
    let dirs = [
        Some((&b"levels/boss"[..], &b"boss"[..])),
        Some((&b"levels/x/a"[..], &b"deep"[..])),
    ];
    match map_path(b"ember", dirs, path) {
        Ok((got, lo)) => {
            assert_eq!(error, Error::Ok, "{path:?}");
            assert_eq!(Some(got.as_bytes()), output);
            assert_eq!(lo, loader);
        }
        Err(got) => assert_eq!(got, error, "{path:?}"),
    }
}

#[test]
fn map_cases() {
    expect_map(
        b"assets/data/textures/a.png",
        Error::Ok,
        Some(b"data/textures/a.png"),
        false,
    );
    expect_map(
        b"assets/data3/s.wav",
        Error::Ok,
        Some(b"data3/s.wav"),
        false,
    );
    expect_map(
        b"assets/data5/m.ogg",
        Error::Ok,
        Some(b"data5/m.ogg"),
        false,
    );
    expect_map(
        b"maps/map_ember_a/map.surf",
        Error::Ok,
        Some(b"custom/map_ember__ember_a/map.surf"),
        false,
    );
    expect_map(
        b"maps/map_1/sub/x.png",
        Error::Ok,
        Some(b"custom/map_ember__1/sub/x.png"),
        false,
    );
    expect_map(
        b"music/theme.ogg",
        Error::Ok,
        Some(b"custom/ember__theme.ogg"),
        false,
    );
    expect_map(
        b"sky/dusk/front.png",
        Error::Ok,
        Some(b"custom/sky/ember__dusk/front.png"),
        false,
    );
    expect_map(
        b"mapskin/tile.png",
        Error::Ok,
        Some(b"data/custom/mapskin/tile.png"),
        false,
    );
    expect_map(
        b"mapskin/a/tile.png",
        Error::Ok,
        Some(b"data/custom/mapskin/a/tile.png"),
        false,
    );
    expect_map(
        b"scripts/main.luau",
        Error::Ok,
        Some(b"scripts/main.luau"),
        true,
    );
    expect_map(
        b"scripts/util/m.luau",
        Error::Ok,
        Some(b"scripts/util/m.luau"),
        true,
    );
    expect_map(
        b"gamedata/ember.gd",
        Error::Ok,
        Some(b"gamedata/ember.gd"),
        true,
    );
    expect_map(
        b"levels/boss/map.surf",
        Error::Ok,
        Some(b"custom/map_ember__boss/map.surf"),
        false,
    );
    expect_map(
        b"levels/x/a/b/c.png",
        Error::Ok,
        Some(b"custom/map_ember__deep/b/c.png"),
        false,
    );
    expect_map(b"mod.txt", Error::Folder, None, false);
    expect_map(b"log.txt", Error::Folder, None, false);
    expect_map(b"save/main/slot1.txt", Error::Folder, None, false);
    expect_map(b"assets/x.png", Error::Folder, None, false);
    expect_map(b"assets/data", Error::Folder, None, false);
    expect_map(b"assets/data4/x.png", Error::Folder, None, false);
    expect_map(b"assets/datax/x.png", Error::Folder, None, false);
    expect_map(b"maps/x.png", Error::Folder, None, false);
    expect_map(b"maps/map_/x.png", Error::Folder, None, false);
    expect_map(b"maps/mapa/x.png", Error::Folder, None, false);
    expect_map(b"maps/map_ending/x.png", Error::Name, None, false);
    expect_map(b"maps/map_a__b/x.png", Error::Name, None, false);
    expect_map(b"maps/map__a/x.png", Error::Name, None, false);
    expect_map(b"maps/map_a b/x.png", Error::Name, None, false);
    expect_map(
        b"maps/map_abcdefghijklmnopqrstuvwxy/x.png",
        Error::Name,
        None,
        false,
    );
    expect_map(b"music/a/b.ogg", Error::Folder, None, false);
    expect_map(b"music/a.wav", Error::Folder, None, false);
    expect_map(b"music/.ogg", Error::Folder, None, false);
    expect_map(b"music/a.b.ogg", Error::Name, None, false);
    expect_map(b"music/a__b.ogg", Error::Name, None, false);
    expect_map(b"sky/x.png", Error::Folder, None, false);
    expect_map(b"sky/a__b/x.png", Error::Name, None, false);
    expect_map(b"sky/_a/x.png", Error::Name, None, false);
    expect_map(b"scripts/a.png", Error::Folder, None, false);
    expect_map(b"scripts/a.gd", Error::Folder, None, false);
    expect_map(b"gamedata/a.luau", Error::Folder, None, false);
    expect_map(b"ui/a.png", Error::Ok, Some(b"ui/a.png"), true);
    expect_map(b"ui/b/a.txt", Error::Ok, Some(b"ui/b/a.txt"), true);
    expect_map(b"ui/a.wav", Error::Folder, None, false);
    expect_map(b"levels/boss", Error::Folder, None, false);
    expect_map(b"levels/bossy/x.png", Error::Folder, None, false);
    expect_map(b"x.png", Error::Folder, None, false);
}

#[test]
fn generated_normalization() {
    for c in 0u8..=255 {
        let input = [b'_', c, b'b', b'.', b'p', b'n', b'g'];
        let error = match c {
            0..=0x1f | 0x7f..=0xff => Error::Byte,
            b':' => Error::Colon,
            b'<' | b'>' | b'"' | b'|' | b'?' | b'*' => Error::Char,
            _ => Error::Ok,
        };
        let expected = [
            b'_',
            if c == b'\\' {
                b'/'
            } else {
                c.to_ascii_lowercase()
            },
            b'b',
            b'.',
            b'p',
            b'n',
            b'g',
        ];
        expect_norm(&input, F, error, Some(&expected));
    }
    for ext in [
        b"png".as_slice(),
        b"ogg",
        b"wav",
        b"mdx4",
        b"xskb",
        b"xska",
        b"xms",
        b"xfnt",
        b"script",
        b"surf",
        b"zone",
        b"mdv4",
        b"pbin",
        b"luau",
        b"gd",
        b"txt",
    ] {
        let mut name = b"x.".to_vec();
        name.extend_from_slice(ext);
        expect_norm(&name, F, Error::Ok, Some(&name));
        expect_norm(&name.to_ascii_uppercase(), F, Error::Ok, Some(&name));
        assert!(ext_allowed(ext));
    }
    assert!(!ext_allowed(b""));
    assert!(!ext_allowed(b"pngpngpng"));
    let mut devices = vec![
        "con".to_owned(),
        "prn".to_owned(),
        "aux".to_owned(),
        "nul".to_owned(),
        "conin$".to_owned(),
        "conout$".to_owned(),
    ];
    for digit in 0..10 {
        devices.push(format!("com{digit}"));
        devices.push(format!("lpt{digit}"));
    }
    for dev in devices {
        for (input, flags) in [
            (format!("{dev}.png"), F),
            (format!("a/{dev}/b.png"), F),
            (dev.clone(), 0),
            (dev.to_ascii_uppercase(), 0),
            (format!("{dev} .x.png"), F),
        ] {
            expect_norm(input.as_bytes(), flags, Error::Device, None);
        }
        for input in [format!("{dev}x.png"), format!("x{dev}.png")] {
            expect_norm(input.as_bytes(), F, Error::Ok, Some(input.as_bytes()));
        }
    }
    let at_limit = format!("{}.png", "a".repeat(236));
    expect_norm(at_limit.as_bytes(), F, Error::Ok, Some(at_limit.as_bytes()));
    expect_norm(format!("a{at_limit}").as_bytes(), F, Error::TooLong, None);
    let a = "a".repeat(100);
    let b = "b".repeat(100);
    let separators = "/".repeat(400);
    expect_norm(
        format!("{a}{separators}{b}.png").as_bytes(),
        F,
        Error::Ok,
        Some(format!("{a}/{b}.png").as_bytes()),
    );
    expect_norm(
        format!("{}x.png", "a/".repeat(239)).as_bytes(),
        F,
        Error::TooLong,
        None,
    );
    let huge = "a".repeat(1 << 20);
    expect_norm(format!("{huge}.png").as_bytes(), F, Error::TooLong, None);
    let separators = "/".repeat(1_048_575);
    expect_norm(format!("a{separators}").as_bytes(), F, Error::Empty, None);
    expect_norm(
        format!("a{separators}/x.pn").as_bytes(),
        F,
        Error::Ext,
        None,
    );
    expect_norm(
        format!("a{separators}/x.png").as_bytes(),
        F,
        Error::Ok,
        Some(b"a/x.png"),
    );
}

#[test]
fn mapping_limits_and_order() {
    let p = format!("maps/map_m/{}.png", "a".repeat(225));
    expect_map(p.as_bytes(), Error::TooLong, None, false);
    let p = format!("music/{}.png", "a".repeat(230));
    expect_map(p.as_bytes(), Error::Folder, None, false);
    for id in [b"Ember".as_slice(), b"a__b"] {
        assert!(matches!(
            map_path(id, [], b"assets/data/x.png"),
            Err(Error::Name)
        ));
    }
    let invalid = [Some((b"levels/a".as_slice(), b"a__b".as_slice()))];
    assert!(matches!(
        map_path(b"ember", invalid, b"levels/a/x.png"),
        Err(Error::Name)
    ));
    let dirs = [
        Some((b"maps".as_slice(), b"first".as_slice())),
        Some((b"maps/map_a".as_slice(), b"second".as_slice())),
        None,
    ];
    let result = map_path(b"ember", dirs, b"maps/map_a/x.png");
    assert!(
        matches!(result, Ok((path, false)) if path.as_bytes() == b"custom/map_ember__first/map_a/x.png")
    );
    assert!(matches!(map_path(b"ember", [], b""), Err(Error::Arg)));
    assert!(matches!(
        map_path(b"ember", [], &[b'a'; 241]),
        Err(Error::Arg)
    ));
}

fn random(state: &mut u32) -> u32 {
    *state = state.wrapping_mul(1664525).wrapping_add(1013904223);
    *state
}

#[test]
fn fixed_seed_path_mutations() {
    let mut state = 0x519e_8b24;
    for seed in [
        b"assets/data/textures/Tile.PNG".as_slice(),
        b"maps/map_a/sub/x.png",
        b"scripts/lib/main.luau",
        b"music/theme.ogg",
        b"sky/dusk/front.png",
        b"mapskin/tile.png",
        b"gamedata/thing.gd",
    ] {
        for _ in 0..2048 {
            let mut input = seed.to_vec();
            let i = usize::try_from(random(&mut state))
                .unwrap_or_default()
                .checked_rem(input.len())
                .unwrap_or_default();
            let byte = random(&mut state)
                .to_be_bytes()
                .first()
                .copied()
                .unwrap_or_default();
            if let Some(c) = input.get_mut(i) {
                *c = byte;
            }
            if let Ok(folded) = normalize(&input, F) {
                let folded = folded.as_bytes();
                assert!(!folded.is_empty() && folded.len() <= PATH_MAX);
                assert!(
                    folded.iter().all(|c| (0x20..0x7f).contains(c)
                        && !c.is_ascii_uppercase()
                        && *c != b'\\')
                );
                assert!(matches!(normalize(folded, F), Ok(path) if path.as_bytes() == folded));
                assert!(
                    matches!(normalize(&input, F | KEEP_CASE), Ok(path) if path.as_bytes().to_ascii_lowercase() == folded)
                );
                if let Ok((mapped, loader)) = map_path(b"ember", [], folded) {
                    assert!(
                        matches!(normalize(mapped.as_bytes(), F), Ok(path) if path.as_bytes() == mapped.as_bytes())
                    );
                    if loader {
                        assert_eq!(mapped.as_bytes(), folded);
                    }
                }
            } else {
                assert!(normalize(&input, F | KEEP_CASE).is_err());
            }
        }
    }
}

#[test]
fn fixed_seed_name_mutations() {
    let mut state = 0x4e81_2a31;
    for _ in 0..4096 {
        let c = random(&mut state)
            .to_be_bytes()
            .first()
            .copied()
            .unwrap_or_default();
        let d = random(&mut state)
            .to_be_bytes()
            .first()
            .copied()
            .unwrap_or_default();
        let name = [c, d];
        let tail = d.is_ascii_lowercase() || d.is_ascii_digit() || d == b'_';
        assert_eq!(valid_mod_id(&name), c.is_ascii_lowercase() && tail);
        assert_eq!(
            valid_local_name(&name),
            (c.is_ascii_lowercase() || c.is_ascii_digit()) && tail
        );
    }
}

#[test]
fn log_text() {
    assert_eq!(
        report_text(b"a\0\xff\x7f b", false).get(..7),
        Some(b"a??? b\0".as_slice())
    );
    let expected = format!("{}...\0", "x".repeat(240));
    assert_eq!(report_text(&[b'x'; 241], false), expected.as_bytes());
    assert_eq!(report_text(&[b'x'; 240], true), expected.as_bytes());
}

#[test]
fn full_length_music_and_sky() {
    let name = "abcdefghijklmnopqrstuvwxyz123456";
    for (source, dest) in [
        (
            format!("music/{name}.ogg"),
            format!("custom/ember__{name}.ogg"),
        ),
        (
            format!("sky/{name}/a.png"),
            format!("custom/sky/ember__{name}/a.png"),
        ),
    ] {
        expect_map(source.as_bytes(), Error::Ok, Some(dest.as_bytes()), false);
    }
}

#[test]
fn mod_file_counts_folders_after_normalising() {
    let path = format!("scripts/{}main.luau", "lib//".repeat(15));
    assert!(mod_file("ember", &path).is_ok());
    let deeper = format!("scripts/{}main.luau", "lib\\".repeat(16));
    assert_eq!(mod_file("ember", &deeper), Err("folder too deep"));
}

#[test]
fn mod_files_stay_in_the_read_folders() {
    assert_eq!(mod_file("ember", "mod.txt").as_deref(), Ok("mod.txt"));
    assert_eq!(
        mod_file("ember", "Scripts\\Main.LUAU").as_deref(),
        Ok("scripts/main.luau")
    );
    assert!(mod_file("ember", "maps/map_a/map.zone").is_ok());
    for path in [
        "",
        "../mod.txt",
        "/mod.txt",
        "c:mod.txt",
        "store.dat",
        "log.txt",
        "save/ember/slot0.txt",
        "scripts/../../x.luau",
        "scripts/x.exe",
        "maps/map_ending/a.png",
        "assets/data9/a.png",
        "nul.txt",
    ] {
        assert!(mod_file("ember", path).is_err(), "{path}");
    }
    assert!(!mod_id_ok("con") && !mod_id_ok("../x") && mod_id_ok("ember"));
    assert!(!map_id_ok("ending") && map_id_ok("ember_a"));
}
