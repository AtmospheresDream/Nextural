use crate::brush::P;

type Bounds = (P, P);

struct Node {
    bounds: Bounds,
    end: usize,
    start: usize,
    count: usize,
}

#[derive(Default)]
pub(crate) struct Tree {
    nodes: Vec<Node>,
    ids: Vec<usize>,
}

impl Tree {
    pub fn new(count: usize, bounds: impl Fn(usize) -> Bounds) -> Self {
        let mut tree = Self {
            ids: (0..count).collect(),
            ..Self::default()
        };
        if count > 0 {
            tree.split(0, count, &bounds);
        }
        tree
    }

    fn split(&mut self, start: usize, count: usize, get: &impl Fn(usize) -> Bounds) {
        let ids = &mut self.ids[start..start + count];
        let (mut min, mut max) = get(ids[0]);
        for &id in &ids[1..] {
            let (a, b) = get(id);
            for k in 0..3 {
                min[k] = min[k].min(a[k]);
                max[k] = max[k].max(b[k]);
            }
        }
        let here = self.nodes.len();
        self.nodes.push(Node {
            bounds: (min, max),
            start,
            count,
            end: here + 1,
        });
        if count <= 8 {
            return;
        }
        let axis = (0..3)
            .max_by(|&i, &j| (max[i] - min[i]).total_cmp(&(max[j] - min[j])))
            .unwrap_or(0);
        let at = |&id: &usize| {
            let (a, b) = get(id);
            a[axis] + b[axis]
        };
        let half = count / 2;
        ids.select_nth_unstable_by(half, |i, j| at(i).total_cmp(&at(j)));
        self.nodes[here].count = 0;
        self.split(start, half, get);
        self.split(start + half, count - half, get);
        self.nodes[here].end = self.nodes.len();
    }

    pub fn visit(&self, min: P, max: P, mut visit: impl FnMut(usize)) {
        let mut i = 0;
        while let Some(node) = self.nodes.get(i) {
            let (a, b) = node.bounds;
            if (0..3).any(|k| a[k] > max[k] || b[k] < min[k]) {
                i = node.end;
            } else {
                for &id in &self.ids[node.start..node.start + node.count] {
                    visit(id);
                }
                i += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn touching_and_nested_boxes_are_candidates() {
        let bounds = |i: usize| ([i as f64; 3], [i as f64 + 32.; 3]);
        let tree = Tree::new(1000, bounds);
        for at in 0usize..1033 {
            let point = [at as f64; 3];
            let mut got = vec![];
            tree.visit(point, point, |i| got.push(i));
            got.sort_unstable();
            assert!(got.windows(2).all(|p| p[0] != p[1]));
            for i in at.saturating_sub(32)..=at.min(999) {
                assert!(got.contains(&i));
            }
        }
    }
}
