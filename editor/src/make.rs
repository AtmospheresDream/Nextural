use crate::doc::manifest::{self, Episode};
use crate::doc::{Snapshot, copies_of, disk};
use crate::settings;
use nxparse::{get::paper, vfs};
use nxrun::files::{COPY_FILE_MAX, loader_file, prune};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

const KEPT: usize = 80;
const DEEP: usize = 16;
const USED: &str = "used";
pub const BUILT: [&str; 8] = [
    "map.mdx4",
    "map.surf",
    "map.zone",
    "lmap.png",
    "lmap_big.png",
    "moverdata.mdv4",
    "pathmover.pbin",
    "mover.script",
];
pub const STOPPED: &str = nxmap::STOPPED;

pub type Tell<'a> = dyn Fn(&str, f32) -> bool + Sync + 'a;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Light {
    Draft,
    Full,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Which {
    All,
    One(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fault {
    pub file: Option<String>,
    pub words: String,
}

impl Fault {
    pub fn new(file: Option<&str>, words: impl Into<String>) -> Fault {
        Fault {
            file: file.map(Into::into),
            words: words.into(),
        }
    }
}

pub struct Made {
    pub folder: PathBuf,
    pub id: String,
    pub maps: Vec<Row>,
    pub left_out: Vec<String>,
}

pub struct Shelf(PathBuf);

impl Default for Shelf {
    fn default() -> Self {
        Shelf(settings::data().join("made"))
    }
}

fn mark(plan: &Value, light: Light) -> String {
    let own = std::env::current_exe().and_then(fs::metadata).ok();
    let own = own.map(|m| {
        let time = m.modified().unwrap_or(UNIX_EPOCH);
        let time = time.duration_since(UNIX_EPOCH).unwrap_or_default();
        (m.len(), time.as_nanos())
    });
    let words = format!("{light:?} {own:?} {plan}");
    let twice = format!("{} {words}", words.len());
    format!(
        "{:016x}{:016x}",
        crate::ui::id(&words),
        crate::ui::id(&twice)
    )
}

fn tidy(maps: &Path) {
    let time = |path: &PathBuf| {
        fs::metadata(path.join(USED))
            .and_then(|m| m.modified())
            .ok()
    };
    let all = fs::read_dir(maps).into_iter().flatten().flatten();
    let mut all: Vec<PathBuf> = all.map(|e| e.path()).collect();
    all.sort_by_key(|p| std::cmp::Reverse(time(p)));
    for old in all.iter().skip(KEPT) {
        let _ = fs::remove_dir_all(old);
    }
}

pub fn walk(dir: &Path, prefix: &str, deep: usize, out: &mut Vec<String>) -> Result<(), String> {
    let failed = |why: std::io::Error| format!("{} cannot be read: {why}", dir.display());
    for entry in fs::read_dir(dir).map_err(failed)? {
        let entry = entry.map_err(failed)?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let kind = entry.file_type().map_err(failed)?;
        if name.starts_with('.') || deep > DEEP {
            continue;
        }
        let path = format!("{prefix}{name}");
        if kind.is_dir() {
            walk(&entry.path(), &format!("{path}/"), deep + 1, out)?;
        } else if kind.is_file() {
            out.push(path);
        }
    }
    Ok(())
}

pub fn own_pictures(dir: &Path) -> Vec<String> {
    let mut all = vec![];
    let _ = walk(dir, "", DEEP, &mut all);
    all.retain(|n| n.ends_with(".png") && !BUILT.contains(&n.as_str()));
    all.sort();
    all
}

enum From {
    File(PathBuf),
    Data(Vec<u8>),
}

fn same(path: &Path, data: &[u8]) -> bool {
    fs::metadata(path).is_ok_and(|m| m.len() == data.len() as u64)
        && fs::read(path).is_ok_and(|old| old == data)
}

fn sync(to: &Path, wanted: &BTreeMap<String, From>) -> Result<(), String> {
    fs::create_dir_all(to).map_err(|why| format!("{} cannot be made: {why}", to.display()))?;
    let mut there = vec![];
    walk(to, "", 0, &mut there)?;
    for old in there.iter().filter(|f| !wanted.contains_key(*f)) {
        let _ = fs::remove_file(to.join(old));
    }
    prune(to);
    for (name, from) in wanted {
        let failed = |why: std::io::Error| format!("{name} cannot be written: {why}");
        let read;
        let data = match from {
            From::Data(data) => data,
            From::File(path) => {
                if fs::metadata(path).is_ok_and(|m| m.len() > COPY_FILE_MAX) {
                    return Err(format!("{name} is larger than 128 MB."));
                }
                read = fs::read(path).map_err(|why| format!("{name} cannot be read: {why}"))?;
                &read
            }
        };
        let path = to.join(name);
        if !same(&path, data) {
            path.parent()
                .map_or(Ok(()), fs::create_dir_all)
                .and_then(|()| fs::write(&path, data))
                .map_err(failed)?;
        }
    }
    Ok(())
}

#[derive(Clone, Debug)]
pub struct Row {
    pub id: String,
    pub title: String,
    pub dir: String,
    pub file: String,
}

fn whole(from: &Snapshot, which: &Which) -> Result<(String, Vec<Row>), String> {
    let mut text = from.about()?;
    let mut rows = vec![];
    let mut order = from.manifest.episodes.clone();
    let known = &from.manifest.maps;
    for (map, file) in known.iter().zip(&from.plans) {
        let mut row = Row {
            id: map.id.clone(),
            title: map.title.clone(),
            dir: map.dir.clone(),
            file: file.clone(),
        };
        if row.id.is_empty() {
            if *which != Which::One(file.clone()) {
                continue;
            }
            let stem = file.rsplit_once('/').map_or(file.as_str(), |f| f.0);
            let stem = stem.rsplit('/').next().unwrap_or(stem);
            let stem = stem.trim_start_matches("map_").split('.').next();
            let taken = |id: &str| known.iter().any(|m| m.id == id);
            row.id = manifest::local_id(stem.unwrap_or_default(), &taken);
            row.dir = format!("maps/map_{}", row.id);
        }
        let listed = order.iter().any(|e| e.maps.contains(&row.id));
        if !listed && *which == Which::One(file.clone()) {
            let taken = |id: &str| order.iter().any(|e| e.id == id);
            order.push(Episode {
                id: manifest::local_id("alone", &taken),
                title: "Alone".into(),
                maps: vec![row.id.clone()],
            });
            text = manifest::arrange(&text, &order);
        }
        rows.push(row);
    }
    Ok((text, rows))
}

impl Shelf {
    pub fn known(&self, plan: &Value, light: Light) -> Option<PathBuf> {
        let folder = self.0.join("maps").join(mark(plan, light));
        let used = folder.join(USED);
        used.is_file().then(|| {
            let _ = fs::write(used, "");
            folder
        })
    }

    pub fn best(&self, plan: &Value) -> Option<PathBuf> {
        let full = self.known(plan, Light::Full);
        full.or_else(|| self.known(plan, Light::Draft))
    }

    pub fn map(
        &self,
        plan: &Value,
        light: Light,
        watch: &(dyn Fn(f32) -> bool + Sync),
    ) -> Result<PathBuf, String> {
        if let Some(folder) = self.known(plan, light) {
            return Ok(folder);
        }
        let build = || {
            let mut plan = plan.clone();
            if let Some(plan) = plan.as_object_mut() {
                plan.insert("draft".into(), json!(light == Light::Draft));
            }
            let plan = nxmap::Plan::from_json(&plan)?;
            let files = nxmap::map_files_watched(&plan, watch)?;
            let files = files
                .into_iter()
                .map(|(name, data)| (name.to_owned(), data));
            let mut files: Vec<(String, Vec<u8>)> = files.collect();
            files.extend(nxmap::pictures(&plan));
            Ok::<_, String>(files)
        };
        let files = catch_unwind(AssertUnwindSafe(build)).unwrap_or_else(|_| {
            Err("The map cannot be built since the last change. Undo takes it back.".into())
        })?;
        let maps = self.0.join("maps");
        let name = mark(plan, light);
        let part = maps.join(format!("{name}.{}.part", std::process::id()));
        let failed = |why: std::io::Error| format!("{} cannot be written: {why}", part.display());
        let _ = fs::remove_dir_all(&part);
        fs::create_dir_all(&part).map_err(failed)?;
        for (file, data) in &files {
            fs::write(part.join(file), data).map_err(failed)?;
        }
        fs::write(part.join(USED), "").map_err(failed)?;
        let folder = maps.join(name);
        if fs::rename(&part, &folder).is_err() {
            let _ = fs::remove_dir_all(&folder);
            fs::rename(&part, &folder).map_err(failed)?;
        }
        tidy(&maps);
        Ok(folder)
    }

    pub fn whole_mod(
        &self,
        from: &Snapshot,
        which: &Which,
        light: Light,
        id: Option<&str>,
        tell: &Tell,
    ) -> Result<Made, Vec<Fault>> {
        let all = |words: String| vec![Fault::new(None, words)];
        let id = id.unwrap_or(&from.id);
        let (text, rows) = whole(from, which).map_err(all)?;
        let text = manifest::set(&text, "", "id", id);
        let summary = nxparse::mods::summary(id, text.as_bytes())
            .map_err(|why| vec![Fault::new(Some(disk::MANIFEST), why)])?;
        let generated = |map: &str| {
            summary
                .campaigns
                .iter()
                .filter(|c| c.endless)
                .flat_map(|c| &c.episodes)
                .any(|(_, maps)| maps.first().is_some_and(|first| first == map))
        };
        let mut names = vec![];
        walk(&from.folder, "", 0, &mut names).map_err(all)?;
        let mut wanted = BTreeMap::new();
        let mut left_out = vec![];
        for name in names {
            let left = loader_file(&name) || from.gone.contains(&name);
            if left || disk::is_plan(&name) || name == disk::MANIFEST {
                continue;
            }
            if vfs::mod_file(id, &name).is_ok() || paper(&name) {
                let new = from.comes.get(&name).cloned();
                let path = new.unwrap_or_else(|| from.folder.join(&name));
                wanted.insert(name.clone(), From::File(path));
            } else {
                left_out.push(name);
            }
        }
        for (name, text) in from.unsaved() {
            if disk::is_plan(name) || vfs::mod_file(id, name).is_err() {
                continue;
            }
            match text.map_err(all)? {
                Some(text) => wanted.insert(name.into(), From::Data(text.into())),
                None => wanted.remove(name),
            };
        }
        wanted.insert(disk::MANIFEST.into(), From::Data(text.into()));
        let mut faults = vec![];
        let mut maps = vec![];
        for (i, row) in rows.iter().enumerate() {
            let mine = *which == Which::All || *which == Which::One(row.file.clone());
            let plan = match from.plan(&row.file) {
                Ok(Some(plan)) => plan,
                Ok(None)
                    if generated(&row.id)
                        || wanted.contains_key(&format!("{}/{}", row.dir, BUILT[0])) =>
                {
                    maps.push(row.clone());
                    continue;
                }
                Ok(None) if !mine => continue,
                Ok(None) => {
                    let words = format!("There is no {} yet.", row.file);
                    faults.push(Fault::new(Some(&row.file), words));
                    continue;
                }
                Err(_) if !mine => continue,
                Err(why) => {
                    faults.push(Fault::new(Some(&row.file), why));
                    continue;
                }
            };
            let part = if *which == Which::All {
                [i as f32, 1.0].map(|v| v / rows.len() as f32)
            } else {
                [0.0, 1.0]
            };
            let watch = |done: f32| tell(&row.title, part[0] + part[1] * done);
            let made = if !mine {
                self.best(&plan).ok_or_else(String::new)
            } else {
                match self.known(&plan, Light::Full) {
                    Some(folder) => Ok(folder),
                    None => self.map(&plan, light, &watch),
                }
            };
            let folder = match made {
                Ok(folder) => folder,
                Err(why) if why == STOPPED => return Err(all(STOPPED.into())),
                Err(_) if !mine => continue,
                Err(why) => {
                    faults.push(Fault::new(Some(&row.file), why));
                    continue;
                }
            };
            for name in BUILT {
                wanted.remove(&format!("{}/{name}", row.dir));
            }
            for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if name != USED {
                    let file = format!("{}/{name}", row.dir);
                    wanted.insert(file, From::File(entry.path()));
                }
            }
            let beside = row.file.rsplit_once('/').map_or("", |f| f.0);
            if beside != row.dir {
                let mut own = own_pictures(&from.folder.join(beside));
                own.retain(|name| !from.gone.contains(&format!("{beside}/{name}")));
                for name in &own {
                    let path = from.folder.join(beside).join(name);
                    let file = format!("{}/{name}", row.dir);
                    wanted.entry(file).or_insert(From::File(path));
                }
            }
            maps.push(row.clone());
        }
        if !faults.is_empty() {
            return Err(faults);
        }
        let folder = self.0.join("mods").join(copies_of(&from.folder)).join(id);
        sync(&folder, &wanted).map_err(all)?;
        Ok(Made {
            folder,
            id: id.into(),
            maps,
            left_out,
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::code::state;
    use crate::doc::Doc;

    #[test]
    fn an_endless_campaign_starts_without_a_plan() {
        let root = std::env::temp_dir().join(format!("quarry-endless-{}", std::process::id()));
        let mut doc = Doc::at(root.join("home"));
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/bottomless");
        doc.open(&folder).unwrap();
        let from = doc.snapshot().unwrap();
        let shelf = Shelf(root.join("made"));
        let made = shelf
            .whole_mod(&from, &Which::All, Light::Draft, None, &|_, _| true)
            .unwrap();
        assert_eq!(made.maps[0].id, "floor");
        assert!(!made.folder.join("maps/map_floor/plan.txt").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn what_the_game_gets_is_made_beside_the_mod() {
        let root = std::env::temp_dir().join(format!("quarry-make-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let folder = disk::create(&root, "demo", &crate::doc::starts::ALL[1], "").unwrap();
        fs::create_dir_all(folder.join("scripts/.git")).unwrap();
        for file in ["scripts/a.luau", "notes.odt", "README.md", "scripts/.git/x"] {
            fs::write(folder.join(file), "x").unwrap();
        }
        let mut before = vec![];
        walk(&folder, "", 0, &mut before).unwrap();
        let mut doc = Doc::at(root.join("home"));
        doc.open(&folder).unwrap();
        doc.write("New", false, "scripts/b.luau", "y").unwrap();
        doc.set("Title", "", "title", "Changed").unwrap();
        let shelf = Shelf(root.join("made"));
        let go = |doc: &Doc, which: &Which, id| {
            let from = doc.snapshot().unwrap();
            shelf.whole_mod(&from, which, Light::Draft, id, &|_, _| true)
        };
        let made = go(&doc, &Which::All, Some("try_demo")).unwrap();
        assert_eq!(made.left_out, ["notes.odt"]);
        let mut files = vec![];
        walk(&made.folder, "", 0, &mut files).unwrap();
        for file in [
            "mod.txt",
            "README.md",
            "scripts/b.luau",
            "maps/map_first/map.mdx4",
        ] {
            assert!(files.iter().any(|f| f == file), "{file}: {files:?}");
        }
        assert!(
            !files
                .iter()
                .any(|f| f.ends_with("plan.txt") || f.ends_with(USED))
        );
        let text = fs::read(made.folder.join("mod.txt")).unwrap();
        let summary = nxparse::mods::summary("try_demo", &text).unwrap();
        assert_eq!(summary.title, "Changed");
        let mut after = vec![];
        walk(&folder, "", 0, &mut after).unwrap();
        assert_eq!(before, after, "the mod itself stays as it was");

        doc.undo();
        doc.undo();
        let none = |_: &str, _: f32| false;
        let from = doc.snapshot().unwrap();
        let done = shelf.whole_mod(&from, &Which::All, Light::Draft, None, &none);
        assert!(done.is_ok(), "a map that is known is not lit again");
        let done = shelf.whole_mod(&from, &Which::All, Light::Full, None, &none);
        assert_eq!(done.err().unwrap()[0].words, STOPPED);
        doc.change("Break", |plan| plan["rooms"] = json!([]));
        let faults = go(&doc, &Which::All, None).err().unwrap();
        assert_eq!(faults[0].file.as_deref(), Some("maps/map_first/plan.txt"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_mod_of_a_stranger_reaches_no_file_outside_of_it() {
        let root = std::env::temp_dir().join(format!("quarry-stranger-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let plan = crate::doc::starts::ALL[1].plan;
        let own = |case: &str| root.join(case).join("victim").display().to_string();
        let up = "../../../victim";
        for (case, key, value) in [
            ("id_up", "id", up.to_owned()),
            ("id_whole", "id", own("id_whole")),
            ("dir_up", "dir", up.to_owned()),
            ("dir_whole", "dir", own("dir_whole")),
            ("dir_link", "dir", "maps/out".to_owned()),
            ("script", "script", "../victim/one.txt".to_owned()),
            ("numbers", "gamedata", "../victim/one.txt".to_owned()),
            ("map", "map", "../../victim/one".to_owned()),
        ] {
            let place = root.join(case);
            let (victim, folder) = (place.join("victim"), place.join("stranger"));
            fs::create_dir_all(&victim).unwrap();
            fs::create_dir_all(folder.join("maps/map_first")).unwrap();
            for file in ["one.txt", "map.zone", "photo.png", "one.luau"] {
                fs::write(victim.join(file), "mine").unwrap();
            }
            #[cfg(unix)]
            std::os::unix::fs::symlink(&victim, folder.join("maps/out")).unwrap();
            let of = |k: &str, usual: &str| {
                let value = if k == key { &value } else { usual };
                if value.is_empty() {
                    String::new()
                } else {
                    format!("{k} = {value}\n")
                }
            };
            let map = if key == "map" { &value } else { "first" };
            let text = format!(
                "format = 1\n{}title = Nice\nversion = 1.0.0\nscope = campaign\n{}{}\n[campaign main]\ntitle = Nice\nepisode = one\n\n[episode one]\ntitle = Nice\nmaps = {map} ending\n\n[map {map}]\ntitle = One\n{}",
                of("id", "stranger"),
                of("script", ""),
                of("gamedata", ""),
                of("dir", "maps/map_first"),
            );
            fs::write(folder.join("mod.txt"), text).unwrap();
            fs::write(folder.join("plan.json"), plan).unwrap();
            let mut desk = crate::desk::Desk {
                doc: Doc::at(place.join("home")),
                ..Default::default()
            };
            let opened = desk.doc.open(&folder);
            assert!(opened.is_ok(), "{case}: {opened:?}");
            if let Some(file) = state::map_file(&desk.doc) {
                let _ = state::write(&mut desk, "Script", false, &file, "print(1)\n");
            }
            let _ = desk.doc.write("Text", false, "../victim/one.txt", "theirs");
            let _ = desk.doc.write("Text", false, "maps/out/one.txt", "theirs");
            let _ = desk.doc.save();
            let shelf = Shelf(place.join("made"));
            let from = desk.doc.snapshot().unwrap();
            let _ = shelf.whole_mod(&from, &Which::All, Light::Draft, None, &|_, _| true);
            let mut left = vec![];
            walk(&victim, "", 0, &mut left).unwrap();
            assert_eq!(left.len(), 4, "{case}: {left:?}");
            for file in left {
                assert_eq!(fs::read(victim.join(&file)).unwrap(), b"mine", "{case}");
            }
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_single_plan_plays_too() {
        let root = std::env::temp_dir().join(format!("quarry-alone-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let folder = disk::create(&root, "demo", &crate::doc::starts::ALL[1], "").unwrap();
        let plan = root.join("The Yard.json");
        fs::copy(folder.join("maps/map_first/plan.txt"), &plan).unwrap();
        fs::write(root.join("mywall.png"), "x").unwrap();
        let mut doc = Doc::at(root.join("home"));
        doc.open(&plan).unwrap();
        let file = doc.map().unwrap().to_owned();
        let shelf = Shelf(root.join("made"));
        let from = doc.snapshot().unwrap();
        let which = Which::One(file);
        let made = shelf.whole_mod(&from, &which, Light::Draft, None, &|_, _| true);
        let made = made.map_err(|f| format!("{f:?}")).unwrap();
        let text = fs::read(made.folder.join("mod.txt")).unwrap();
        let summary = nxparse::mods::summary(&made.id, &text).unwrap();
        assert_eq!(summary.maps[0].0, "the_yard");
        assert!(made.folder.join("maps/map_the_yard/mywall.png").is_file());
        fs::remove_dir_all(root).unwrap();
    }
}
