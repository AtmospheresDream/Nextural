use crate::image::{base64, png};
use crate::workspace::read_plain;
use nxmap::{Image, stock_files};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;

pub const PAGE: usize = 48;
const COLUMNS: usize = 8;
const SIDE: usize = 128;
const STRIP: usize = 14;
const LETTER: usize = 6;
const PICTURE_MAX: u64 = 128 << 20;
const GLYPHS: [(char, [u8; 7]); 38] = [
    ('0', [14, 17, 19, 21, 25, 17, 14]),
    ('1', [4, 12, 4, 4, 4, 4, 14]),
    ('2', [14, 17, 1, 2, 4, 8, 31]),
    ('3', [31, 2, 4, 2, 1, 17, 14]),
    ('4', [2, 6, 10, 18, 31, 2, 2]),
    ('5', [31, 16, 30, 1, 1, 17, 14]),
    ('6', [6, 8, 16, 30, 17, 17, 14]),
    ('7', [31, 1, 2, 4, 8, 8, 8]),
    ('8', [14, 17, 17, 14, 17, 17, 14]),
    ('9', [14, 17, 17, 15, 1, 2, 12]),
    ('a', [14, 17, 17, 31, 17, 17, 17]),
    ('b', [30, 17, 17, 30, 17, 17, 30]),
    ('c', [14, 17, 16, 16, 16, 17, 14]),
    ('d', [28, 18, 17, 17, 17, 18, 28]),
    ('e', [31, 16, 16, 30, 16, 16, 31]),
    ('f', [31, 16, 16, 30, 16, 16, 16]),
    ('g', [14, 17, 16, 23, 17, 17, 15]),
    ('h', [17, 17, 17, 31, 17, 17, 17]),
    ('i', [14, 4, 4, 4, 4, 4, 14]),
    ('j', [7, 2, 2, 2, 2, 18, 12]),
    ('k', [17, 18, 20, 24, 20, 18, 17]),
    ('l', [16, 16, 16, 16, 16, 16, 31]),
    ('m', [17, 27, 21, 21, 17, 17, 17]),
    ('n', [17, 17, 25, 21, 19, 17, 17]),
    ('o', [14, 17, 17, 17, 17, 17, 14]),
    ('p', [30, 17, 17, 30, 16, 16, 16]),
    ('q', [14, 17, 17, 17, 21, 18, 13]),
    ('r', [30, 17, 17, 30, 20, 18, 17]),
    ('s', [15, 16, 16, 14, 1, 1, 30]),
    ('t', [31, 4, 4, 4, 4, 4, 4]),
    ('u', [17, 17, 17, 17, 17, 17, 14]),
    ('v', [17, 17, 17, 17, 17, 10, 4]),
    ('w', [17, 17, 17, 21, 21, 21, 10]),
    ('x', [17, 17, 10, 4, 10, 17, 17]),
    ('y', [17, 17, 17, 10, 4, 4, 4]),
    ('z', [31, 1, 2, 4, 8, 16, 31]),
    ('_', [0, 0, 0, 0, 0, 0, 31]),
    ('-', [0, 0, 0, 31, 0, 0, 0]),
];

struct Sheet {
    width: usize,
    rgb: Vec<u8>,
}

impl Sheet {
    fn dot(&mut self, x: usize, y: usize, color: [u8; 3]) {
        let at = (y * self.width + x) * 3;
        if x < self.width
            && let Some(to) = self.rgb.get_mut(at..at + 3)
        {
            to.copy_from_slice(&color);
        }
    }

    fn word(&mut self, text: &str, x: usize, y: usize) {
        for (n, letter) in text.chars().take(SIDE / LETTER).enumerate() {
            let known = GLYPHS.iter().find(|g| g.0 == letter.to_ascii_lowercase());
            for (row, bits) in known.map_or([0; 7], |g| g.1).into_iter().enumerate() {
                for column in (0..5).filter(|c| bits >> (4 - c) & 1 == 1) {
                    self.dot(x + 2 + n * LETTER + column, y + 3 + row, [255; 3]);
                }
            }
        }
    }

