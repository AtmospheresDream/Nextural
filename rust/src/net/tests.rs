use super::*;

fn h(ty: u8, flags: u8, sid: u32, b: &[u8]) -> Header {
    Header {
        ty,
        flags,
        epoch: 0,
        sid,
        seq: 0,
        ack: 0,
        ack_bits: 0,
        len: u16::try_from(b.len()).unwrap_or_default(),
        payload: b.as_ptr(),
    }
}

fn frame(key: &[u8], payload: &[u8]) -> Vec<u8> {
    let mut b = vec![
        0x5a, 0x54, 1, 6, 0xd4, 0xc3, 0xb2, 0xa1, 0xff, 0xff, 0xd2, 4, 1, 0, 0, 128, 1, 3,
    ];
    b.extend(
        u16::try_from(payload.len())
            .unwrap_or_default()
            .to_le_bytes(),
    );
    b.extend(payload);
    b.extend(tag(key, &b));
    b
}

fn welcome_bytes(me: u8, count: u8, a: u8, b: u8, map: &[u8]) -> Vec<u8> {
    let mut v = vec![7; 32];
    v.extend([me, count, a, 4]);
    v.extend(b"host");
    if count > 1 {
        v.extend([b, 2]);
        v.extend(b"p1");
    }
    v.push(u8::try_from(map.len()).unwrap_or_default());
    v.extend(map);
    v.push(3);
    v.extend(99u64.to_le_bytes());
    v
}

const STEAM_ID: u64 = 0x0123_4567_89ab_cdef;

fn join_bytes(name: &[u8], ticket: &[u8]) -> Vec<u8> {
    let mut v = vec![1; 32];
    v.push(u8::try_from(name.len()).unwrap_or_default());
    v.extend(name);
    v.extend([2; 96]);
    v.extend(STEAM_ID.to_le_bytes());
    v.extend(
        u16::try_from(ticket.len())
            .unwrap_or_default()
            .to_le_bytes(),
    );
    v.extend(ticket);
    v
}

fn message_bytes() -> Vec<u8> {
    let mut b = Vec::new();
    b.extend(65535u16.to_le_bytes());
    b.extend(4000000000u32.to_le_bytes());
    b.extend([255, 1]);
    b.extend(0.5f32.to_le_bytes());
    b.extend((-123456i32).to_le_bytes());
    b.extend([6]);
    b.extend("héllo".as_bytes());
    for x in [1.5f32, -2.25, 1024.0] {
        b.extend(x.to_le_bytes());
    }
    b
}

const TYPES: [i32; 8] = [2, 3, 1, 0, 5, 4, 6, 7];

fn snap_bytes() -> Vec<u8> {
    let mut b = vec![5, 0, 5, b'c', b'r', b'a', b't', b'e', 7];
    for x in [16i32, -40, 0] {
        b.extend(x.to_le_bytes());
    }
    for x in [16384u16, 0, 65535] {
        b.extend(x.to_le_bytes());
    }
    b.extend(75.5f32.to_le_bytes());
    b
}

fn mutated(b: &[u8], mut check: impl FnMut(&[u8])) {
    let mut seed = 42u64;
    for n in 0..=b.len() {
        if let Some(x) = b.get(..n) {
            check(x);
        }
    }
    for _ in 0..512 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let mut x = b.to_vec();
        let i = (seed as usize).checked_rem(x.len()).unwrap_or_default();
        match seed & 3 {
            0 => {
                if let Some(y) = x.get_mut(i) {
                    *y ^= (seed >> 32) as u8;
                }
            }
            1 => x.truncate(i),
            2 => x.push(seed as u8),
            _ => {
                if let Some(y) = x.get_mut(i) {
                    *y = seed as u8;
                }
            }
        }
        check(&x);
    }
}

fn truncations(b: &[u8], mut reject: impl FnMut(&[u8]) -> bool) {
    for n in 0..b.len() {
        assert!(b.get(..n).is_some_and(&mut reject));
    }
    let mut x = b.to_vec();
    x.push(0);
    assert!(reject(&x));
}

