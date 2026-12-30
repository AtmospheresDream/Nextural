use super::*;
use ed25519_compact::{PublicKey, Signature};

const EXAMPLE: &[u8] = include_bytes!("../testdata/example-list.txt");
const KEY: &str = include_str!("../testdata/example-key.txt");

fn key() -> [u8; 32] {
    super::super::list::unhex(KEY.trim().as_bytes()).unwrap()
}

fn read(body: &str) -> Result<List, Error> {
    let (pair, key) = pair(1);
    read_list(&signed(&pair, body.as_bytes()), &[key])
}

fn body(releases: &str) -> String {
    format!(
        "format = 1\nserial = 7\nmade = 1000\nuntil = 2000\n[mod ember]\ntitle = Ember\n{releases}"
    )
}

fn release(version: &str) -> String {
    let hash = "ab".repeat(32);
    format!(
        "[release ember]\nversion = {version}\nnextural = 1.0.0\nmade = 1000\nsize = 10\n\
         unpacked = 20\nfiles = 2\nsha256 = {hash}\ntree = {hash}\nmanifest = {hash}\n"
    )
}

#[test]
fn signatures_agree_with_rfc_8032() {
    let cases = [
        (
            "9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60",
            "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a",
            "",
            "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b",
        ),
        (
            "4ccd089b28ff96da9db6c346ec114e0f5b8a319f35aba624da8cf6ed4fb8a6fb",
            "3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c",
            "72",
            "92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00",
        ),
        (
            "c5aa8df43f9f837bedb7442f31dcb7b166d38535076f094b85ce3a2e0b4458f7",
            "fc51cd8e6218a1a38da47ed00230f0580816ed13ba3303ac5deb911548908025",
            "af82",
            "6291d657deec24024827e69c3abe01a30ce548a284743a445e3680d7db5ac3ac18ff9b538d16f290ae67f760984dc6594a7c15e9716ed28dc027beceea1ec40a",
        ),
    ];
    let bytes = |text: &str| -> Vec<u8> {
        (0..text.len())
            .step_by(2)
            .map(|at| u8::from_str_radix(&text[at..at + 2], 16).unwrap())
            .collect()
    };
    for (seed, public, message, signature) in cases {
        let pair = KeyPair::from_seed(Seed::from_slice(&bytes(seed)).unwrap());
        assert_eq!(pair.pk.as_ref(), bytes(public));
        let key = PublicKey::from_slice(&bytes(public)).unwrap();
        let signature = bytes(signature);
        assert_eq!(pair.sk.sign(bytes(message), None).as_ref(), signature);
        let check = |signature: &[u8], message: &[u8]| {
            key.verify(message, &Signature::from_slice(signature).unwrap())
                .is_ok()
        };
        assert!(check(&signature, &bytes(message)));
        assert!(!check(&signature, b"other"));
        for bit in 0..512 {
            let mut wrong = signature.clone();
            wrong[bit / 8] ^= 1 << (bit % 8);
            assert!(!check(&wrong, &bytes(message)), "bit {bit}");
        }
    }
    let zero = PublicKey::new([0; 32]);
    let mut one = [0; 32];
    one[0] = 1;
    let empty = Signature::from_slice(&[one, [0; 32]].concat()).unwrap();
    assert!(zero.verify(b"", &empty).is_err());
    assert!(PublicKey::new(one).verify(b"", &empty).is_err());
}

#[test]
fn the_example_list_is_read() {
    let list = read_list(EXAMPLE, &[key()]).unwrap();
    assert_eq!(
        (list.serial, list.made, list.until),
        (1, 1_798_147_255, 1_813_699_255)
    );
    let ids: Vec<_> = list.mods.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(ids[..3], ["outposts", "ember_station", "bottomless"]);
    let outposts = &list.mods[0];
    assert_eq!(
        (outposts.title.as_str(), outposts.author.as_str()),
        ("Outposts", "Atmosphere Studios")
    );
    let release = outposts.fitting("1.0.1".parse().unwrap()).unwrap();
    assert_eq!(
        (release.size, release.unpacked, release.files),
        (9_567_986, 14_272_797, 111)
    );
    assert_eq!(release.saves_from, ["1.0.0".parse().unwrap()]);
    assert!(outposts.fitting("0.9.9".parse().unwrap()).is_none());
    assert!(list.mods[2].author.is_empty());
}

