pub mod disk;
pub mod keeper;
pub mod manifest;
pub mod numbers;
pub mod starts;

use crate::plan::{Patch, Place, faces, rows};
use crate::settings;
use keeper::{Keeper, Left, Rescued, Unsaved, Work};
use manifest::{Manifest, MapRow};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

const STEPS: usize = 5000;
const TRAIL: usize = 256;
const FRAME: Duration = Duration::from_millis(10);
const GOES_ON: Duration = Duration::from_millis(1000);
const TOGETHER: Duration = Duration::from_secs(60);

#[derive(Clone, Debug)]
pub enum Body {
    Plan(Arc<Value>),
    Text(Arc<str>),
}

impl PartialEq for Body {
    fn eq(&self, other: &Body) -> bool {
        match (self, other) {
            (Body::Plan(a), Body::Plan(b)) => Arc::ptr_eq(a, b) || a == b,
            (Body::Text(a), Body::Text(b)) => a == b,
            _ => false,
        }
    }
}

impl Body {
    pub fn read(file: &str, text: &str) -> (Body, Option<String>) {
        let plain = |why| (Body::Text(text.into()), why);
        if !disk::is_plan(file) {
            return plain(None);
        }
        let clean = text.trim_start_matches('\u{feff}');
        match serde_json::from_str::<Value>(clean) {
            Ok(plan) if plan.is_object() => (Body::Plan(Arc::new(plan)), None),
            Ok(_) => plain(Some("a plan starts with { and ends with }".into())),
            Err(why) => plain(Some(why.to_string())),
        }
    }

    pub fn text(&self, base: Option<&str>) -> Result<String, String> {
        match self {
            Body::Text(text) => Ok(text.to_string()),
            Body::Plan(plan) => {
                let base = base.unwrap_or("{}\n");
                let clean = base.trim_start_matches('\u{feff}');
                let mark = &base[..base.len() - clean.len()];
                let mut text =
                    nxmap::rewrite(clean, plan).or_else(|_| nxmap::rewrite("{}\n", plan))?;
                if clean.contains("\r\n") && !clean.replace("\r\n", "").contains('\n') {
                    text = text.replace("\r\n", "\n").replace('\n', "\r\n");
                }
                text.insert_str(0, mark);
                Ok(text)
            }
        }
    }
}

#[derive(Clone, Default)]
struct Paper {
    body: Option<Body>,
    base: Option<Arc<str>>,
    layout: Option<Arc<str>>,
    saved: Option<Body>,
    fault: Option<String>,
    unsaved: bool,
    follows: bool,
    taken: Option<Instant>,
}

impl Paper {
    fn template(&self) -> Option<&str> {
        self.base.as_deref().or(self.layout.as_deref())
    }

    fn new(file: &str, text: Option<String>) -> Paper {
        let mut out = Paper::default();
        out.seen(file, text);
        out.set(out.saved.clone());
        out
    }

    fn seen(&mut self, file: &str, text: Option<String>) {
        (self.saved, self.fault) = match &text {
            Some(text) => {
                let (body, fault) = Body::read(file, text);
                (Some(body), fault)
            }
            None => (None, None),
        };
        if text.is_some() {
            self.layout = None;
        } else if self.base.is_some() {
            self.layout = self.base.take();
        }
        self.base = text.map(Into::into);
        self.unsaved = self.body != self.saved;
    }

    fn set(&mut self, body: Option<Body>) {
        self.unsaved = body != self.saved;
        self.follows = false;
        self.body = body;
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chosen {
    pasted: bool,
    pub places: Vec<Place>,
    pub sides: Vec<(Place, String)>,
}

enum Change {
    Plan(String, Arc<Patch>),
    Whole(String, Option<Body>, Option<Body>),
    Moved(Move),
    Comes(String, PathBuf),
    Gone(String, bool),
}

#[derive(Clone)]
struct Move {
    file: String,
    aside: PathBuf,
    comes: bool,
}

struct Step {
    turn: u64,
    words: String,
    map: Option<String>,
    map_id: Option<String>,
    changes: Vec<Change>,
    before: Chosen,
    after: Chosen,
    at: Instant,
    open: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Drift {
    pub from: Vec<Place>,
    pub places: Arc<[Place]>,
    pub by: [f64; 3],
}

#[derive(Debug, PartialEq)]
pub enum Fault {
    Changed(String),
    Failed(String),
}

struct Went {
    to: String,
    base: Option<Arc<str>>,
}

struct Past {
    row: MapRow,
    beside: Vec<String>,
}

pub struct Shift {
    pub title: String,
    pub from: String,
    pub to: String,
    pub both: bool,
}

fn folder_id(path: &Path) -> Result<[u64; 2], String> {
    let mut options = std::fs::File::options();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x02000000;
        options
            .access_mode(0)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS);
    }
    options
        .open(path)
        .and_then(|f| settings::identity(&f))
        .map_err(|e| format!("Cannot identify {}: {e}", path.display()))
}

#[derive(Default)]
struct Locks {
    places: BTreeSet<Place>,
    kinds: BTreeMap<&'static str, BTreeSet<String>>,
    things: bool,
}

fn lock_kind(place: Place, row: &Value) -> &str {
    match (place.list, rows::word(row, "kind")) {
        ("doors", "") => "closedoor",
        ("exit", "") => "button",
        (_, kind) => kind,
    }
}

pub struct Doc {
    opened: Option<[u64; 2]>,
    home: PathBuf,
    folder: Option<PathBuf>,
    manifest: Manifest,
    plans: Vec<String>,
    papers: BTreeMap<String, Paper>,
    map: Option<String>,
    map_id: Option<String>,
    pub(crate) cut: Option<crate::code::state::Cut>,
    pub(crate) followed: Option<String>,
    steps: Vec<Step>,
    at: usize,
    sketch: Option<Arc<Value>>,
    touched: Vec<Place>,
    drift: Drift,
    base: [f64; 3],
    chosen: Chosen,
    hidden: HashMap<String, BTreeSet<Place>>,
    locks: HashMap<String, Locks>,
    pub plane: Option<[f64; 3]>,
    version: u64,
    picks: u64,
    trail: VecDeque<(u64, Arc<Patch>, bool)>,
    lost: u64,
    travels: u64,
    turns: u64,
    shifts: Vec<Shift>,
    seconds: BTreeMap<String, String>,
    past: BTreeMap<String, Past>,
    went: BTreeMap<String, Went>,
    none: Arc<Value>,
    trouble: Option<String>,
    asides: usize,
    gone: BTreeSet<String>,
    away: BTreeMap<String, PathBuf>,
    comes: BTreeMap<String, PathBuf>,
    under: HashMap<PathBuf, PathBuf>,
    replaced: HashMap<PathBuf, PathBuf>,
    keeper: Keeper,
    pub lock: bool,
    slow: bool,
}

impl Default for Doc {
    fn default() -> Self {
        Doc::at(settings::data())
    }
}

impl Doc {
    pub fn at(home: PathBuf) -> Doc {
        Doc {
            home,
            opened: None,
            folder: None,
            manifest: Manifest::default(),
            plans: vec![],
            papers: BTreeMap::new(),
            map: None,
            map_id: None,
            cut: None,
            followed: None,
            steps: vec![],
            at: 0,
            sketch: None,
            touched: vec![],
            drift: Drift::default(),
            base: [0.0; 3],
            chosen: Chosen::default(),
            hidden: HashMap::new(),
            locks: HashMap::new(),
            plane: None,
            version: 1,
            picks: 1,
            trail: VecDeque::new(),
            lost: 0,
            travels: 0,
            turns: 0,
            shifts: vec![],
            seconds: BTreeMap::new(),
            past: BTreeMap::new(),
            went: BTreeMap::new(),
            none: Arc::new(Value::Null),
            trouble: None,
            asides: 0,
            gone: BTreeSet::new(),
            away: BTreeMap::new(),
            comes: BTreeMap::new(),
            under: HashMap::new(),
            replaced: HashMap::new(),
            keeper: Keeper::default(),
            lock: false,
            slow: false,
        }
    }

    pub fn shown(title: &str, plan: &str) -> Doc {
        let mut doc = Doc::at(PathBuf::new());
        let paper = Paper::new(disk::PLAN, Some(plan.into()));
        doc.papers.insert(disk::PLAN.into(), paper);
        doc.manifest.title = title.into();
        doc.manifest.maps.push(MapRow {
            title: title.into(),
            ..MapRow::default()
        });
        doc.plans.push(disk::PLAN.into());
        doc.turn_to(Some(disk::PLAN.into()));
        doc
    }

    fn copies(&self) -> PathBuf {
        self.home.join("copies")
    }

    fn rescue(&self) -> PathBuf {
        self.home.join("rescue")
    }

    pub fn left(&self) -> Vec<Left> {
        keeper::left(&self.rescue())
    }

    pub fn resumed(&self, left: Left) {
        self.keeper.retire(left, self.copies());
    }

    pub fn put_away(&self, left: Left) {
        left.put_away(&self.copies());
    }

    pub fn open(&mut self, path: &Path) -> Result<(), String> {
        self.open_found(disk::find(path)?)
    }

    pub fn open_found(&mut self, found: disk::Found) -> Result<(), String> {
        let opened = folder_id(&found.folder)?;
        let text = disk::read(&found.folder.join(disk::MANIFEST))?;
        self.close();
        if !self.keeper.runs() {
            self.keeper = Keeper::new(self.rescue());
        }
        if text.is_some() {
            let paper = Paper::new(disk::MANIFEST, text);
            self.papers.insert(disk::MANIFEST.into(), paper);
        }
        self.opened = Some(opened);
        self.folder = Some(found.folder);
        self.read_manifest();
        if let Some(plan) = found.plan {
            if !self.plans.contains(&plan) {
                let name = plan.rsplit('/').next().unwrap_or(&plan);
                self.manifest.maps.push(MapRow {
                    title: name.into(),
                    ..MapRow::default()
                });
                self.plans.push(plan.clone());
            }
            if self.folder().is_some_and(|f| f.join(&plan).exists()) {
                self.open_map(&plan)?;
            }
        } else if let Some(folder) = &self.folder {
            let there = |file: &&String| folder.join(file.as_str()).is_file();
            if let Some(first) = self.plans.iter().find(there).cloned() {
                self.open_map(&first)?;
            }
        }
        self.watch();
        Ok(())
    }

    pub fn close(&mut self) {
        self.keeper.done();
        self.keeper.watch(vec![]);
        let version = self.version;
        let keeper = std::mem::take(&mut self.keeper);
        *self = Doc {
            keeper,
            version: version + 1,
            picks: self.picks + 1,
            turns: self.turns + 1,
            ..Doc::at(std::mem::take(&mut self.home))
        };
    }

    pub fn end(&mut self) {
        self.keeper.done();
        self.keeper.end();
    }

    pub fn is_open(&self) -> bool {
        self.folder.is_some()
    }

    pub fn folder(&self) -> Option<&Path> {
        self.folder.as_deref()
    }

    pub fn title(&self) -> String {
        let folder = self.folder.as_ref().and_then(|f| f.file_name());
        if self.manifest.title.is_empty() {
            folder.unwrap_or_default().to_string_lossy().into_owned()
        } else {
            self.manifest.title.clone()
        }
    }

    pub fn id(&self) -> String {
        if self.manifest.id.is_empty() {
            let folder = self.folder.as_ref().and_then(|f| f.file_name());
            disk::id_of(&folder.unwrap_or_default().to_string_lossy())
        } else {
            self.manifest.id.clone()
        }
    }

    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    pub fn set(
        &mut self,
        words: &str,
        section: &str,
        key: &str,
        value: &str,
    ) -> Result<(), String> {
        let Some(text) = self.text(disk::MANIFEST)? else {
            return Err("There is no mod.txt here yet.".into());
        };
        let new = manifest::set(&text, section, key, value);
        if key == "title"
            && let Some(id) = section.strip_prefix("map ")
        {
            return self.put_manifest(&format!("{words} of {id}"), true, &new);
        }
        self.put_manifest(words, false, &new)
    }

    pub fn put_manifest(&mut self, words: &str, goes_on: bool, new: &str) -> Result<(), String> {
        let good = |text: &str| {
            let id = manifest::read(text).id;
            nxparse::mods::summary(&id, text.as_bytes()).map(|_| ())
        };
        let old = self.text(disk::MANIFEST)?;
        if let Err(why) = good(new)
            && old.is_some_and(|old| good(&old).is_ok())
        {
            return Err(format!("Not changed: {why}"));
        }
        self.write(words, goes_on, disk::MANIFEST, new)
    }

    pub fn maps(&self) -> impl Iterator<Item = (&MapRow, &str)> {
        let files = self.plans.iter().map(String::as_str);
        self.manifest.maps.iter().zip(files)
    }

    pub(crate) fn plan_links<'a>(
        &self,
        sources: impl Iterator<Item = &'a str>,
    ) -> BTreeMap<String, String> {
        let mut links = BTreeMap::new();
        if self.plans.len() < 2 {
            return links;
        }
        let path = |file: &str| disk::inside(self.folder()?, file).ok()?.canonicalize().ok();
        let plans = sources.filter(|f| self.plan_of(f).is_some());
        let targets: BTreeMap<_, _> = plans.filter_map(|f| Some((path(f)?, f))).collect();
        if !targets.is_empty() {
            for file in &self.plans {
                if !self.is_touched(file)
                    && let Some(target) = path(file).and_then(|p| targets.get(&p))
                    && file != *target
                {
                    links.insert(file.clone(), (*target).into());
                }
            }
        }
        links
    }

