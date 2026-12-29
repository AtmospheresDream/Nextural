use crate::look::Theme;
use ab_glyph::{
    Font, FontRef, GlyphId, Outline, OutlineCurve, OutlinedGlyph, PxScaleFactor, Rect,
    VariableFont, point,
};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Face {
    #[default]
    Plain,
    Bold,
    Code,
    Name(Theme),
}

pub struct Letter {
    pub at: [i32; 2],
    pub size: [usize; 2],
    pub dots: Vec<[u8; 4]>,
    pub step: f32,
}

struct Book {
    font: FontRef<'static>,
    unit: f32,
    flat: [f32; 5],
}

pub struct Letters {
    books: [Book; 8],
}

const PLAIN: usize = 0;
const BOLD: usize = 1;
const CODE: usize = 2;
const ABOVE: usize = 3;
const ABOVE_BOLD: usize = 4;
const ABOVE_NAME: usize = 5;
const INSIDE: usize = 6;
const INSIDE_BOLD: usize = 7;

impl Book {
    fn new(data: &'static [u8]) -> Option<Book> {
        Book::from(FontRef::try_from_slice(data).ok()?)
    }

    fn weighing(data: &'static [u8], weight: f32) -> Option<Book> {
        let mut font = FontRef::try_from_slice(data).ok()?;
        font.set_variation(b"wght", weight)
            .then(|| Book::from(font))?
    }

    fn from(font: FontRef<'static>) -> Option<Book> {
        let unit = font.units_per_em()?;
        let edge = |c: char, top: bool| {
            let bounds = font.outline(font.glyph_id(c)).map(|o| o.bounds);
            bounds.map(|b| if top { b.min.y } else { b.max.y })
        };
        let flat = [
            edge('p', false)?,
            0.0,
            edge('x', true)?,
            edge('H', true)?,
            edge('d', true)?,
        ];
        Some(Book { font, unit, flat })
    }

    fn fitted(&self, px: f32) -> ([f32; 5], f32) {
        let plain = px / self.unit;
        let small = self.flat[2] * plain;
        let small = if px <= 14.0 {
            (small - 0.05).ceil()
        } else {
            small.round()
        };
        let tall = small / self.flat[2];
        (self.flat.map(|y| (y * tall).round()), tall)
    }

    fn knots(&self, outline: &Outline, px: f32) -> Vec<[f32; 2]> {
        let (zones, tall) = self.fitted(px);
        let over = self.unit * 0.02;
        let thin = self.unit * 0.13;
        let mut flat: Vec<f32> = vec![];
        for curve in &outline.curves {
            match curve {
                OutlineCurve::Line(a, b) => {
                    if a.y == b.y && (a.x - b.x).abs() > self.unit * 0.06 {
                        flat.push(a.y);
                    }
                }
                OutlineCurve::Quad(a, c, b) => {
                    if a.y == c.y {
                        flat.push(a.y);
                    }
                    if b.y == c.y {
                        flat.push(b.y);
                    }
                }
                OutlineCurve::Cubic(a, c, d, b) => {
                    if a.y == c.y {
                        flat.push(a.y);
                    }
                    if b.y == d.y {
                        flat.push(b.y);
                    }
                }
            }
        }
        flat.extend([outline.bounds.min.y, outline.bounds.max.y]);
        flat.sort_by(f32::total_cmp);
        flat.dedup_by(|a, b| (*a - *b).abs() < self.unit * 0.012);
        let zone = |y: f32| {
            let near = |i: &usize| (y - self.flat[*i]).abs() <= over;
            (0..5).find(near).map(|i| zones[i])
        };
        let mut out: Vec<[f32; 2]> = vec![];
        let mut i = 0;
        while i < flat.len() {
            let here = flat[i];
            let next = flat.get(i + 1).copied().filter(|n| n - here <= thin);
            let wide = next.map_or(0.0, |n| ((n - here) * tall).round().max(1.0));
            match (zone(here), next, next.and_then(zone)) {
                (Some(to), Some(next), None) => {
                    out.extend([[here, to], [next, to + wide]]);
                    i += 2;
                }
                (None, Some(next), Some(to)) => {
                    out.extend([[here, to - wide], [next, to]]);
                    i += 2;
                }
                (None, Some(next), None) => {
                    let to = ((here + next) / 2.0 * tall - wide / 2.0).round();
                    out.extend([[here, to], [next, to + wide]]);
                    i += 2;
                }
                (Some(to), _, _) => {
                    out.push([here, to]);
                    i += 1;
                }
                (None, None, _) => {
                    out.push([here, (here * tall).round()]);
                    i += 1;
                }
            }
        }
        for i in 1..out.len() {
            out[i][1] = out[i][1].max(out[i - 1][1]);
        }
        out
    }
}

