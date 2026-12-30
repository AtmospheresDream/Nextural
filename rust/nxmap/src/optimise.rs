use crate::Plan;
use crate::check::ZONES_MAX;
use crate::face::{Flat, Look};
use crate::sector::{Cell, sectors};
use crate::shape::{Shape, limits};
use nxparse::content::{OLD_VIS_MAX, VIS_MAX, spaced};
use std::collections::BTreeMap;

fn touches(a: &Cell, b: &Cell) -> bool {
    (0..3).all(|i| a.0[i] <= b.1[i] && b.0[i] <= a.1[i])
}

fn safe(cells: &[Cell]) -> bool {
    cells
        .iter()
        .all(|a| cells.iter().filter(|b| touches(a, b)).take(18).count() <= 17)
}

pub fn boxes(shape: &Shape, split: bool, rows: usize) -> Vec<Cell> {
    let cells = crate::sector::bounded(shape, split, VIS_MAX + 1);
    let cells = divide(
        shape,
        split,
        cells,
        VIS_MAX.min(ZONES_MAX.saturating_sub(rows)),
    );
    if cells.len() > OLD_VIS_MAX
        && !spaced(
            &cells
                .iter()
                .map(|(a, b)| (a.map(|v| v as f32), b.map(|v| v as f32)))
                .collect::<Vec<_>>(),
        )
    {
        return sectors(shape, false);
    }
    cells
}

fn divide(shape: &Shape, split: bool, mut cells: Vec<Cell>, limit: usize) -> Vec<Cell> {
    if !split || cells.len() >= limit || !safe(&cells) {
        return if cells.len() > limit || !safe(&cells) {
            sectors(shape, false)
        } else {
            cells
        };
    }
    if cells.len() == 1 && shape.airs.len() != 1 {
        return cells;
    }
    let original = cells.len();
    let mut i = 0;
    while i < cells.len() && cells.len() < limit {
        let (a, b) = cells[i];
        let axis = if b[0] - a[0] > b[2] - a[2] { 0 } else { 2 };
        if b[axis] - a[axis] <= 2048. {
            i += 1;
            continue;
        }
        let cut = f64::midpoint(a[axis], b[axis]).round();
        cells[i].1[axis] = cut;
        let mut far = (a, b);
        far.0[axis] = cut;
        cells.push(far);
    }
    if cells.len() > original && !safe(&cells) {
        return sectors(shape, split);
    }
    cells
}

pub fn groups(shape: &Shape) -> Vec<usize> {
    let mut groups = BTreeMap::new();
    shape
        .airs
        .iter()
        .enumerate()
        .map(|(id, air)| {
            let (a, b) = limits(&air.parts);
            if (0..3).any(|k| b[k] - a[k] > 1536.) {
                return id;
            }
            let cell = [0, 1, 2].map(|k| (f64::midpoint(a[k], b[k]) / 1536.).round() as i64);
            *groups.entry(cell).or_insert(id)
        })
        .collect()
}

pub fn layout(plan: &Plan, shape: &Shape) -> Vec<Cell> {
    if !plan.compact {
        return sectors(shape, plan.sectors);
    }
    let occupied =
        plan.lights.len() + shape.bodies.len() + plan.actors.len() + plan.triggers.len() + 2;
    if plan.stream {
        boxes(shape, plan.sectors, occupied)
    } else {
        divide(
            shape,
            plan.sectors,
            sectors(shape, plan.sectors),
            OLD_VIS_MAX.min(ZONES_MAX.saturating_sub(occupied)),
        )
    }
}

fn opaque(look: &Look) -> bool {
    matches!(look.spec.as_str(), "none" | "unlit") && look.skin != "sky"
}

pub fn group(look: &Look, groups: Option<&[usize]>) -> usize {
    if let Some(ids) = groups
        && opaque(look)
    {
        return ids[look.owner];
    }
    look.owner
}

pub fn pack(shape: &Shape, looks: &[Look], flats: &mut [Flat]) {
    let ids = groups(shape);
    for part in flats.split_mut(|f| !opaque(&looks[f.look])) {
        part.sort_by_key(|f| {
            let look = &looks[f.look];
            (ids[look.owner], look.skin.as_str(), look.spec.as_str())
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn split_long_rooms_within_the_remaining_allowance() {
        let plan = Plan::from_json(
            &json!({"start":{"at":[0,0,0],"angle":0},"exit":{"kind":"tag","tag":1},
            "rooms":[{"name":"hall","min":[-256,0,-4096],"max":[256,384,4096]}]}),
        );
        let Ok(plan) = plan else {
            assert!(plan.is_ok());
            return;
        };
        let (s, _) = Shape::draft(&plan);
        let boxes_all = boxes(&s, true, 2);
        assert!(boxes_all.len() > 2);
        assert_eq!(boxes(&s, true, ZONES_MAX - 2).len(), 2);
        assert_eq!(boxes(&s, false, 2).len(), 1);
        let volume = |c: &Cell| (0..3).map(|k| c.1[k] - c.0[k]).product::<f64>();
        assert_eq!(
            boxes_all.iter().map(volume).sum::<f64>(),
            volume(&sectors(&s, false)[0])
        );
        assert!(safe(&boxes_all));
    }
}
