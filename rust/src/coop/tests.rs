use super::*;

fn name(s: &str) -> [u8; NAME + 1] {
    let mut v = [0; NAME + 1];
    v[..s.len()].copy_from_slice(s.as_bytes());
    v
}

fn beat() -> Beat {
    Beat {
        id: 511,
        turnover: 1,
        has: ROW | AIM | ROTATION | PARTS | VITAL,
        pos: [-1000.5, 20.0625, 88000.0],
        turn: 1.5,
        frame: 83.5,
        row: [83.0, 100.0, -0.25],
        state: -100,
        pitch: -0.5,
        rotation: [0.0, 1.0, 0.0, -1.0],
        roll: 0.25,
        pulse: 3.5,
        parts: [1.0, -2.0, 0.5],
        hp: 170.0,
        rise: -48.0,
        done: 1,
        flags: 17,
        target: 25,
        shot: 3,
        hit: 10,
        over: 4,
    }
}

fn pack<T: Entry>(entries: &[T]) -> Vec<u8> {
    let mut room = [0; 1000];
    let mut p = Put::new(&mut room, 0);
    Head {
        round: 7,
        load: 65539,
        number: 900,
        stamp: 65000,
    }
    .put(&mut p);
    entries.iter().for_each(|e| e.put(&mut p));
    let used = p.used().unwrap();
    room[..used].to_vec()
}

fn back<T: Entry>(data: &[u8]) -> Option<(Head, Vec<T>)> {
    let mut out = [T::default(); 64];
    read(data, &mut out).map(|(h, n)| (h, out[..n].to_vec()))
}

#[test]
fn everything_comes_back() {
    let all = beat();
    let small = Beat {
        turnover: 1,
        id: 3,
        pos: [1.0, 2.0, 3.0],
        turn: -1.5,
        frame: 7.0,
        ..Beat::default()
    };
    let (head, got) = back::<Beat>(&pack(&[all, small])).unwrap();
    assert_eq!((head.round, head.number, head.stamp), (7, 900, 65000));
    assert_eq!(got.len(), 2);
    assert_eq!(pack(&[small]).len(), 12 + 17);
    for (a, b) in got.iter().zip([all, small]) {
        assert!((a.turn - b.turn).abs() < 1e-3 && (a.pitch - b.pitch).abs() < 1e-3);
        for (x, y) in a.rotation.iter().zip(b.rotation) {
            assert!((x - y).abs() < 1e-3);
        }
        assert_eq!(
            Beat {
                turn: b.turn,
                pitch: b.pitch,
                rotation: b.rotation,
                ..*a
            },
            b
        );
    }
    let meet = Meet {
        id: 1,
        turnover: 1,
        over: 1,
        reference: 77,
        kind: name("xJumpBruteLaunch"),
        pos: [4.0, 5.0, 6.0],
        turn: 0.0,
        hp_max: 250.0,
        scale: 1.5,
        tint: [1.0, 0.5, 0.25],
    };
    assert_eq!(back::<Meet>(&pack(&[meet])).unwrap().1, [meet]);
    for reference in [0, 4094, 4095, 4096, u32::MAX] {
        let mut b = pack(&[Meet {
            reference,
            turnover: 3,
            ..meet
        }]);
        assert_eq!(back::<Meet>(&b).is_some(), reference != 4095);
        b[14] ^= 1;
        assert!(back::<Meet>(&b).is_none());
    }
    let end = End {
        id: 9,
        turnover: 2,
        how: 3,
        by: 25,
        stamp: 12,
    };
    assert_eq!(back::<End>(&pack(&[end])).unwrap().1, [end]);
    let hit = Hit {
        id: 9,
        turnover: 1,
        part: -1,
        damage: 32.3,
    };
    assert_eq!(back::<Hit>(&pack(&[hit, hit])).unwrap().1, [hit, hit]);
    let hits = pack(&[hit; 96]);
    assert_eq!(hits.len(), 972);
    let mut out = [Hit::default(); 96];
    assert_eq!(read(&hits, &mut out).unwrap().1, 96);
    assert!(read(&pack(&[hit; 97]), &mut out).is_none());
    let touch = Touch {
        id: 512,
        damage: 12.0,
        push: [1.0, -20.5, 0.0],
    };
    assert_eq!(back::<Touch>(&pack(&[touch])).unwrap().1, [touch]);
    let shot = Act {
        turnover: 1,
        what: SHOT,
        id: 4,
        number: 65535,
        stamp: 5,
        name: name("xBruteBull"),
        target: 2,
        pellet: 10,
        speed: [28.0, -1.25, 10.5],
        rotation: [0.0, 0.0, 0.0, 1.0],
        damage: 31.0,
        life: 300.0,
        ..Act::default()
    };
    for target in 0..=31 {
        let a = Act { target, ..shot };
        let decoded = back::<Act>(&pack(&[a]));
        if target <= PEOPLE {
            assert_eq!(decoded.unwrap().1, [a]);
        } else {
            assert!(decoded.is_none());
        }
    }
    let sound = Act {
        turnover: 1,
        what: SOUND,
        name: name("brute_fire"),
        special: 0.75,
        ..Act::default()
    };
    let blood = Act {
        turnover: 1,
        what: BLOOD,
        damage: 9.0,
        ..Act::default()
    };
    assert_eq!(
        back::<Act>(&pack(&[shot, sound, blood])).unwrap().1,
        [shot, sound, blood]
    );
}

