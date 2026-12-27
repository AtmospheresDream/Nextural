use std::f32::consts::{PI, TAU};

pub type Dot = [f32; 2];
pub type Line = Vec<Dot>;

pub struct Outline {
    pub lines: Vec<Line>,
    pub closed: Vec<bool>,
}

pub fn path(words: &str) -> Option<Outline> {
    let mut out = Outline {
        lines: vec![],
        closed: vec![],
    };
    let mut rest = words.trim_start();
    let mut pen = [0.0f32; 2];
    let mut verb = 'M';
    while let Some(first) = rest.chars().next() {
        if first.is_ascii_alphabetic() {
            verb = first;
            rest = rest[1..].trim_start_matches([' ', ',']);
        }
        let mut take = |count: usize| -> Option<Vec<f32>> {
            let mut all = Vec::with_capacity(count);
            for i in 0..count {
                let flag = count == 7 && (i == 3 || i == 4);
                let end = if flag { 1 } else { number(rest) };
                all.push(rest.get(..end)?.parse().ok()?);
                rest = rest[end..].trim_start_matches([' ', ',']);
            }
            Some(all)
        };
        let base = if verb.is_ascii_lowercase() {
            pen
        } else {
            [0.0; 2]
        };
        match verb.to_ascii_uppercase() {
            'M' => {
                let v = take(2)?;
                pen = [base[0] + v[0], base[1] + v[1]];
                out.lines.push(vec![pen]);
                out.closed.push(false);
                verb = if verb == 'm' { 'l' } else { 'L' };
                continue;
            }
            'L' => {
                let v = take(2)?;
                pen = [base[0] + v[0], base[1] + v[1]];
            }
            'H' => pen[0] = base[0] + take(1)?[0],
            'V' => pen[1] = base[1] + take(1)?[0],
            'A' => {
                let v = take(7)?;
                let to = [base[0] + v[5], base[1] + v[6]];
                arc(
                    out.lines.last_mut()?,
                    pen,
                    to,
                    v[0],
                    v[3] != 0.0,
                    v[4] != 0.0,
                );
                pen = to;
                continue;
            }
            'Z' => {
                *out.closed.last_mut()? = true;
                pen = *out.lines.last()?.first()?;
                rest = rest.trim_start();
                continue;
            }
            _ => return None,
        }
        out.lines.last_mut()?.push(pen);
    }
    Some(out)
}

fn number(s: &str) -> usize {
    let mut dot = false;
    for (i, c) in s.char_indices() {
        let fits = c.is_ascii_digit() || i == 0 && c == '-' || c == '.' && !dot;
        if !fits {
            return i;
        }
        dot |= c == '.';
    }
    s.len()
}

fn arc(line: &mut Line, from: Dot, to: Dot, radius: f32, large: bool, sweep: bool) {
    let half = [(from[0] - to[0]) / 2.0, (from[1] - to[1]) / 2.0];
    let far = half[0].hypot(half[1]);
    let radius = radius.max(far);
    let off = (radius * radius - far * far).max(0.0).sqrt() / far.max(1e-6);
    let side = if large == sweep { -off } else { off };
    let centre = [
        (from[0] + to[0]) / 2.0 + side * half[1],
        (from[1] + to[1]) / 2.0 - side * half[0],
    ];
    let angle = |p: Dot| (p[1] - centre[1]).atan2(p[0] - centre[0]);
    let start = angle(from);
    let mut turn = angle(to) - start;
    if sweep && turn <= 0.0 {
        turn += TAU;
    } else if !sweep && turn >= 0.0 {
        turn -= TAU;
    }
    let steps = (turn.abs() * 8.0).ceil().max(2.0) as usize;
    for i in 1..=steps {
        let a = start + turn * i as f32 / steps as f32;
        line.push([centre[0] + radius * a.cos(), centre[1] + radius * a.sin()]);
    }
}