    pub fn map(&self) -> Option<&str> {
        self.map.as_deref()
    }

    pub fn map_row(&self) -> Option<&MapRow> {
        let map = self.map()?;
        self.row_index(map, self.map_id.as_deref())
            .and_then(|i| self.manifest.maps.get(i))
    }

    pub fn row_index(&self, file: &str, id: Option<&str>) -> Option<usize> {
        let matches = |(row, path): (&MapRow, &str)| path == file && Some(row.id.as_str()) == id;
        self.maps()
            .position(matches)
            .or_else(|| self.plans.iter().position(|p| p == file))
    }

    pub fn select_row(&mut self, id: Option<String>) {
        self.map_id = id;
    }

    pub fn open_map(&mut self, file: &str) -> Result<(), String> {
        self.plan_in(file)?;
        self.turn_to(Some(file.into()));
        Ok(())
    }

    fn turn_to(&mut self, map: Option<String>) {
        self.sketch = None;
        self.touched.clear();
        self.drift = Drift::default();
        self.base = [0.0; 3];
        self.map_id = None;
        self.map = map;
        self.plane = None;
        self.chosen = Chosen::default();
        self.picks += 1;
        self.version += 1;
        self.trail.clear();
        self.lost = self.version;
    }

    fn load(&mut self, file: &str) -> Result<(), String> {
        let Some(folder) = &self.folder else {
            return Err("No mod is open.".into());
        };
        if !self.papers.contains_key(file) {
            let text = disk::read(&disk::inside(folder, file)?)?;
            self.papers.insert(file.into(), Paper::new(file, text));
            self.watch();
        }
        Ok(())
    }

    fn watch(&self) {
        if let Some(folder) = &self.folder {
            let usual = self.manifest.maps.iter().flat_map(disk::places);
            let all = self.papers.keys().cloned().chain(usual);
            let all = all.map(|f| (folder.join(&f), f)).map(|(path, f)| (f, path));
            self.keeper.watch(all.collect());
        }
    }

    pub fn check_plans(&self, text: &str, removed: impl Fn(&str) -> bool) -> Result<(), String> {
        let Some(folder) = self.folder() else {
            return Ok(());
        };
        let there = |name: &str| {
            !removed(name)
                && !self.gone.contains(name)
                && self
                    .papers
                    .get(name)
                    .map_or_else(|| folder.join(name).is_file(), |p| p.body.is_some())
        };
        let (manifest, files) = disk::maps(text, &|_| None, &there);
        for (row, file) in manifest.maps.iter().zip(files) {
            if let Some((_, old)) = self.maps().find(|m| m.0.id == row.id)
                && file != old
            {
                return Err(format!(
                    "Cannot remove the map. {} would open {file} instead of {old}.",
                    row.title
                ));
            }
        }
        Ok(())
    }

    fn read_manifest(&mut self) {
        let (Some(folder), Some(paper)) = (&self.folder, self.papers.get(disk::MANIFEST)) else {
            return;
        };
        let Some(Body::Text(text)) = &paper.body else {
            return;
        };
        let there = |file: &str| match self.papers.get(file) {
            Some(paper) => paper.body.is_some(),
            None => folder.join(file).is_file(),
        };
        let known = |map: &MapRow| {
            let mut rows = self.manifest.maps.iter();
            let before = rows
                .clone()
                .position(|m| m.dir == map.dir && m.id == map.id)
                .or_else(|| rows.position(|m| m.dir == map.dir));
            before.and_then(|i| self.plans.get(i).cloned())
        };
        let (mut manifest, mut plans) = disk::maps(text, &known, &there);
        let loose = self.manifest.maps.iter().position(|m| m.id.is_empty());
        if let Some((row, plan)) =
            loose.and_then(|i| Some((self.manifest.maps.get(i)?, self.plans.get(i)?)))
        {
            manifest.maps.push(row.clone());
            plans.push(plan.clone());
        }
        for (row, plan) in self.manifest.maps.iter().zip(&self.plans) {
            if !plans.contains(plan) {
                let past = Past {
                    row: row.clone(),
                    beside: self.plans.clone(),
                };
                self.past.insert(plan.clone(), past);
            }
        }
        self.past.retain(|plan, _| !plans.contains(plan));
        (self.manifest, self.plans) = (manifest, plans);
    }

    fn heir(&self, folder: &Path, from: &str, past: &Past) -> Option<usize> {
        let paper = self.papers.get(from).filter(|p| p.body.is_some())?;
        let gone = !folder.join(from).is_file();
        let rank = |(i, (row, to)): (usize, (&MapRow, &String))| {
            let taken = self.papers.get(to).is_some_and(|p| p.unsaved);
            if past.beside.contains(to) || taken {
                return None;
            }
            if self.went.get(to).is_some_and(|w| w.to == from) {
                return Some((0, i));
            }
            let there = disk::read(&folder.join(to)).ok()??;
            if paper.base.as_deref() == Some(&*there) {
                return Some((1, i));
            }
            let same = [row.id == past.row.id, row.title == past.row.title];
            let at = same.iter().position(|s| *s && gone)?;
            Some((2 + at, i))
        };
        let maps = self.manifest.maps.iter().zip(&self.plans).enumerate();
        maps.filter_map(rank).min().map(|m| m.1)
    }

    fn follow_maps(&mut self) {
        let Some(folder) = self.folder.clone().filter(|_| !self.past.is_empty()) else {
            return;
        };
        let before = self.shifts.len();
        for (from, past) in std::mem::take(&mut self.past) {
            let Some(i) = self.heir(&folder, &from, &past) else {
                self.past.insert(from, past);
                continue;
            };
            let to = self.plans[i].clone();
            let went = Went {
                to: to.clone(),
                base: self.papers.get(&from).and_then(|p| p.base.clone()),
            };
            self.rename(&from, &to);
            self.went.insert(from.clone(), went);
            if !folder.join(&to).is_file() {
                let _ = self.see(&to);
            } else if let Some(before) = self.went.remove(&to)
                && let Some(paper) = self.papers.get_mut(&to)
            {
                paper.seen(&to, before.base.map(|b| b.to_string()));
            }
            self.shifts.push(Shift {
                title: self.manifest.maps[i].title.clone(),
                from,
                to,
                both: false,
            });
        }
        if self.shifts.len() > before {
            self.watch();
        }
    }

    pub fn is_loose(&self, file: &str) -> bool {
        let own = self.map() == Some(file) || self.past.contains_key(file);
        own && !self.plans.iter().any(|p| p == file) && self.plan_of(file).is_some()
    }

    fn plan_of(&self, file: &str) -> Option<&Arc<Value>> {
        match self.papers.get(file)?.body.as_ref()? {
            Body::Plan(plan) => Some(plan),
            Body::Text(_) => None,
        }
    }

    pub fn kept(&self) -> &Arc<Value> {
        let kept = self.map.as_ref().and_then(|m| self.plan_of(m));
        kept.unwrap_or(&self.none)
    }

    pub fn plan(&self) -> &Arc<Value> {
        self.sketch.as_ref().unwrap_or(self.kept())
    }

    pub fn row(&self, place: &Place) -> Option<&Value> {
        rows::row(self.plan(), place)
    }

    pub fn text(&mut self, file: &str) -> Result<Option<Arc<str>>, String> {
        self.load(file)?;
        let paper = self.papers.get(file);
        match paper.and_then(|p| Some((p.body.as_ref()?, p.template()))) {
            None => Ok(None),
            Some((Body::Text(text), _)) => Ok(Some(text.clone())),
            Some((plan, base)) => Ok(Some(plan.text(base)?.into())),
        }
    }

