use crate::{read_zones, stock_files, stock_maps};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::sync::LazyLock;

pub const KINDS: [&str; 5] = ["model", "music", "sky", "sound", "thing"];

#[derive(Clone, Debug)]
pub struct Entry {
    pub kind: &'static str,
    pub name: &'static str,
    pub facts: &'static str,
    pub used: &'static str,
    pub what: &'static str,
    pub uses: &'static str,
    pub words: &'static str,
}

fn rows<const N: usize>(table: &'static str, file: &str) -> Result<Vec<[&'static str; N]>, String> {
    let mut previous = None;
    table
        .lines()
        .enumerate()
        .map(|(i, line)| {
            let error = |why: &str| format!("{file} line {}: {why}", i + 1);
            let fields: [&str; N] = line
                .split('\t')
                .collect::<Vec<_>>()
                .try_into()
                .map_err(|_| error("wrong column count"))?;
            let key = (fields[0], fields[1]);
            if !KINDS.contains(&key.0) || key.1.trim().is_empty() || line.contains('\r') {
                return Err(error("invalid kind or name"));
            }
            if previous.replace(key).is_some_and(|p| p >= key) {
                return Err(error("duplicate or unsorted key"));
            }
            Ok(fields)
        })
        .collect()
}

fn join(facts: &'static str, words: &'static str) -> Result<Vec<Entry>, String> {
    let mut entries = BTreeMap::new();
    for [kind, name, facts, used] in rows(facts, "facts.tsv")? {
        entries.insert(
            (kind, name),
            Entry {
                kind,
                name,
                facts,
                used,
                what: "",
                uses: "",
                words: "",
            },
        );
    }
    for [kind, name, what, uses, words] in rows(words, "words.tsv")? {
        let entry = entries
            .get_mut(&(kind, name))
            .ok_or_else(|| format!("words.tsv: unknown {kind} {name}"))?;
        (entry.what, entry.uses, entry.words) = (what, uses, words);
    }
    Ok(entries.into_values().collect())
}

static TABLE: LazyLock<Result<Vec<Entry>, String>> = LazyLock::new(|| {
    join(
        include_str!("../catalogue/facts.tsv"),
        include_str!("../catalogue/words.tsv"),
    )
});

pub fn entries() -> Result<&'static [Entry], String> {
    TABLE.as_deref().map_err(Clone::clone)
}

fn terms(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
}

const FILLER: [&str; 12] = [
    "a",
    "an",
    "and",
    "for",
    "in",
    "of",
    "on",
    "some",
    "something",
    "that",
    "the",
    "to",
];

fn ranked<'a>(entries: &'a [Entry], text: &str, kind: Option<&str>) -> Vec<&'a Entry> {
    let query = text.trim().to_lowercase();
    let mut wanted: BTreeSet<_> = terms(&query).collect();
    if wanted.iter().any(|w| !FILLER.contains(w)) {
        wanted.retain(|w| !FILLER.contains(w));
    }
    let mut scores = Vec::new();
    let mut frequency = BTreeMap::new();
    for entry in entries.iter().filter(|e| kind.is_none_or(|k| k == e.kind)) {
        let mut hits = BTreeMap::new();
        for (field, weight) in [
            (entry.name, 3.0),
            (entry.what, 3.0),
            (entry.uses, 2.5),
            (entry.words, 2.5),
            (entry.facts, 1.5),
            (entry.used, 1.0),
            (entry.kind, 1.0),
        ] {
            for word in terms(&field.to_lowercase()) {
                if let Some(&word) = wanted.get(word) {
                    hits.entry(word).or_insert(weight);
                }
            }
        }
        let name = entry.name.to_lowercase();
        for &word in &wanted {
            if word.len() >= 3 && name.contains(word) {
                hits.entry(word).or_insert(1.8);
            }
        }
        for word in hits.keys() {
            *frequency.entry(*word).or_insert(0usize) += 1;
        }
        scores.push((entry, hits));
    }
    let total = scores.len() as f64;
    let mut scored: Vec<_> = scores
        .into_iter()
        .filter_map(|(entry, hits)| {
            let exact = entry.name.eq_ignore_ascii_case(&query);
            if hits.is_empty() && !exact {
                return None;
            }
            let score = hits
                .iter()
                .map(|(word, weight)| weight * (1.0 + total / frequency[word] as f64).ln())
                .sum::<f64>();
            Some((exact, score * (1.0 + hits.len() as f64 * 0.2), entry))
        })
        .collect();
    scored.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| b.1.total_cmp(&a.1))
            .then_with(|| a.2.name.cmp(b.2.name))
    });
    scored.into_iter().map(|(_, _, e)| e).collect()
}

pub fn find(text: &str, kind: Option<&str>) -> Result<Vec<&'static Entry>, String> {
    Ok(ranked(entries()?, text, kind))
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Item {
    pub kind: &'static str,
    pub name: String,
    pub file: String,
}

