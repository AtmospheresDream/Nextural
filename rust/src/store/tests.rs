use super::save::*;
use super::*;

const EMPTY: &[u8] = b"NXS1\0\0\0\0";
const HASH: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn encoded(entries: Vec<Entry<'_>>) -> Option<Vec<u8>> {
    let mut storage = vec![0u8; STORE_MAX];
    let n = encode(entries.into_iter().map(Some), &mut storage)?;
    storage.truncate(n);
    Some(storage)
}

#[test]
fn bounded_reads_and_duplicate_keys() {
    let binary = b"NXS1\x01\0\0\0\x01x\x04\x03\0\0\0\x01\0\x02";
    let mut visited = Vec::new();
    assert!(decode(binary, |e| visited.push(e)).is_some());
    assert_eq!(
        visited,
        vec![(
            b"x".as_slice(),
            Value::Scalar(Scalar::String(b"\x01\0\x02"))
        )]
    );
    for i in 0..binary.len() {
        assert!(!valid(binary.get(..i).unwrap_or_default()));
    }
    let mut extra = binary.to_vec();
    extra.push(0);
    assert!(!valid(&extra));
    for (i, n) in [(4, 255), (8, 0), (10, 99), (11, 255)] {
        let mut bad = binary.to_vec();
        if let Some(b) = bad.get_mut(i) {
            *b = n;
        }
        assert!(!valid(&bad));
    }
    assert!(valid(EMPTY));
    let make = |n| (Scalar::Number(n), Scalar::True);
    let mut pairs = vec![make(0.0), (Scalar::String(b"0"), Scalar::True)];
    assert!(encoded(vec![(b"x", Value::Table(pairs.clone()))]).is_some());
    pairs.push(make(-0.0));
    assert!(encoded(vec![(b"x", Value::Table(pairs))]).is_none());
    let v = Value::Scalar(Scalar::True);
    assert!(
        encoded(vec![
            (b"a", v.clone()),
            (b"b", v.clone()),
            (b"a", v.clone())
        ])
        .is_none()
    );
    assert!(encoded(vec![(b"\xc0\xaf", v.clone())]).is_none());
    assert!(encoded(vec![(b"x", Value::Scalar(Scalar::Number(f64::INFINITY)))]).is_none());
    assert!(
        encoded(vec![(
            b"x",
            Value::Table(vec![(Scalar::True, Scalar::False)])
        )])
        .is_none()
    );
    for size in [VALUE_MAX - 5, VALUE_MAX - 4] {
        let data = vec![0; size];
        assert_eq!(
            encoded(vec![(b"x", Value::Scalar(Scalar::String(&data)))]).is_some(),
            size == VALUE_MAX - 5
        );
    }
}

fn block(id: &str, body: &[u8]) -> Option<Vec<u8>> {
    let mut b = vec![u8::try_from(id.len()).ok()?];
    b.extend(id.bytes());
    b.extend(u32::try_from(body.len()).ok()?.to_le_bytes());
    b.extend(body);
    Some(b)
}
#[test]
fn snapshots_keep_corruption_distinct_from_absence() {
    let exercise = || {
        let a = block("alpha", EMPTY)?;
        let mut both = a.clone();
        both.extend(block("beta", b"bad")?);
        assert_eq!(snapshot(&both, 2, Some("alpha")), Ok(Some(EMPTY)));
        assert_eq!(snapshot(&both, 2, Some("beta")), Err(()));
        assert_eq!(snapshot(&both, 2, Some("other")), Ok(None));
        assert_eq!(snapshot(&both, 2, None), Err(()));
        for i in 1..a.len() {
            assert!(snapshot(a.get(..i)?, 1, None).is_err());
        }
        let mut duplicate = a.clone();
        duplicate.extend(&a);
        assert!(snapshot(&duplicate, 2, Some("other")).is_err());
        assert!(snapshot(&a, 0, None).is_err());
        assert_eq!(snapshot(&[], 0, None), Ok(None));
        assert!(snapshot(&[], BLOCKS_MAX + 1, None).is_err());
        Some(())
    };
    assert!(exercise().is_some());
}