#[test]
fn a_release_can_name_its_page() {
    let of = |more: &str| read(&body(&(release("1.0.0") + more)));
    let page = |list: List| list.mods[0].releases[0].page;
    assert_eq!(of("").map(page), Ok(None));
    let sum = "0c".repeat(32);
    assert_eq!(of(&format!("page = {sum}\n")).map(page), Ok(Some([12; 32])));
    for wrong in [
        "page = 0c\n".to_owned(),
        format!("page = {}\n", sum.to_uppercase()),
        format!("page = {sum}\npage = {sum}\n"),
    ] {
        assert_eq!(of(&wrong).map(page), Err(Error::Damaged), "{wrong}");
    }
}

#[test]
fn every_byte_of_the_list_counts() {
    let keys = [key()];
    for at in 0..EXAMPLE.len() {
        for change in [1u8, 0x20, 0x80, 0xff] {
            let mut data = EXAMPLE.to_vec();
            data[at] ^= change;
            assert_eq!(read_list(&data, &keys), Err(Error::NotSigned), "byte {at}");
        }
    }
    for length in 0..EXAMPLE.len() {
        assert_eq!(read_list(&EXAMPLE[..length], &keys), Err(Error::NotSigned));
    }
    let longer = [EXAMPLE, b"\n"].concat();
    assert_eq!(read_list(&longer, &keys), Err(Error::NotSigned));
}

#[test]
fn keys_are_known_or_do_not_count() {
    let ((one, key_one), (two, key_two)) = (pair(1), pair(2));
    let text = body(&release("1.0.0"));
    let text = text.as_bytes();
    let head = |lines: &[&str]| [b"NXLIST1\n", lines.concat().as_bytes(), b"\n", text].concat();
    let (a, b) = (sign_line(&one, text), sign_line(&two, text));
    let wrong = sign_line(&two, b"another body");
    let ok = |data: &[u8], keys: &[[u8; 32]]| read_list(data, keys).map(|_| ());
    assert_eq!(ok(&head(&[&a]), &[key_one]), Ok(()));
    assert_eq!(ok(&head(&[&a]), &[key_two, key_one]), Ok(()));
    assert_eq!(ok(&head(&[&a, &b]), &[key_two]), Ok(()));
    assert_eq!(ok(&head(&[&a, &b]), &[key_one, key_two]), Ok(()));
    assert_eq!(ok(&head(&[&a, &wrong]), &[key_one]), Ok(()));
    for (data, keys) in [
        (head(&[&a]), &[][..]),
        (head(&[&a]), &[key_two]),
        (head(&[&a, &wrong]), &[key_one, key_two]),
        (head(&[&wrong, &a]), &[key_one, key_two]),
        (head(&[&wrong]), &[key_two]),
        (head(&[]), &[key_one]),
        (head(&[&a, &a, &a]), &[key_one]),
        (head(&[&a.to_uppercase()]), &[key_one]),
        (head(&[&a.replace("sign = ", "sign  = ")]), &[key_one]),
        (head(&[&a.replace('\n', "\r\n")]), &[key_one]),
        (head(&[&a.replace('\n', " \n")]), &[key_one]),
        (head(&["other = 1\n", &a]), &[key_one]),
        (text.to_vec(), &[key_one]),
        (
            [b"\xef\xbb\xbf", head(&[&a]).as_slice()].concat(),
            &[key_one],
        ),
    ] {
        assert_eq!(ok(&data, keys), Err(Error::NotSigned));
    }
    let bare = one.sk.sign(text, None);
    let line = format!(
        "sign = {} {}\n",
        super::text(&key_id(&key_one)),
        super::text(bare.as_ref())
    );
    assert_eq!(ok(&head(&[&line]), &[key_one]), Err(Error::NotSigned));
    let swapped = [&a[..24], &b[24..]].concat();
    assert_eq!(
        ok(&head(&[&swapped]), &[key_one, key_two]),
        Err(Error::NotSigned)
    );
}

