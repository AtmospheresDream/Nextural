use super::{kinds, rows};
use nxmap::Place;
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};

const PAIRS: usize = 4_000_000;

#[derive(Clone, Debug, PartialEq)]
struct Run {
    old: usize,
    new: usize,
    out: Vec<Value>,
    put: Vec<Value>,
}

#[derive(Clone, Debug, PartialEq)]
enum Edit {
    Key(String, Option<Value>, Option<Value>),
    List(String, Vec<Run>),
}

#[derive(Clone, Debug, PartialEq)]
struct Found {
    list: &'static str,
    there: Vec<Option<usize>>,
    back: Vec<Option<usize>>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Patch {
    edits: Vec<Edit>,
    found: Vec<Found>,
}

impl Found {
    fn pair<K: PartialEq>(
        &mut self,
        was: impl Fn(usize) -> Option<K>,
        is: impl Fn(usize) -> Option<K>,
    ) {
        let left = |all: &[Option<usize>], key: &dyn Fn(usize) -> Option<K>| {
            let free = (0..all.len()).filter(|&i| all[i].is_none());
            free.filter_map(|i| Some((i, key(i)?))).collect::<Vec<_>>()
        };
        let old = left(&self.there, &was);
        let mut new = left(&self.back, &is);
        for (i, key) in &old {
            if let Some(at) = new.iter().position(|n| n.1 == *key) {
                let j = new.remove(at).0;
                (self.there[*i], self.back[j]) = (Some(j), Some(*i));
            }
        }
    }