#[test]
fn refuses_wrong_numbers() {
    let good = pack(&[beat()]);
    for n in 0..good.len() {
        assert!(back::<Beat>(&good[..n]).is_none() || n == 12);
    }
    let vital = good.len() - 10;
    for bits in [f32::NAN, f32::INFINITY, 1e30] {
        let mut b = good.clone();
        b[vital..vital + 4].copy_from_slice(&bits.to_bits().to_le_bytes());
        assert!(back::<Beat>(&b).is_none());
    }
    for who in [26, 5 << 5] {
        let mut b = good.clone();
        b[good.len() - 3] = who;
        assert!(back::<Beat>(&b).is_none());
    }
    for damage in [-1.0, 0.0, f32::NAN, 10_001.0] {
        let hit = Hit {
            turnover: 1,
            damage,
            ..Hit::default()
        };
        assert!(back::<Hit>(&pack(&[hit])).is_none());
    }
    for text in ["", "a/b", "a b", "x\u{e9}"] {
        let m = Meet {
            turnover: 1,
            scale: 1.0,
            kind: name(text),
            ..Meet::default()
        };
        assert!(back::<Meet>(&pack(&[m])).is_none());
    }
    let what = Act {
        turnover: 1,
        what: 3,
        ..Act::default()
    };
    assert!(back::<Act>(&pack(&[what])).is_none());
    let mut few = [Hit::default(); 1];
    let two = pack(
        &[Hit {
            damage: 1.0,
            ..Hit::default()
        }; 2],
    );
    assert!(read(&two, &mut few).is_none());
}

#[test]
fn a_full_message_takes_no_more() {
    let mut room = [0; 40];
    let mut p = Put::new(&mut room, 0);
    beat().put(&mut p);
    assert!(p.used().is_none());
}

#[test]
fn random_bytes_never_break_it() {
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut data = [0u8; 200];
    for turn in 0..60_000usize {
        for b in &mut data {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            *b = seed as u8;
        }
        let part = &data[..turn % 200];
        for b in back::<Beat>(part).map(|v| v.1).unwrap_or_default() {
            assert!(b.pos.iter().chain(&b.parts).all(|v| v.is_finite()) && b.hp.is_finite());
            assert!(b.id < HERD && b.target <= PEOPLE);
        }
        for a in back::<Act>(part).map(|v| v.1).unwrap_or_default() {
            assert!(a.damage.is_finite() && a.life.is_finite() && a.special.is_finite());
        }
        back::<Meet>(part);
        back::<End>(part);
        back::<Hit>(part);
        back::<Touch>(part);
    }
}