#[test]
fn frame_and_tag() {
    assert_eq!(
        tag(&[0x0b; 16], b"Hi There"),
        [0x49, 0x2c, 0xe0, 0x20, 0xfe, 0x25, 0x34, 0xa5]
    );
    let key = [7; 16];
    let b = frame(&key, &[3; 1100]);
    let p = parse(&key, &b).ok();
    assert!(p.is_some_and(|p| p.ty == 6
        && p.flags == 1
        && p.epoch == 3
        && p.sid == 0xa1b2c3d4
        && p.seq == 65535
        && p.ack == 1234
        && p.ack_bits == 0x80000001
        && p.len == 1100
        && p.payload == b.as_ptr().wrapping_add(20)));
    assert_eq!(parse(&[8; 16], &b).err(), Some(4));
    assert_eq!(parse(&key, &[0; 27]).err(), Some(1));
    assert_eq!(parse(&key, &[0; 1201]).err(), Some(1));
    for (i, v, e) in [
        (0, 0, 2),
        (2, 2, 2),
        (3, 0, 2),
        (3, 10, 2),
        (16, 2, 2),
        (16, 128, 2),
        (18, 0, 3),
    ] {
        let mut x = b.clone();
        if let Some(y) = x.get_mut(i) {
            *y = v;
        }
        assert_eq!(parse(&key, &x).err(), Some(e));
    }
    assert_eq!(parse(&key, &frame(&key, &[0; 1101])).err(), Some(3));
    let b = frame(&key, &[3; 40]);
    for i in 0..b.len() {
        for bit in 0..8 {
            let mut x = b.clone();
            if let Some(c) = x.get_mut(i) {
                *c ^= 1 << bit;
            }
            assert!(parse(&key, &x).is_err());
        }
    }
    mutated(&b, |x| {
        let t = tag(&key, x);
        assert_eq!(t, tag(&key, x));
        if parse(&key, x).is_ok() {
            assert_eq!(x, b);
        }
    });
}

#[test]
fn map_names_follow_vfs_rules() {
    for name in [
        b"maps/AUX.data".as_slice(),
        b"map.",
        b"CoM0/room",
        b"dir./arena",
    ] {
        assert!(!map(name));
    }
    assert!(map(b"maps/Auxiliary.v2"));
}

#[test]
fn names_and_utf8() {
    for b in [
        b"".as_slice(),
        b"abc",
        b"\xc3\xa9",
        b"\xe2\x82\xac",
        b"\xf0\x9f\x98\x80",
        b"\xf4\x8f\xbf\xbf",
        b"\xef\xbf\xbf",
    ] {
        assert!(utf8(b));
    }
    for b in [
        b"\xc0\x80".as_slice(),
        b"\xc1\xbf",
        b"\xe0\x80\x80",
        b"\xe0\x9f\xbf",
        b"\xf0\x8f\xbf\xbf",
        b"\xed\xa0\x80",
        b"\xed\xbf\xbf",
        b"\xf4\x90\x80\x80",
        b"\xf5\x80\x80\x80",
        b"\x80",
        b"\xbf",
        b"\xc3",
        b"\xe2\x82",
        b"\xf0\x9f\x98",
        b"a\0b",
        b"\xc3(",
        b"\xff",
        b"\xfe",
    ] {
        assert!(!utf8(b));
    }
    assert!(
        ident(b"a_9", false) && ident(b"_A", true) && !ident(b"_a", false) && !ident(b"", false)
    );
    assert!(kind(b"crate_9") && !kind(b"Crate") && !kind(b""));
    assert!(map(b"maps/arena-1.v2"));
    for b in [
        b"/a".as_slice(),
        b"a/",
        b"a//b",
        b"a/./b",
        b"a/../b",
        b"a b",
        b"..",
    ] {
        assert!(!map(b));
    }
    let (n, l) = sanitize(b"  a\x01b\x7f\xc3\xa9 c  ");
    assert_eq!(n.get(..l), Some(b"ab c".as_slice()));
    assert_eq!(sanitize(b"\x01\x02 ").1, 6);
    assert_eq!(sanitize(b"abcdefghijklmnopqrstuvwxyz0123").1, 24);
    mutated(b"maps/arena-1.v2", |x| {
        let _ = (utf8(x), ident(x, false), ident(x, true), kind(x), map(x));
        let (n, l) = sanitize(x);
        assert!((1..=24).contains(&l));
        assert_eq!(n.get(l), Some(&0));
    });
}