    pub fn health_after(&mut self, earlier: &[numbers::Inputs]) -> BTreeMap<&'static str, f64> {
        let manifest = self.text(disk::MANIFEST).ok().flatten();
        let id = self
            .manifest
            .id
            .split('#')
            .next()
            .unwrap_or_default()
            .trim();
        let id = id.to_owned();
        let Some(summary) = manifest.and_then(|m| nxparse::mods::summary(&id, m.as_bytes()).ok())
        else {
            return BTreeMap::new();
        };
        let read = |file: &String| {
            if !self.papers.contains_key(file) {
                let path = disk::inside(self.folder()?, file).ok()?;
                let meta = path.metadata().ok()?;
                if !meta.is_file() || meta.len() > nxparse::gamedata::FILE_MAX as u64 {
                    return None;
                }
            }
            self.text(file).ok().flatten()
        };
        let files: Vec<_> = summary.gamedata.iter().map(read).collect();
        let mut groups: Vec<_> = earlier.iter().map(numbers::Inputs::group).collect();
        groups.push((
            &id,
            files
                .iter()
                .map(|f| f.as_ref().map(|s| s.as_bytes()))
                .collect(),
        ));
        nxparse::gamedata::health(groups)
    }

    pub fn plan_in(&mut self, file: &str) -> Result<Arc<Value>, String> {
        self.load(file)?;
        if let Some(plan) = self.plan_of(file) {
            return Ok(plan.clone());
        }
        let fault = self.papers.get(file).and_then(|p| p.fault.as_ref());
        Err(match fault {
            Some(why) => format!("{file} cannot be read as a plan: {why}"),
            None => format!("There is no {file} yet."),
        })
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn since(&self) -> u64 {
        self.lost
    }

    pub fn change<R>(&mut self, words: &str, f: impl FnOnce(&mut Value) -> R) -> R {
        self.change_plan(words, false, f)
    }

    pub fn change_on<R>(&mut self, words: &str, f: impl FnOnce(&mut Value) -> R) -> R {
        self.change_plan(words, true, f)
    }

    fn change_plan<R>(&mut self, words: &str, goes_on: bool, f: impl FnOnce(&mut Value) -> R) -> R {
        let mut next = Value::clone(self.kept());
        let out = f(&mut next);
        if let Some(map) = self.map.clone() {
            self.commit(
                words,
                goes_on,
                vec![(map, Some(Body::Plan(Arc::new(next))))],
            );
        }
        out
    }

    pub fn change_in(
        &mut self,
        words: &str,
        files: &[String],
        mut f: impl FnMut(&mut Value) -> usize,
    ) -> Result<usize, String> {
        let (mut all, mut count) = (vec![], 0);
        for file in files {
            let mut plan = Value::clone(&*self.plan_in(file)?);
            let changed = f(&mut plan);
            if changed > 0 {
                all.push((file.clone(), Some(Body::Plan(Arc::new(plan)))));
                count += changed;
            }
        }
        self.commit(words, false, all);
        Ok(count)
    }

    pub fn write(
        &mut self,
        words: &str,
        goes_on: bool,
        file: &str,
        text: &str,
    ) -> Result<(), String> {
        self.write_all(words, goes_on, &[(file, Some(text))])
    }

    pub fn write_all(
        &mut self,
        words: &str,
        goes_on: bool,
        files: &[(&str, Option<&str>)],
    ) -> Result<(), String> {
        self.write_with(words, goes_on, files, vec![])
    }

    fn aside(&mut self, file: &str) -> Result<PathBuf, String> {
        let folder = self.folder.as_ref().ok_or("No mod is open.")?;
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        let now = now.unwrap_or_default().as_millis();
        self.asides += 1;
        let name = format!("{now:013}-{}", self.asides);
        let copies = self.copies().join(copies_of(folder)).join("files");
        Ok(copies
            .join(name)
            .join(Path::new(file).file_name().unwrap_or_default()))
    }

    pub fn bring(
        &mut self,
        words: &str,
        files: &[(&str, Option<&str>)],
        bring: &[(String, PathBuf)],
        take: &[String],
    ) -> Result<(), String> {
        let folder = self.folder.clone().ok_or("No mod is open.")?;
        let mut moves = vec![];
        for (file, from) in bring {
            if self.gone.contains(file) {
                moves.push(Change::Gone(file.clone(), false));
            }
            let there = disk::inside(&folder, file)?.exists();
            let aside = self.aside(file)?;
            let put = |to: &Path| {
                std::fs::create_dir_all(to.parent().unwrap_or(to))?;
                std::fs::copy(from, to)
            };
            put(&aside).map_err(|why| format!("{} cannot be read: {why}", from.display()))?;
            let file = file.clone();
            moves.push(if there {
                Change::Comes(file, aside)
            } else {
                let comes = true;
                Change::Moved(Move { file, aside, comes })
            });
        }
        let mut files = files.to_vec();
        for file in take {
            if self.load(file).is_ok() {
                files.push((file, None));
            } else {
                disk::inside(&folder, file)?;
                moves.push(Change::Gone(file.clone(), true));
            }
        }
        self.write_with(words, false, &files, moves)?;
        self.trouble.take().map_or(Ok(()), Err)
    }

    fn write_with(
        &mut self,
        words: &str,
        goes_on: bool,
        files: &[(&str, Option<&str>)],
        moves: Vec<Change>,
    ) -> Result<(), String> {
        let mut all = vec![];
        for (file, text) in files {
            self.load(file)?;
            let body = text.map(|text| Body::read(file, text));
            if let Some((_, Some(why))) = &body {
                return Err(format!("{file} cannot be read as a plan: {why}"));
            }
            all.push(((*file).to_owned(), body.map(|b| b.0)));
        }
        self.commit_with(words, goes_on, all, moves);
        Ok(())
    }

    pub fn join(&mut self, file: &str, text: &str) -> Result<(), String> {
        self.load(file)?;
        let old = self.papers.get(file).and_then(|p| p.body.clone());
        let new = Some(Body::Text(text.into()));
        if old != new && self.at == self.steps.len() {
            self.lay(file, new.clone());
            if let Some(step) = self.steps.last_mut() {
                step.changes.push(Change::Whole(file.into(), old, new));
            }
            self.keep_safe();
        }
        Ok(())
    }

    pub fn rename_in(&mut self, file: &str, text: &str) -> Result<(), String> {
        let own = self.is_touched(file);
        self.join(file, text)?;
        if let Some(paper) = self.papers.get_mut(file) {
            paper.follows = !own;
        }
        Ok(())
    }

    pub fn derive(&mut self, file: &str, text: &str) -> Result<(), String> {
        self.load(file)?;
        let new = Some(Body::Text(text.into()));
        if self.papers.get(file).is_some_and(|p| p.body != new) {
            self.lay(file, new);
            self.keep_safe();
        }
        Ok(())
    }

    pub(crate) fn applied_here(&self, turn: u64) -> bool {
        self.steps[..self.at]
            .iter()
            .rev()
            .any(|s| s.turn == turn && s.map == self.map)
    }

    pub fn travels(&self) -> u64 {
        self.travels
    }

    pub fn turns(&self) -> u64 {
        self.turns
    }

    pub fn files(&self) -> impl Iterator<Item = &str> {
        let there = self.papers.iter().filter(|p| p.1.body.is_some());
        there.map(|p| p.0.as_str())
    }

    fn commit(&mut self, words: &str, goes_on: bool, all: Vec<(String, Option<Body>)>) {
        self.commit_with(words, goes_on, all, vec![]);
    }

    fn commit_with(
        &mut self,
        words: &str,
        goes_on: bool,
        all: Vec<(String, Option<Body>)>,
        moves: Vec<Change>,
    ) {
        self.drop_sketch();
        let mut changes = moves;
        for (file, body) in all {
            let old = self.papers.get(&file).and_then(|p| p.body.clone());
            if old == body {
                continue;
            }
            changes.push(match (&old, &body) {
                (Some(Body::Plan(a)), Some(Body::Plan(b))) => {
                    Change::Plan(file, Arc::new(Patch::between(a, b)))
                }
                _ => Change::Whole(file, old, body),
            });
        }
        if changes.is_empty() {
            return;
        }
        self.turns += 1;
        let before = self.chosen.clone();
        let plan = changes
            .iter()
            .any(|c| matches!(c, Change::Plan(file, _) if self.map() == Some(file)));
        let old = plan.then(|| (self.kept().clone(), self.version));
        self.go(&changes, true);
        let last = self.at.checked_sub(1).and_then(|i| self.steps.get_mut(i));
        if let Some(last) = last.filter(|s| {
            goes_on
                && s.open
                && s.words == words
                && s.map == self.map
                && s.map_id == self.map_id
                && s.at.elapsed() < GOES_ON
        }) {
            for change in changes {
                match (last.changes.last_mut(), change) {
                    (Some(Change::Whole(a, _, is)), Change::Whole(b, _, new)) if *a == b => {
                        *is = new
                    }
                    (_, change) => last.changes.push(change),
                }
            }
            last.after = self.chosen.clone();
            last.at = Instant::now();
        } else {
            self.steps.truncate(self.at);
            self.steps.push(Step {
                turn: self.turns,
                words: words.into(),
                map: self.map.clone(),
                map_id: self.map_id.clone(),
                changes,
                before,
                after: self.chosen.clone(),
                at: Instant::now(),
                open: goes_on,
            });
            if self.steps.len() > STEPS {
                self.steps.remove(0);
            }
        }
        self.at = self.steps.len();
        if let Some((plan, version)) = old {
            crate::code::state::follow(self, &plan, version);
        }
        self.follow_maps();
        self.keep_safe();
    }

    fn go(&mut self, changes: &[Change], forward: bool) {
        let mut turned: Vec<&Change> = changes.iter().collect();
        if !forward {
            turned.reverse();
        }
        for change in turned {
            match change {
                Change::Plan(file, patch) => {
                    let Some(plan) = self.plan_of(file) else {
                        continue;
                    };
                    let mut plan = Value::clone(plan);
                    patch.apply(&mut plan, forward);
                    self.lay(file, Some(Body::Plan(Arc::new(plan))));
                    if let Some(locks) = self.locks.get_mut(file) {
                        let old = std::mem::take(&mut locks.places);
                        locks
                            .places
                            .extend(old.into_iter().filter_map(|p| patch.follow(p, forward)));
                    }
                    if let Some(hidden) = self.hidden.get_mut(file) {
                        let old = std::mem::take(hidden);
                        hidden.extend(old.into_iter().filter_map(|p| patch.follow(p, forward)));
                    }
                    if self.map.as_ref() == Some(file) {
                        self.follow(patch, forward);
                    }
                }
                Change::Whole(file, was, is) => {
                    let body = if forward { is } else { was };
                    self.lay(file, body.clone());
                    if self.map.as_ref() == Some(file) {
                        let there = matches!(body, Some(Body::Plan(_)));
                        self.turn_to(there.then(|| file.clone()));
                    }
                }
                Change::Moved(m) => self.shift_file(m, m.comes == forward),
                Change::Comes(file, aside) if forward => {
                    if let Some(under) = self.comes.insert(file.clone(), aside.clone()) {
                        self.under.insert(aside.clone(), under);
                    }
                }
                Change::Comes(file, aside) => {
                    if self.comes.get(file) == Some(aside) {
                        self.comes.remove(file);
                    } else {
                        self.put_back(file, aside);
                    }
                    if let Some(under) = self.under.remove(aside) {
                        self.comes.insert(file.clone(), under);
                    }
                }
                Change::Gone(file, on) if *on == forward => {
                    self.gone.insert(file.clone());
                }
                Change::Gone(file, _) => {
                    if !self.gone.remove(file)
                        && let Some(aside) = self.away.remove(file)
                    {
                        let file = file.clone();
                        let comes = true;
                        self.shift_file(&Move { file, aside, comes }, comes);
                    }
                }
            }
        }
        if changes
            .iter()
            .any(|c| matches!(c, Change::Whole(f, ..) if f == disk::MANIFEST))
        {
            self.read_manifest();
        }
    }

    fn put_back(&mut self, file: &str, aside: &Path) {
        let shift = |aside: PathBuf, comes| Move {
            file: file.into(),
            aside,
            comes,
        };
        self.shift_file(&shift(aside.into(), false), false);
        if let Some(old) = self.replaced.remove(aside) {
            self.shift_file(&shift(old, true), true);
        }
    }

    fn put_in(&mut self, folder: &Path, file: &str, new: &Path) -> Result<(), String> {
        let place = disk::inside(folder, file)?;
        let failed = |why| format!("{file} cannot be replaced: {why}");
        if place.exists() {
            let old = self.aside(file)?;
            settings::shift(&place, &old).map_err(failed)?;
            if let Err(why) = settings::shift(new, &place) {
                let _ = settings::shift(&old, &place);
                return Err(failed(why));
            }
            self.replaced.insert(new.into(), old);
        } else {
            settings::shift(new, &place).map_err(failed)?;
        }
        self.comes.remove(file);
        Ok(())
    }

    fn shift_file(&mut self, m: &Move, comes: bool) {
        let Some(folder) = &self.folder else {
            return;
        };
        let place = folder.join(&m.file);
        let (from, to) = if comes {
            (&m.aside, &place)
        } else {
            (&place, &m.aside)
        };
        let done = if to.exists() {
            Err(std::io::ErrorKind::AlreadyExists.into())
        } else {
            settings::shift(from, to)
        };
        if let Err(why) = done {
            self.trouble = Some(format!("{} cannot be moved: {why}", m.file));
        }
    }

    fn lay(&mut self, file: &str, body: Option<Body>) {
        self.papers.entry(file.into()).or_default().set(body);
    }

    fn follow(&mut self, patch: &Arc<Patch>, forward: bool) {
        self.touched.clear();
        self.version += 1;
        self.trail.push_back((self.version, patch.clone(), forward));
        if self.trail.len() > TRAIL
            && let Some((old, ..)) = self.trail.pop_front()
        {
            self.lost = old;
        }
        let to = |p: &Place| {
            let whole = patch.follow(*p, forward);
            whole.or_else(|| {
                p.part
                    .and_then(|_| patch.follow(Place { part: None, ..*p }, forward))
            })
        };
        let Chosen {
            places,
            sides,
            pasted,
        } = std::mem::take(&mut self.chosen);
        self.chosen.pasted = pasted;
        self.chosen.places = places.iter().filter_map(to).collect();
        let side = |(p, name): (Place, String)| Some((to(&p)?, name));
        self.chosen.sides = sides.into_iter().filter_map(side).collect();
        if self.locked() {
            self.set_chosen(self.chosen.clone());
        }
        self.picks += 1;
    }

    pub fn now(&self, place: Place, since: u64) -> Option<Place> {
        if since < self.lost {
            return None;
        }
        let later = self.trail.iter().filter(|t| t.0 > since);
        later.into_iter().try_fold(place, |p, t| t.1.follow(p, t.2))
    }

    pub fn back_to_text(&mut self, step: &str, file: &str, text: &str) -> bool {
        for (count, prior) in self.steps[..self.at].iter().rev().enumerate() {
            if !prior.open || prior.words != step || prior.map != self.map {
                return false;
            }
            let Some(Change::Whole(name, before, _)) = prior.changes.first() else {
                return false;
            };
            if name != file {
                return false;
            }
            let old = match before {
                Some(Body::Text(words)) => words.trim_end(),
                None => "",
                _ => return false,
            };
            if old == text {
                for _ in 0..=count {
                    self.undo();
                }
                return true;
            }
        }
        false
    }

    pub fn undo(&mut self) -> Option<String> {
        if self.sketch.is_some() {
            self.drop_sketch();
            return None;
        }
        self.at = self.at.checked_sub(1)?;
        self.travel(self.at, false)
    }

    pub fn redo(&mut self) -> Option<String> {
        self.drop_sketch();
        let at = self.at;
        self.steps.get(at)?;
        self.at += 1;
        self.travel(at, true)
    }

    fn travel(&mut self, at: usize, forward: bool) -> Option<String> {
        self.travels += 1;
        self.turns += 1;
        let mut steps = std::mem::take(&mut self.steps);
        for step in steps.iter_mut().rev().take_while(|s| s.open) {
            step.open = false;
        }
        if let Some(step) = steps
            .get_mut(at)
            .filter(|s| !forward && s.map == self.map && s.map_id == self.map_id)
        {
            step.after = self.chosen.clone();
        }
        let step = steps.get(at);
        if let Some(step) = step {
            if step.map != self.map && step.map.as_ref().is_some_and(|m| self.plan_of(m).is_some())
            {
                self.turn_to(step.map.clone());
            }
            self.go(&step.changes, forward);
            if step.map == self.map {
                self.map_id.clone_from(&step.map_id);
                let chosen = if forward { &step.after } else { &step.before };
                self.set_chosen(chosen.clone());
            }
        }
        let words = step.map(|s| s.words.clone());
        self.steps = steps;
        self.follow_maps();
        self.keep_safe();
        words
    }

    pub fn undo_words(&self) -> Option<&str> {
        let last = self.steps.get(self.at.checked_sub(1)?)?;
        Some(&last.words)
    }

    pub fn redo_words(&self) -> Option<&str> {
        Some(&self.steps.get(self.at)?.words)
    }

    pub fn sketch(&mut self, touched: &[Place], f: impl FnOnce(&mut Value)) {
        if self.map.is_some() {
            let mut plan = Value::clone(self.kept());
            f(&mut plan);
            self.touched = rows::with_needing(&plan, touched);
            self.sketch = Some(Arc::new(plan));
            self.version += 1;
        }
    }

    pub fn touched(&self) -> &[Place] {
        &self.touched
    }

    pub fn slide(&mut self, by: [f64; 3]) {
        self.slide_and(by, |_| ());
    }

    pub fn slide_and(&mut self, by: [f64; 3], then: impl FnOnce(&mut Value)) {
        let same = self.drift.from == self.chosen.places;
        if self.sketch.is_none() || !same {
            let places = self.with_inside(self.chosen(), &[]);
            if !same || *self.drift.places != places {
                self.drift = Drift {
                    from: self.chosen.places.clone(),
                    places: places.into(),
                    by: [0.0; 3],
                };
                self.base = [0.0; 3];
                self.slow = false;
            }
        }
        let to = [0, 1, 2].map(|i| self.base[i] + by[i]);
        if self.drift.by == to {
            return;
        }
        let places = self.drift.places.clone();
        let lock = self.lock && !self.slow;
        let since = Instant::now();
        let attached = !self.chosen.pasted;
        self.sketch(&[], |plan| {
            rows::shift_rows(plan, &places, by, lock, attached);
            then(plan);
        });
        self.slow |= lock && since.elapsed() > FRAME;
        self.drift.by = to;
    }

    pub fn drift(&self) -> &Drift {
        &self.drift
    }

    pub fn is_sketch(&self) -> bool {
        self.sketch.is_some()
    }

    pub fn keep(&mut self, words: &str) {
        self.keep_plan(words, false);
    }

    pub fn keep_on(&mut self, words: &str) {
        self.keep_plan(words, true);
    }

    fn keep_plan(&mut self, words: &str, goes_on: bool) {
        if let (Some(mut sketch), Some(map)) = (self.sketch.take(), self.map.clone()) {
            if std::mem::take(&mut self.slow) && self.drift.from == self.chosen.places {
                let by = [0, 1, 2].map(|i| self.drift.by[i] - self.base[i]);
                let few = faces::Few::new(self.kept(), &self.drift.places);
                let plan = Arc::make_mut(&mut sketch);
                faces::hold(&few, plan, &self.drift.places, by);
            }
            self.base = self.drift.by;
            self.version += 1;
            let touched = std::mem::take(&mut self.touched);
            self.commit(words, goes_on, vec![(map, Some(Body::Plan(sketch)))]);
            self.touched = touched;
        }
    }

    pub fn drop_sketch(&mut self) {
        self.touched.clear();
        if self.sketch.take().is_some() {
            self.drift.by = self.base;
            self.version += 1;
        }
    }

    pub fn chosen(&self) -> &[Place] {
        &self.chosen.places
    }

    pub fn chosen_sides(&self) -> &[(Place, String)] {
        &self.chosen.sides
    }

    pub fn is_chosen(&self, place: &Place) -> bool {
        self.chosen.places.contains(place)
    }

    pub fn picks(&self) -> u64 {
        self.picks
    }

    fn set_chosen(&mut self, mut chosen: Chosen) {
        let plan = self.kept();
        chosen
            .places
            .retain(|p| self.pickable(*p) && rows::row(plan, p).is_some());
        chosen
            .sides
            .retain(|s| self.pickable(s.0) && rows::row(plan, &s.0).is_some());
        if chosen != self.chosen {
            self.chosen = chosen;
            self.picks += 1;
        }
    }

    pub fn with_inside(&self, all: &[Place], but: &[Place]) -> Vec<Place> {
        if self.chosen.pasted {
            all.to_vec()
        } else {
            rows::with_inside(self.kept(), all, but)
        }
    }

    pub fn copy_selection(&self) -> rows::Rows {
        if self.chosen.pasted {
            rows::selected(self.kept(), self.chosen())
        } else {
            rows::copies(self.kept(), self.chosen())
        }
    }

    pub fn choose_pasted(&mut self, all: &[Place]) {
        self.choose(all);
        self.chosen.pasted = all.iter().any(|p| p.list == "rooms");
    }

    pub fn choose(&mut self, all: &[Place]) {
        let mut places: Vec<Place> = vec![];
        for place in all {
            if !places.contains(place) {
                places.push(*place);
            }
        }
        self.set_chosen(Chosen {
            pasted: false,
            places,
            sides: vec![],
        });
    }

    pub fn choose_sides(&mut self, all: &[(Place, String)]) {
        self.set_chosen(Chosen {
            pasted: false,
            places: vec![],
            sides: all.to_vec(),
        });
    }

    fn locks(&self) -> Option<&Locks> {
        self.locks.get(self.map()?)
    }

    pub fn locked(&self) -> bool {
        self.locks()
            .is_some_and(|l| l.things || !l.places.is_empty() || !l.kinds.is_empty())
    }

    pub fn only_things(&self) -> bool {
        self.locks().is_some_and(|l| l.things)
    }

    pub fn pickable(&self, mut place: Place) -> bool {
        let Some(locks) = self.locks() else {
            return true;
        };
        place.part = None;
        if locks.things && !matches!(place.list, "actors" | "start" | "exit" | "triggers") {
            return false;
        }
        !locks.places.contains(&place)
            && locks.kinds.get(place.list).is_none_or(|kinds| {
                rows::row(self.kept(), &place)
                    .is_some_and(|row| !kinds.contains(lock_kind(place, row)))
            })
    }

    pub fn freeze(&mut self, by_kind: bool) {
        let Some(map) = self.map.clone() else { return };
        let places = self
            .chosen()
            .iter()
            .chain(self.chosen_sides().iter().map(|s| &s.0));
        let places: BTreeSet<_> = places.map(|p| Place { part: None, ..*p }).collect();
        if by_kind {
            let kinds: Vec<_> = places
                .iter()
                .filter_map(|p| Some((p.list, lock_kind(*p, self.row(p)?).to_owned())))
                .collect();
            let locks = self.locks.entry(map).or_default();
            for (list, kind) in kinds {
                locks.kinds.entry(list).or_default().insert(kind);
            }
        } else {
            self.locks.entry(map).or_default().places.extend(places);
        }
        self.set_chosen(self.chosen.clone());
    }

    pub fn toggle_things(&mut self) {
        let Some(map) = self.map.clone() else { return };
        let locks = self.locks.entry(map).or_default();
        locks.things = !locks.things;
        self.set_chosen(self.chosen.clone());
    }

    pub fn unlock(&mut self) {
        if let Some(map) = &self.map {
            self.locks.remove(map);
        }
    }

    fn hidden_now(&mut self) -> Option<&mut BTreeSet<Place>> {
        Some(self.hidden.entry(self.map.clone()?).or_default())
    }

    pub fn is_hidden(&self, place: &Place) -> bool {
        self.hidden().contains(place)
    }

    pub fn hidden(&self) -> &BTreeSet<Place> {
        const NONE: &BTreeSet<Place> = &BTreeSet::new();
        let map = self.map.as_ref().and_then(|m| self.hidden.get(m));
        map.unwrap_or(NONE)
    }

    pub fn hide(&mut self, all: &[Place]) {
        if let Some(hidden) = self.hidden_now() {
            hidden.extend(all);
        }
        let hidden = self.hidden().clone();
        let mut chosen = self.chosen.clone();
        chosen.places.retain(|p| !hidden.contains(p));
        chosen.sides.retain(|s| !hidden.contains(&s.0));
        self.set_chosen(chosen);
        self.version += 1;
    }

    pub fn show_all(&mut self) {
        if let Some(hidden) = self.hidden_now() {
            hidden.clear();
        }
        self.version += 1;
    }

    pub fn is_unsaved(&self) -> bool {
        let moves = !self.gone.is_empty() || !self.comes.is_empty();
        moves || self.papers.values().any(|p| p.unsaved)
    }

    pub fn comes(&self) -> &BTreeMap<String, PathBuf> {
        &self.comes
    }

    pub fn has(&self, file: &str) -> bool {
        match self.papers.get(file) {
            Some(paper) => paper.body.is_some(),
            None => {
                let there = self.folder.as_ref().is_some_and(|f| f.join(file).exists());
                self.comes.contains_key(file) || there && !self.gone.contains(file)
            }
        }
    }

    pub fn gone(&self) -> &BTreeSet<String> {
        &self.gone
    }

    pub fn unsaved(&self) -> impl Iterator<Item = &str> {
        let all = self.papers.iter().filter(|p| p.1.unsaved);
        all.map(|p| p.0.as_str())
    }

    fn keep_safe(&self) {
        let Some(folder) = &self.folder else {
            return;
        };
        let all = self.papers.iter().filter(|p| p.1.unsaved);
        let files = all.map(|(file, paper)| Unsaved {
            file: file.clone(),
            base: paper.base.clone(),
            layout: paper.layout.clone(),
            body: paper.body.clone(),
            comes: None,
        });
        let still = self.comes.iter().filter(|c| !self.gone.contains(c.0));
        let moves = still.map(|(file, from)| (file, Some(from.clone())));
        let moves = moves.chain(self.gone.iter().map(|file| (file, None)));
        let moves = moves.map(|(file, comes)| Unsaved {
            file: file.clone(),
            base: None,
            layout: None,
            body: None,
            comes,
        });
        let files = files.chain(moves);
        self.keeper.keep(Work {
            folder: folder.clone(),
            map: self.map.clone().unwrap_or_default(),
            manifest: self
                .papers
                .get(disk::MANIFEST)
                .filter(|p| !p.unsaved)
                .and_then(|p| p.base.clone()),
            files: files.collect(),
        });
    }

    fn now_at(&self, file: &str, all: &[Rescued]) -> String {
        if self.plans.iter().any(|f| f == file) {
            return file.into();
        }
        let maps = self.manifest.maps.iter().zip(&self.plans);
        let usual = |(map, _): &(&MapRow, &String)| disk::places(map).iter().any(|f| f == file);
        let base = all.iter().find(|r| r.file == file);
        let base = base
            .and_then(|r| r.base.as_deref())
            .filter(|_| disk::is_plan(file));
        let same = |(_, now): &(&MapRow, &String)| {
            let folder = self.folder.as_ref();
            let there = folder.and_then(|f| disk::read(&f.join(now)).ok()?);
            base.is_some() && there.as_deref() == base && !all.iter().any(|r| r.file == **now)
        };
        let now = maps.clone().find(usual).or_else(|| maps.clone().find(same));
        now.map_or(file.into(), |m| m.1.clone())
    }

    pub fn go_on<'a>(&mut self, map: &str, files: &'a [Rescued]) -> Result<(), String> {
        let map = &self.now_at(map, files);
        let now = |r: &'a Rescued| (self.now_at(&r.file, files), r);
        let files: Vec<(String, &Rescued)> = files.iter().map(now).collect();
        let (mut all, mut gone) = (vec![], vec![]);
        for (file, rescued) in &files {
            let Rescued { text, .. } = rescued;
            if let Some(aside) = &rescued.comes {
                gone.push(Change::Comes(file.clone(), aside.clone()));
                continue;
            }
            if text.is_none() && self.load(file).is_err() {
                gone.push(Change::Gone(file.clone(), true));
                continue;
            }
            self.load(file)?;
            all.push((file.clone(), text.as_ref().map(|t| Body::read(file, t).0)));
        }
        self.commit_with("Work from last time", false, all, gone);
        for (file, Rescued { base, text, .. }) in &files {
            if let Some(paper) = self.papers.get_mut(file) {
                paper.seen(file, base.clone());
                if base.is_none() {
                    paper.layout = text.as_deref().map(Into::into);
                }
            }
        }
        if !map.is_empty() && self.plan_in(map).is_ok() {
            self.turn_to(Some(map.into()));
            if let Some(step) = self.steps.last_mut() {
                step.map = self.map.clone();
            }
        }
        self.keep_safe();
        Ok(())
    }

    pub fn fault(&mut self) -> Option<String> {
        self.trouble.take().or_else(|| self.keeper.fault())
    }

    fn others(&self, i: usize, folder: &Path) -> Vec<String> {
        let (Some(map), Some(now)) = (self.manifest.maps.get(i), self.plans.get(i)) else {
            return vec![];
        };
        let mut all = disk::places(map).to_vec();
        if !all.contains(now) {
            return vec![];
        }
        all.retain(|f| !self.plans.contains(f) && folder.join(f).is_file());
        all
    }

    pub fn doubles(&self) -> Option<Shift> {
        let folder = self.folder.as_ref()?;
        (0..self.plans.len()).find_map(|i| {
            let from = self.others(i, folder).into_iter().next()?;
            let to = self.plans.get(i)?.clone();
            let there = folder.join(&to).is_file();
            there.then(|| Shift {
                title: self.manifest.maps[i].title.clone(),
                from,
                to,
                both: true,
            })
        })
    }

    fn follow_plans(&mut self) -> Vec<String> {
        let Some(folder) = self.folder.clone() else {
            return vec![];
        };
        let mut out = vec![];
        for i in 0..self.plans.len().min(self.manifest.maps.len()) {
            let usual = disk::places(&self.manifest.maps[i]);
            let from = self.plans[i].clone();
            let place = |file: &String| usual.iter().position(|f| f == file);
            let there = folder.join(&from).is_file();
            let is_new = self.papers.get(&from).is_some_and(|p| p.base.is_none());
            let mut others = self.others(i, &folder);
            others.retain(|f| !there && !is_new || place(f) < place(&from));
            let Some(to) = others.into_iter().next() else {
                continue;
            };
            if self.papers.get(&to).is_some_and(|p| p.unsaved) {
                continue;
            }
            self.shifts.push(Shift {
                title: self.manifest.maps[i].title.clone(),
                from: from.clone(),
                to: to.clone(),
                both: there,
            });
            self.rename(&from, &to);
            self.plans[i].clone_from(&to);
            if there && self.is_changed(&to) {
                if let Some(paper) = self.papers.get_mut(&to) {
                    paper.unsaved = true;
                }
                self.seconds.insert(to.clone(), from);
            }
            out.push(to);
        }
        if !out.is_empty() {
            self.watch();
            self.keep_safe();
        }
        out
    }

    fn rename(&mut self, from: &str, to: &str) {
        if let Some(paper) = self.papers.remove(from) {
            self.papers.insert(to.into(), paper);
        }
        if let Some(locks) = self.locks.remove(from) {
            self.locks.insert(to.into(), locks);
        }
        if let Some(hidden) = self.hidden.remove(from) {
            self.hidden.insert(to.into(), hidden);
        }
        let turn = |file: &mut String| {
            if file == from {
                to.clone_into(file);
            }
        };
        self.map.iter_mut().for_each(turn);
        for step in &mut self.steps {
            step.map.iter_mut().for_each(turn);
            for change in &mut step.changes {
                if let Change::Plan(file, _) | Change::Whole(file, ..) = change {
                    turn(file);
                }
            }
        }
    }

    pub fn shifts(&mut self) -> Vec<Shift> {
        std::mem::take(&mut self.shifts)
    }

    pub fn second_of(&self, file: &str) -> Option<&str> {
        self.seconds.get(file).map(String::as_str)
    }

    pub fn news(&mut self) -> Vec<String> {
        let mut out = self.keeper.changed();
        if !out.is_empty() && self.moved() {
            self.trouble = Some("The mod folder has moved. Use Save to find it.".into());
            return vec![];
        }
        if out.iter().any(|f| disk::is_plan(f)) {
            out.extend(self.follow_plans());
            self.follow_maps();
            out.sort();
            out.dedup();
        }
        out.retain(|file| {
            if !self.is_changed(file) {
                return false;
            }
            let broken = self.papers.get(file).is_some_and(|p| p.fault.is_some());
            if !self.agrees(file) {
                return true;
            }
            if broken {
                self.trouble = Some(format!("{file} can be read again and is up to date here"));
            }
            false
        });
        out
    }

    fn agrees(&mut self, file: &str) -> bool {
        let there = self
            .folder
            .as_ref()
            .and_then(|f| disk::read(&f.join(file)).ok());
        let there = there.map(|text| text.map(|text| Body::read(file, &text).0));
        let same = self.papers.get(file).map(|p| &p.body) == there.as_ref();
        if same && self.see(file).is_ok() {
            self.keep_safe();
        }
        same
    }

    pub fn is_touched(&self, file: &str) -> bool {
        let paper = self.papers.get(file);
        paper.is_some_and(|p| p.unsaved && !p.follows)
    }

    pub fn just_taken(&self, file: &str) -> bool {
        let taken = self.papers.get(file).and_then(|p| p.taken);
        taken.is_some_and(|at| at.elapsed() < TOGETHER)
    }

    pub fn from_outside(&self, since: u64) -> bool {
        let mut later = self.trail.iter().filter(|t| t.0 > since);
        later.any(|t| t.1.is_from_outside())
    }

    pub fn is_changed(&self, file: &str) -> bool {
        let (Some(folder), Some(paper)) = (&self.folder, self.papers.get(file)) else {
            return false;
        };
        disk::read(&folder.join(file)).is_ok_and(|text| text.as_deref() != paper.base.as_deref())
    }

    pub fn take_theirs(&mut self, file: &str) -> Result<(), String> {
        self.see(file)?;
        let Some(paper) = self.papers.get(file) else {
            return Ok(());
        };
        if let Some(why) = &paper.fault {
            return Err(format!(
                "{file} was changed outside and cannot be read: {why}"
            ));
        }
        if paper.saved.is_none() {
            self.keep_safe();
            return Err(format!("{file} was deleted outside. Save writes it again."));
        }
        let name = file.rsplit('/').next().unwrap_or(file);
        let words = format!("{name} changed outside");
        let redo = self.redo_words().is_some();
        if let (Some(Body::Plan(mine)), Some(Body::Plan(theirs))) = (&paper.body, &paper.saved) {
            let patch = Patch::from_outside(mine, theirs);
            if !patch.is_empty() {
                let change = Change::Plan(file.into(), Arc::new(patch));
                self.commit_with(&words, false, vec![], vec![change]);
            }
        } else {
            let theirs = paper.saved.clone();
            self.commit(&words, false, vec![(file.into(), theirs)]);
        }
        if redo && self.redo_words().is_none() {
            self.trouble = Some(format!(
                "{name} changed outside. You can no longer redo the steps you undid."
            ));
        }
        if let Some(paper) = self.papers.get_mut(file) {
            paper.taken = Some(Instant::now());
        }
        if self.map.is_none() && self.plan_of(file).is_some() {
            self.turn_to(Some(file.into()));
        }
        Ok(())
    }

    pub fn keep_mine(&mut self, file: &str) -> Result<(), String> {
        if !self.moved() {
            self.see(file)?;
        }
        self.keep_safe();
        Ok(())
    }

    fn see(&mut self, file: &str) -> Result<(), String> {
        let Some(folder) = &self.folder else {
            return Ok(());
        };
        let text = disk::read(&folder.join(file))?;
        self.seconds.remove(file);
        if let Some(paper) = self.papers.get_mut(file) {
            paper.seen(file, text);
        }
        Ok(())
    }

    pub fn moved(&self) -> bool {
        self.folder()
            .is_some_and(|folder| folder_id(folder).ok() != self.opened)
    }

    pub fn locate(&mut self, folder: &Path) -> Result<(), String> {
        if Some(folder_id(folder)?) != self.opened {
            return Err("That is a different folder. Choose the original mod folder.".into());
        }
        self.folder = Some(folder.into());
        self.watch();
        self.keep_safe();
        Ok(())
    }

    pub fn save(&mut self) -> Result<usize, Fault> {
        self.drop_sketch();
        let Some(folder) = self.folder.clone() else {
            return Ok(0);
        };
        if self.moved() {
            return Err(Fault::Failed(format!(
                "The mod folder is missing or has been replaced at {}.",
                folder.display()
            )));
        }
        let files: Vec<String> = self.unsaved().map(str::to_owned).collect();
        let mut targets = BTreeMap::new();
        let mut pending = vec![];
        for file in &files {
            let path = disk::inside(&folder, file).map_err(Fault::Failed)?;
            let path = if self.papers[file].body.is_some() && (path.exists() || path.is_symlink()) {
                path.canonicalize()
                    .map_err(|why| Fault::Failed(format!("{file} cannot be followed: {why}")))?
            } else {
                path
            };
            if let Some(first) = targets.insert(path.clone(), file) {
                return Err(Fault::Failed(format!(
                    "{first} and {file} lead to the same file. Undo one edit or separate the plans before saving."
                )));
            }
            pending.push((file, path));
        }
        let mut taken = vec![];
        for &(file, ref path) in &pending {
            let there = disk::read(path).map_err(Fault::Failed)?;
            let base = self.papers.get(file).and_then(|p| p.base.as_deref());
            if there.as_deref() != base && !self.agrees(file) {
                if self.is_touched(file) {
                    return Err(Fault::Changed(file.clone()));
                }
                self.take_theirs(file).map_err(Fault::Failed)?;
                taken.push(file.clone());
            }
        }
        pending.retain(|(file, _)| !taken.contains(file));
        let links = self.plan_links(self.unsaved());
        let rescue = self.rescue();
        let copies = self.copies().join(copies_of(&folder));
        let mut beside = None;
        let count = pending.len();
        for (file, path) in pending {
            let Some(paper) = self.papers.get_mut(file) else {
                continue;
            };
            let copies = Path::new(file)
                .parent()
                .map_or(copies.clone(), |p| copies.join(p));
            let text = match &paper.body {
                Some(body) => Some(body.text(paper.template()).map_err(Fault::Failed)?),
                None => None,
            };
            let done = settings::store(
                &path,
                text.as_deref().map(str::as_bytes),
                &copies,
                Some(&rescue),
                |why| {
                    use std::io::ErrorKind;
                    if !matches!(
                        why.kind(),
                        ErrorKind::StorageFull | ErrorKind::QuotaExceeded
                    ) {
                        return Ok(None);
                    }
                    let Some(parent) = folder.parent() else {
                        return Ok(None);
                    };
                    if beside.is_none() {
                        let now = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap_or_default();
                        let dir = parent.join(format!(".quarry-copies-{}", now.as_nanos()));
                        std::fs::create_dir(&dir).map_err(|e| {
                            std::io::Error::new(
                                e.kind(),
                                format!(
                                    "{} is full and no copy can be kept beside the mod: {e}",
                                    copies.display()
                                ),
                            )
                        })?;
                        beside = Some(dir);
                    }
                    let inner = Path::new(file).parent().unwrap_or(Path::new(""));
                    Ok(beside.as_ref().map(|d| d.join(inner)))
                },
            );
            done.map_err(|why| Fault::Failed(format!("{file} cannot be saved: {why}")))?;
            paper.base = text.map(Into::into);
            paper.layout = None;
            paper.saved = paper.body.clone();
            paper.fault = None;
            paper.unsaved = false;
            for (alias, source) in &links {
                if source != file || !self.papers.contains_key(alias) {
                    continue;
                }
                if self.map() == Some(alias)
                    && let (Some(old), Some(new)) = (self.plan_of(alias), self.plan_of(file))
                {
                    let patch = Patch::between(old, new);
                    self.follow(&Arc::new(patch), true);
                }
                self.papers.insert(alias.clone(), self.papers[file].clone());
            }
        }
        let comes = self.comes.clone();
        for (file, new) in &comes {
            self.put_in(&folder, file, new).map_err(Fault::Failed)?;
        }
        let gone = self.gone.clone();
        for file in &gone {
            let path = disk::inside(&folder, file).map_err(Fault::Failed)?;
            if path.exists() {
                let aside = self.aside(file).map_err(Fault::Failed)?;
                settings::shift(&path, &aside)
                    .map_err(|why| Fault::Failed(format!("{file} cannot be removed: {why}")))?;
                self.away.insert(file.clone(), aside);
            }
            self.gone.remove(file);
        }
        if let Some(dir) = beside {
            self.trouble = Some(format!(
                "Saved. The home disk is full. Previous files are in {}",
                dir.display()
            ));
        }
        self.keep_safe();
        Ok(count + comes.len() + gone.len())
    }

    pub fn snapshot(&self) -> Option<Snapshot> {
        let papers = self.papers.iter().map(|(file, paper)| {
            let base = paper.base.clone().or_else(|| paper.layout.clone());
            (file.clone(), (paper.body.clone(), base, paper.unsaved))
        });
        let mut papers: BTreeMap<_, _> = papers.collect();
        for (alias, source) in self.plan_links(self.unsaved()) {
            papers.insert(alias, papers[&source].clone());
        }
        Some(Snapshot {
            folder: self.folder.clone()?,
            id: self.id(),
            title: self.title(),
            manifest: self.manifest.clone(),
            plans: self.plans.clone(),
            gone: self.gone.clone(),
            comes: self.comes.clone(),
            papers,
        })
    }

    pub fn copy_to(&self, to: &Path) -> Result<(), String> {
        self.snapshot().ok_or("No mod is open.")?.copy_to(to)
    }
}