fn bend(knots: &[[f32; 2]], y: f32) -> f32 {
    let after = knots.iter().position(|k| k[0] >= y);
    match after {
        Some(0) => knots[0][1],
        Some(i) => {
            let ([a, p], [b, q]) = (knots[i - 1], knots[i]);
            p + (q - p) * (y - a) / (b - a)
        }
        None => knots.last().map_or(y, |k| k[1]),
    }
}

impl Letters {
    pub fn new() -> Option<Letters> {
        Some(Letters {
            books: [
                Book::new(include_bytes!("../../fonts/Arimo-Regular.ttf"))?,
                Book::new(include_bytes!("../../fonts/Arimo-Bold.ttf"))?,
                Book::new(include_bytes!("../../fonts/DejaVuSansMono.ttf"))?,
                Book::weighing(include_bytes!("../../fonts/Overpass.ttf"), 460.0)?,
                Book::weighing(include_bytes!("../../fonts/Overpass.ttf"), 760.0)?,
                Book::new(include_bytes!("../../fonts/LondrinaSolid-Black.ttf"))?,
                Book::new(include_bytes!("../../fonts/B612-Regular.ttf"))?,
                Book::new(include_bytes!("../../fonts/B612-Bold.ttf"))?,
            ],
        })
    }

    fn book(&self, theme: Theme, face: Face, c: char) -> &Book {
        let (own, plain) = match (face, theme) {
            (Face::Code, _) => (CODE, CODE),
            (Face::Plain, Theme::Classic) => (PLAIN, PLAIN),
            (Face::Plain, Theme::Above) => (ABOVE, PLAIN),
            (Face::Plain, Theme::Inside) => (INSIDE, PLAIN),
            (Face::Bold, Theme::Above) => (ABOVE_BOLD, BOLD),
            (Face::Bold, Theme::Inside) | (Face::Name(Theme::Inside), _) => (INSIDE_BOLD, BOLD),
            (Face::Name(Theme::Above), _) => (ABOVE_NAME, BOLD),
            (Face::Bold | Face::Name(Theme::Classic), _) => (BOLD, BOLD),
        };
        let own = &self.books[own];
        if own.font.glyph_id(c).0 == 0 {
            &self.books[plain]
        } else {
            own
        }
    }

    pub fn step(&self, theme: Theme, face: Face, px: f32, c: char) -> f32 {
        let book = self.book(theme, face, c);
        let id = book.font.glyph_id(c);
        let step = book.font.h_advance_unscaled(id) * px / book.unit;
        if face == Face::Code {
            step.round()
        } else {
            step
        }
    }

    pub fn draw(
        &self,
        theme: Theme,
        face: Face,
        px: f32,
        c: char,
        fringe: bool,
        shift: f32,
    ) -> Letter {
        let book = self.book(theme, face, c);
        let id = book.font.glyph_id(c);
        let step = self.step(theme, face, px, c);
        let empty = Letter {
            at: [0; 2],
            size: [0; 2],
            dots: vec![],
            step,
        };
        let Some(mut outline) = book.font.outline(id) else {
            return empty;
        };
        book.shift(&mut outline, shift * book.unit / px);
        let grain = if fringe { 3 } else { 1 };
        let (rect, sheet) = book.fill(id, outline, px, grain as f32);
        let [left, top] = [rect[0], rect[1]];
        let [wide, high] = [rect[2] as usize, rect[3] as usize];
        if wide == 0 || high == 0 {
            return empty;
        }
        if !fringe {
            let dots = sheet.iter().map(|v| shade([*v; 3])).collect();
            return Letter {
                at: [left, top],
                size: [wide, high],
                dots,
                step,
            };
        }
        let first = (left - 2).div_euclid(3);
        let last = (left + wide as i32 + 2).div_euclid(3);
        let across = (last - first + 1) as usize;
        let taps = [8.0, 77.0, 86.0, 77.0, 8.0];
        let mut dots = Vec::with_capacity(across * high);
        for row in sheet.chunks(wide) {
            for x in 0..across as i32 {
                let sum = |sub: i32| {
                    let at = (first + x) * 3 + sub - left;
                    let mut sum = 0.0;
                    for (i, tap) in taps.iter().enumerate() {
                        let part = usize::try_from(at + i as i32 - 2).ok();
                        sum += part.and_then(|p| row.get(p)).unwrap_or(&0.0) * tap / 256.0;
                    }
                    sum
                };
                dots.push(shade([sum(0), sum(1), sum(2)]));
            }
        }
        Letter {
            at: [first, top],
            size: [across, high],
            dots,
            step,
        }
    }
}

fn shade(cover: [f32; 3]) -> [u8; 4] {
    let [r, g, b] = cover.map(|v| (v.clamp(0.0, 1.0).powf(0.82) * 255.0).round() as u8);
    [r, g, b, r.max(g).max(b)]
}

