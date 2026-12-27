#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use nxfilm::{Film, HEIGHT, Packer, RATE, RAW, WIDTH, best, part, whole};
use std::fs;
use std::path::{Path, PathBuf};

fn bench(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

fn scene(second: usize, still: bool) -> Vec<u8> {
    let mut raw = Vec::with_capacity(RAW * RATE as usize);
    for n in 0..RATE as usize {
        let at = if still { 0 } else { second * 30 + n };
        let box_at = (at * 7 % 700, at * 3 % 400);
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let (u, v) = (x + at * 5, y + at * 2);
                let wall = 60 + (u / 16 * 37 + v / 24 * 91) % 70 + (u ^ v) % 9;
                let inside = (box_at.0..box_at.0 + 120).contains(&x)
                    && (box_at.1..box_at.1 + 90).contains(&y);
                raw.push(if inside {
                    190 - (x + y) as u8 % 30
                } else {
                    wall as u8
                });
            }
        }
        for tint in [110usize, 140] {
            for y in 0..HEIGHT / 2 {
                for x in 0..WIDTH / 2 {
                    raw.push((tint + (x + at * 5 / 2) / 40 % 12 + y / 60) as u8);
                }
            }
        }
    }
    raw
}

fn far(a: &[u8], b: &[u8]) -> f64 {
    let light = WIDTH * HEIGHT;
    let mut sum = 0u64;
    for (a, b) in a.chunks(RAW).zip(b.chunks(RAW)) {
        let pairs = a[..light].iter().zip(&b[..light]);
        sum += pairs
            .map(|(a, b)| u64::from(a.abs_diff(*b)).pow(2))
            .sum::<u64>();
    }
    let mean = sum as f64 / (light * (a.len() / RAW)) as f64;
    10.0 * (255.0 * 255.0 / mean).log10()
}

fn sum(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf2_9ce4_8422_2325, |sum, b| {
        (sum ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3)
    })
}

fn piece(folder: &Path, n: usize, raw: &[u8], flags: u8, hits: u8) {
    let mut raw = raw.to_vec();
    raw.extend([flags, hits]);
    fs::write(folder.join(format!("test_film_{n}.yuv")), raw).unwrap();
}

fn film(folder: &Path, seconds: usize) -> Film {
    let mut packer = Packer::new(folder, &folder.join("film.nxf")).unwrap();
    for second in 0..seconds {
        let flags = u8::from(second == 0) | u8::from(second + 1 == seconds) << 1;
        piece(
            folder,
            second + 1,
            &scene(second, false),
            flags,
            second as u8,
        );
        packer.step().unwrap();
    }
    packer.finish().unwrap()
}

#[test]
fn pictures_come_back_the_same_everywhere() {
    let folder = bench("same");
    let raw = scene(3, false);
    piece(&folder, 1, &[], 0, 0);
    let mut packer = Packer::new(&folder, &folder.join("film.nxf")).unwrap();
    piece(&folder, 1, &scene(1, true), 1, 9);
    piece(&folder, 2, &raw, 15, 200);
    while !packer.whole() {
        packer.step().unwrap();
    }
    let mut film = packer.finish().unwrap();
    assert_eq!((film.seconds(), film.marks()), (1, vec![63 | 64 | 128]));
    let mut back = Vec::new();
    film.raw(0, 1, &mut back).unwrap();
    let close = far(&raw, &back);
    assert!(close > 38.0, "{close}");
    assert_eq!(sum(&back), 0xbcee_96fc_1e4e_9d13);
    let mut rgb = Vec::new();
    for n in [29, 3, 3, 4] {
        film.picture(n, &mut rgb).unwrap();
        assert_eq!(rgb.len(), WIDTH * HEIGHT * 3);
        let light = f64::from(back[n as usize * RAW + 5000]) - 16.0;
        let seen = f64::from(rgb[15001]);
        assert!((seen - light * 1.164).abs() < 24.0, "{seen} {light}");
    }
    assert!(film.picture(30, &mut rgb).is_err());
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
}

#[test]
fn a_part_is_cut_and_fits() {
    let folder = bench("part");
    let mut film = film(&folder, 12);
    let cut = part(&mut film, 2, 9, &folder.join("part.nxf")).unwrap();
    assert_eq!((cut.seconds(), cut.quality()), (7, film.quality()));
    assert_eq!(cut.marks(), [2, 3, 4, 5, 6, 7, 8]);
    let (mut a, mut b) = (Vec::new(), Vec::new());
    film.raw(4, 5, &mut a).unwrap();
    cut.raw(2, 3, &mut b).unwrap();
    assert!(a == b);
    for (from, to, code) in [(0, 1, "short"), (9, 2, "short"), (8, 13, "short")] {
        let refused = part(&mut film, from, to, &folder.join("no.nxf"));
        assert_eq!(refused.err().map(|e| e.code), Some(code));
    }
    assert_eq!(whole(&mut film, &[], true).unwrap(), Some((0, 12)));
    assert_eq!(whole(&mut film, &[(3, 5)], true).unwrap(), Some((5, 12)));
    let mut calm = blinking(&bench("calm"), 12, |_| false);
    let best = best(&mut calm, &[]).unwrap().unwrap();
    assert!(best.to - best.from >= 10 && best.to <= 12);
}

fn blinking(folder: &Path, seconds: usize, white: impl Fn(usize) -> bool) -> Film {
    let mut packer = Packer::new(folder, &folder.join("film.nxf")).unwrap();
    for second in 0..seconds {
        let mut raw = scene(second, false);
        for (n, picture) in raw.chunks_mut(RAW).enumerate() {
            if white(second * RATE as usize + n) {
                let (light, tint) = picture.split_at_mut(WIDTH * HEIGHT);
                light.fill(235);
                tint.fill(128);
            } else {
                picture[..WIDTH * HEIGHT].iter_mut().for_each(|l| *l /= 2);
            }
        }
        let flags = u8::from(second == 0) | u8::from(second + 1 == seconds) << 1;
        piece(folder, second + 1, &raw, flags, 0);
        packer.step().unwrap();
    }
    packer.finish().unwrap()
}