type Sheet = (Option<Body>, Option<Arc<str>>, bool);

pub struct Snapshot {
    pub folder: PathBuf,
    pub id: String,
    pub title: String,
    pub manifest: Manifest,
    pub plans: Vec<String>,
    pub gone: BTreeSet<String>,
    pub comes: BTreeMap<String, PathBuf>,
    papers: BTreeMap<String, Sheet>,
}

impl Snapshot {
    pub fn text(&self, file: &str) -> Result<Option<String>, String> {
        match self.papers.get(file) {
            None => disk::read(&disk::inside(&self.folder, file)?),
            Some((None, ..)) => Ok(None),
            Some((Some(body), base, _)) => body.text(base.as_deref()).map(Some),
        }
    }

    pub fn about(&self) -> Result<String, String> {
        let text = self.text(disk::MANIFEST)?;
        Ok(text.unwrap_or_else(|| {
            format!(
                "format = 1\nid = {}\ntitle = {}\nversion = 1.0.0\nscope = campaign\n",
                self.id, self.title
            )
        }))
    }

    pub fn put(&mut self, file: &str, text: &str) {
        let sheet = (Some(Body::Text(text.into())), None, true);
        self.papers.insert(file.into(), sheet);
    }

    pub fn leave_out(&mut self, file: &str) {
        self.papers.remove(file);
        self.gone.insert(file.into());
    }