#[test]
fn unknown_keys_and_sections_are_skipped() {
    let text = body(&release("1.0.0"))
        .replace("serial = 7\n", "serial = 7\nnotice = hello\n# a remark\n\n")
        .replace(
            "title = Ember\n",
            "title = Ember\nmood = dark\nmood = darker\n[news ember]\ntitle = x\ntitle = y\n",
        );
    let list = read(&text).unwrap();
    assert_eq!((list.serial, list.mods.len()), (7, 1));
    assert_eq!(list.mods[0].title, "Ember");
    assert_eq!(
        read("format = 1\nserial = 1\nmade = 0\nuntil = 1\n")
            .unwrap()
            .mods,
        []
    );
}

#[test]
fn newest_release_comes_first() {
    let three = body(&[release("1.10.0"), release("1.9.0"), release("1.0.12")].concat());
    let list = read(&three).unwrap();
    assert_eq!(
        list.mods[0]
            .fitting("1.0.0".parse().unwrap())
            .unwrap()
            .version,
        "1.10.0".parse().unwrap()
    );
    let three = three.replacen("nextural = 1.0.0", "nextural = 1.2.0", 1);
    let list = read(&three).unwrap();
    assert_eq!(
        list.mods[0]
            .fitting("1.1.9".parse().unwrap())
            .unwrap()
            .version,
        "1.9.0".parse().unwrap()
    );
    for wrong in [["1.9.0", "1.10.0"], ["1.0.0", "1.0.0"]] {
        assert_eq!(
            read(&body(&wrong.map(release).concat())),
            Err(Error::Damaged)
        );
    }
}

