use crate::doc::{Doc, Snapshot, disk, numbers::Inputs};
use crate::window::Waker;
use nxparse::{mods, vfs};
use nxrun::files::{COPY_FILE_MAX, plain_file, read_plain, real_dir, walk};
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant, SystemTime};

#[derive(Default, PartialEq)]
pub struct Sources {
    paths: BTreeMap<String, Vec<(PathBuf, u64, Option<SystemTime>)>>,
    archives: BTreeMap<PathBuf, (u64, Option<SystemTime>)>,
    pub folders: Vec<PathBuf>,
    pub issues: BTreeSet<String>,
    pub scripts: Vec<String>,
    pub needs: BTreeSet<String>,
    pub local: Vec<String>,
    pub data: Vec<Inputs>,
    pub before: BTreeMap<(&'static str, &'static str), f64>,
}

#[derive(Default, Clone, PartialEq, Eq)]
struct Request {
    game: Option<PathBuf>,
    folder: Option<PathBuf>,
    map: String,
    id: String,
    manifest: Arc<str>,
    gone: BTreeSet<String>,
    comes: BTreeMap<String, PathBuf>,
}

pub fn required(game: &Path, id: &str, manifest: &[u8]) -> Result<Vec<String>, String> {
    let base = game.join("mods");
    let order = real_dir(&base)
        .then(|| read_plain(&base.join("loadorder.txt"), 65536))
        .flatten()
        .unwrap_or_default();
    mods::required_order(id, manifest, &order, |name| {
        let path = base.join(name);
        if !real_dir(&base) || !real_dir(&path) {
            return None;
        }
        read_plain(&path.join("mod.txt"), 65536)
    })
    .map_err(|why| format!("{why}. Check {} or look in Get Mods.", base.display()))
}

impl Sources {
    pub fn for_plan(game: Option<PathBuf>, from: &Snapshot, map: &str, manifest: &str) -> Self {
        Self::load(&Request {
            game,
            folder: Some(from.folder.clone()),
            map: map.into(),
            id: from.id.clone(),
            manifest: manifest.into(),
            gone: from.gone.clone(),
            comes: from.comes.clone(),
        })
    }

    pub fn light_key(&self) -> u64 {
        let mut key = DefaultHasher::new();
        self.archives.hash(&mut key);
        for (name, files) in &self.paths {
            if name.ends_with(".png")
                && matches!(
                    name.rsplit_once('/'),
                    Some(("beside" | "data/mapskin" | "data/custom/mapskin", _))
                )
            {
                name.hash(&mut key);
                files.hash(&mut key);
            }
        }
        key.finish()
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.paths.keys().map(String::as_str)
    }

    pub fn shared_textures(&self) -> impl Iterator<Item = &str> {
        self.names().filter_map(|name| {
            let (folder, file) = name.rsplit_once('/')?;
            matches!(folder, "data/mapskin" | "data/custom/mapskin")
                .then(|| file.strip_suffix(".png"))?
        })
    }

    pub fn textures(&self) -> impl Iterator<Item = &str> {
        self.shared_textures().chain(
            self.names()
                .filter_map(|name| name.strip_prefix("beside/")?.strip_suffix(".png")),
        )
    }