#[test]
fn paths_and_metadata() {
    let exercise = || {
        let c = Context::new(Some("alpha"), Some("story"))?;
        for (kind, p, leaf) in [
            (0, "save/a.sav", "a.sav"),
            (1, "SAVE\\a.png", "a.png"),
            (2, "tmp.sav", "tmp.sav"),
            (3, "save/progress.dat", "progress.dat"),
            (4, "demo/a.dem", "a.dem"),
        ] {
            assert_eq!(
                c.redirect(kind, p.as_bytes()),
                Some(format!("modsaves/alpha/story/{leaf}"))
            );
        }
        for bad in [
            "../x",
            "save/../a",
            "save/a/./x",
            "save/a:stream",
            "save/a. ",
            "/save/x",
            "C:/save/x",
            "\\\\server\\save\\x",
            "save/aux.png",
            "save/a~1.txt",
            "save/slot1.mst",
            "save/slot1.mod.tmp",
            "save/slot1.gdb",
            "save/slot1.gdb.tmp",
            "save/store.dat.bad",
            "save/x?",
        ] {
            assert!(c.redirect(0, bad.as_bytes()).is_none());
        }
        for id in [
            "../a", "a/b", "a\\b", "a:b", "_tainted", "aa__bb", "con", "a",
        ] {
            assert!(Context::new(Some(id), Some("story")).is_none());
            assert!(store_path(id, None).is_none());
        }
        assert!(Context::new(None, Some("story")).is_none());
        assert!(Context::new(Some("alpha"), Some("con")).is_none());
        assert!(c.sidecar(-1, false).is_none() && c.sidecar(i64::MAX, true).is_none());
        assert_eq!(
            c.sidecar(1, true).as_deref(),
            Some("modsaves/alpha/story/slot1.mst")
        );
        assert_eq!(
            store_path("alpha", None).as_deref(),
            Some("modsaves/alpha/store.dat")
        );
        assert_eq!(
            store_path("alpha", Some("story")).as_deref(),
            Some("modsaves/alpha/story/store.dat")
        );
        assert!(store_path("alpha", Some("../story")).is_none());
        let t = Context::new(None, None)?;
        assert_eq!(
            t.redirect(0, b"save/a.sav").as_deref(),
            Some("modsaves/_tainted/a.sav")
        );
        let mods = || [Some(("alpha", "1.2.3"))].into_iter();
        let s = metadata(c, HASH, 1234, None, mods())?;
        assert!(matches_metadata(s.as_bytes(), HASH).is_some());
        for bad in [
            s.replace("1234", "4294967296"),
            s.replace("alpha:story", "alpha:../x"),
            s.replace("1.2.3", "65536.2.3"),
            s.replace("modset", "mod\0et"),
            format!("{s}mod = alpha 1.2.3\n"),
        ] {
            assert!(matches_metadata(bad.as_bytes(), HASH).is_none());
        }
        assert!(matches_metadata(s.as_bytes(), &"0".repeat(64)).is_none());
        assert!(matches_metadata(b"", HASH).is_none());
        let floor = "f".repeat(64);
        let on_floor = metadata(c, HASH, 1234, Some(&floor), mods())?;
        assert!(matches_metadata(on_floor.as_bytes(), HASH).is_some());
        assert!(same_floor(on_floor.as_bytes(), &floor));
        assert!(!same_floor(on_floor.as_bytes(), HASH));
        assert!(!same_floor(s.as_bytes(), &floor) && !same_floor(s.as_bytes(), ""));
        assert!(metadata(c, HASH, 1234, Some("f"), mods()).is_none());
        assert_eq!(version_of(s.as_bytes(), "alpha"), Some("1.2.3"));
        assert_eq!(version_of(s.as_bytes(), "gone"), None);
        assert_eq!(version_of(b"bad", "alpha"), None);
        assert!(metadata(t, HASH, 1, None, mods())?.contains("campaign = none\n"));
        assert!(metadata(t, HASH, 1, None, [Some(("alpha", "65536.1.2"))].into_iter()).is_none());
        Some(())
    };
    assert!(exercise().is_some());
}