#[test]
fn a_wrong_body_refuses_the_whole_list() {
    let good =
        body(&(release("1.0.0") + "saves_from = 0.9.0, 0.9.1\nrequires = outposts >= 1.0.0\n"));
    let read_good = read(&good).unwrap();
    assert_eq!(
        read_good.mods[0].releases[0].requires,
        ["outposts >= 1.0.0"]
    );
    let long = "x".repeat(600);
    let (many_mods, many_releases) = (
        (0..65)
            .map(|n| {
                format!(
                    "[mod m{n}]\ntitle = A\n{}",
                    release("1.0.0").replace("ember", &format!("m{n}"))
                )
            })
            .collect::<String>(),
        (0..9)
            .rev()
            .map(|n| release(&format!("1.0.{n}")))
            .collect::<String>(),
    );
    let versions = ["1.0.0"; 17].join(", ");
    for (from, to) in [
        ("format = 1\n", ""),
        ("format = 1\n", "format = 2\n"),
        ("format = 1\n", "format = 01x\n"),
        ("format = 1\n", "format = 1\nformat = 1\n"),
        ("format = 1\n", "format = \n"),
        ("serial = 7\n", ""),
        ("serial = 7", "serial = 0"),
        ("serial = 7", "serial = 4294967296"),
        ("serial = 7", "serial = -1"),
        ("serial = 7", "serial = +7"),
        ("serial = 7", "serial = 7 7"),
        ("serial = 7", "serial = 99999999999999999999999"),
        ("made = 1000\nuntil", "until"),
        ("until = 2000", "until = 1000"),
        ("until = 2000", "until = 999"),
        ("until = 2000", "until = 34561001"),
        ("until = 2000", "until = 253402300800"),
        ("until = 2000\n", "until = 2000\n[release ember]\n"),
        ("[mod ember]", "[mod Ember]"),
        ("[mod ember]", "[mod ../ember]"),
        ("[mod ember]", "[mod con]"),
        ("[mod ember]", "[mod]"),
        ("[mod ember]", "[mod ember"),
        ("[mod ember]", "[mod ember] x"),
        ("[mod ember]", "[mod a b]"),
        ("title = Ember\n", ""),
        ("title = Ember\n", "title = Ember\ntitle = Ember\n"),
        ("title = Ember", "title = "),
        ("title = Ember", &format!("title = {long}")),
        ("title = Ember", &format!("title = Ember\nabout = {long}")),
        ("title = Ember", "title = Ember\nauthor"),
        ("title = Ember", "title = Em\u{7}ber"),
        ("[release ember]", "[release other]"),
        ("version = 1.0.0", "version = 1.0"),
        ("version = 1.0.0", "version = 1.0.70000"),
        ("version = 1.0.0", "version = v1.0.0"),
        ("size = 10", "size = 0"),
        ("size = 10", "size = 67108865"),
        ("size = 10", "size = 0x10"),
        ("unpacked = 20", "unpacked = 268435457"),
        ("files = 2", "files = 10001"),
        ("files = 2", "files = 0"),
        ("sha256 = ab", "sha256 = AB"),
        ("sha256 = ab", "sha256 = "),
        ("sha256 = ab", "sha256 = abab"),
        ("tree = ab", "tree = zz"),
        ("manifest = ab", "x = ab"),
        ("nextural = 1.0.0\n", ""),
        ("0.9.1", "0.9.1,"),
        ("0.9.1", &versions),
        ("outposts >= 1.0.0", "../outposts"),
        ("outposts >= 1.0.0", "outposts, , a"),
        ("\n", "\r\n"),
        (
            "[mod ember]\ntitle = Ember\n",
            &format!("{many_mods}[mod ember]\ntitle = Ember\n"),
        ),
        (
            "[release ember]",
            &format!("{many_releases}[release ember]"),
        ),
        ("[mod ember]", "[mod empty]\ntitle = A\n[mod ember]"),
    ] {
        assert!(good.contains(from), "{from:?}");
        assert_eq!(
            read(&good.replacen(from, to, 1)),
            Err(Error::Damaged),
            "{from:?} {to:?}"
        );
    }
    let twice = format!("{good}[mod ember]\ntitle = Ember\n{}", release("1.0.0"));
    assert_eq!(read(&twice), Err(Error::Damaged));
    assert_eq!(
        read(&format!("{good}[mod last]\ntitle = Last\n")),
        Err(Error::Damaged)
    );
    assert_eq!(read(&format!("{good}\0")), Err(Error::Damaged));
    assert_eq!(read(&format!("\u{feff}{good}")), Err(Error::Damaged));
    assert_eq!(
        read(&format!("{good}# {}\n", "x".repeat(1100))),
        Err(Error::Damaged)
    );
    assert_eq!(
        read(&format!("{good}{}", "# x\n".repeat(2001))),
        Err(Error::Damaged)
    );
    assert_eq!(
        read(&format!("{good}{}", "\n".repeat(LIST_MAX))),
        Err(Error::NotSigned)
    );
}

#[test]
fn random_signed_bodies_never_break_the_reader() {
    let good = body(&(release("1.1.0") + &release("1.0.0") + "saves_from = 0.9.0\n")).into_bytes();
    let (pair, key) = pair(3);
    let mut dice = Dice(0x2545_f491_4f6c_dd1d);
    let rounds = std::env::var("NX_GET_FUZZ")
        .ok()
        .and_then(|n| n.parse().ok());
    let mut read = 0u32;
    for _ in 0..rounds.unwrap_or(3_000) {
        let mut text = good.clone();
        damage(&mut dice, &mut text);
        match read_list(&signed(&pair, &text), &[key]) {
            Ok(list) => {
                read += 1;
                for m in &list.mods {
                    assert!(
                        crate::vfs::mod_id_ok(&m.id)
                            && (1..=RELEASES_MAX).contains(&m.releases.len())
                    );
                    assert!(m.releases.iter().all(|r| r.size as usize <= ARCHIVE_MAX));
                }
            }
            Err(e) => assert_eq!(e, Error::Damaged),
        }
        let mut data = signed(&pair, &good);
        damage(&mut dice, &mut data);
        if data != signed(&pair, &good) {
            assert!(read_list(&data, &[key]).is_err());
        }
    }
    println!("{read} changed bodies were still lists");
}