    fn new(
        list: &'static str,
        [was, is]: [&[Value]; 2],
        titles: &[HashMap<Place, String>; 2],
    ) -> Found {
        let mut out = Found {
            list,
            there: vec![None; was.len()],
            back: vec![None; is.len()],
        };
        let title = |which: usize, i: usize| titles[which].get(&Place::row(list, i));
        let kind = |row: &Value| rows::word(row, "kind").to_owned();
        let bare = |row: &Value| {
            let mut row = row.clone();
            rows::set_note(&mut row, "name", None);
            row.as_object_mut()?.remove("name");
            Some(mark(&row))
        };
        out.pair(|i| Some(mark(&was[i])), |j| Some(mark(&is[j])));
        out.pair(|i| bare(&was[i]), |j| bare(&is[j]));
        out.pair(|i| title(0, i), |j| title(1, j));
        let stays: HashSet<&String> = titles[1].values().collect();
        let gone = |i: usize| title(0, i).is_none_or(|t| !stays.contains(t));
        out.pair(
            |i| gone(i).then(|| (i, kind(&was[i]))),
            |j| Some((j, kind(&is[j]))),
        );
        out
    }
}

fn mark(value: &Value) -> u64 {
    let mut sum = DefaultHasher::new();
    value.hash(&mut sum);
    sum.finish()
}

fn pairs(old: &[u64], new: &[u64]) -> Vec<(usize, usize)> {
    let (n, m) = (old.len(), new.len());
    if n == m {
        return (0..n)
            .filter(|&i| old[i] == new[i])
            .map(|i| (i, i))
            .collect();
    }
    if n * m > PAIRS {
        return vec![];
    }
    let mut long = vec![0u32; (n + 1) * (m + 1)];
    let at = |i: usize, j: usize| i * (m + 1) + j;
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            long[at(i, j)] = if old[i] == new[j] {
                long[at(i + 1, j + 1)] + 1
            } else {
                long[at(i + 1, j)].max(long[at(i, j + 1)])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut out = vec![];
    while i < n && j < m {
        if old[i] == new[j] {
            out.push((i, j));
            (i, j) = (i + 1, j + 1);
        } else if long[at(i + 1, j)] >= long[at(i, j + 1)] {
            i += 1;
        } else {
            j += 1;
        }
    }
    out
}

fn runs(old: &[Value], new: &[Value]) -> Vec<Run> {
    let marks = [old, new].map(|list| list.iter().map(mark).collect::<Vec<u64>>());
    let [a, b] = [&marks[0][..], &marks[1][..]];
    let head = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let most = a.len().min(b.len()) - head;
    let (ends, more) = (a.iter().rev(), b.iter().rev());
    let tail = ends
        .zip(more)
        .take(most)
        .take_while(|(x, y)| x == y)
        .count();
    let same = pairs(&a[head..a.len() - tail], &b[head..b.len() - tail]);
    let mut out = vec![];
    let (mut i, mut j) = (head, head);
    let end = (a.len() - tail - head, b.len() - tail - head);
    for (x, y) in same.into_iter().chain([end]) {
        let (x, y) = (x + head, y + head);
        if x > i || y > j {
            out.push(Run {
                old: i,
                new: j,
                out: old[i..x].to_vec(),
                put: new[j..y].to_vec(),
            });
        }
        (i, j) = (x + 1, y + 1);
    }
    out
}

impl Patch {
    pub fn between(old: &Value, new: &Value) -> Patch {
        let none = Map::new();
        let [old, new] = [old, new].map(|v| v.as_object().unwrap_or(&none));
        let mut out = vec![];
        for (key, was) in old {
            match (was, new.get(key)) {
                (was, Some(is)) if was == is => {}
                (Value::Array(was), Some(Value::Array(is)))
                    if was.iter().chain(is).any(Value::is_object) =>
                {
                    out.push(Edit::List(key.clone(), runs(was, is)));
                }
                (was, is) => out.push(Edit::Key(key.clone(), Some(was.clone()), is.cloned())),
            }
        }
        for (key, is) in new.iter().filter(|(key, _)| !old.contains_key(*key)) {
            out.push(Edit::Key(key.clone(), None, Some(is.clone())));
        }
        Patch {
            edits: out,
            found: vec![],
        }
    }

    pub fn from_outside(old: &Value, new: &Value) -> Patch {
        let mut out = Patch::between(old, new);
        let titles = [old, new].map(|plan| kinds::titles(plan, &rows::places(plan)));
        for edit in &out.edits {
            if let Edit::List(key, _) = edit
                && let Some(list) = rows::list(key)
                && let (Some(was), Some(is)) = (old[key].as_array(), new[key].as_array())
            {
                out.found.push(Found::new(list, [was, is], &titles));
            }
        }
        out
    }

    pub fn is_from_outside(&self) -> bool {
        !self.found.is_empty()
    }

    pub fn is_empty(&self) -> bool {
        self.edits.is_empty()
    }

    pub fn apply(&self, plan: &mut Value, forward: bool) {
        if !plan.is_object() {
            *plan = Value::Object(Map::new());
        }
        let Some(fields) = plan.as_object_mut() else {
            return;
        };
        for edit in &self.edits {
            match edit {
                Edit::Key(key, was, is) => match if forward { is } else { was } {
                    Some(value) => {
                        fields.insert(key.clone(), value.clone());
                    }
                    None => {
                        fields.remove(key);
                    }
                },
                Edit::List(key, runs) => {
                    let Some(list) = fields.get_mut(key).and_then(Value::as_array_mut) else {
                        continue;
                    };
                    for run in runs.iter().rev() {
                        let (at, out, put) = if forward {
                            (run.old, run.out.len(), &run.put)
                        } else {
                            (run.new, run.put.len(), &run.out)
                        };
                        let at = at.min(list.len());
                        let end = (at + out).min(list.len());
                        list.splice(at..end, put.iter().cloned());
                    }
                }
            }
        }
    }

    pub fn follow(&self, place: Place, forward: bool) -> Option<Place> {
        let at = match place.index {
            Some(at) if place != Place::PLAN => at,
            _ => {
                let gone = |edit: &Edit| match edit {
                    Edit::Key(key, was, is) => {
                        key == place.list && if forward { is } else { was }.is_none()
                    }
                    Edit::List(..) => false,
                };
                return (!self.edits.iter().any(gone)).then_some(place);
            }
        };
        if let Some(found) = self.found.iter().find(|f| f.list == place.list) {
            let all = if forward { &found.there } else { &found.back };
            let index = Some((*all.get(at)?)?);
            return Some(Place { index, ..place });
        }
        let mut to = Some(at);
        for edit in &self.edits {
            match edit {
                Edit::Key(key, was, is) if key == place.list => {
                    let list = if forward { is } else { was }.as_ref()?.as_array()?;
                    to = (at < list.len()).then_some(at);
                }
                Edit::List(key, runs) if key == place.list => {
                    let mut by = 0;
                    for run in runs {
                        let (from, start, out, put) = if forward {
                            (run.old, run.new, run.out.len(), run.put.len())
                        } else {
                            (run.new, run.old, run.put.len(), run.out.len())
                        };
                        if at < from {
                            break;
                        }
                        if at < from + out {
                            let off = at - from;
                            return (off < put).then_some(Place {
                                index: Some(start + off),
                                ..place
                            });
                        }
                        by = (start + put) as isize - (from + out) as isize;
                    }
                    to = Some((at as isize + by) as usize);
                }
                _ => {}
            }
        }
        to.map(|at| Place {
            index: Some(at),
            ..place
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use serde_json::json;

    fn row(list: &'static str, at: usize) -> Place {
        Place::row(list, at)
    }

    #[test]
    fn a_patch_goes_there_and_back() {
        let old = json!({"scale": 512, "blocks": [{"a": 1}, {"a": 2}, {"a": 3}, {"a": 4}], "start": {"at": [0, 0, 0]}});
        let new = json!({"scale": 256, "blocks": [{"a": 0}, {"a": 1}, {"a": 3}, {"a": 5}], "lights": [{"at": [1, 2, 3]}]});
        let patch = Patch::between(&old, &new);
        let mut plan = old.clone();
        patch.apply(&mut plan, true);
        assert_eq!(plan, new);
        patch.apply(&mut plan, false);
        assert_eq!(plan, old);
        assert!(Patch::between(&old, &old).is_empty());
        assert_eq!(patch.follow(Place::whole("start"), true), None);
        assert_eq!(patch.follow(Place::PLAN, true), Some(Place::PLAN));
    }

    #[test]
    fn things_are_found_again_when_others_come_and_go() {
        let old = json!({"blocks": [{"a": 1}, {"a": 2}, {"a": 3}, {"a": 4}, {"a": 5}]});
        let new = json!({"blocks": [{"a": 1}, {"a": 9}, {"a": 4}, {"a": 5}, {"a": 6}, {"a": 7}]});
        let patch = Patch::between(&old, &new);
        let go = |at| patch.follow(row("blocks", at), true).and_then(|p| p.index);
        assert_eq!(
            [0, 1, 2, 3, 4].map(go),
            [Some(0), Some(1), None, Some(2), Some(3)]
        );
        let back = |at| patch.follow(row("blocks", at), false).and_then(|p| p.index);
        assert_eq!([0, 2, 3, 4].map(back), [Some(0), Some(3), Some(4), None]);
        assert_eq!(patch.follow(row("lights", 7), true), Some(row("lights", 7)));
        let part: Place = "blocks[4].parts.walls[1]".parse().unwrap();
        assert_eq!(
            patch.follow(part, true).unwrap().to_string(),
            "blocks[3].parts.walls[1]"
        );
    }

    #[test]
    fn another_program_may_put_things_in_another_order() {
        let thing = |kind: &str, at: i64| json!({"kind": kind, "at": [at, 0, 0]});
        let old = json!({"actors": [thing("beast_hollow", 0), thing("beast_hollow", 100),
            thing("beast_brute", 200), thing("food_soda", 300)]});
        let find = |actors: Value| {
            let new = json!({"actors": actors});
            let patch = Patch::from_outside(&old, &new);
            let mut plan = old.clone();
            patch.apply(&mut plan, true);
            assert_eq!(plan, new);
            patch.apply(&mut plan, false);
            assert_eq!(plan, old);
            [0, 1, 2, 3].map(|at| {
                let to = patch.follow(row("actors", at), true)?;
                assert_eq!(patch.follow(to, false), Some(row("actors", at)));
                to.index
            })
        };
        let some = |all: [usize; 4]| all.map(Some);
        let all = json!([
            thing("food_soda", 300),
            thing("beast_brute", 200),
            thing("beast_hollow", 100),
            thing("beast_hollow", 0)
        ]);
        assert_eq!(find(all), some([3, 2, 1, 0]), "the same things");
        let all = json!([
            thing("food_soda", 301),
            thing("beast_brute", 201),
            thing("beast_hollow", 101),
            thing("beast_hollow", 1)
        ]);
        assert_eq!(find(all), some([2, 3, 1, 0]), "the same names");
        let all = json!([
            thing("beast_hollow", 900),
            thing("beast_hollow", 0),
            thing("beast_hollow", 100),
            thing("beast_brute", 200),
            thing("food_soda", 300)
        ]);
        assert_eq!(find(all), some([1, 2, 3, 4]), "one more in front");
        let all = json!([thing("beast_hollow", 0), thing("food_burger", 100)]);
        assert_eq!(find(all), [Some(0), None, None, None]);
    }

    #[test]
    fn any_change_can_be_taken_back() {
        let mut seed = 7u32;
        let mut roll = move |most: usize| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) as usize % most
        };
        let mut plan = json!({"rooms": [], "lights": [{"at": [0, 0, 0]}]});
        let mut steps = vec![];
        for turn in 0..2_000 {
            let mut next = plan.clone();
            for _ in 0..=roll(4) {
                let key = ["rooms", "lights", "blocks"][roll(3)];
                let list = next
                    .as_object_mut()
                    .unwrap()
                    .entry(key)
                    .or_insert(json!([]));
                let list = list.as_array_mut().unwrap();
                let count = list.len();
                match roll(5) {
                    0 | 1 => list.insert(roll(count + 1), json!({"at": [turn, roll(3)]})),
                    2 if count > 0 => drop(list.remove(roll(count))),
                    3 if count > 1 => list.swap(roll(count), roll(count)),
                    _ if count > 0 => list[roll(count)] = json!({"at": [turn]}),
                    _ => drop(next.as_object_mut().unwrap().remove(key)),
                }
            }
            let patch = Patch::between(&plan, &next);
            let mut there = plan.clone();
            patch.apply(&mut there, true);
            assert_eq!(there, next, "{turn}");
            patch.apply(&mut there, false);
            assert_eq!(there, plan, "{turn}");
            let list = plan["lights"].as_array().map_or(0, Vec::len);
            for at in 0..list {
                if let Some(to) = patch.follow(row("lights", at), true)
                    && let Some(back) = patch.follow(to, false)
                {
                    assert_eq!(back.index, Some(at), "{turn}");
                }
            }
            steps.push(patch);
            plan = next;
        }
        for patch in steps.iter().rev() {
            patch.apply(&mut plan, false);
        }
        assert_eq!(plan, json!({"rooms": [], "lights": [{"at": [0, 0, 0]}]}));
    }
}
