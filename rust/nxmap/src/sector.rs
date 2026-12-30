use crate::brush::{Brush, P};
use crate::shape::{Shape, limits, overlap};

pub type Cell = (P, P);

const NEIGHBOURS: usize = 16;

const THIN: f64 = 1.0;

fn thick(cell: &Cell) -> bool {
    (0..3).all(|a| cell.1[a] - cell.0[a] >= THIN)
}

fn minus(cell: Cell, taken: &Cell) -> Vec<Cell> {
    if (0..3).any(|a| cell.0[a] >= taken.1[a] || cell.1[a] <= taken.0[a]) {
        return vec![cell];
    }
    let mut left = cell;
    let mut out = Vec::new();
    for axis in [1, 0, 2] {
        if left.0[axis] < taken.0[axis] {
            let mut part = left;
            part.1[axis] = taken.0[axis];
            left.0[axis] = taken.0[axis];
            out.push(part);
        }
        if left.1[axis] > taken.1[axis] {
            let mut part = left;
            part.0[axis] = taken.1[axis];
            left.1[axis] = taken.1[axis];
            out.push(part);
        }
    }
    out
}

fn touching(a: &Cell, b: &Cell) -> bool {
    (0..3).all(|i| a.0[i] <= b.1[i] && a.1[i] >= b.0[i])
}

fn whole(shape: &Shape) -> Cell {
    shape.airs.iter().fold(
        ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]),
        |(low, high), air| {
            let (min, max) = limits(&air.parts);
            (
                [0, 1, 2].map(|a| low[a].min(min[a] - 16.0)),
                [0, 1, 2].map(|a| high[a].max(max[a] + 16.0)),
            )
        },
    )
}

pub fn sectors(shape: &Shape, split: bool) -> Vec<Cell> {
    bounded(shape, split, nxparse::content::OLD_VIS_MAX)
}

pub fn bounded(shape: &Shape, split: bool, limit: usize) -> Vec<Cell> {
    let mut out: Vec<Cell> = Vec::new();
    let mut wanted: Vec<Cell> = Vec::new();
    for air in shape.airs.iter().filter(|_| split) {
        if air.long {
            wanted.extend(air.parts.iter().map(|p| (p.min, p.max)));
        } else {
            wanted.push(limits(&air.parts));
        }
    }
    for cell in wanted {
        let mut parts = vec![(cell.0.map(near), cell.1.map(near))];
        for taken in &out {
            parts = parts.into_iter().flat_map(|c| minus(c, taken)).collect();
        }
        let filled = |c: &Cell| {
            thick(c)
                && Brush::cuboid(c.0, c.1).is_some_and(|cell| {
                    let mut parts = shape.airs.iter().flat_map(|a| &a.parts);
                    parts.any(|b| overlap(b, &cell))
                })
        };
        out.extend(parts.into_iter().filter(filled));
    }
    let mut i = 0;
    while i < out.len() && out.len() < limit {
        let here = out[i];
        let count = out.iter().filter(|c| touching(&here, c)).count() - 1;
        let axis = (0..3)
            .max_by(|&a, &b| (here.1[a] - here.0[a]).total_cmp(&(here.1[b] - here.0[b])))
            .unwrap_or(0);
        if count <= NEIGHBOURS || here.1[axis] - here.0[axis] < 128.0 {
            i += 1;
            continue;
        }
        let middle = f64::midpoint(here.0[axis], here.1[axis]).round();
        out[i].1[axis] = middle;
        let mut far = here;
        far.0[axis] = middle;
        out.push(far);
        i = 0;
    }
    if out.len() < 2 || out.len() >= limit {
        return vec![whole(shape)];
    }
    out
}

fn near(v: f64) -> f64 {
    (v * 4.0).round() / 4.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_left_of_a_box_is_apart_from_the_rest() {
        let taken = ([0.0, 0.0, 0.0], [64.0, 64.0, 64.0]);
        let parts = minus(([-64.0, 0.0, -64.0], [128.0, 128.0, 32.0]), &taken);
        let volume = |c: &Cell| (0..3).map(|a| c.1[a] - c.0[a]).product::<f64>();
        let sum: f64 = parts.iter().map(volume).sum();
        assert_eq!(sum, 192.0 * 128.0 * 96.0 - 64.0 * 64.0 * 32.0);
        for (i, a) in parts.iter().enumerate() {
            for b in parts.iter().skip(i + 1).chain([&taken]) {
                assert!((0..3).any(|k| a.0[k] >= b.1[k] || a.1[k] <= b.0[k]));
            }
        }
    }
}