#[test]
fn codes() {
    let valid = b"ZT-127.0.0.1:27960-00000000000000000000000000";
    assert_eq!(join_code(valid), Some((0x7f000001, 27960, [0; 16])));
    assert_eq!(
        join_code(b"zt-127.0.0.1:27960-OOOOOOOOOOOOOOOOOOOOOOOOOO"),
        join_code(valid)
    );
    for s in ["", "ZT-", "ZT-127.0.0.1:27960", "ZT-127.0.0.1:27960-"] {
        assert!(join_code(s.as_bytes()).is_none());
    }
    for prefix in [
        "XT-127.0.0.1:27960-",
        "ZT_127.0.0.1:27960-",
        "ZT-127.0.0.1-27960-",
        "ZT-127.0.0:27960-",
        "ZT-256.0.0.1:27960-",
        "ZT-127.0.0.01:27960-",
        "ZT-0.0.0.1:27960-",
        "ZT-224.0.0.1:27960-",
        "ZT-127.0.0.1:0-",
        "ZT-127.0.0.1:65536-",
        "ZT-127.0.0.1:027960-",
        "ZT-127.0.0.1:279600-",
        "ZT-1270.0.0.1:27960-",
        "ZT--127.0.0.1:27960-",
        "ZT-127.0.0.1:27960 -",
    ] {
        assert!(join_code(format!("{prefix}{}", "0".repeat(26)).as_bytes()).is_none());
    }
    for suffix in ["", "U", "1", "-", "00", "0 "] {
        assert!(
            join_code(format!("ZT-127.0.0.1:27960-{}{suffix}", "0".repeat(25)).as_bytes())
                .is_none()
        );
    }
    mutated(valid, |x| {
        if let Some((ip, port, _)) = join_code(x) {
            assert!((1..=223).contains(&(ip >> 24)) && port != 0);
        }
    });
}

#[test]
fn handshakes() {
    let mut b = vec![0; 484];
    if let Some(x) = b.first_mut() {
        *x = 1;
    }
    assert!(
        hello(&h(1, 0, 0, &b), &b, 512)
            .is_some_and(|x| x.version == 1 && x.nonce == b.as_ptr().wrapping_add(1))
    );
    assert!(hello(&h(1, 0, 0, &b), &b, 511).is_none());
    assert!(hello(&h(1, 0, 1, &b), &b, 512).is_none());
    assert!(hello(&h(1, 0, 0, &b), b.get(..16).unwrap_or_default(), 512).is_none());
    mutated(&b, |x| {
        if let Some(p) = hello(&h(1, 0, 0, x), x, 512) {
            assert!(x.len() >= 17 && Some(&p.version) == x.first());
        }
    });

    let mut b = vec![5; 16];
    b.extend([77, 0, 0, 0]);
    b.extend([1; 16]);
    b.extend(STEAM_ID.to_le_bytes());
    assert!(challenge(&h(2, 0, 77, &b), &b).is_some_and(|p| p.sid == 77
        && p.nonce == b.as_ptr()
        && p.cookie == b.as_ptr().wrapping_add(20)
        && p.host_id == STEAM_ID));
    assert!(challenge(&h(2, 0, 78, &b), &b).is_none());
    truncations(&b, |x| challenge(&h(2, 0, 77, x), x).is_none());
    mutated(&b, |x| {
        if let Some(p) = challenge(&h(2, 0, 77, x), x) {
            assert_eq!(p.sid, 77);
            assert_eq!(x.get(36..), Some(p.host_id.to_le_bytes().as_slice()));
        }
    });
    assert!(challenge(&h(2, 0, 0, &[0; 44]), &[0; 44]).is_none());

    let b = join_bytes(b"eve", b"ticket");
    assert!(join(&h(3, 0, 5, &b), &b).is_some_and(|x| x.name_len == 3
        && x.name == b.as_ptr().wrapping_add(33)
        && x.steam_id == STEAM_ID
        && x.ticket_len == 6
        && x.ticket == b.as_ptr().wrapping_add(142)));
    truncations(&b, |x| join(&h(3, 0, 5, x), x).is_none());
    let too_long = join_bytes(&[1; 25], &[]);
    assert!(join(&h(3, 0, 5, &too_long), &too_long).is_none());
    assert!(join(&h(1, 0, 5, &b), &b).is_none());
    mutated(&b, |x| {
        if let Some(p) = join(&h(3, 0, 5, x), x) {
            let offset = 139usize.saturating_add(p.name_len);
            assert_eq!(x.len(), offset.saturating_add(p.ticket_len));
            assert_eq!(p.ticket.is_null(), p.ticket_len == 0);
            if p.ticket_len > 0 {
                assert_eq!(p.ticket, x.as_ptr().wrapping_add(offset));
            }
        }
    });
    for len in [0, TICKET_MAX, TICKET_MAX.saturating_add(1)] {
        let b = join_bytes(b"eve", &vec![7; len]);
        let expected = if len <= TICKET_MAX { len } else { 0 };
        assert!(
            join(&h(3, 0, 5, &b), &b)
                .is_some_and(|p| p.ticket_len == expected && p.ticket.is_null() == (expected == 0))
        );
        truncations(&b, |x| join(&h(3, 0, 5, x), x).is_none());
    }

    let b = welcome_bytes(2, 2, 1, 2, b"map01");
    assert!(welcome(&h(4, 0, 5, &b), &b).is_some_and(|x| x.me == 2
        && x.salt == b.as_ptr().wrapping_add(16)
        && x.count == 2
        && x.ids.get(..2) == Some([1, 2].as_slice())
        && x.names.first().is_some_and(|n| n.starts_with(b"host\0"))
        && x.map.starts_with(b"map01\0")
        && x.epoch == 3
        && x.seed == 99));
    truncations(&b, |x| welcome(&h(4, 0, 5, x), x).is_none());
    for (me, count, a, c, m) in [
        (9, 2, 1, 2, b"map01".as_slice()),
        (1, 2, 1, 2, b"map01"),
        (2, 1, 1, 2, b"map01"),
        (2, 9, 1, 2, b"map01"),
        (2, 2, 1, 1, b"map01"),
        (2, 2, 3, 2, b"map01"),
        (3, 2, 1, 2, b"map01"),
        (2, 2, 1, 9, b"map01"),
        (2, 2, 0, 2, b"map01"),
        (2, 2, 1, 2, b"../x"),
        (2, 2, 1, 2, b""),
    ] {
        let x = welcome_bytes(me, count, a, c, m);
        assert!(welcome(&h(4, 0, 5, &x), &x).is_none());
    }
    assert!(welcome(&h(3, 0, 5, &b), &b).is_none());
    mutated(&b, |x| {
        if let Some(p) = welcome(&h(4, 0, 5, x), x) {
            assert!((2..=8).contains(&p.count));
        }
    });

    let mut b = vec![9; 16];
    b.push(3);
    assert!(reject(&h(5, 0, 5, &b), &b).is_some_and(|x| x.code == 3));
    truncations(&b, |x| reject(&h(5, 0, 5, x), x).is_none());
    mutated(&b, |x| {
        if let Some(p) = reject(&h(5, 0, 5, x), x) {
            assert!((1..8).contains(&p.code));
        }
    });
    for c in [0, 8] {
        if let Some(v) = b.last_mut() {
            *v = c;
        }
        assert!(reject(&h(5, 0, 5, &b), &b).is_none());
    }
}