    pub fn plan(&self, file: &str) -> Result<Option<Arc<Value>>, String> {
        if let Some((Some(Body::Plan(plan)), ..)) = self.papers.get(file) {
            return Ok(Some(plan.clone()));
        }
        let Some(text) = self.text(file)? else {
            return Ok(None);
        };
        match Body::read(file, &text) {
            (Body::Plan(plan), _) => Ok(Some(plan)),
            (_, why) => Err(why.unwrap_or_else(|| "it is no plan".into())),
        }
    }

    pub fn unsaved(&self) -> impl Iterator<Item = (&str, Result<Option<String>, String>)> {
        let all = self.papers.iter().filter(|p| p.1.2);
        all.map(|(file, _)| (file.as_str(), self.text(file)))
    }

    pub fn copy_to(&self, to: &Path) -> Result<(), String> {
        disk::copy(&self.folder, to)?;
        for (file, from) in &self.comes {
            std::fs::copy(from, to.join(file))
                .map_err(|why| format!("{file} cannot be written: {why}"))?;
        }
        for file in &self.gone {
            let _ = std::fs::remove_file(to.join(file));
        }
        for (file, text) in self.unsaved() {
            let path = to.join(file);
            match text? {
                Some(text) => settings::replace(&path, text.as_bytes()),
                None if path.exists() => std::fs::remove_file(&path),
                None => Ok(()),
            }
            .map_err(|why| format!("{file} cannot be written: {why}"))?;
        }
        Ok(())
    }
}