#[test]
fn white_in_every_fifth_picture_is_six_flashes_a_second() {
    let folder = bench("fifth");
    let mut film = blinking(&folder, 6, |n| n % 5 == 2);
    assert_eq!(film.flashes(0, 6).unwrap(), 6.0);
    assert_eq!(best(&mut film, &[]).unwrap(), None);
    assert_eq!(whole(&mut film, &[], true).unwrap(), None);
    assert_eq!(whole(&mut film, &[], false).unwrap(), Some((0, 6)));
}

#[test]
fn red_and_blue_of_the_same_light_flash_too() {
    let folder = bench("red");
    let mut packer = Packer::new(&folder, &folder.join("film.nxf")).unwrap();
    for second in 0..6 {
        let mut raw = scene(second, false);
        for (n, picture) in raw.chunks_mut(RAW).enumerate() {
            if second < 3 {
                continue;
            }
            let (light, tint) = picture.split_at_mut(WIDTH * HEIGHT);
            let (us, vs) = tint.split_at_mut(WIDTH * HEIGHT / 4);
            let [y, u, v] = [[75, 100, 235], [116, 190, 90]][n / 2 % 2];
            light.fill(y);
            us.fill(u);
            vs.fill(v);
        }
        let flags = u8::from(second == 0) | u8::from(second == 5) << 1;
        piece(&folder, second + 1, &raw, flags, 0);
        packer.step().unwrap();
    }
    let mut film = packer.finish().unwrap();
    assert!(film.flashes(0, 3).unwrap() < 2.0);
    assert!(film.flashes(3, 6).unwrap() > 6.0);
    assert_eq!(whole(&mut film, &[], true).unwrap(), Some((0, 3)));
    let mut calm = part(&mut film, 0, 6, &folder.join("part.nxf")).unwrap();
    assert!(calm.flashes(0, 6).unwrap() <= 3.0);
}

#[test]
fn seconds_that_flash_are_dimmed_and_the_others_are_copied() {
    let folder = bench("dimmed");
    let mut film = blinking(&folder, 12, |n| (90..120).contains(&n) && n / 3 % 2 == 0);
    assert!(film.flashes(0, 12).unwrap() > 3.0);
    let mut calm = part(&mut film, 0, 12, &folder.join("part.nxf")).unwrap();
    let flashes = calm.flashes(0, 12).unwrap();
    assert!(flashes <= 3.0, "{flashes}");
    let bytes = |film: &Film, from| {
        let mut out = Vec::new();
        film.raw(from, from + 1, &mut out).unwrap();
        out
    };
    for second in [0, 7, 11] {
        assert!(bytes(&film, second) == bytes(&calm, second), "{second}");
    }
    let (was, now) = (bytes(&film, 3), bytes(&calm, 3));
    let light = |raw: &[u8], n: usize| {
        let all = raw[n * RAW..][..WIDTH * HEIGHT].iter();
        all.map(|l| u64::from(*l)).sum::<u64>() / (WIDTH * HEIGHT) as u64
    };
    let peaks = [0, 6, 12, 18, 24].map(|n| (light(&was, n), light(&now, n)));
    let kept = peaks.iter().filter(|(was, now)| was.abs_diff(*now) < 3);
    let less = peaks.iter().filter(|(was, now)| *was > 200 && *now < 120);
    let (kept, less) = (kept.count(), less.count());
    assert!(kept > 0 && kept + less == peaks.len(), "{peaks:?}");
    assert!(light(&was, 4).abs_diff(light(&now, 4)) < 3);
    let mut all = blinking(&bench("all"), 4, |n| n / 3 % 2 == 0);
    let calm = part(&mut all, 0, 4, &folder.join("all.nxf"));
    assert!(calm.unwrap().flashes(0, 4).unwrap() <= 3.0);
}

#[test]
fn broken_films_are_refused_and_nothing_panics() {
    let folder = bench("broken");
    let good = folder.join("film.nxf");
    drop(film(&folder, 2));
    let data = fs::read(&good).unwrap();
    let bad = folder.join("bad.nxf");
    let open = |data: &[u8]| {
        fs::write(&bad, data).unwrap();
        Film::open(&bad)
    };
    assert!(open(&data).is_ok());
    for cut in [0, 7, 19, 24, 27, data.len() - 1] {
        assert!(open(&data[..cut]).is_err(), "{cut}");
    }
    assert!(open(&[&data[..], &[0]].concat()).is_err());
    for (at, value) in [
        (0, 0),
        (8, 0),
        (10, 9),
        (12, 31),
        (13, 0),
        (13, 32),
        (14, 1),
        (16, 0),
        (17, 9),
        (22, 255),
    ] {
        let mut data = data.clone();
        data[at] = value;
        assert!(open(&data).is_err(), "{at} {value}");
    }
    let mut seed = 99u32;
    let mut refused = 0;
    let tries = std::env::var("TRIES").map_or(60, |t| t.parse().unwrap());
    for _ in 0..tries {
        let mut data = data.clone();
        for _ in 0..3 {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            let at = 28 + (seed >> 8) as usize % 4000;
            data[at] ^= 1 << (seed >> 5 & 7);
        }
        let mut out = Vec::new();
        refused += usize::from(open(&data).unwrap().raw(0, 1, &mut out).is_err());
    }
    assert!(refused * 10 > tries * 9, "{refused}");
}