fn own(version: &str, lines: &str) -> String {
    format!(
        "format = 1\nserial = 7\nmade = 1000\nuntil = 2000\n[nextural {version}]\n{lines}\
         [mod ember]\ntitle = Ember\n{}",
        release("1.0.0")
    )
}

#[test]
fn the_part_for_nextural_is_read() {
    let (a, b) = ("ab".repeat(32), "cd".repeat(32));
    let lines = format!("loader = 3900000 {a}\nfoehn = 400000 {b}\n");
    let found = read(&own("1.1.1", &lines)).unwrap();
    let nextural = found.nextural.unwrap();
    assert_eq!(nextural.version, "1.1.1".parse().unwrap());
    assert_eq!(
        (nextural.loader.size, nextural.foehn.size),
        (3_900_000, 400_000)
    );
    assert_eq!(
        (nextural.loader.sha256, nextural.foehn.sha256),
        ([0xab; 32], [0xcd; 32])
    );
    assert_eq!(found.mods.len(), 1);
    assert_eq!(read(&body(&release("1.0.0"))).unwrap().nextural, None);
    let more = read(&own("1.1.1", &format!("{lines}later = 1\n"))).unwrap();
    assert_eq!(more.nextural, found.nextural);
    for (version, lines) in [
        ("1.1", lines.clone()),
        ("0.0.0", lines.clone()),
        ("1.1.1-beta", lines.clone()),
        ("1.1.1", format!("loader = 1 {a}\n")),
        ("1.1.1", format!("{lines}foehn = 1 {b}\n")),
        ("1.1.1", format!("{lines}[nextural 1.1.2]\n{lines}")),
        ("1.1.1", lines.replace("3900000", "0")),
        ("1.1.1", lines.replace("3900000", "16777217")),
        ("1.1.1", lines.replace("3900000 ", "3900000  ")),
        ("1.1.1", lines.replace("abab", "ABAB")),
        ("01.1.1", lines.clone()),
        ("1.1.1-beta.1", lines.clone()),
        ("1.1.1", format!("{lines}news = \n")),
        ("1.1.1", format!("{lines}news = a\nnews = b\n")),
        ("1.1.1", format!("{lines}news = {}\n", "x".repeat(91))),
        ("1.1.1", format!("{lines}news = caf\u{e9}\n")),
    ] {
        let read = read(&own(version, &lines));
        assert_eq!(read, Err(Error::Damaged), "{version} {lines}");
    }
    let news = "x".repeat(90);
    let told = read(&own("1.1.1", &format!("{lines}news = {news}\n"))).unwrap();
    assert_eq!(told.nextural.unwrap().news.text(), news);
    assert_eq!(nextural.news.text(), "");
}

#[test]
fn a_beta_has_a_part_of_its_own() {
    let sum = "ab".repeat(32);
    let part = |head: &str| format!("[{head}]\nloader = 2 {sum}\nfoehn = 3 {sum}\nnews = {head}\n");
    let list = |parts: &[&str]| {
        let parts: String = parts.iter().map(|head| part(head)).collect();
        read(&body(&release("1.0.0")).replace("[mod ember]", &format!("{parts}[mod ember]")))
    };
    let found = list(&["nextural 1.1.0", "beta 1.1.1-beta.2"]).unwrap();
    let (own, beta) = (found.nextural.unwrap(), found.beta.unwrap());
    assert_eq!(
        [own.version.to_string(), beta.version.to_string()],
        ["1.1.0", "1.1.1-beta.2"]
    );
    assert_eq!((own.news.text(), beta.loader.size), ("nextural 1.1.0", 2));
    assert_eq!(beta.news.text(), "beta 1.1.1-beta.2");
    let alone = list(&["beta 1.1.0-beta.3"]).unwrap();
    assert!(alone.nextural.is_none() && alone.beta.is_some());
    for wrong in [
        &["nextural 1.1.0", "beta 1.1.0-beta.3"][..],
        &["beta 1.1.0-beta.3", "nextural 1.1.0"],
        &["nextural 1.1.1", "beta 1.1.0-beta.10"],
        &["beta 1.1.1-beta.1", "beta 1.1.1-beta.2"],
        &["beta 1.1.1"],
        &["beta 1.1.1-beta.0"],
        &["beta 1.1.1-beta.01"],
        &["beta 1.1.1-beta.65536"],
        &["beta 1.1.1-beta.+1"],
        &["beta 1.1.1-beta.1x"],
        &["beta 1.1.1-beta"],
        &["beta 1.1.1-rc.1"],
        &["beta"],
    ] {
        assert_eq!(list(wrong), Err(Error::Damaged), "{wrong:?}");
    }
}