#[test]
fn fixed_seed_wire_mutations() {
    let exercise = || {
        let body = b"NXS1\x01\0\0\0\x01x\x05\x01\0\x04\x03\0\0\0key\x03\0\0\0\0\0\0\x08\x40";
        let mst = block("alpha", body)?;
        let meta = metadata(Context::Tainted, HASH, 1234, None, std::iter::empty())?;
        let mut seed = 0x32fb91u32;
        for sample in [body.as_slice(), mst.as_slice(), meta.as_bytes()] {
            for _ in 0..1024 {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let mut data = sample.to_vec();
                let i = (seed as usize).checked_rem(data.len())?;
                *data.get_mut(i)? ^= (seed >> 16) as u8;
                if valid(&data) {
                    let mut entries = Vec::new();
                    decode(&data, |e| entries.push(e))?;
                    assert_eq!(encoded(entries)?.as_slice(), data.as_slice());
                }
                if snapshot(&data, 1, None).is_ok() {
                    assert!(snapshot(&data, 1, Some("alpha")).is_ok());
                }
                let _ = matches_metadata(&data, HASH);
            }
        }
        Some(())
    };
    assert!(exercise().is_some());
}

#[test]
fn maximal_store_and_block_counts() {
    let exercise = || {
        let keys: Vec<_> = (0..ENTRIES_MAX).map(|n| format!("{n:k>61}")).collect();
        let entries = keys
            .iter()
            .map(|s| (s.as_bytes(), Value::Scalar(Scalar::False)))
            .collect();
        let body = encoded(entries)?;
        assert!(body.len() > 250000 && valid(&body));
        let names: Vec<_> = (0..BLOCKS_MAX).map(|n| format!("m{n:04}")).collect();
        let mut buf = vec![0u8; 16 * BLOCK_MAX];
        let blocks = names
            .iter()
            .take(16)
            .map(|s| Some((s.as_str(), body.as_slice())));
        let n = encode_snapshot(blocks, &mut buf)?;
        let snap = buf.get(..n)?;
        assert!(snapshot(snap, 16, None).is_ok());
        for id in names.iter().take(16) {
            assert_eq!(snapshot(snap, 16, Some(id)), Ok(Some(body.as_slice())));
        }
        let blocks = names.iter().map(|s| Some((s.as_str(), EMPTY)));
        let n = encode_snapshot(blocks, &mut buf)?;
        let snap = buf.get(..n)?;
        assert!(snapshot(snap, BLOCKS_MAX, None).is_ok());
        assert!(snapshot(snap, BLOCKS_MAX - 1, None).is_err());
        assert_eq!(snapshot(snap, BLOCKS_MAX, Some("m1023")), Ok(Some(EMPTY)));
        Some(())
    };
    assert!(exercise().is_some());
}

#[test]
fn metadata_uses_manifest_line_rules() {
    let prefix = format!("format=1\ncampaign=none\nmodset={HASH}\ngame_build=1\n");
    let line = format!("#{}\r\n", "a".repeat(1023));
    assert_eq!(
        matches_metadata(format!("{prefix}{line}").as_bytes(), HASH),
        Some(())
    );
    assert_eq!(
        matches_metadata(format!("{prefix}#\u{0085}\n").as_bytes(), HASH),
        None
    );
    assert_eq!(
        matches_metadata(format!("{prefix}mod=alpha\t1.0.0\n").as_bytes(), HASH),
        Some(())
    );
}

#[test]
fn redirect_reserves_only_loader_files_and_their_descendants() {
    for name in ["store.png", "slot1.model", "slotguide.mod"] {
        let p = format!("save/{name}");
        assert_eq!(
            Context::Tainted.redirect(0, p.as_bytes()),
            Some(format!("modsaves/_tainted/{name}"))
        );
    }
    for p in [
        b"save/store.dat/page.txt".as_slice(),
        b"save/slot3.mst.tmp/page.txt",
    ] {
        assert_eq!(Context::Tainted.redirect(0, p), None);
    }
}
