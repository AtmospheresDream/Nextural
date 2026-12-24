use crate::map::Vec3;
use crate::plan::Picture;
use crate::png::Image;

const SIDE: usize = 256;

fn speck(x: usize, y: usize) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    ((h ^ (h >> 15)) & 0xffff) as f32 / 65_535.0
}

fn noise(x: usize, y: usize, across: usize, down: usize) -> f32 {
    let cell = |v: usize, n: usize| {
        let at = (v * n) as f32 / SIDE as f32;
        let part = at.fract();
        (at as usize, part * part * (3.0 - 2.0 * part))
    };
    let ((i, u), (j, v)) = (cell(x, across), cell(y, down));
    let own = |i: usize, j: usize| speck(i % across + across * 512, j % down + down * 512);
    let row = |j: usize| own(i, j) * (1.0 - u) + own(i + 1, j) * u;
    row(j) * (1.0 - v) + row(j + 1) * v
}

fn mix(from: Vec3, to: Vec3, share: f32) -> Vec3 {
    [0, 1, 2].map(|a| from[a] + (to[a] - from[a]) * share.clamp(0.0, 1.0))
}

fn fall(picture: &Picture, x: usize, y: usize) -> Vec3 {
    let thin = noise(x, y, 128, 9) * 0.45 + noise(x, y, 64, 5) * 0.55;
    let v = thin * 0.75 + noise(x, y, 14, 3) * 0.35;
    let faint = picture.dark.map(|c| c * 0.08);
    if v < 0.62 {
        mix(faint, picture.dark, (v - 0.28) / 0.34)
    } else {
        mix(picture.dark, picture.bright, (v - 0.62) / 0.26)
    }
}

fn spot(picture: &Picture, x: usize, y: usize) -> Vec3 {
    let off = |v: usize| v.min(SIDE - v) as f32 * 2.0 / SIDE as f32;
    let left = (1.0 - off(x).hypot(off(y))).max(0.0);
    picture.bright.map(|c| c * left.powf(1.8))
}

pub fn paint(picture: &Picture) -> Image {
    let draw = if picture.falls { fall } else { spot };
    let pixels = (0..SIDE * SIDE).map(|i| {
        let [r, g, b] = draw(picture, i % SIDE, i / SIDE).map(|c| (c * 255.0).round() as u8);
        [r, g, b, 255]
    });
    Image {
        width: SIDE,
        height: SIDE,
        pixels: pixels.collect(),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::{SIDE, paint};
    use crate::plan::Picture;

    #[test]
    fn a_spot_is_bright_in_the_corners_and_both_kinds_repeat_without_a_seam() {
        let picture = |falls| {
            paint(&Picture {
                name: "a".to_owned(),
                falls,
                dark: [0.2, 0.5, 0.7],
                bright: [0.8, 0.9, 1.0],
            })
        };
        let spot = picture(false);
        assert_eq!(spot.at(0, 0), [204, 230, 255, 255]);
        assert_eq!(spot.at(SIDE / 2, SIDE / 2), [0, 0, 0, 255]);
        let fall = picture(true);
        let step = |a: usize, b: usize| {
            let rows = (0..SIDE).map(|x| fall.at(x, a)[1].abs_diff(fall.at(x, b)[1]));
            rows.max().unwrap()
        };
        let inside = (1..SIDE).map(|y| step(y - 1, y)).max().unwrap();
        assert!(step(SIDE - 1, 0) <= inside);
        let shades = |low: u8, high: u8| fall.pixels.iter().any(|p| (low..=high).contains(&p[1]));
        assert!(shades(0, 30) && shades(200, 230));
    }
}
