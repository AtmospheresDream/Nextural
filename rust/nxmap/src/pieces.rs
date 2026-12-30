use crate::brush::{P, cross, dot, less, triangles};
use nxparse::crypto::sha256;
use std::collections::BTreeMap;
use std::sync::Arc;

const MAGIC: &[u8; 8] = b"QTRI0001";
pub const LIMIT: usize = 4 * 1024 * 1024;
type Key = [u8; 32];
pub type Record = (Key, Arc<[u8]>);
type Faces = Vec<[usize; 3]>;

#[derive(Default)]
pub struct Pieces(BTreeMap<Key, Arc<[u8]>>);

fn stamp(points: &[P], ring: &[usize]) -> Key {
    let mut input = Vec::with_capacity(24 * ring.len());
    for &i in ring {
        for c in points[i] {
            input.extend(c.to_le_bytes());
        }
    }
    sha256(&input)
}

fn replay(points: &[P], ring: &[usize], steps: &[u8]) -> Option<Faces> {
    if steps.len() + 2 != ring.len() {
        return None;
    }
    let mut left = ring.to_vec();
    let mut faces = Vec::with_capacity(steps.len());
    let mut normal = [0.; 3];
    for &step in steps {
        let i = usize::from(step);
        let n = left.len();
        let ear = [left[(i + n - 1) % n], *left.get(i)?, left[(i + 1) % n]];
        let [a, b, c] = ear.map(|k| points[k]);
        let up = cross(less(b, a), less(c, a));
        if faces.is_empty() {
            normal = up;
        }
        if !matches!(
            dot(normal, up).partial_cmp(&0.),
            Some(std::cmp::Ordering::Greater)
        ) {
            return None;
        }
        faces.push(ear);
        left.remove(i);
    }
    Some(faces)
}

impl Pieces {
    pub fn fill(&self, points: &[P], ring: &[usize]) -> (Faces, Option<Record>) {
        if !(8..=255).contains(&ring.len()) {
            return (triangles(points, ring), None);
        }
        let key = stamp(points, ring);
        if let Some(saved) = self.0.get(&key)
            && let Some(found) = replay(points, ring, saved)
        {
            return (found, Some((key, saved.clone())));
        }
        let faces = triangles(points, ring);
        let mut left = ring.to_vec();
        let mut steps = Vec::new();
        if faces.len() + 2 == ring.len() {
            for ear in &faces {
                let Some(i) = left.iter().position(|&k| k == ear[1]) else {
                    break;
                };
                steps.push(i as u8);
                left.remove(i);
            }
            if replay(points, ring, &steps).as_ref() == Some(&faces) {
                return (faces, Some((key, steps.into())));
            }
        }
        (faces, None)
    }

    pub fn keep(&mut self, records: impl Iterator<Item = Record>) {
        self.0 = records.take(16000).collect();
    }

    pub fn bytes(&self) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        for (key, steps) in &self.0 {
            if out.len() + 33 + steps.len() + 32 > LIMIT {
                break;
            }
            out.extend(key);
            out.push(steps.len() as u8);
            out.extend(steps.iter());
        }
        out.extend(sha256(&out));
        out
    }

    pub fn read(data: &[u8]) -> Option<Self> {
        if data.len() > LIMIT {
            return None;
        }
        let (body, sum) = data.split_at_checked(data.len().checked_sub(32)?)?;
        if sha256(body) != sum {
            return None;
        }
        let mut input = body.strip_prefix(MAGIC)?;
        let mut records = BTreeMap::new();
        while !input.is_empty() {
            if records.len() >= 16000 {
                return None;
            }
            let (key, rest) = input.split_first_chunk::<32>()?;
            let (&n, rest) = rest.split_first()?;
            if !(6..=253).contains(&n) {
                return None;
            }
            let (steps, rest) = rest.split_at_checked(usize::from(n))?;
            if steps
                .iter()
                .enumerate()
                .any(|(i, &v)| usize::from(v) + i >= usize::from(n) + 2)
                || records.insert(*key, Arc::from(steps)).is_some()
            {
                return None;
            }
            input = rest;
        }
        Some(Self(records))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    #[test]
    fn only_the_exact_seam_can_use_a_saved_cut() {
        let mut pts: Vec<P> = (0..24)
            .map(|i| {
                let a = f64::from(i) * std::f64::consts::TAU / 24.;
                [a.cos(), 0., a.sin()]
            })
            .collect();
        let ring: Vec<_> = (0..24).collect();
        let mut cache = Pieces::default();
        let (plain, saved) = cache.fill(&pts, &ring);
        cache.keep(std::iter::once(saved.unwrap()));
        let data = cache.bytes();
        let cache = Pieces::read(&data).unwrap();
        let (got, saved) = cache.fill(&pts, &ring);
        assert_eq!(got, plain);
        assert!(Arc::ptr_eq(
            &saved.unwrap().1,
            &cache.0[&stamp(&pts, &ring)]
        ));
        pts[1][0] += 0.01;
        assert!(!cache.0.contains_key(&stamp(&pts, &ring)));
        assert_eq!(cache.fill(&pts, &ring).0, triangles(&pts, &ring));
        for end in 0..data.len() {
            assert!(Pieces::read(&data[..end]).is_none());
        }
        let mut bad = data[..data.len() - 32].to_owned();
        bad[41] = 255;
        bad.extend(sha256(&bad));
        assert!(Pieces::read(&bad).is_none());
        assert!(Pieces::read(&vec![0; LIMIT + 1]).is_none());
    }
}
