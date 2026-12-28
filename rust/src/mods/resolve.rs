use super::{abi::*, *};
use std::collections::BTreeMap;

pub(super) struct Node<'a> {
    pub id: Id,
    pub version: Version,
    pub requires: &'a [Dependency],
    pub after: &'a [Id],
    pub conflicts: &'a [Id],
    pub enabled: bool,
    pub rank: usize,
}

#[derive(Clone, Copy, Default)]
struct Edges([u64; 4]);
impl Edges {
    fn has(&self, i: usize) -> bool {
        self.0
            .get(i >> 6)
            .is_some_and(|row| row & (1u64 << (i & 63)) != 0)
    }
    fn remove(&mut self, i: usize) {
        if let Some(row) = self.0.get_mut(i >> 6) {
            *row &= !(1u64 << (i & 63));
        }
    }
    fn insert(&mut self, i: usize) {
        if let Some(row) = self.0.get_mut(i >> 6) {
            *row |= 1u64 << (i & 63)
        }
    }
    fn extend(&mut self, other: Self) {
        for (a, b) in self.0.iter_mut().zip(other.0) {
            *a |= b
        }
    }
}

pub(super) fn dependency_errors(
    nodes: &mut [Node<'_>],
    mut lookup: impl FnMut(&Id) -> Option<usize>,
    issue: &mut impl FnMut(usize, E, String),
) {
    let mut dependents = vec![Edges::default(); nodes.len()];
    let mut pending = Edges([u64::MAX; 4]);
    loop {
        let mut changed = false;
        for i in 0..nodes.len() {
            if !pending.has(i) {
                continue;
            }
            pending.remove(i);
            let Some(node) = nodes.get(i).filter(|n| n.enabled) else {
                continue;
            };
            let failure = node.requires.iter().find_map(|dep| {
                let id = dep.id.text();
                let at = lookup(&dep.id);
                if let Some(waiting) = at.and_then(|j| dependents.get_mut(j)) {
                    waiting.insert(i);
                }
                let wanted = match dep.compare {
                    1 => format!("{id} {}", dep.version),
                    2 => format!("{id} {} or newer", dep.version),
                    _ => id.to_owned(),
                };
                match at.and_then(|at| nodes.get(at)) {
                    None => Some((
                        E::Dependency,
                        format!("needs {wanted}, which is not installed"),
                    )),
                    Some(n) if !n.enabled => Some((
                        E::Dependency,
                        format!("needs {wanted}, which is switched off or has an error"),
                    )),
                    Some(n)
                        if (dep.compare == 1 && n.version != dep.version)
                            || (dep.compare == 2 && n.version < dep.version) =>
                    {
                        Some((
                            E::Version,
                            format!("needs {wanted}, but {} is installed", n.version),
                        ))
                    }
                    _ => None,
                }
            });
            if let Some((code, msg)) = failure
                && let Some(n) = nodes.get_mut(i)
            {
                n.enabled = false;
                issue(i, code, msg);
                if let Some(waiting) = dependents.get(i) {
                    pending.extend(*waiting);
                }
                changed = true
            }
        }
        if !changed {
            return;
        }
    }
}

pub(super) fn resolve(
    nodes: &mut [Node<'_>],
    mut issue: impl FnMut(usize, E, String),
) -> Result<Vec<usize>> {
    let n = nodes.len();
    if n > MOD_MAX {
        return Err(E::Limit);
    }
    let lookup = nodes
        .iter()
        .enumerate()
        .map(|(i, m)| (m.id, i))
        .collect::<BTreeMap<_, _>>();
    let mut conflicts = vec![Edges::default(); n];
    for (i, node) in nodes.iter().enumerate().filter(|(_, node)| node.enabled) {
        for j in node
            .conflicts
            .iter()
            .filter_map(|id| lookup.get(id).copied())
        {
            conflicts.get_mut(i).ok_or(E::Value)?.insert(j);
            conflicts.get_mut(j).ok_or(E::Value)?.insert(i);
        }
    }
    loop {
        dependency_errors(nodes, |id| lookup.get(id).copied(), &mut issue);
        let mut graph = vec![Edges::default(); n];
        let mut degree = vec![0usize; n];
        for (i, node) in nodes.iter().enumerate().filter(|(_, m)| m.enabled) {
            for id in node.requires.iter().map(|d| &d.id).chain(node.after) {
                if let Some(&at) = lookup.get(id)
                    && nodes.get(at).is_some_and(|n| n.enabled)
                    && let Some(edges) = graph.get_mut(at)
                    && !edges.has(i)
                {
                    edges.insert(i);
                    let d = degree.get_mut(i).ok_or(E::Value)?;
                    *d = d.saturating_add(1)
                }
            }
        }
        let mut order = Vec::with_capacity(n);
        let mut done = Edges::default();
        while let Some((i, _)) = nodes
            .iter()
            .enumerate()
            .filter(|(i, node)| node.enabled && !done.has(*i) && degree.get(*i) == Some(&0))
            .min_by_key(|(_, node)| (node.rank, node.id))
        {
            done.insert(i);
            order.push(i);
            let row = graph.get(i).ok_or(E::Value)?;
            for (j, d) in degree.iter_mut().enumerate() {
                if row.has(j) {
                    *d = d.saturating_sub(1)
                }
            }
        }
        if nodes.iter().filter(|n| n.enabled).count() != order.len() {
            for k in (0..n).filter(|&k| !done.has(k)) {
                let via = *graph.get(k).ok_or(E::Value)?;
                for row in &mut graph {
                    if row.has(k) {
                        row.extend(via)
                    }
                }
            }
            for (i, row) in graph.iter().enumerate().filter(|(i, row)| row.has(*i)) {
                let mut reason = String::from("dependency/order cycle:");
                for (j, node) in nodes.iter().enumerate() {
                    if row.has(j) && graph.get(j).is_some_and(|edge| edge.has(i)) {
                        if reason
                            .len()
                            .saturating_add(node.id.bytes().len())
                            .saturating_add(6)
                            >= 196
                        {
                            reason.push_str(" ...");
                            break;
                        }
                        reason.push(' ');
                        reason.push_str(node.id.text())
                    }
                }
                nodes.get_mut(i).ok_or(E::Value)?.enabled = false;
                issue(i, E::Cycle, reason);
            }
            continue;
        }
        let mut changed = false;
        let mut kept = Edges::default();
        for (pos, &i) in order.iter().enumerate() {
            if changed
                && nodes
                    .get(i)
                    .ok_or(E::Value)?
                    .requires
                    .iter()
                    .any(|dep| lookup.get(&dep.id).is_some_and(|&j| !kept.has(j)))
            {
                continue;
            }
            let row = conflicts.get(i).ok_or(E::Value)?;
            if let Some(other) = order
                .iter()
                .take(pos)
                .filter(|&&j| row.has(j) && kept.has(j))
                .find_map(|&j| nodes.get(j))
            {
                issue(
                    i,
                    E::Conflict,
                    format!("conflicts with {}; switch one of them off", other.id.text()),
                );
                nodes.get_mut(i).ok_or(E::Value)?.enabled = false;
                changed = true
            } else {
                kept.insert(i);
            }
        }
        if !changed {
            return Ok(order);
        }
    }
}