pub fn stroke(outline: &Outline, wide: f32, dash: Option<[f32; 2]>) -> Vec<Line> {
    let mut out = vec![];
    let half = wide / 2.0;
    let mut bar = |a: Dot, b: Dot| {
        let long = (b[0] - a[0]).hypot(b[1] - a[1]);
        if long > 0.0 {
            let n = [(a[1] - b[1]) / long * half, (b[0] - a[0]) / long * half];
            out.push(vec![
                [a[0] - n[0], a[1] - n[1]],
                [b[0] - n[0], b[1] - n[1]],
                [b[0] + n[0], b[1] + n[1]],
                [a[0] + n[0], a[1] + n[1]],
            ]);
        }
    };
    let mut joints = vec![];
    for (line, closed) in outline.lines.iter().zip(&outline.closed) {
        let count = line.len();
        let parts = if *closed {
            count
        } else {
            count.saturating_sub(1)
        };
        for i in 0..parts {
            let (a, b) = (line[i], line[(i + 1) % count]);
            match dash {
                None => bar(a, b),
                Some([on, off]) => {
                    let long = (b[0] - a[0]).hypot(b[1] - a[1]);
                    let mut at = 0.0;
                    while at < long {
                        let point = |t: f32| {
                            let t = (t / long).min(1.0);
                            [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
                        };
                        bar(point(at), point(at + on));
                        at += on + off;
                    }
                }
            }
            if dash.is_none() && (*closed || i > 0) {
                joints.push(a);
            }
        }
    }
    for [x, y] in joints {
        out.push(
            (0..12)
                .map(|i| (i as f32 * PI / 6.0).sin_cos())
                .map(|(s, c)| [x + c * half, y + s * half])
                .collect(),
        );
    }
    out
}

pub struct Grain {
    pub size: usize,
    pub odd: bool,
    pub crisp: bool,
}

pub fn cover(lines: &[Line], grain: &Grain) -> Vec<f32> {
    let size = grain.size;
    let rows = if grain.crisp { 1 } else { 8 };
    let mut out = vec![0.0f32; size * size];
    let mut hits: Vec<(f32, i32)> = vec![];
    for row in 0..size * rows {
        let y = (row as f32 + 0.5) / rows as f32;
        hits.clear();
        for line in lines {
            for (i, a) in line.iter().enumerate() {
                let b = line[(i + 1) % line.len()];
                if (a[1] <= y) != (b[1] <= y) {
                    let x = a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
                    hits.push((x, if b[1] > a[1] { 1 } else { -1 }));
                }
            }
        }
        hits.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut wind = 0;
        for pair in hits.windows(2) {
            wind += pair[0].1;
            let inside = if grain.odd { wind % 2 != 0 } else { wind != 0 };
            if inside {
                span(
                    &mut out[row / rows * size..][..size],
                    pair[0].0,
                    pair[1].0,
                    grain.crisp,
                    1.0 / rows as f32,
                );
            }
        }
    }
    out
}

fn span(row: &mut [f32], from: f32, to: f32, crisp: bool, part: f32) {
    let (from, to) = (from.max(0.0), to.min(row.len() as f32));
    let mut x = from.floor().max(0.0) as usize;
    while (x as f32) < to && x < row.len() {
        let left = x as f32;
        if crisp {
            if left + 0.5 >= from && left + 0.5 < to {
                row[x] = 1.0;
            }
        } else {
            row[x] += (to.min(left + 1.0) - from.max(left)).max(0.0) * part;
        }
        x += 1;
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const EIGHT: Grain = Grain {
        size: 8,
        odd: false,
        crisp: true,
    };

    #[test]
    fn a_crisp_frame_is_one_dot_wide() {
        let box_ = path("M1.5 1.5h5v5h-5z").unwrap();
        let line = cover(&stroke(&box_, 1.0, None), &EIGHT);
        let dots = |y: usize| (0..8).filter(|x| line[y * 8 + x] > 0.0).count();
        assert_eq!(
            [dots(0), dots(1), dots(3), dots(6), dots(7)],
            [0, 6, 2, 6, 0]
        );
    }

    #[test]
    fn half_a_dot_is_half_covered() {
        let grain = Grain {
            crisp: false,
            ..EIGHT
        };
        let area = cover(&path("M1 1h2.5v2h-2.5z").unwrap().lines, &grain);
        assert!((area.iter().sum::<f32>() - 5.0).abs() < 0.01);
        assert!((area[8 + 3] - 0.5).abs() < 0.01);
    }

    #[test]
    fn a_full_circle_of_two_arcs() {
        let round = path("M1 4a3 3 0 1 1 6 0a3 3 0 1 1-6 0z").unwrap();
        let grain = Grain {
            crisp: false,
            ..EIGHT
        };
        let area: f32 = cover(&round.lines, &grain).iter().sum();
        assert!((area - 9.0 * PI).abs() < 0.6, "{area}");
    }

    #[test]
    fn nonsense_is_no_path() {
        assert!(path("M1 1q3 3").is_none());
        assert!(path("M1").is_none());
        assert!(path("L1 1").is_none());
    }
}
