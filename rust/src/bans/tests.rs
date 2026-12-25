use super::*;

#[test]
fn records() {
    let parsed = record(b"steam 18446744073709551615 0 a # b");
    assert!(parsed.is_some_and(|b| b.steam_id == u64::MAX && b.name.starts_with(b"a # b\0")));
    assert!(
        record(b"ip 255.0.128.1 18446744073709551615 Z")
            .is_some_and(|b| b.ip == 0xff008001 && b.time == u64::MAX)
    );
    assert!(
        record(b"account 000102030405060708090a0b0c0d0eff 5 Kim").is_some_and(|b| b.account
            == [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 255]
            && b.steam_id == 0
            && b.time == 5)
    );
    for line in [
        b"account 000102030405060708090a0b0c0d0eFF 5 Kim".as_slice(),
        b"account 000102030405060708090a0b0c0d0e 5 Kim",
        b"account 00000000000000000000000000000000 5 Kim",
        b"account 000102030405060708090a0b0c0d0e+f 5 Kim",
    ] {
        assert_eq!(next_line(line), Some((line.len(), Line::Malformed)));
    }
    for line in [
        b"ip 1.2.3.256 0 a".as_slice(),
        b"ip 01.0.0.0 0 a",
        b"steam 0 0 a",
        b"steam 18446744073709551616 0 a",
        b"ip 1.2.3.4 +1 x",
        b"steam 1 1 a\x00b",
        b"steam 1 1 q ",
        b"steam 1 1  abc",
        b"steam 1 1 ",
        b"steam 1 1 abcdefghijklmnopqrstuvwxy",
        b"steam 9 18446744073709551616 A",
        b"future 1 2 X",
    ] {
        assert_eq!(next_line(line), Some((line.len(), Line::Malformed)));
    }
    assert_eq!(next_line(b" # hi\r\nnext"), Some((7, Line::Keep)));
    assert_eq!(next_line(b"\n"), Some((1, Line::Keep)));
    assert_eq!(next_line(&[]), None);
    assert_eq!(next_line(&vec![0; FILE_MAX.saturating_add(1)]), None);
}

#[test]
fn seeded_line_mutations() {
    let mut seed = 42u32;
    let source = b"steam 12345 90 Test name\r\nip 10.0.0.3 1 Player\n#\n\nunknown\naccount 000102030405060708090a0b0c0d0eff 5 K";
    for _ in 0..4096 {
        let mut data = *source;
        for _ in 0..4 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let offset = (seed as usize).checked_rem(data.len());
            if let Some(b) = offset.and_then(|i| data.get_mut(i)) {
                *b = (seed >> 16) as u8;
            }
        }
        let mut rest = data.as_slice();
        while let Some((n, line)) = next_line(rest) {
            assert!(n > 0 && n <= rest.len());
            let (raw, tail) = rest.split_at(n);
            if let Line::Ban(ban) = line {
                let name = ban.name.split(|b| *b == 0).next().unwrap_or_default();
                assert!(!name.is_empty() && name.len() <= 24);
                assert!(name.iter().all(|b| (32..=126).contains(b)));
                let name = String::from_utf8_lossy(name);
                let key = if ban.account != [0; 16] {
                    format!("account {:032x}", u128::from_be_bytes(ban.account))
                } else if ban.steam_id == 0 {
                    format!("ip {}", Ipv4Addr::from(ban.ip))
                } else {
                    format!("steam {}", ban.steam_id)
                };
                let canonical = format!("{key} {} {name}", ban.time);
                assert_eq!(record(canonical.as_bytes()), Some(ban));
            }
            assert_eq!(next_line(raw), Some((n, line)));
            rest = tail;
        }
        assert!(rest.is_empty());
    }
}