#[test]
fn control_and_records() {
    let b = [1, 2, 3, 4];
    assert_eq!(ctl(&h(7, 0, 5, &[]), &[]), Some((0, 0)));
    assert_eq!(ctl(&h(7, 0, 5, &b), &b), Some((1, 0x04030201)));
    assert_eq!(ctl(&h(8, 0, 5, &b), &b), Some((1, 0x04030201)));
    assert_eq!(ctl(&h(9, 0, 5, &[1]), &[1]), Some((1, 1)));
    assert!(ctl(&h(9, 0, 5, &[7]), &[7]).is_none());
    assert!(ctl(&h(9, 0, 5, &[1, 0]), &[1, 0]).is_none());
    assert!(ctl(&h(8, 0, 5, &[]), &[]).is_none());
    assert!(ctl(&h(6, 0, 5, &b), &b).is_none());
    mutated(&b, |x| {
        for ty in 1..=9 {
            let _ = ctl(&h(ty, 0, 5, x), x);
        }
    });
    fn lookup(slot: u8, msg: u8) -> Option<(bool, Option<bool>)> {
        match slot {
            0 => Some((
                true,
                match msg {
                    0..=3 => Some(false),
                    4 => Some(true),
                    _ => None,
                },
            )),
            1 => Some((false, None)),
            2 => Some((true, (msg == 0).then_some(false))),
            _ => None,
        }
    }
    let b = [0, 2, 0, 1, 0, 1, 4, 0, 4, 2, 0, 1, 1];
    assert!(
        data(&h(6, 0, 5, &b), &b, |r| record_ok(r, true, lookup))
            .is_some_and(|x| x.records == 2 && x.reliable == 0)
    );
    assert!(data(&h(6, 0, 5, &b), &b, |r| record_ok(r, false, lookup)).is_none());
    assert!(
        data(&h(6, 0, 5, &[]), &[], |r| record_ok(r, true, lookup)).is_some_and(|x| x.records == 0)
    );
    assert!(data(&h(6, 1, 5, &[0]), &[0], |r| record_ok(r, true, lookup)).is_none());
    let rel = [7, 1, 0, 2, 0, 1, 0, 1];
    assert!(
        data(&h(6, 1, 5, &rel), &rel, |r| record_ok(r, false, lookup)).is_some_and(|x| x.records
            == 1
            && x.rseq == 263
            && x.reliable == 1
            && x.len == 6)
    );
    for (host, kind, slot, msg) in [
        (true, 0, 1, 0),
        (true, 0, 4, 0),
        (true, 0, 200, 0),
        (true, 0, 0, 5),
        (true, 0, 0, 4),
        (false, 4, 0, 4),
        (true, 4, 0, 0),
        (true, 5, 0, 0),
        (false, 5, 1, 0),
        (false, 5, 0, 3),
        (true, 1, 0, 0),
        (true, 3, 0, 0),
        (false, 2, 0, 1),
        (false, 3, 1, 0),
        (false, 6, 0, 0),
        (false, 255, 0, 0),
    ] {
        let b = [kind, slot, msg, 1, 0, 0];
        assert!(data(&h(6, 0, 5, &b), &b, |r| record_ok(r, host, lookup)).is_none());
    }
    mutated(&b, |x| {
        for host in [false, true] {
            if let Some(p) = data(&h(6, 0, 5, x), x, |r| record_ok(r, host, lookup)) {
                let mut r = Reader::new(x);
                let mut n = 0i32;
                while let Some(rec) = next_record(&mut r) {
                    assert!(record_ok(&rec, host, lookup));
                    n = n.saturating_add(1);
                }
                assert_eq!(p.records, n);
            }
        }
        let mut r = Reader::new(x);
        let _ = next_record(&mut r);
        assert!(r.pos <= x.len());
    });
}