fn asset(path: &str) -> Option<(&'static str, &str)> {
    let (folder, file) = path.rsplit_once('/')?;
    match folder {
        "data3/sound" | "data3/sound_dyn" | "data3/sound_glob" => {
            Some(("sound", file.strip_suffix(".wav")?))
        }
        "data5/bgm" => Some(("music", file.strip_suffix(".ogg")?)),
        _ if folder.starts_with("data/mesh_")
            && !path.starts_with("data/mesh_test/")
            && !path.contains("/removed/") =>
        {
            Some(("model", path.strip_prefix("data/")?.strip_suffix(".mdx4")?))
        }
        _ => None,
    }
}

fn safe(name: &str) -> bool {
    name.split('/').all(|part| {
        !matches!(part, "" | "." | "..") && !part.contains(['\\', '\t', '\n', '\r', '\0'])
    })
}

pub fn installed(game: &Path) -> Result<Vec<Item>, String> {
    let mut found = BTreeMap::new();
    let mut skies: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    stock_files(game, |path, _| {
        if let Some((kind, name)) = asset(path) {
            found.insert((kind, name.to_owned()), path.to_owned());
        } else if let Some((folder, face)) = path.rsplit_once('/')
            && let Some((parent, name)) = folder.rsplit_once('/')
            && parent.ends_with("/sky")
        {
            skies
                .entry(folder.to_owned())
                .or_default()
                .insert(face.to_owned());
            if skies[folder].len() >= 6
                && ["up", "dn", "ft", "rt", "bk", "lt"]
                    .iter()
                    .all(|side| skies[folder].contains(&format!("sky_{side}.png")))
            {
                found.insert(("sky", name.to_owned()), folder.to_owned());
            }
        }
    })?;
    match fs::read_dir(game.join("custom")) {
        Ok(dir) => {
            for file in dir {
                let file = file.map_err(|e| e.to_string())?;
                if file.file_type().map_err(|e| e.to_string())?.is_file()
                    && let Some(path) = file.file_name().to_str()
                    && let Some(name) = path.strip_suffix(".ogg")
                {
                    found
                        .entry(("music", name.to_owned()))
                        .or_insert_with(|| format!("custom/{path}"));
                }
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.to_string()),
    }
    for level in stock_maps(game)? {
        for zone in read_zones(&level.path)? {
            found.entry(("thing", zone.kind)).or_default();
        }
    }
    if found.is_empty() {
        return Err(format!("{}: no game assets found", game.display()));
    }
    found
        .into_iter()
        .map(|((kind, name), file)| {
            if !safe(&name) || (!file.is_empty() && !safe(&file)) {
                return Err(format!("invalid {kind} name {name:?}"));
            }
            Ok(Item { kind, name, file })
        })
        .collect()
}

pub fn unknown(game: &Path) -> Result<Vec<Item>, String> {
    let known: BTreeSet<_> = entries()?.iter().map(|e| (e.kind, e.name)).collect();
    Ok(installed(game)?
        .into_iter()
        .filter(|i| !known.contains(&(i.kind, i.name.as_str())))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tables_are_sorted_and_join_without_losing_unwritten_entries() -> Result<(), String> {
        entries()?;
        let facts = "model\tmesh_item/door\tgrey\t\nsound\tdoor5\tlow\t\nsound\ttap\thigh\t";
        let all = join(facts, "sound\tdoor5\tmetal scrape\theavy door\tgate")?;
        assert_eq!(all.len(), 3);
        assert!(ranked(&all, "something for the gate", Some("model")).is_empty());
        assert_eq!(ranked(&all, "the heavy door", None)[0].name, "door5");
        assert_eq!(ranked(&all, "heavy door", None)[0].name, "door5");
        assert_eq!(ranked(&all, "MESH_item/door", None)[0].kind, "model");
        assert_eq!(ranked(&all, "low", Some("sound"))[0].name, "door5");
        assert!(ranked(&all, "gate", Some("model")).is_empty());
        assert!(join(facts, "thing\ttap\t\t\t").is_err());
        assert!(join("sound\ttap\t\t\nsound\ttap\t\t", "").is_err());
        assert!(join("thing\ttap", "").is_err());
        Ok(())
    }

    #[test]
    fn only_game_assets() {
        for file in [
            "data3/sound/prev/a.wav",
            "data3/sound_test/a.wav",
            "data3/sound/a.wav.old",
            "data/mesh_test/b.mdx4",
            "data/mesh_item/removed/a.mdx4",
        ] {
            assert_eq!(asset(file), None);
        }
        assert_eq!(
            asset("data/mesh_beast/a/b.mdx4"),
            Some(("model", "mesh_beast/a/b"))
        );
        assert!(!safe("mesh_item/../../b"));
    }
}