impl Book {
    fn shift(&self, outline: &mut Outline, by: f32) {
        for curve in &mut outline.curves {
            match curve {
                OutlineCurve::Line(a, b) => [a, b].into_iter().for_each(|p| p.x += by),
                OutlineCurve::Quad(a, b, c) => [a, b, c].into_iter().for_each(|p| p.x += by),
                OutlineCurve::Cubic(a, b, c, d) => {
                    [a, b, c, d].into_iter().for_each(|p| p.x += by);
                }
            }
        }
        outline.bounds.min.x += by;
        outline.bounds.max.x += by;
    }

    fn fill(&self, id: GlyphId, mut outline: Outline, px: f32, grain: f32) -> ([i32; 4], Vec<f32>) {
        if px <= 40.0 {
            let knots = self.knots(&outline, px);
            for curve in &mut outline.curves {
                match curve {
                    OutlineCurve::Line(a, b) => {
                        for p in [a, b] {
                            p.y = bend(&knots, p.y);
                        }
                    }
                    OutlineCurve::Quad(a, b, c) => {
                        for p in [a, b, c] {
                            p.y = bend(&knots, p.y);
                        }
                    }
                    OutlineCurve::Cubic(a, b, c, d) => {
                        for p in [a, b, c, d] {
                            p.y = bend(&knots, p.y);
                        }
                    }
                }
            }
            let Rect { min, max } = outline.bounds;
            outline.bounds = Rect {
                min: point(min.x, bend(&knots, min.y)),
                max: point(max.x, bend(&knots, max.y)),
            };
        }
        let across = px / self.unit;
        let factor = PxScaleFactor {
            horizontal: across * grain,
            vertical: if px <= 40.0 { 1.0 } else { across },
        };
        let shape = OutlinedGlyph::new(id.with_scale(px), outline, factor);
        let rect = shape.px_bounds();
        let (wide, high) = (rect.width() as usize, rect.height() as usize);
        let mut sheet = vec![0.0; wide * high];
        shape.draw(|x, y, v| {
            if let Some(dot) = sheet.get_mut(y as usize * wide + x as usize) {
                *dot = v;
            }
        });
        (
            [
                rect.min.x as i32,
                rect.min.y as i32,
                wide as i32,
                high as i32,
            ],
            sheet,
        )
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn small_letters_stand_on_whole_dots() {
        let letters = Letters::new().unwrap();
        for (c, high) in [('x', 7), ('H', 9), ('o', 7), ('z', 7)] {
            let letter = letters.draw(Theme::Classic, Face::Plain, 12.0, c, false, 0.0);
            assert_eq!(
                (letter.at[1], letter.size[1]),
                (-high, high as usize),
                "{c}"
            );
        }
        let bar = letters.draw(Theme::Classic, Face::Plain, 12.0, 'z', false, 0.0);
        let row = |y: usize| bar.dots[y * bar.size[0] + 3][3];
        assert!(row(0) > 240 && row(6) > 240, "{} {}", row(0), row(6));
        assert!(
            letters
                .draw(Theme::Classic, Face::Code, 12.0, ' ', true, 0.0)
                .dots
                .is_empty()
        );
    }

    #[test]
    fn code_letters_are_all_as_wide_as_each_other() {
        let letters = Letters::new().unwrap();
        for px in [12.0, 15.0, 18.0, 24.0] {
            let wide = letters.step(Theme::Classic, Face::Code, px, 'i');
            assert!(
                "mW0.Ж"
                    .chars()
                    .all(|c| letters.step(Theme::Classic, Face::Code, px, c) == wide)
            );
        }
    }

    #[test]
    fn each_look_has_its_own_letters_and_borrows_what_it_lacks() {
        let letters = Letters::new().unwrap();
        let wide = |theme, face, c| letters.step(theme, face, 40.0, c);
        let plain = Theme::ALL.map(|t| wide(t, Face::Plain, 'm'));
        assert!(plain[0] != plain[1] && plain[1] != plain[2] && plain[0] != plain[2]);
        for theme in [Theme::Above, Theme::Inside] {
            let ink = |face| -> u32 {
                let letter = letters.draw(theme, face, 40.0, 'm', false, 0.0);
                letter.dots.iter().map(|d| u32::from(d[3])).sum()
            };
            assert!(ink(Face::Plain) < ink(Face::Bold), "{theme:?}");
            for c in ['ß', 'Ж', 'é'] {
                let letter = letters.draw(theme, Face::Plain, 14.0, c, false, 0.0);
                assert!(!letter.dots.is_empty(), "{theme:?} {c}");
            }
        }
        let borrowed = wide(Theme::Above, Face::Name(Theme::Above), 'Ж');
        assert_eq!(borrowed, wide(Theme::Classic, Face::Bold, 'Ж'));
    }
}