#[test]
fn messages_and_vars() {
    let b = message_bytes();
    let mut v = [Value::default(); 8];
    assert!(message(TYPES, &b, &mut v).is_some());
    for (x, expected) in v
        .iter()
        .zip([65535.0, 4000000000.0, 255.0, 1.0, 0.5, -123456.0, 0.0, 0.0])
    {
        assert_eq!(x.num, expected);
    }
    assert!(
        v.get(6)
            .is_some_and(|x| x.len == 6 && x.str == b.as_ptr().wrapping_add(17))
    );
    assert!(v.last().is_some_and(|x| x.vec == [1.5, -2.25, 1024.0]));
    truncations(&b, |x| message(TYPES, x, &mut v).is_none());
    for (i, replacement) in [
        (7usize, b"\x02".as_slice()),
        (8, b"\x00\x00\xc0\x7f"),
        (16, b"\x81"),
        (17, b"\xff"),
        (18, b"\0"),
        (23, b"\x00\x00\x80\xff"),
    ] {
        let mut x = b.clone();
        if let Some(dst) = x.get_mut(i..i.saturating_add(replacement.len())) {
            dst.copy_from_slice(replacement);
        }
        assert!(message(TYPES, &x, &mut v).is_none());
    }
    for len in [0u16, 1, 1000] {
        let mut blob = len.to_le_bytes().to_vec();
        blob.extend(vec![255; usize::from(len)]);
        assert!(message([8], &blob, &mut v).is_some());
        assert!(v.first().is_some_and(|x| x.len == usize::from(len)));
        truncations(&blob, |x| message([8], x, &mut v).is_none());
    }
    let mut blob = 1001u16.to_le_bytes().to_vec();
    blob.extend([0; 1001]);
    assert!(message([8], &blob, &mut v).is_none());
    let mut long = vec![128];
    long.extend([b'a'; 128]);
    assert!(message([6], &long, &mut v).is_some());
    let oversized = long.repeat(8);
    assert!(message([6; 8], &oversized, &mut v).is_none());
    mutated(&b, |x| {
        if message(TYPES, x, &mut v).is_some() {
            assert!(
                v.iter().all(|v| v.num.is_finite()
                    && v.vec.iter().all(|x| x.is_finite())
                    && v.len <= 128)
            );
        }
    });
    let mut b = vec![5, b's', b'c', b'o', b'r', b'e', 2];
    b.extend((-7.25f64).to_le_bytes());
    assert!(
        named_var(&b)
            .is_some_and(|x| x.name.starts_with(b"score\0") && x.v.ty == 2 && x.v.num == -7.25)
    );
    truncations(&b, |x| named_var(x).is_none());
    for (index, c) in [(1, b'S'), (6, 9), (14, 255), (0, 0)] {
        let mut x = b.clone();
        if let Some(d) = x.get_mut(index) {
            *d = c;
        }
        if index != 14 {
            assert!(named_var(&x).is_none());
        }
    }
    for x in [
        b"\x01a\x01\x02".as_slice(),
        b"\x01a\x02\xff\xff\xff\xff\xff\xff\xff\xff",
        b"\x01a\x03\x01\0",
    ] {
        assert!(named_var(x).is_none());
    }
    assert!(named_var(b"\x01a\x01\x01").is_some_and(|v| v.v.num == 1.0));
    let mut b2 = vec![1, b'a', 3, 128];
    b2.extend([b'a'; 128]);
    assert!(named_var(&b2).is_some_and(|v| v.v.len == 128));
    mutated(&b2, |x| {
        let _ = named_var(x);
    });
    mutated(&b, |x| {
        let _ = named_var(x);
        let mut r = Reader::new(x.get(6..).unwrap_or_default());
        if let Some(v) = decode_var(&mut r) {
            assert!(v.num.is_finite() && v.len <= 128);
        }
    });
}