    pub fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.paths
            .get(&path.to_ascii_lowercase())?
            .iter()
            .find_map(|(file, ..)| {
                let bytes = read_plain(file, COPY_FILE_MAX)?;
                nxparse::content::accept(path, &bytes, &[]).ok()?;
                Some(bytes)
            })
    }

    pub fn texture(&self, name: &str) -> Option<Vec<u8>> {
        ["beside", "data/custom/mapskin", "data/mapskin"]
            .iter()
            .find_map(|folder| self.read(&format!("{folder}/{name}.png")))
    }

    pub(super) fn picture(&self, path: &str) -> Result<Option<Vec<u8>>, String> {
        let key = path.to_ascii_lowercase();
        let Some((file, ..)) = self.paths.get(&key).and_then(|files| files.first()) else {
            return Ok(None);
        };
        let bytes = read_plain(file, COPY_FILE_MAX)
            .ok_or_else(|| format!("Cannot read {}.", file.display()))?;
        nxparse::content::accept(&key, &bytes, &[])
            .map_err(|_| format!("{} is not a supported picture.", file.display()))?;
        Ok(Some(bytes))
    }

    pub(super) fn map_picture(&self, name: &str) -> Result<Option<Vec<u8>>, String> {
        for folder in ["beside", "data/custom/mapskin", "data/mapskin"] {
            if let Some(bytes) = self.picture(&format!("{folder}/{name}.png"))? {
                return Ok(Some(bytes));
            }
        }
        Ok(None)
    }

    fn scan(
        &mut self,
        dir: &Path,
        id: &str,
        own: Option<&Request>,
        summary: Option<&mods::Summary>,
    ) {
        self.folders.push(dir.into());
        let mut found = Vec::new();
        let mut dirs = vec!["assets", "mapskin"];
        let beside = own
            .and_then(|r| r.map.rsplit_once('/').map(|m| m.0))
            .filter(|s| disk::is_plain(s));
        if own.is_some() {
            dirs.extend(["sky", "music"]);
            if own.is_some_and(|r| !r.map.is_empty() && !r.map.contains('/')) {
                for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    if name.to_ascii_lowercase().ends_with(".png")
                        && let Some(meta) = plain_file(&entry.path())
                    {
                        found.push((name, meta.len()));
                    }
                }
            }
        }
        dirs.extend(beside);
        for sub in dirs {
            let mut path = dir.to_owned();
            if !sub.split('/').all(|part| {
                path.push(part);
                real_dir(&path)
            }) {
                continue;
            }
            if let Err(why) = walk(&path, &format!("{sub}/"), 1, &mut found) {
                self.issues.insert(format!("{id} – {why}"));
                break;
            }
        }
        found.sort();
        for (file, _) in found {
            if own.is_some_and(|r| r.gone.contains(&file)) {
                continue;
            }
            let lower = file.to_ascii_lowercase();
            if !matches!(
                lower.rsplit_once('.').map(|p| p.1),
                Some("png" | "wav" | "ogg" | "mdx4" | "xskb" | "xska" | "script" | "txt")
            ) {
                continue;
            }
            let path = own
                .and_then(|r| r.comes.get(&file))
                .cloned()
                .unwrap_or_else(|| dir.join(&file));
            let Some(meta) = plain_file(&path) else {
                continue;
            };
            if own.is_some() && (lower.starts_with("music/") || lower.starts_with("sky/")) {
                self.local.push(file.clone());
            }
            let key = if !file.contains('/') {
                format!("beside/{lower}")
            } else if let Some((prefix, name)) = file.rsplit_once('/')
                && Some(prefix) == beside
            {
                if !lower.ends_with(".png") {
                    continue;
                }
                format!("beside/{}", name.to_ascii_lowercase())
            } else if let Ok(key) = vfs::place(id, &[], &file) {
                key
            } else {
                continue;
            };
            self.paths
                .entry(key)
                .or_default()
                .push((path, meta.len(), meta.modified().ok()));
        }
        if let Some(summary) = summary {
            self.needs.extend(summary.needs.iter().cloned());
            if summary.script {
                self.scripts.push(format!("{id}/{}", summary.main))
            }
            if own.is_none() && !summary.gamedata.is_empty() {
                let mut files = vec![];
                for file in &summary.gamedata {
                    if let Ok(path) = disk::inside(dir, file)
                        && let Some(data) = read_plain(&path, nxparse::gamedata::FILE_MAX as u64)
                    {
                        files.push(data)
                    }
                }
                self.data.push(Inputs {
                    id: id.into(),
                    files,
                });
            }
        }
    }

    fn load(request: &Request) -> Self {
        let mut out = Self::default();
        if let Some(game) = &request.game {
            for entry in std::fs::read_dir(game).into_iter().flatten().flatten() {
                let path = entry.path();
                if path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("dat"))
                    && let Some(meta) = plain_file(&path)
                {
                    out.archives
                        .insert(path, (meta.len(), meta.modified().ok()));
                }
            }
        }
        let Some(dir) = request.folder.as_deref() else {
            return out;
        };
        let summary = mods::summary(&request.id, request.manifest.as_bytes()).ok();
        out.scan(dir, &request.id, Some(request), summary.as_ref());
        let (Some(game), Some(summary)) = (&request.game, summary) else {
            return out;
        };
        let base = game.join("mods");
        if summary.requires.is_empty() {
            return out;
        }
        let ids = match required(game, &request.id, request.manifest.as_bytes()) {
            Ok(ids) => ids,
            Err(why) => {
                out.issues.insert(why);
                return out;
            }
        };
        for id in ids {
            let path = base.join(&id);
            let Some(summary) =
                read_plain(&path.join("mod.txt"), 65536).and_then(|m| mods::summary(&id, &m).ok())
            else {
                continue;
            };
            out.scan(&path, &id, None, Some(&summary));
        }
        for entries in out.paths.values_mut() {
            let first = usize::from(entries.first().is_some_and(|f| {
                f.0.starts_with(dir) || request.comes.values().any(|path| path == &f.0)
            }));
            entries[first..].reverse();
        }
        out.before = nxparse::gamedata::preview(out.data.iter().map(Inputs::group).collect());
        out
    }
}