#[test]
fn betas_come_before_their_finished_version() {
    let order = [
        "1.0.9",
        "1.1.0-beta.1",
        "1.1.0-beta.2",
        "1.1.0-beta.10",
        "1.1.0-beta.65535",
        "1.1.0",
        "1.1.1-beta.1",
        "1.2.0",
    ];
    let builds = order.map(|text| text.parse::<Build>().unwrap());
    assert!(builds.is_sorted_by(|a, b| a < b));
    assert_eq!(builds.map(|build| build.to_string()), order);
}

#[test]
fn the_site_keys_are_read() {
    let key = |c: &str| c.repeat(32);
    let part = |c: &str, until: i64| format!("[open {}]\nuntil = {until}\n", key(c));
    let list = |parts: &str| read(&body(&release("1.0.0")).replace("[mod ember]", parts));
    let end = 1000 + OPEN_LIFE_MAX;
    let found = list(&format!("{}[mod ember]", part("ab", end))).unwrap();
    let first = SiteKey {
        key: [0xab; 32],
        until: end,
    };
    assert_eq!((found.open, found.mods.len()), (vec![first], 1));
    let both = format!(
        "{}[mod ember]\ntitle = A\n{}",
        part("ab", end),
        part("cd", 5)
    );
    let both = body(&release("1.0.0")).replace("[mod ember]\ntitle = Ember\n", &both);
    let found = read(&both).unwrap();
    assert_eq!(found.open.len(), 2);
    assert_eq!((found.open[1].until, found.mods[0].releases.len()), (5, 1));
    for wrong in [
        part("ab", end + 1),
        format!("[open {}]\n", key("ab")),
        format!("{}until = 5\n", part("ab", end)),
        part("ab", 5) + &part("ab", 6),
        part("ab", 5) + &part("cd", 5) + &part("ef", 5),
        part("AB", 5),
        part("ab", 5).replace("abab]", "ab]"),
        part("ab", 5).replace("= 5", "= -5"),
        part("ab", 5).replace("[open ", "[open now "),
    ] {
        let read = list(&format!("{wrong}[mod ember]"));
        assert_eq!(read, Err(Error::Damaged), "{wrong}");
    }
}

#[test]
fn beta_releases_keep_an_ordinary_release_for_older_games() {
    let old = release("1.1.1").replace("nextural = 1.0.0", "nextural = 1.1.0");
    let beta = release("1.2.0")
        .replace("[release ", "[beta_release ")
        .replace("nextural = 1.0.0", "nextural = 1.1.0-beta.11");
    let text = body(&format!("{beta}{old}"));
    let list = read(&text).unwrap();
    assert_eq!(read(&super::super::body(&list)).unwrap(), list);
    for (running, expected) in [
        ("1.1.0-beta.6", "1.1.1"),
        ("1.1.0-beta.10", "1.1.1"),
        ("1.1.0-beta.11", "1.2.0"),
        ("1.1.0-beta.20", "1.2.0"),
        ("1.1.0", "1.2.0"),
        ("1.1.1-beta.1", "1.2.0"),
    ] {
        let selected = list.mods[0].fitting(running.parse().unwrap()).unwrap();
        assert_eq!(selected.version.to_string(), expected);
    }
    let legacy = read(&text.replace("beta_release", "unknown")).unwrap();
    assert_eq!(legacy, read(&body(&old)).unwrap());
    for bad in [
        body(&beta),
        text.replace("beta_release", "release"),
        text.replace("-beta.11", ""),
        text.replace("-beta.11", "-beta.0"),
        body(&format!("{old}{beta}")),
    ] {
        assert!(read(&bad).is_err());
    }
}