#[test]
fn sync_records() {
    let b = snap_bytes();
    assert!(snap(&b).is_some_and(|p| p.id == 5
        && p.fields == 7
        && p.kind.starts_with(b"crate\0")
        && p.st.pos == [1.0, -2.5, 0.0]
        && p.st.ori.first() == Some(&90.0)
        && p.st.hp == 75.5));
    truncations(&b, |x| snap(x).is_none());
    for (i, c) in [(3, b'C'), (8, 0), (8, 8), (0, 0), (1, 4), (30, 255)] {
        let mut x = b.clone();
        if let Some(d) = x.get_mut(i) {
            *d = c;
        }
        assert!(snap(&x).is_none());
    }
    mutated(&b, |x| {
        if let Some(p) = snap(x) {
            assert!(
                (1..=1024).contains(&p.id) && (1..=7).contains(&p.fields) && p.st.hp.is_finite()
            );
        }
    });
    assert!(delta(&[9, 0, 128]).is_some_and(|p| p.removed == 1 && p.id == 9));
    assert!(delta(&[9, 0, 128, 0]).is_none());
    assert!(delta(&[9, 0, 0]).is_none());
    let b = [9, 0, 4, 0, 0, 128, 63];
    assert!(delta(&b).is_some_and(|p| p.removed == 0 && p.mask == 4 && p.st.hp == 1.0));
    truncations(&b, |x| delta(x).is_none());
    assert!(delta(&[9, 0, 132, 0, 0, 128, 63]).is_none());
    mutated(&b, |x| {
        if let Some(p) = delta(x) {
            assert!(p.st.hp.is_finite());
        }
    });
    let mut b = vec![1];
    b.extend(1234u64.to_le_bytes());
    b.extend(b"\x05map02");
    assert!(
        sys(0, &b).is_some_and(|p| p.epoch == 1 && p.seed == 1234 && p.map.starts_with(b"map02\0"))
    );
    truncations(&b, |x| sys(0, x).is_none());
    assert!(sys(3, &b).is_none());
    let mut bad = b.clone();
    if let Some(m) = bad.get_mut(10..) {
        m.copy_from_slice(b"../xx");
    }
    assert!(sys(0, &bad).is_none());
    assert!(sys(1, b"\x02\x03bob").is_some_and(|p| p.id == 2 && p.name.starts_with(b"bob\0")));
    assert!(sys(1, b"\x01\x03bob").is_none());
    assert!(sys(1, b"\x09\x03bob").is_none());
    assert!(sys(2, &[3, 1]).is_some_and(|p| p.id == 3 && p.code == 1));
    assert!(sys(2, &[3, 7]).is_none() && sys(2, &[3, 0, 0]).is_none());
    for (sub, b) in [(0, b.as_slice()), (1, b"\x02\x03bob"), (2, b"\x03\x01")] {
        mutated(b, |x| {
            let _ = sys(sub, x);
        });
    }
}