#[derive(Default)]
pub struct Library {
    pub files: Arc<Sources>,
    request: Request,
    waiting: Option<mpsc::Receiver<Option<Arc<Sources>>>>,
    checked: Option<Instant>,
    pub version: u64,
}

impl Library {
    pub fn refresh(&mut self) {
        self.checked = None;
    }
    pub fn busy(&self) -> bool {
        self.checked.is_none() && self.waiting.is_some()
    }

    pub fn tick(&mut self, doc: &mut Doc, game: Option<&PathBuf>) -> bool {
        let manifest = if doc.is_open() {
            doc.text(disk::MANIFEST).ok().flatten().unwrap_or_default()
        } else {
            Arc::default()
        };
        let change = self.request.game.as_ref() != game
            || self.request.folder.as_deref() != doc.folder()
            || self.request.map != doc.map().unwrap_or_default()
            || self.request.manifest != manifest
            || &self.request.gone != doc.gone()
            || &self.request.comes != doc.comes();
        let mut changed = false;
        if change {
            self.request = Request {
                game: game.cloned(),
                folder: doc.folder().map(Path::to_owned),
                map: doc.map().unwrap_or_default().into(),
                id: doc.id(),
                manifest,
                gone: doc.gone().clone(),
                comes: doc.comes().clone(),
            };
            self.waiting = None;
            self.checked = None;
            self.files = Arc::default();
            changed = true;
        }
        if let Some(rx) = &self.waiting
            && let Ok(files) = rx.try_recv()
        {
            if let Some(files) = files {
                self.files = files;
                changed = true;
            }
            self.waiting = None;
            self.checked = Some(Instant::now());
        }
        if self.request.folder.is_some()
            && self.waiting.is_none()
            && self
                .checked
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(2))
        {
            let (tx, rx) = mpsc::channel();
            let request = self.request.clone();
            let old = self.files.clone();
            self.waiting = Some(rx);
            std::thread::spawn(move || {
                let files = Sources::load(&request);
                if tx.send((files != *old).then(|| Arc::new(files))).is_ok() {
                    Waker.wake()
                }
            });
        }
        if changed {
            self.version += 1
        }
        changed
    }
}

pub fn for_build(game: &Path, folder: &Path, id: &str, manifest: &str) -> Sources {
    for_map(game, folder, id, manifest, "")
}

