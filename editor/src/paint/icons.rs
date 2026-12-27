use super::raster::{Grain, cover, path, stroke};
use crate::look::{Look, Tint, rgb};
use std::collections::HashMap;

struct Part {
    class: &'static str,
    crisp: bool,
    odd: bool,
    dash: Option<[f32; 2]>,
    wide: f32,
    shift: [f32; 2],
    fill: Option<Tint>,
    line: Option<&'static str>,
    path: &'static str,
}

pub struct Icon {
    pub size: f32,
    parts: Vec<Part>,
}

fn pair(words: &str) -> Option<[f32; 2]> {
    let (a, b) = words.split_once(',')?;
    Some([a.parse().ok()?, b.parse().ok()?])
}

fn hex(words: &str) -> Option<Tint> {
    let digits = words.strip_prefix('#')?;
    let value = u32::from_str_radix(digits, 16).ok()?;
    Some(match digits.len() {
        3 => rgb((value >> 8) * 0x110000 + (value >> 4 & 15) * 0x1100 + (value & 15) * 0x11),
        _ => rgb(value),
    })
}

fn part(row: &'static str) -> Option<Part> {
    let (head, path) = row.split_once(" : ")?;
    let mut words = head.split(' ');
    let mut part = Part {
        class: words.next()?,
        crisp: false,
        odd: false,
        dash: None,
        wide: 1.0,
        shift: [0.0; 2],
        fill: None,
        line: None,
        path,
    };
    for word in words {
        match word.split_once('=') {
            None if word == "crisp" => part.crisp = true,
            None if word == "odd" => part.odd = true,
            Some(("dash", v)) => part.dash = Some(pair(v)?),
            Some(("wide", v)) => part.wide = v.parse().ok()?,
            Some(("move", v)) => part.shift = pair(v)?,
            Some(("fill", v)) => part.fill = hex(v),
            Some(("line", v)) => part.line = Some(v),
            _ => return None,
        }
    }
    Some(part)
}

pub fn all() -> HashMap<&'static str, Icon> {
    let mut out = HashMap::new();
    let mut name = "";
    for row in include_str!("icons.txt").lines() {
        if let Some(head) = row.strip_prefix("= ") {
            let (word, size) = head.split_once(' ').unwrap_or((head, "16"));
            name = word;
            let size = size.parse().unwrap_or(16.0);
            out.insert(
                name,
                Icon {
                    size,
                    parts: vec![],
                },
            );
        } else if let (Some(icon), Some(part)) = (out.get_mut(name), part(row)) {
            icon.parts.push(part);
        }
    }
    out
}

impl Icon {
    pub fn draw(&self, look: &Look, scale: f32) -> (usize, Vec<[u8; 4]>) {
        let size = (self.size * scale).round().max(1.0) as usize;
        let scale = size as f32 / self.size;
        let mut out = vec![[0.0f32; 4]; size * size];
        for part in &self.parts {
            let Some(mut shape) = path(part.path) else {
                continue;
            };
            for dot in shape.lines.iter_mut().flatten() {
                *dot = [0, 1].map(|i| (dot[i] + part.shift[i]) * scale);
            }
            let grain = Grain {
                size,
                odd: part.odd,
                crisp: part.crisp,
            };
            let (fill, line) = look.icon(part.class);
            let line = match part.line {
                Some("ik") => Some(look.edge),
                Some(word) => hex(word),
                None => line,
            };
            if let Some(tint) = part.fill.or(fill) {
                lay(&mut out, &cover(&shape.lines, &grain), tint);
            }
            if let Some(tint) = line {
                let dash = part.dash.map(|d| d.map(|v| v * scale));
                let grain = Grain {
                    odd: false,
                    ..grain
                };
                let ring = stroke(&shape, part.wide * scale, dash);
                lay(&mut out, &cover(&ring, &grain), tint);
            }
        }
        (
            size,
            out.iter()
                .map(|p| p.map(|v| (v * 255.0).round() as u8))
                .collect(),
        )
    }
}

fn lay(out: &mut [[f32; 4]], cover: &[f32], tint: Tint) {
    for (dot, part) in out.iter_mut().zip(cover) {
        let part = part.min(1.0);
        for i in 0..4 {
            dot[i] = dot[i] * (1.0 - part) + f32::from(tint[i]) / 255.0 * part;
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::look::{DARK, LIGHT};

    #[test]
    fn every_row_is_read_and_every_icon_shows_something() {
        let rows = include_str!("icons.txt")
            .lines()
            .filter(|r| !r.starts_with("= "));
        for row in rows {
            let part = part(row).unwrap_or_else(|| unreachable!("{row}"));
            assert!(path(part.path).is_some(), "{row}");
            let known = part.class == "raw" || LIGHT.icon(part.class) != (None, None);
            assert!(known, "{row}");
        }
        for (name, icon) in all() {
            for look in [LIGHT, DARK] {
                let (size, dots) = icon.draw(&look, 1.5);
                assert_eq!(dots.len(), size * size);
                assert!(dots.iter().any(|d| d[3] > 200), "{name}");
            }
        }
    }
}