    fn picture(&mut self, image: &Image, x: usize, y: usize) {
        let longest = image.width.max(image.height).max(1);
        let (w, h) = (
            (image.width * SIDE / longest).max(1),
            (image.height * SIDE / longest).max(1),
        );
        for ty in 0..h {
            for tx in 0..w {
                let span = |t: usize, of: usize, from: usize| {
                    let first = t * from / of;
                    first..((t + 1) * from / of).max(first + 1)
                };
                let (mut sum, mut count) = ([0u32; 3], 0u32);
                for sy in span(ty, h, image.height) {
                    for sx in span(tx, w, image.width) {
                        let [r, g, b, _] = image.at(sx, sy);
                        for (to, from) in sum.iter_mut().zip([r, g, b]) {
                            *to += u32::from(from);
                        }
                        count += 1;
                    }
                }
                self.dot(x + tx, y + ty, sum.map(|v| (v / count.max(1)) as u8));
            }
        }
    }
}

pub fn sheet(job: &Value) -> Result<Value, String> {
    let words = |key: &str| -> Vec<&str> {
        let list = job.get(key).and_then(Value::as_array);
        list.into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect()
    };
    let wanted = words("names");
    let mut found: BTreeMap<String, Image> = BTreeMap::new();
    let game = job.get("game").and_then(Value::as_str).unwrap_or_default();
    stock_files(Path::new(game), |path, data| {
        let mut parts = path.rsplit('/');
        let name = match (parts.next(), parts.next(), parts.next()) {
            (Some("sky_ft.png"), Some(name), Some("sky")) => name,
            (Some(file), Some("mapskin"), _) => file.strip_suffix(".png").unwrap_or_default(),
            _ => return,
        };
        if wanted.iter().any(|w| w.eq_ignore_ascii_case(name))
            && let Some(image) = data().ok().and_then(|d| Image::decode(&d))
        {
            found.insert(name.to_owned(), image);
        }
    })?;
    for path in words("files") {
        let path = Path::new(path);
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        if let Some(image) = read_plain(path, PICTURE_MAX).and_then(|d| Image::decode(&d)) {
            found.insert(name.to_ascii_lowercase(), image);
        }
    }
    let shown: Vec<(&str, &Image)> = wanted
        .iter()
        .filter_map(|w| Some((*w, found.get(&w.to_ascii_lowercase())?)))
        .collect();
    let columns = shown.len().clamp(1, COLUMNS);
    let (width, height) = (
        columns * SIDE,
        shown.len().div_ceil(columns).max(1) * (SIDE + STRIP),
    );
    let mut sheet = Sheet {
        width,
        rgb: vec![24; width * height * 3],
    };
    for (i, (name, image)) in shown.iter().enumerate() {
        let (x, y) = (i % columns * SIDE, i / columns * (SIDE + STRIP));
        sheet.word(name, x, y);
        sheet.picture(image, x, y + STRIP);
    }
    let rows: Vec<Value> = shown
        .iter()
        .map(|(name, image)| {
            json!({
                "texture": name,
                "size": [image.width, image.height],
                "brightness": (f64::from(image.shade()) * 100.0).round() / 100.0,
            })
        })
        .collect();
    let picture = (!shown.is_empty()).then(|| base64(&png(width, height, &sheet.rgb)));
    Ok(json!({"textures": rows, "picture": picture}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_keeps_its_shape_and_place_on_the_sheet() {
        let mut sheet = Sheet {
            width: SIDE * 2,
            rgb: vec![0; SIDE * 2 * (SIDE + STRIP) * 3],
        };
        let image = Image {
            width: 4,
            height: 2,
            pixels: vec![[200, 100, 50, 255]; 8],
        };
        sheet.picture(&image, SIDE, STRIP);
        sheet.word("a", 0, 0);
        let at = |x: usize, y: usize| sheet.rgb.get((y * SIDE * 2 + x) * 3).copied();
        assert_eq!(at(SIDE, STRIP), Some(200));
        assert_eq!(at(SIDE * 2 - 1, STRIP + SIDE / 2 - 1), Some(200));
        assert_eq!(at(SIDE * 2 - 1, STRIP + SIDE / 2), Some(0));
        assert_eq!(at(SIDE - 1, STRIP), Some(0));
        assert_eq!((at(2, 3), at(3, 3)), (Some(0), Some(255)));
    }
}