pub(super) fn for_map(game: &Path, folder: &Path, id: &str, manifest: &str, map: &str) -> Sources {
    Sources::load(&Request {
        map: map.into(),
        game: Some(game.into()),
        folder: Some(folder.into()),
        id: id.into(),
        manifest: manifest.into(),
        ..Request::default()
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn required_files_follow_the_game_order_and_the_open_mod_wins() {
        let root = nxrun::files::Scratch(std::env::temp_dir().join(nxrun::files::unused()));
        let game = &root.0;
        let put = |file: &str, text: &[u8]| {
            let file = game.join(file);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        };
        let manifest = |name: &str, extra: &str| {
            format!("format = 1\nid = {name}\nversion = 1.2.0\ntitle = Test\n{extra}\n")
        };
        let mine = manifest("mine", "requires = base >= 1.2, pack");
        let folder = game.join("mine");
        put("mine/mod.txt", mine.as_bytes());
        put(
            "mods/base/mod.txt",
            manifest("base", "gamedata = gamedata/values.gd").as_bytes(),
        );
        put(
            "mods/base/gamedata/values.gd",
            b"[gun_shotgun]\ndamage = 22\n",
        );
        let missing = for_build(game, &folder, "mine", &mine);
        assert!(missing.issues.iter().any(|s| s.contains("pack")));
        put(
            "mods/pack/mod.txt",
            manifest("pack", "requires = library").as_bytes(),
        );
        put("mods/library/mod.txt", manifest("library", "").as_bytes());
        put("mods/loadorder.txt", b"library\npack\nbase\n");
        let colour = |n| {
            nxmap::Image {
                width: 1,
                height: 1,
                pixels: vec![[n, 0, 0, 255]],
            }
            .encode()
        };
        put("mods/library/mapskin/stone.png", &colour(1));
        put("mods/base/assets/data/mesh_item/test_snack.png", &colour(2));
        put("mods/pack/assets/data/mesh_item/test_snack.png", &colour(3));
        let files = for_build(game, &folder, "mine", &mine);
        assert!(files.issues.is_empty(), "{:?}", files.issues);
        assert_eq!(files.before.get(&("gun_shotgun", "damage")), Some(&22.));
        assert_eq!(files.texture("stone"), Some(colour(1)));
        assert_eq!(files.read("data/mesh_item/test_snack.png"), Some(colour(2)));
        put("mine/assets/data/mesh_item/TEST_SNACK.png", &colour(4));
        let files = for_build(game, &folder, "mine", &mine);
        let skin = "data/mesh_item/test_snack.png";
        assert_eq!(files.read(skin), Some(colour(4)));
        put("mine/assets/data/mesh_item/TEST_SNACK.png", b"incomplete");
        assert!(files.picture(skin).is_err());
        put("mine/assets/data/mesh_item/TEST_SNACK.png", &colour(5));
        assert_eq!(files.picture(skin), Ok(Some(colour(5))));
        put(
            "mods/library/mod.txt",
            manifest("library", "requires = pack").as_bytes(),
        );
        assert!(required(game, "mine", mine.as_bytes()).is_err());
        let mut extra = String::new();
        for i in 0..16 {
            let path = format!("gamedata/g{i}.gd");
            extra.push_str(&format!("gamedata = {path}\n"));
            put(
                &format!("mods/library/{path}"),
                b"[beast_brute]\nhealth=213\n",
            );
        }
        put(
            "mods/library/mod.txt",
            manifest("library", &extra).as_bytes(),
        );
        let files = for_build(game, &folder, "mine", &mine);
        assert_eq!(files.before.get(&("gun_shotgun", "damage")), Some(&22.));
        assert_eq!(files.before.get(&("beast_brute", "health")), Some(&213.));
        let newer = manifest("mine", "requires = base >= 2");
        assert!(
            required(game, "mine", newer.as_bytes())
                .unwrap_err()
                .contains("2.0.0")
        );
    }
}