pub fn copies_of(folder: &Path) -> String {
    let name = folder.file_name().unwrap_or_default().to_string_lossy();
    let mark = crate::ui::id(&folder.to_string_lossy()) as u32;
    format!("{name}-{mark:08x}")
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fs;

    struct Bench(PathBuf);

    impl Drop for Bench {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    impl Bench {
        fn new(name: &str) -> Bench {
            let root =
                std::env::temp_dir().join(format!("quarry-doc-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(&root).unwrap();
            Bench(root)
        }

        fn doc(&self) -> Doc {
            Doc::at(self.0.join("home"))
        }

        fn read(&self, file: &str) -> String {
            fs::read_to_string(self.0.join(file)).unwrap()
        }
    }

    const MAP: &str = "maps/map_first/plan.txt";
    const FILE: &str = "my_mod/maps/map_first/plan.txt";

    fn bench(name: &str) -> (Bench, Doc) {
        let bench = Bench::new(name);
        let folder = disk::create(&bench.0, "My Mod", &starts::ALL[1], "Rosa").unwrap();
        assert!(
            std::fs::read_to_string(folder.join("mod.txt"))
                .unwrap()
                .contains("\nauthor = Rosa\n")
        );
        assert!(folder.ends_with("my_mod"));
        let mut doc = bench.doc();
        doc.open(&folder).unwrap();
        (bench, doc)
    }

    #[test]
    fn health_follows_the_last_mod_after_sixteen_files() {
        let (base, mut doc) = bench("health");
        let dir = base.0.join("my_mod/gamedata");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("own.gd"), "[beast_brute]\nhealth=235\n").unwrap();
        let text =
            base.read("my_mod/mod.txt")
                .replacen("format", "gamedata = gamedata/own.gd\nformat", 1);
        doc.put_manifest("Numbers", false, &text).unwrap();
        let before = [numbers::Inputs {
            id: "base".into(),
            files: vec![b"[beast_brute]\nhealth=151\n".to_vec(); 16],
        }];
        assert_eq!(doc.health_after(&before).get("beast_brute"), Some(&235.));
    }

    #[cfg(unix)]
    #[test]
    fn two_edits_to_one_destination_stay_in_the_editor() {
        let bench = Bench::new("aliases");
        let a = "maps/map_a/plan.txt";
        let b = "maps/map_b/plan.txt";
        let folder = bench.0.join("mod");
        for name in [a, b] {
            fs::create_dir_all(folder.join(name).parent().unwrap()).unwrap();
        }
        let about = "[episode one]\nmaps = a b ending\n[map a]\n[map b]\n";
        fs::write(folder.join("mod.txt"), about).unwrap();
        let old = r#"{"wall":"tile514"}"#;
        fs::write(folder.join(a), old).unwrap();
        std::os::unix::fs::symlink("../map_a/plan.txt", folder.join(b)).unwrap();
        let mut doc = bench.doc();
        doc.open(&folder).unwrap();
        doc.change("Wall", |p| p["wall"] = json!("tile202"));
        doc.open_map(b).unwrap();
        doc.change("Floor", |p| p["floor"] = json!("tile315"));
        assert!(matches!(doc.save(), Err(Fault::Failed(_))));
        assert!(doc.is_touched(a) && doc.is_touched(b));
        assert_eq!(doc.plan_in(a).unwrap()["wall"], "tile202");
        assert_eq!(doc.plan_in(b).unwrap()["floor"], "tile315");
        for file in [a, b] {
            assert_eq!(fs::read_to_string(folder.join(file)).unwrap(), old);
        }
        assert!(folder.join(b).is_symlink());
        doc.undo();
        doc.save().unwrap();
        for file in [a, b] {
            assert!(
                fs::read_to_string(folder.join(file))
                    .unwrap()
                    .contains("tile202")
            );
        }
    }

    #[test]
    fn another_folder_with_the_same_name_is_not_the_open_mod() {
        let (bench, mut doc) = bench("replacement");
        put(&mut doc, 0);
        let folder = bench.0.join("my_mod");
        let moved = bench.0.join("away");
        fs::rename(&folder, &moved).unwrap();
        fs::create_dir(&folder).unwrap();
        doc.keep_mine(MAP).unwrap();
        assert!(matches!(doc.save(), Err(Fault::Failed(_))));
        assert!(doc.is_unsaved() && !folder.join(MAP).exists());
        fs::remove_dir(&folder).unwrap();
        fs::rename(moved, folder).unwrap();
        doc.keep_mine(MAP).unwrap();
        doc.save().unwrap();
        assert!(bench.read(FILE).contains("blocks"));
    }

    #[cfg(unix)]
    #[test]
    fn go_on_keeps_line_breaks_in_loose_plan_names() {
        let bench = Bench::new("loose");
        let name = "two\nrooms.json";
        let path = bench.0.join(name);
        fs::write(&path, "{}").unwrap();
        let mut doc = bench.doc();
        doc.open(&path).unwrap();
        doc.change("Wall", |p| p["wall"] = json!("tile202"));
        drop(doc);
        let mut doc = bench.doc();
        let left = doc.left().pop().unwrap();
        assert_eq!(left.map, name);
        doc.open(&left.folder.join(&left.map)).unwrap();
        doc.go_on(&left.map, &left.files).unwrap();
        assert_eq!(doc.map(), Some(name));
        assert_eq!(doc.kept()["wall"], "tile202");
        doc.save().unwrap();
        assert!(bench.read(name).contains("tile202"));
    }

    #[test]
    fn changing_two_map_titles_takes_two_undos() {
        let bench = Bench::new("titles");
        let mut doc = bench.doc();
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/two_rooms");
        doc.open(&folder).unwrap();
        for (id, title) in [("rooms", "Hall"), ("parts", "Y"), ("parts", "Yard")] {
            doc.set("Change the title", &format!("map {id}"), "title", title)
                .unwrap();
        }
        doc.undo();
        assert_eq!(doc.manifest.maps[0].title, "Hall");
        assert_eq!(doc.manifest.maps[1].title, "Parts");
    }

    #[test]
    fn editing_one_number_keeps_the_mark_and_line_ends() {
        for mark in ["\u{feff}", ""] {
            for end in ["\r\n", "\n"] {
                let old = format!("{mark}{{{end}\t\"size\" : 3{end}}}{end}");
                let body = Body::Plan(Arc::new(json!({"size": 4})));
                assert_eq!(body.text(Some(&old)).unwrap(), old.replace('3', "4"));
            }
        }
    }

    #[test]
    fn restoring_a_deleted_plan_keeps_the_original_text() {
        let (bench, mut doc) = bench("deleted");
        let original = "\u{feff}{\r\n\t\"scale\" : 512.0, \"rooms\": []\r\n}\r\n";
        fs::write(bench.0.join(FILE), original).unwrap();
        doc.open(&bench.0.join("my_mod")).unwrap();
        fs::remove_file(bench.0.join(FILE)).unwrap();
        assert!(doc.take_theirs(MAP).is_err());
        assert!(doc.is_unsaved() && !doc.is_changed(MAP));
        doc.save().unwrap();
        assert_eq!(bench.read(FILE), original);
    }

    #[test]
    fn save_waits_for_the_mod_folder_to_come_back() {
        let (bench, mut doc) = bench("away");
        put(&mut doc, 0);
        let folder = bench.0.join("my_mod");
        let away = bench.0.join("away");
        fs::rename(&folder, &away).unwrap();
        doc.keep_mine(MAP).unwrap();
        assert!(matches!(doc.save(), Err(Fault::Failed(_))));
        assert!(doc.is_unsaved() && !folder.exists());
        fs::rename(&away, folder).unwrap();
        doc.keep_mine(MAP).unwrap();
        assert_eq!(doc.save(), Ok(1));
    }

    #[cfg(unix)]
    #[test]
    fn save_follows_a_plan_link_only_inside_the_mod() {
        use std::os::unix::fs::symlink;
        let (bench, mut doc) = bench("link");
        let plan = bench.0.join(FILE);
        let real = bench.0.join("my_mod/real.json");
        let outside = bench.0.join("other.json");
        fs::rename(&plan, &real).unwrap();
        symlink(&real, &plan).unwrap();
        put(&mut doc, 0);
        assert_eq!(doc.save(), Ok(1));
        assert!(plan.is_symlink());
        assert!(bench.read("my_mod/real.json").contains("blocks"));
        fs::rename(&real, &outside).unwrap();
        fs::remove_file(&plan).unwrap();
        symlink(&outside, &plan).unwrap();
        put(&mut doc, 128);
        assert!(matches!(doc.save(), Err(Fault::Failed(_))));
        assert!(plan.is_symlink() && doc.is_unsaved());
    }

    #[test]
    fn a_line_break_in_the_folder_survives_a_crash() {
        let (bench, mut doc) = bench("break");
        let path = bench.0.join("a\nb");
        fs::rename(bench.0.join("my_mod"), &path).unwrap();
        doc.open(&path).unwrap();
        put(&mut doc, 0);
        drop(doc);
        assert_eq!(bench.doc().left().pop().unwrap().folder, path);
    }

    #[test]
    fn a_pasted_room_moves_only_its_own_rows_through_history() {
        let (_bench, mut doc) = bench("paste_edge");
        doc.change("Hall", |plan| {
            *plan = json!({
                "rooms": [{"name":"hall","min":[-640,0,0],"max":[640,576,1536]}],
                "pillars":[{"at":[640,0,1024],"radius":64,"height":256}]
            })
        });
        let original = doc.kept().clone();
        let clip = rows::copies(&original, &[Place::row("rooms", 0)]);
        let added = doc.change("Paste", |plan| {
            rows::put(
                plan,
                clip,
                [64., 0., 64.],
                false,
                rows::Paste::Copy(&BTreeSet::new()),
            )
        });
        doc.choose_pasted(&added);
        doc.undo();
        doc.redo();
        let check = |doc: &Doc, x: i64| {
            for list in ["rooms", "pillars"] {
                assert_eq!(doc.kept()[list][0], original[list][0]);
            }
            assert_eq!(doc.kept()["pillars"][1]["at"], json!([x, 0, 1088]));
        };
        doc.slide([64., 0., 0.]);
        doc.keep("Nudge");
        check(&doc, 768);
        doc.undo();
        check(&doc, 704);
        doc.redo();
        check(&doc, 768);
        doc.slide([2048., 0., 0.]);
        doc.keep("Move clear");
        check(&doc, 2816);
        doc.undo();
        check(&doc, 768);
        doc.redo();
        check(&doc, 2816);
    }

    fn block(at: i64) -> Value {
        json!({"min": [at, 0, 0], "max": [at + 64, 64, 64]})
    }

    fn put(doc: &mut Doc, at: i64) -> Place {
        doc.change("Block", |plan| rows::add(plan, "blocks", block(at)))
            .unwrap()
    }

    fn wait(mut what: impl FnMut() -> bool) {
        let end = Instant::now() + Duration::from_secs(8);
        while !what() {
            assert!(Instant::now() < end, "it never came");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn a_single_undo_restores_the_missing_lighting_key() {
        let (_bench, mut doc) = bench("lighting");
        assert_eq!(doc.kept()["lighting"], "normal");
        doc.change("Old plan", |plan| {
            plan.as_object_mut().unwrap().remove("lighting")
        });
        let before = doc.kept().clone();
        let mut desk = crate::desk::Desk {
            doc,
            ..Default::default()
        };
        crate::parts::map_sheet::change(&mut desk, MAP, "Change lighting", false, |plan| {
            plan["lighting"] = json!("game");
        });
        assert_eq!(desk.doc.kept()["lighting"], "game");
        assert_eq!(desk.doc.undo().as_deref(), Some("Change lighting"));
        assert_eq!(desk.doc.kept(), &before);
    }

    #[test]
    fn a_script_that_follows_a_name_goes_back_with_the_same_step() {
        let (bench, mut doc) = bench("follow_name");
        doc.write("Script", false, "scripts/a.luau", "old").unwrap();
        put(&mut doc, 0);
        doc.join("scripts/a.luau", "new").unwrap();
        doc.derive("scripts/names/a.luau", "return {}\n").unwrap();
        assert_eq!(doc.text("scripts/a.luau").unwrap().as_deref(), Some("new"));
        assert_eq!(doc.undo().as_deref(), Some("Block"));
        assert_eq!(doc.text("scripts/a.luau").unwrap().as_deref(), Some("old"));
        doc.redo();
        assert_eq!(doc.text("scripts/a.luau").unwrap().as_deref(), Some("new"));
        doc.save().unwrap();
        assert_eq!(bench.read("my_mod/scripts/names/a.luau"), "return {}\n");
        assert_eq!(
            disk::scripts(doc.folder().unwrap()),
            ["scripts/a.luau", "scripts/names/a.luau"]
        );
    }

    #[test]
    fn a_new_mod_opens_with_its_first_map() {
        let (bench, doc) = bench("new");
        for (name, id) in [("Part 1/2", "part_1_2"), ("../../up", "up"), ("/up", "up")] {
            let _ = fs::remove_dir_all(bench.0.join("up"));
            let made = disk::create(&bench.0, name, &starts::ALL[1], "").unwrap();
            assert_eq!(made, bench.0.join(id));
        }
        assert_eq!((doc.title(), doc.id()), ("My Mod".into(), "my_mod".into()));
        assert_eq!(doc.map(), Some(MAP));
        assert_eq!(doc.map_row().unwrap().title, "First map");
        assert!(!doc.is_unsaved() && doc.undo_words().is_none());
        assert!(disk::create(&bench.0, "my mod", &starts::ALL[1], "").is_err());
        let manifest = bench.read("my_mod/mod.txt");
        let found = nxparse::mods::summary("my_mod", manifest.as_bytes());
        assert!(found.is_ok(), "{:?}", found.err());
    }

    #[test]
    fn a_picture_comes_and_goes_with_undo() {
        let (bench, mut doc) = bench("bring");
        let from = bench.0.join("rust.png");
        fs::write(&from, [137, 80, 0, 255]).unwrap();
        let there = |name: &str| fs::read(bench.0.join("my_mod/mapskin").join(name)).ok();
        let file = "mapskin/rust.png".to_owned();
        let one = [(file.clone(), from.clone())];
        doc.bring("Add", &[], &one, &[]).unwrap();
        assert_eq!(there("rust.png").unwrap(), [137, 80, 0, 255]);
        assert!(doc.has(&file) && !doc.is_unsaved());
        for new in ["second", "third"] {
            fs::write(&from, new).unwrap();
            doc.bring("Add", &[], &one, &[]).unwrap();
        }
        assert_eq!(there("rust.png").unwrap(), [137, 80, 0, 255]);
        assert!(doc.is_unsaved());
        let copy = bench.0.join("copy");
        doc.copy_to(&copy).unwrap();
        assert_eq!(fs::read(copy.join(&file)).unwrap(), b"third");
        let rescue = bench.0.join("home/rescue");
        wait(|| fs::read_dir(&rescue).is_ok_and(|mut d| d.next().is_some()));
        drop(doc);

        let mut doc = bench.doc();
        let left = doc.left().pop().unwrap();
        doc.open(&left.folder).unwrap();
        doc.go_on(&left.map, &left.files).unwrap();
        doc.put_away(left);
        assert_eq!(there("rust.png").unwrap(), [137, 80, 0, 255]);
        assert_eq!(doc.save(), Ok(1));
        assert_eq!(there("rust.png").unwrap(), b"third");
        fs::write(&from, "fourth").unwrap();
        doc.bring("Add", &[], &one, &[]).unwrap();
        fs::write(&from, "fifth").unwrap();
        doc.bring("Add", &[], &one, &[]).unwrap();
        assert_eq!(doc.save(), Ok(1));
        assert_eq!(there("rust.png").unwrap(), b"fifth");
        doc.undo();
        assert_eq!(doc.save(), Ok(1));
        assert_eq!(there("rust.png").unwrap(), b"fourth");
        doc.undo();
        assert_eq!(there("rust.png").unwrap(), b"third");
        doc.undo();
        assert_eq!(there("rust.png").unwrap(), [137, 80, 0, 255]);
        while doc.redo().is_some() {}
        assert_eq!(doc.save(), Ok(1));
        assert_eq!(there("rust.png").unwrap(), b"fifth");
        while doc.undo().is_some() {}
        assert_eq!(there("rust.png").unwrap(), [137, 80, 0, 255]);
        assert!(!doc.is_unsaved() && doc.fault().is_none());
    }

    #[test]
    fn a_removed_file_stays_on_the_disk_until_it_is_saved() {
        let (bench, mut doc) = bench("take");
        let mine = bench.0.join("my_mod/maps/map_first");
        fs::write(mine.join("wall.png"), [137, 80, 0, 255]).unwrap();
        fs::write(mine.join("notes.txt"), "mine").unwrap();
        let there = || {
            let one = |file: &str| mine.join(file).is_file();
            (one("wall.png"), one("notes.txt"))
        };
        let take = ["wall.png", "notes.txt"].map(|f| format!("maps/map_first/{f}"));
        doc.bring("Remove", &[], &[], &take).unwrap();
        assert!(doc.is_unsaved() && there() == (true, true));
        let copy = bench.0.join("copy");
        doc.copy_to(&copy).unwrap();
        assert!(!copy.join(&take[0]).exists() && !copy.join(&take[1]).exists());
        doc.undo();
        assert!(!doc.is_unsaved());
        doc.redo();
        let rescue = bench.0.join("home/rescue");
        wait(|| fs::read_dir(&rescue).is_ok_and(|mut d| d.next().is_some()));
        drop(doc);
        assert_eq!(
            there(),
            (true, true),
            "leaving without saving loses nothing"
        );

        let mut doc = bench.doc();
        let left = doc.left().pop().unwrap();
        doc.open(&left.folder).unwrap();
        doc.go_on(&left.map, &left.files).unwrap();
        doc.put_away(left);
        assert!(doc.is_unsaved() && there() == (true, true));
        assert_eq!(doc.save(), Ok(2));
        assert!(!doc.is_unsaved() && there() == (false, false));
        doc.undo();
        assert_eq!(doc.save(), Ok(1));
        assert!(there() == (true, true) && doc.fault().is_none());
        assert_eq!(fs::read(mine.join("wall.png")).unwrap(), [137, 80, 0, 255]);
        doc.redo();
        assert_eq!(doc.save(), Ok(2));
        assert_eq!(there(), (false, false));
    }

    #[test]
    fn a_new_map_beside_a_plan_json_has_a_file_of_its_own() {
        let (bench, _) = bench("beside");
        let folder = bench.0.join("my_mod");
        fs::rename(bench.0.join(FILE), folder.join("plan.json")).unwrap();
        let mut doc = bench.doc();
        doc.open(&folder).unwrap();
        let files = |doc: &Doc| doc.maps().map(|m| m.1.to_owned()).collect::<Vec<_>>();
        assert_eq!(files(&doc), ["plan.json"]);
        let old = doc.text(disk::MANIFEST).unwrap().unwrap();
        for order in ["first cellar", "cellar first"] {
            let new = old.replace("maps = first", &format!("maps = {order}"));
            let new = starts::section(&new, "cellar", "Cellar", "");
            let cellar = "maps/map_cellar/plan.txt";
            let all = [
                (cellar, Some(starts::ALL[0].plan)),
                (disk::MANIFEST, Some(&*new)),
            ];
            doc.write_all("New map", false, &all).unwrap();
            let own = |id: &str| doc.maps().find(|m| m.0.id == id).unwrap().1.to_owned();
            assert_eq!([own("first"), own("cellar")], ["plan.json", cellar]);
            doc.open_map(cellar).unwrap();
            assert_eq!(doc.map_row().unwrap().title, "Cellar");
            doc.undo();
            assert_eq!(files(&doc), ["plan.json"]);
        }
        let none = [
            ("plan.json", None),
            (disk::MANIFEST, Some("format = 1\nid = my_mod\n")),
        ];
        doc.write_all("Remove", false, &none).unwrap();
        doc.save().unwrap();
        doc.undo();
        assert_eq!(files(&doc), ["plan.json"], "it is not on the disk yet");
    }

    #[test]
    fn every_change_can_be_undone_and_the_choice_comes_back() {
        let (_bench, mut doc) = bench("undo");
        let start = doc.kept().clone();
        let (a, b) = (put(&mut doc, 0), put(&mut doc, 500));
        doc.choose(&[b]);
        let two = doc.kept().clone();
        doc.change("Delete", |plan| rows::remove(plan, &[a]));
        assert_eq!(doc.chosen(), [a], "the chosen block has moved up");
        assert_eq!(doc.undo().as_deref(), Some("Delete"));
        assert_eq!((doc.chosen(), doc.kept()), (&[b][..], &two));
        doc.slide([64.0, 0.0, 0.0]);
        doc.slide([128.0, 0.0, 0.0]);
        assert_eq!(doc.row(&b).unwrap()["min"], json!([628, 0, 0]));
        assert_eq!(doc.kept(), &two, "nothing is kept yet");
        doc.keep("Move");
        assert_eq!((doc.undo_words(), doc.redo_words()), (Some("Move"), None));
        assert_eq!(doc.kept()["blocks"][1]["min"], json!([628, 0, 0]));
        while doc.undo().is_some() {}
        assert_eq!(doc.kept(), &start);
        assert!(!doc.is_unsaved(), "all the way back is as on the disk");
        while doc.redo().is_some() {}
        assert_eq!(doc.kept()["blocks"][1]["min"], json!([628, 0, 0]));
        doc.sketch(&[], |plan| {
            drop(plan.as_object_mut().unwrap().remove("rooms"))
        });
        assert_eq!(doc.undo(), None, "undo in a drag drops the drag");
        assert!(doc.kept().get("rooms").is_some());
    }

    #[test]
    fn small_steps_of_one_kind_are_one_step() {
        let (_bench, mut doc) = bench("join");
        let block = put(&mut doc, 0);
        doc.choose(&[block]);
        for _ in 0..3 {
            doc.slide([8.0, 0.0, 0.0]);
            doc.keep_on("Nudge");
        }
        assert_eq!(doc.row(&block).unwrap()["min"], json!([24, 0, 0]));
        doc.undo();
        assert_eq!(doc.row(&block).unwrap()["min"], json!([0, 0, 0]));
        doc.write("Typing", true, "scripts/main.luau", "a").unwrap();
        doc.write("Typing", true, "scripts/main.luau", "ab")
            .unwrap();
        assert_eq!(
            doc.unsaved().collect::<Vec<_>>(),
            [MAP, "scripts/main.luau"]
        );
        doc.undo();
        assert_eq!(doc.text("scripts/main.luau"), Ok(None));
    }

    #[test]
    fn locks_follow_rows_and_filter_groups_sides_and_undo() {
        let (_bench, mut doc) = bench("locks");
        let all: Vec<_> = (0..3).map(|i| put(&mut doc, i * 100)).collect();
        doc.choose_sides(&[(all[2], "south".into())]);
        doc.freeze(false);
        assert!(doc.chosen_sides().is_empty());
        doc.change("Delete", |plan| rows::remove(plan, &all[..1]));
        doc.choose(&all);
        assert_eq!(doc.chosen(), &all[..1]);
        doc.undo();
        assert!(!doc.pickable(all[2]));
        doc.choose(&all);
        doc.freeze(true);
        let another = put(&mut doc, 400);
        assert!(!doc.pickable(another));
        doc.toggle_things();
        assert!(doc.pickable(Place::whole("start")));
        doc.unlock();
        assert!(doc.pickable(all[2]));
        assert!(!doc.locked());
    }

    #[test]
    fn hidden_things_stay_hidden_when_others_go() {
        let (_bench, mut doc) = bench("hide");
        let all: Vec<Place> = (0..3).map(|i| put(&mut doc, i * 100)).collect();
        doc.choose(&all);
        doc.hide(&all[1..]);
        assert_eq!(doc.chosen(), &all[..1]);
        doc.change("Delete", |plan| rows::remove(plan, &all[..1]));
        assert_eq!(doc.hidden().iter().copied().collect::<Vec<_>>(), &all[..2]);
        doc.show_all();
        assert!(doc.hidden().is_empty());
    }

    #[test]
    fn saving_changes_only_what_was_changed_and_keeps_a_copy() {
        let (bench, mut doc) = bench("save");
        let before = bench.read(FILE);
        doc.change("Room", |plan| {
            plan["rooms"][0]["max"] = json!([512, 384, 1024])
        });
        assert_eq!(doc.save(), Ok(1));
        let after = bench.read(FILE);
        let lines = before.lines().zip(after.lines()).filter(|(a, b)| a != b);
        assert_eq!(
            (lines.count(), before.lines().count()),
            (1, after.lines().count())
        );
        assert!(!doc.is_unsaved());
        let mods = fs::read_dir(bench.0.join("home/copies")).unwrap();
        let kept = mods.last().unwrap().unwrap().path().join("maps/map_first");
        let kept = fs::read_dir(kept).unwrap().last().unwrap().unwrap().path();
        assert_eq!(fs::read_to_string(kept).unwrap(), before);
        doc.undo();
        assert!(doc.is_unsaved(), "undo goes on behind a save");
        assert_eq!(doc.save(), Ok(1));
        assert_eq!(bench.read(FILE), before);
    }

    #[test]
    fn a_change_from_outside_is_seen_and_loses_nothing() {
        let (bench, mut doc) = bench("outside");
        let other = bench
            .read(FILE)
            .replace("\"radius\": 922", "\"radius\": 900");
        fs::write(bench.0.join(FILE), &other).unwrap();
        wait(|| !doc.news().is_empty());
        doc.take_theirs(MAP).unwrap();
        assert_eq!(doc.kept()["lights"][0]["radius"], json!(900));
        assert!(!doc.is_unsaved());
        assert_eq!(doc.undo().as_deref(), Some("plan.txt changed outside"));
        assert_eq!(doc.kept()["lights"][0]["radius"], json!(922));
        doc.redo();

        put(&mut doc, 0);
        let third = other.replace("900", "700");
        fs::write(bench.0.join(FILE), &third).unwrap();
        assert_eq!(doc.save(), Err(Fault::Changed(MAP.into())));
        assert_eq!(bench.read(FILE), third, "nothing is written over it");
        doc.keep_mine(MAP).unwrap();
        assert_eq!(doc.save(), Ok(1));
        assert!(bench.read(FILE).contains("\"radius\": 900"));
        fs::write(bench.0.join(FILE), "{ broken").unwrap();
        assert!(doc.take_theirs(MAP).is_err());
        assert_eq!(doc.kept()["lights"][0]["radius"], json!(900));
    }

    #[test]
    fn work_that_was_not_saved_is_there_after_a_crash() {
        let (bench, mut doc) = bench("crash");
        let before = bench.read(FILE);
        put(&mut doc, 0);
        doc.write("Script", false, "scripts/main.luau", "print('hi')\n")
            .unwrap();
        let folder = doc.folder().unwrap().to_path_buf();
        let rescue = bench.0.join("home/rescue");
        wait(|| fs::read_dir(&rescue).is_ok_and(|mut d| d.next().is_some()));
        assert!(bench.doc().left().is_empty(), "somebody still works on it");
        drop(doc);
        assert_eq!(bench.read(FILE), before);

        let mut doc = bench.doc();
        let left = doc.left().pop().unwrap();
        assert_eq!(
            (left.folder.as_path(), left.map.as_str()),
            (folder.as_path(), MAP)
        );
        doc.open(&left.folder).unwrap();
        doc.go_on(&left.map, &left.files).unwrap();
        doc.put_away(left);
        assert_eq!(doc.kept()["blocks"], json!([block(0)]));
        assert_eq!(
            &*doc.text("scripts/main.luau").unwrap().unwrap(),
            "print('hi')\n"
        );
        assert_eq!(doc.save(), Ok(2));
        doc.end();
        assert!(bench.doc().left().is_empty());
        let mut doc = bench.doc();
        doc.open(&folder).unwrap();
        put(&mut doc, 0);
        doc.end();
        assert!(
            bench.doc().left().is_empty(),
            "leaving on purpose leaves nothing"
        );
    }

    #[test]
    fn what_others_changed_after_a_crash_is_not_written_over() {
        let (bench, mut doc) = bench("crash_other");
        put(&mut doc, 0);
        let rescue = bench.0.join("home/rescue");
        let about = |dir: fs::DirEntry| dir.path().join("about.txt").exists();
        wait(|| fs::read_dir(&rescue).is_ok_and(|mut d| d.any(|d| d.is_ok_and(about))));
        let folder = doc.folder().unwrap().to_path_buf();
        drop(doc);
        let theirs = bench
            .read(FILE)
            .replace("\"radius\": 922", "\"radius\": 900");
        fs::write(bench.0.join(FILE), &theirs).unwrap();

        let mut doc = bench.doc();
        let left = doc.left().pop().unwrap();
        doc.open(&folder).unwrap();
        doc.go_on(&left.map, &left.files).unwrap();
        assert!(doc.is_touched(MAP) && doc.is_changed(MAP));
        assert_eq!(doc.save(), Err(Fault::Changed(MAP.into())));
        assert_eq!(bench.read(FILE), theirs);
        doc.undo();
        assert_eq!(doc.kept()["lights"][0]["radius"], json!(900));
        assert_eq!(doc.save(), Ok(1), "both have the same now");
        assert_eq!(bench.read(FILE), theirs);
    }

    #[test]
    fn work_comes_back_into_a_map_that_has_another_name_now() {
        let (bench, mut doc) = bench("crash_renamed");
        put(&mut doc, 0);
        let rescued = [Rescued {
            file: MAP.into(),
            text: Some(doc.kept().to_string()),
            base: Some(bench.read(FILE)),
            comes: None,
        }];
        let folder = bench.0.join("my_mod");
        fs::rename(folder.join("maps/map_first"), folder.join("maps/map_vault")).unwrap();
        let path = folder.join(disk::MANIFEST);
        let text = fs::read_to_string(&path).unwrap().replace("first", "vault");
        fs::write(&path, text).unwrap();
        let mut doc = bench.doc();
        doc.open(&folder).unwrap();
        doc.go_on(MAP, &rescued).unwrap();
        assert_eq!(doc.map(), Some("maps/map_vault/plan.txt"));
        assert_eq!(doc.kept()["blocks"], json!([block(0)]));
        assert_eq!(doc.save(), Ok(1));
        assert!(!folder.join("maps/map_first").exists());
    }

    #[test]
    fn work_comes_back_when_the_plan_on_the_disk_is_broken() {
        let (bench, mut doc) = bench("crash_broken");
        let base = bench.read(FILE);
        put(&mut doc, 0);
        let text = doc.kept().to_string();
        let rescued = [Rescued {
            file: MAP.into(),
            text: Some(text),
            base: Some(base),
            comes: None,
        }];
        let folder = doc.folder().unwrap().to_path_buf();
        let kept = doc.kept().clone();
        drop(doc);
        fs::write(bench.0.join(FILE), "{\"rooms\": [").unwrap();
        let mut doc = bench.doc();
        assert!(doc.open(&folder).is_err());
        doc.go_on(MAP, &rescued).unwrap();
        assert_eq!((doc.map(), doc.kept()), (Some(MAP), &kept));
        assert_eq!(doc.save(), Err(Fault::Changed(MAP.into())));
        assert_eq!(bench.read(FILE), "{\"rooms\": [");
        doc.keep_mine(MAP).unwrap();
        assert_eq!(doc.save(), Ok(1));
        assert!(bench.read(FILE).contains("rooms"));
    }

    #[test]
    fn a_plan_that_is_moved_outside_is_followed() {
        let (bench, _) = bench("moved");
        let folder = bench.0.join("my_mod");
        let loose = folder.join("plan.json");
        fs::rename(bench.0.join(FILE), &loose).unwrap();
        let mut doc = bench.doc();
        doc.open(&folder).unwrap();
        put(&mut doc, 0);
        let kept = doc.kept().clone();
        fs::rename(&loose, bench.0.join(FILE)).unwrap();
        let mut news = vec![];
        wait(|| {
            news.extend(doc.news());
            doc.map() == Some(MAP)
        });
        assert_eq!(news, [""; 0], "it is the same plan");
        let shift = doc.shifts().pop().unwrap();
        assert!(!shift.both && shift.to == MAP && shift.from == "plan.json");
        assert_eq!(doc.kept(), &kept);
        assert_eq!(doc.save(), Ok(1));
        assert!(!loose.exists());
        doc.undo();
        assert_eq!(doc.save(), Ok(1));
        assert!(!loose.exists());
        let again = bench.read(FILE);
        let mut doc = bench.doc();
        doc.open(&folder).unwrap();
        assert_eq!(**doc.kept(), serde_json::from_str::<Value>(&again).unwrap());
    }

    #[test]
    fn a_map_that_gets_another_name_outside_keeps_my_work() {
        let (bench, mut doc) = bench("renamed");
        let folder = bench.0.join("my_mod");
        const NEW: &str = "maps/map_vault/plan.txt";
        let path = folder.join(disk::MANIFEST);
        let text = fs::read_to_string(&path).unwrap();
        let new = text.replace("[map first]", "[map vault]");
        let new = new.replace("maps = first", "maps = vault");
        for (at, edited) in [(0, false), (1, false), (2, false), (0, true)] {
            fs::write(&path, &text).unwrap();
            if edited {
                let theirs = bench.read(FILE).replace(" 922", " 900");
                fs::write(bench.0.join(FILE), theirs).unwrap();
            }
            doc.open(&folder).unwrap();
            if edited {
                let mine = bench.read(FILE).replace(" 900", " 922");
                fs::write(bench.0.join(FILE), mine).unwrap();
            }
            put(&mut doc, 0);
            let kept = doc.kept().clone();
            let turn = || {
                let (from, to) = ("maps/map_first", "maps/map_vault");
                fs::rename(folder.join(from), folder.join(to)).unwrap();
            };
            if at != 1 {
                turn();
            }
            if at == 2 {
                doc.keep_mine(MAP).unwrap();
            }
            fs::write(&path, &new).unwrap();
            doc.take_theirs(disk::MANIFEST).unwrap();
            if at == 1 {
                assert_eq!((doc.map(), doc.is_loose(MAP)), (Some(MAP), true));
                turn();
                wait(|| {
                    doc.news();
                    doc.map() == Some(NEW)
                });
            }
            assert_eq!((doc.map(), doc.kept()), (Some(NEW), &kept), "{at}");
            assert_eq!(doc.map_row().unwrap().id, "vault");
            assert_eq!(doc.shifts().len(), 1);
            if at == 2 || edited {
                assert_eq!(doc.save(), Err(Fault::Changed(NEW.into())));
                doc.keep_mine(NEW).unwrap();
            }
            assert_eq!(doc.undo().as_deref(), Some("mod.txt changed outside"));
            assert_eq!((doc.map(), doc.kept()), (Some(MAP), &kept));
            assert!(doc.is_touched(MAP), "it is not on the disk under this name");
            doc.redo();
            assert_eq!((doc.map(), doc.is_loose(NEW)), (Some(NEW), false));
            assert_eq!(doc.save(), Ok(1));
            assert!(!folder.join("maps/map_first").exists());
            let saved = fs::read_to_string(folder.join(NEW)).unwrap();
            assert_eq!(**doc.kept(), serde_json::from_str::<Value>(&saved).unwrap());
            doc.undo();
            doc.undo();
            assert_eq!(doc.save(), Ok(2));
            fs::remove_dir_all(folder.join("maps/map_vault")).unwrap();
        }
    }

    #[test]
    fn a_map_that_is_taken_out_never_gives_its_work_to_another() {
        let (bench, mut doc) = bench("taken_out");
        let folder = bench.0.join("my_mod");
        let path = folder.join(disk::MANIFEST);
        let one = fs::read_to_string(&path).unwrap();
        let two = one.replace("maps = first", "maps = first twin");
        fs::write(&path, starts::section(&two, "twin", "First map", "")).unwrap();
        fs::create_dir(folder.join("maps/map_twin")).unwrap();
        let twin = folder.join("maps/map_twin/plan.txt");
        fs::copy(bench.0.join(FILE), &twin).unwrap();
        let before = fs::read_to_string(&twin).unwrap();
        doc.open(&folder).unwrap();
        put(&mut doc, 0);
        let text = fs::read_to_string(&path).unwrap();
        let text = text
            .replace("first twin", "twin")
            .replace("[map first]", "[old first]");
        fs::write(&path, text).unwrap();
        fs::remove_dir_all(folder.join("maps/map_first")).unwrap();
        doc.take_theirs(disk::MANIFEST).unwrap();
        assert_eq!((doc.map(), doc.is_loose(MAP)), (Some(MAP), true));
        doc.keep_mine(MAP).unwrap();
        assert_eq!(doc.save(), Ok(1));
        assert_eq!(fs::read_to_string(&twin).unwrap(), before);
        assert!(bench.read(FILE).contains("blocks"));
    }

    #[test]
    fn a_second_plan_is_asked_about_and_the_first_stays() {
        let (bench, _) = bench("second");
        let folder = bench.0.join("my_mod");
        let loose = folder.join("plan.json");
        fs::rename(bench.0.join(FILE), &loose).unwrap();
        let first = fs::read_to_string(&loose).unwrap();
        let mut doc = bench.doc();
        doc.open(&folder).unwrap();
        assert!(doc.doubles().is_none());
        let second = first.replace("\"radius\": 922", "\"radius\": 900");
        fs::write(bench.0.join(FILE), &second).unwrap();
        let mut news = vec![];
        wait(|| {
            news.extend(doc.news());
            !news.is_empty()
        });
        assert_eq!(news, [MAP]);
        assert!(doc.is_touched(MAP) && doc.shifts()[0].both);
        assert_eq!(doc.second_of(MAP), Some("plan.json"));
        assert_eq!(doc.save(), Err(Fault::Changed(MAP.into())));
        doc.take_theirs(MAP).unwrap();
        assert_eq!(doc.kept()["lights"][0]["radius"], json!(900));
        doc.undo();
        assert_eq!(doc.save(), Ok(1));
        assert_eq!(fs::read_to_string(&loose).unwrap(), first);
        let two = doc.doubles().unwrap();
        assert_eq!((&*two.to, &*two.from), (MAP, "plan.json"));
    }

    #[test]
    fn a_plan_that_cannot_be_read_says_so() {
        let bench = Bench::new("broken");
        fs::write(bench.0.join("mod.txt"), "id = a_b\n[map one]\ndir = one\n").unwrap();
        fs::create_dir(bench.0.join("one")).unwrap();
        fs::write(bench.0.join("one/plan.txt"), "{\"rooms\": [}").unwrap();
        let mut doc = bench.doc();
        let why = doc.open(&bench.0).unwrap_err();
        assert!(
            why.contains("one/plan.txt") && why.contains("line 1"),
            "{why}"
        );
        assert!(doc.open(&bench.0.join("nothing")).is_err());
        assert!(doc.is_open(), "a wrong path does not close what is open");
    }
}
