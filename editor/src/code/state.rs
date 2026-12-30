use super::faults::{self, Around, Fault};
use super::helper;
use super::host::{Ask, Luau, Offer, Raw, module};
use super::names::{Known, Names, renamed};
use super::sheet::Sheet;
use crate::desk::Desk;
use crate::doc::{Doc, disk, manifest};
use crate::plan::{Place, kinds, rows};
use nxparse::vfs;
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};
use std::ops::Range;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

pub const MAIN: &str = "scripts/main.luau";

#[derive(Clone)]
pub struct Paper {
    pub file: String,
    pub text: Arc<str>,
    pub sheet: Rc<Sheet>,
    pub rules: Rc<Vec<super::rules::Entry>>,
    pub faults: Vec<Fault>,
    known: Option<Known>,
    raws: Option<Vec<Raw>>,
}

impl Paper {
    #[cfg(test)]
    pub fn of(text: &str) -> Paper {
        Paper::new("scripts/test.luau", text.into())
    }

    pub fn empty(file: &str) -> Paper {
        Paper::new(file, "".into())
    }

    fn new(file: &str, text: Arc<str>) -> Paper {
        let names = file.starts_with("scripts/names/");
        let known = names.then(|| Known::read(&text));
        let sheet = if names || module(file).is_none() {
            Sheet::plain(&text)
        } else {
            Sheet::new(&text)
        };
        let rules = Rc::new(super::rules::read(&sheet, &text));
        Paper {
            file: file.into(),
            sheet: Rc::new(sheet),
            rules,
            faults: vec![],
            known,
            raws: None,
            text,
        }
    }
}

#[derive(Default)]
pub struct Code {
    folder: Option<PathBuf>,
    files: Vec<String>,
    papers: Vec<Paper>,
    luau: Luau,
    pub names: Names,
    known: Known,
    shown: String,
    from: Option<(String, u64)>,
    fresh: bool,
    turns: u64,
    sent: BTreeSet<i64>,
    right: HashMap<String, (Arc<Value>, Arc<str>)>,
}

pub(crate) struct Cut {
    turn: u64,
    pasted: Option<u64>,
    names: Vec<(Place, String)>,
}

fn scripts(doc: &Doc) -> Vec<String> {
    let main = main_file(doc);
    let mut links = None;
    doc.maps()
        .filter(|(row, _)| vfs::map_id_ok(&row.id))
        .filter_map(|(row, plan)| {
            let file = helper::map_file(&row.id, &main);
            if !doc.has(&file) {
                return None;
            }
            let shared = || doc.plan_links(doc.map().into_iter());
            (Some(plan) == doc.map() || links.get_or_insert_with(shared).contains_key(plan))
                .then_some(file)
        })
        .collect()
}

pub fn cutting(doc: &mut Doc, cut: bool) {
    doc.cut = None;
    if !cut {
        return;
    }
    let plan = doc.kept();
    let titles = kinds::titles(plan, &rows::places(plan));
    let mut taken: BTreeSet<String> = titles.values().cloned().collect();
    for file in scripts(doc) {
        if let Ok(Some(text)) = doc.text(&file) {
            taken.extend(Sheet::new(&text).things.into_iter().map(|t| t.name));
        }
    }
    let mut names = vec![];
    for &place in doc.chosen() {
        if place.index.is_some()
            && let Some(name) = titles.get(&place)
        {
            let mark = rows::free_name(&format!("{name} (deleted)"), |s| taken.contains(s));
            taken.insert(mark.clone());
            names.push((place, mark));
        }
    }
    doc.cut = Some(Cut {
        turn: doc.turns() + 1,
        pasted: None,
        names,
    });
}

pub fn pasting(doc: &Doc) -> bool {
    doc.cut.as_ref().is_some_and(|cut| {
        doc.applied_here(cut.turn) && !cut.pasted.is_some_and(|turn| doc.applied_here(turn))
    })
}

pub fn pasted(doc: &mut Doc, places: &[Place]) {
    let titles = kinds::titles(doc.kept(), &rows::places(doc.kept()));
    let turn = doc.turns();
    let Some(cut) = &mut doc.cut else { return };
    cut.pasted = Some(turn);
    let mut new = HashMap::new();
    for ((_, mark), place) in cut.names.iter().zip(places) {
        if let Some(name) = titles.get(place) {
            new.insert(mark.clone(), name.clone());
        }
    }
    rewrite(doc, scripts(doc), &new, false);
}

fn script_titles(plan: &Value) -> HashMap<Place, String> {
    let mut titles = kinds::titles(plan, &rows::places(plan));
    titles.retain(|p, _| match p.list {
        "actors" | "triggers" | "doors" | "movers" | "exit" => true,
        "windows" => rows::row(plan, p).is_some_and(|r| r["glass"] != "none" && r["glass"] != ""),
        _ => false,
    });
    titles
}

pub(crate) fn follow(doc: &mut Doc, old: &Value, version: u64) {
    let files = scripts(doc);
    if files.is_empty() {
        return;
    }
    let outside = doc.from_outside(version);
    let before = script_titles(old);
    let after = script_titles(doc.kept());
    let taken: BTreeSet<_> = after.values().collect();
    let cut = doc.cut.as_ref().filter(|c| c.turn == doc.turns());
    let mut new = HashMap::new();
    for (place, name) in before {
        if let Some(now) = doc.now(place, version) {
            if let Some(title) = after.get(&now).filter(|title| **title != name) {
                new.insert(name, title.clone());
            }
        } else if let Some((_, mark)) = cut.and_then(|c| c.names.iter().find(|p| p.0 == place)) {
            new.insert(name, mark.clone());
        } else if !outside && taken.contains(&name) {
            new.insert(name.clone(), format!("{name} (deleted)"));
        }
    }
    rewrite(doc, files, &new, outside);
}

fn rewrite(doc: &mut Doc, files: Vec<String>, new: &HashMap<String, String>, outside: bool) {
    if new.is_empty() {
        return;
    }
    for file in files {
        if outside && doc.just_taken(&file) {
            continue;
        }
        let Ok(Some(old)) = doc.text(&file) else {
            continue;
        };
        let sheet = Sheet::new(&old);
        if let Some(text) = renamed(&old, &sheet, new) {
            let _ = doc.rename_in(&file, &text);
            if outside {
                let map = doc.map().unwrap_or_default();
                let used: BTreeSet<_> = sheet
                    .things
                    .iter()
                    .map(|t| &t.name)
                    .filter(|n| new.contains_key(*n))
                    .collect();
                let names = if used.len() == 1 {
                    "One name in"
                } else {
                    "The names in"
                };
                doc.followed = Some(format!(
                    "{map} was changed outside. {names} {file} went along."
                ));
            }
        }
    }
}

pub fn changed(old: &str, new: &str) -> (Range<usize>, Range<usize>) {
    let (a, b) = (old.as_bytes(), new.as_bytes());
    let mut head = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    while !(old.is_char_boundary(head) && new.is_char_boundary(head)) {
        head -= 1;
    }
    let same = a[head..].iter().rev().zip(b[head..].iter().rev());
    let mut tail = same.take_while(|(x, y)| x == y).count();
    while !(old.is_char_boundary(a.len() - tail) && new.is_char_boundary(b.len() - tail)) {
        tail -= 1;
    }
    (head..a.len() - tail, head..b.len() - tail)
}

fn moved(faults: &[Fault], old: &str, new: &str, sheet: &Sheet) -> Vec<Fault> {
    let (was, is) = changed(old, new);
    let one = |f: &Fault| {
        let at = if f.at.end < was.start {
            f.at.clone()
        } else if f.at.start > was.end {
            let to = |i: usize| i - was.end + is.end;
            to(f.at.start)..to(f.at.end)
        } else {
            return None;
        };
        Some(Fault {
            line: sheet.line(at.start),
            at,
            ..f.clone()
        })
    };
    faults.iter().filter_map(one).collect()
}

pub fn main_file(doc: &Doc) -> String {
    let own = &doc.manifest().script;
    if own.is_empty() {
        MAIN.into()
    } else {
        own.clone()
    }
}

pub fn map_file(doc: &Doc) -> Option<String> {
    let row = doc.map_row().filter(|r| vfs::map_id_ok(&r.id))?;
    Some(helper::map_file(&row.id, &main_file(doc)))
}

pub fn no_map_file(doc: &Doc) -> &'static str {
    if doc.map_row().is_some() {
        "The game cannot use this map's name in mod.txt. Change it before writing a script."
    } else {
        "Add this map to mod.txt before writing a script."
    }
}

impl Code {
    pub fn paper(&self, file: &str) -> Option<&Paper> {
        self.papers.iter().find(|p| p.file == file)
    }

    pub fn known(&self, doc: &Doc, map: &str) -> Option<&Known> {
        if doc.map_row().is_some_and(|r| r.id == map) {
            return Some(&self.known);
        }
        self.paper(&helper::names_file(map))?.known.as_ref()
    }

    pub fn sent(&self) -> &BTreeSet<i64> {
        &self.sent
    }

    pub fn sent_on(&self, doc: &Doc, plan: &str) -> BTreeSet<i64> {
        if doc.map() == Some(plan) {
            return self.sent.clone();
        }
        let id = doc.maps().find(|m| m.1 == plan).map(|m| m.0.id.as_str());
        let all = self.papers.iter().map(|p| (p.file.as_str(), &*p.text));
        let all: Vec<(&str, &str)> = all.collect();
        nxmap::told_in(&all, id.unwrap_or_default())
    }

    fn sends(&self, shown: &str) -> BTreeSet<i64> {
        let mut out = BTreeSet::new();
        for paper in self.own_scripts() {
            out.extend(nxmap::told(&paper.text));
            if paper.sheet.map(&paper.text).is_some_and(|m| m.0 == shown) {
                let all = paper.sheet.sets_off(&paper.text).into_iter();
                let targets = all
                    .map(|(_, _, name)| name)
                    .chain(paper.sheet.opened.iter().map(String::as_str));
                let named = targets.filter_map(|name| self.names.get(name));
                out.extend(named.map(|n| n.tag).filter(|t| *t != 0));
            }
        }
        out
    }

    pub fn turns(&self) -> u64 {
        self.turns
    }

    pub fn papers(&self) -> &[Paper] {
        &self.papers
    }

    pub fn is_busy(&self) -> bool {
        self.luau.is_busy()
    }

    pub fn ask(&mut self, ask: Ask) {
        self.luau.ask(ask);
    }

    pub fn offers(&mut self) -> Option<(u64, Vec<Offer>)> {
        self.luau.offers()
    }

    pub fn look_again(&mut self) {
        self.folder = None;
    }

    pub fn own_scripts(&self) -> impl Iterator<Item = &Paper> {
        self.papers
            .iter()
            .filter(|p| module(&p.file).is_some() && !helper::is_made(&p.file, &p.text))
    }

    pub fn take_in(&mut self, doc: &mut Doc, file: &str) {
        let there = matches!(doc.text(file), Ok(Some(_)));
        if there && !disk::is_plan(file) && !self.files.iter().any(|f| f == file) {
            self.files.push(file.into());
            let text = doc.text(file).ok().flatten().unwrap_or_default();
            self.papers.push(Paper::new(file, text));
        }
    }

    fn list(&mut self, doc: &Doc) -> bool {
        if self.folder.as_deref() != doc.folder() {
            self.folder = doc.folder().map(Into::into);
            self.files = self
                .folder
                .as_deref()
                .map(disk::scripts)
                .unwrap_or_default();
            return true;
        }
        for file in doc.files() {
            if module(file).is_some() && !self.files.iter().any(|f| f == file) {
                self.files.push(file.into());
            }
        }
        false
    }

    fn read(&mut self, doc: &mut Doc, first: &str) {
        let anew = self.list(doc);
        let mut changed = anew;
        let mut papers = Vec::with_capacity(self.papers.len());
        for file in &self.files {
            let Ok(Some(text)) = doc.text(file) else {
                changed |= self.papers.iter().any(|p| p.file == *file);
                continue;
            };
            let old = self.papers.iter().position(|p| p.file == *file);
            let old = old.map(|i| self.papers.swap_remove(i));
            papers.push(match old {
                Some(old) if Arc::ptr_eq(&old.text, &text) || old.text == text => old,
                old => {
                    changed = true;
                    let mut new = Paper::new(file, text);
                    if let Some(old) = old {
                        new.faults = moved(&old.faults, &old.text, &new.text, &new.sheet);
                    }
                    new
                }
            });
        }
        papers.sort_by(|a, b| a.file.cmp(&b.file));
        self.papers = papers;
        if changed {
            self.fresh = true;
        }
        if changed && !self.papers.is_empty() {
            let one = |p: &Paper| {
                let ours = p.file == helper::FILE && helper::is_ours(&p.text);
                let text = if ours {
                    helper::TYPES.into()
                } else {
                    p.text.clone()
                };
                (p.file.clone(), text)
            };
            let scripts = self.papers.iter().filter(|p| module(&p.file).is_some());
            self.luau.send(scripts.map(one).collect(), first);
        }
    }

    fn learn(&mut self, desk: &mut Desk) {
        let live = &desk.live;
        let Some(map) = desk.doc.map().map(str::to_owned) else {
            self.names = Names::default();
            self.from = None;
            return;
        };
        let here = (map, live.shape.stamp());
        if desk.doc.is_sketch() || !live.is_fresh(&desk.doc) || self.from.as_ref() == Some(&here) {
            return;
        }
        let shape = &live.shape;
        self.names = Names::new(&shape.plan, &shape.geometry, &shape.titles);
        self.from = Some(here);
        let known = Known::of(&self.names);
        if known != self.known {
            self.known = known;
            self.fresh = true;
        }
    }

    fn derive(&mut self, doc: &mut Doc) {
        let Some(row) = doc.map_row().filter(|r| !r.id.is_empty()) else {
            return;
        };
        let file = helper::names_file(&row.id);
        let here = self.paper(&file).is_some() && doc.has(&file);
        if here
            && doc.is_unsaved()
            && self
                .from
                .as_ref()
                .is_some_and(|f| Some(f.0.as_str()) == doc.map() && f.1 == doc.version())
        {
            let _ = doc.derive(&file, &self.names.file());
        }
    }

    fn judge(&mut self, doc: &Doc) {
        if let Some(mut news) = self.luau.news() {
            for paper in &mut self.papers {
                let ours = paper.file == helper::FILE && helper::is_ours(&paper.text);
                if let Some((text, raws)) = news.remove(&paper.file)
                    && !ours
                    && *text == *paper.text
                {
                    paper.raws = Some(raws);
                    self.fresh = true;
                }
            }
        }
        let shown = doc.map_row().map_or("", |r| r.id.as_str());
        if !std::mem::take(&mut self.fresh) && self.shown == shown {
            return;
        }
        self.turns += 1;
        let maps: Vec<String> = doc.maps().map(|m| m.0.id.clone()).collect();
        shown.clone_into(&mut self.shown);
        self.sent = self.sends(shown);
        let files: Vec<String> = self.papers.iter().map(|p| p.file.clone()).collect();
        let files: Vec<&str> = files.iter().map(String::as_str).collect();
        let maps: Vec<&str> = maps.iter().map(String::as_str).collect();
        let mut out = vec![];
        for paper in &self.papers {
            let raws = paper.raws.as_ref();
            let raws = raws.filter(|_| !helper::is_made(&paper.file, &paper.text));
            let known = |map: &str| {
                if map == shown {
                    return Some(&self.known);
                }
                self.paper(&helper::names_file(map))?.known.as_ref()
            };
            let around = Around {
                files: &files,
                maps: &maps,
                known: &known,
            };
            out.push(raws.map(|raws| faults::read(&paper.text, &paper.sheet, raws, &around)));
        }
        for (paper, faults) in self.papers.iter_mut().zip(out) {
            if let Some(faults) = faults {
                paper.faults = faults;
            }
        }
    }

    pub fn faults(&self) -> Vec<(String, usize, String, bool)> {
        let one = |p: &Paper| {
            let file = p.file.clone();
            let row = move |f: &Fault| (file.clone(), f.line + 1, f.words.clone(), f.bad);
            p.faults.iter().map(row).collect::<Vec<_>>()
        };
        self.papers.iter().flat_map(one).collect()
    }
}

pub fn tick(desk: &mut Desk, first: &str) {
    let mut code = std::mem::take(&mut desk.script.code);
    if let Some(words) = desk.doc.followed.take() {
        desk.say(&words);
    }
    code.learn(desk);
    code.derive(&mut desk.doc);
    code.read(&mut desk.doc, first);
    code.judge(&desk.doc);
    desk.script.code = code;
}

pub fn fresh(desk: &mut Desk) {
    desk.script.code.read(&mut desk.doc, &desk.script.file);
    let own = desk.script.code.own_scripts();
    let asked: Vec<String> = own.filter_map(|p| Some(p.sheet.map(&p.text)?.0)).collect();
    if !asked.is_empty() && matches!(desk.doc.text(helper::FILE), Ok(None)) {
        let _ = desk.doc.derive(helper::FILE, helper::TEXT);
    }
    let maps: Vec<(String, String)> = desk
        .doc
        .maps()
        .filter(|m| !m.0.id.is_empty())
        .map(|m| (m.0.id.clone(), m.1.to_owned()))
        .collect();
    let links = desk.doc.plan_links(desk.doc.unsaved());
    for (id, file) in maps {
        let names = helper::names_file(&id);
        let Ok(now) = desk.doc.text(&names) else {
            continue;
        };
        if now.is_none() && !asked.contains(&id) {
            continue;
        }
        let Ok(plan) = desk.doc.plan_in(links.get(&file).unwrap_or(&file)) else {
            continue;
        };
        let known = desk.script.code.right.get(&names);
        if known.is_some_and(|k| Arc::ptr_eq(&k.0, &plan) && now.as_ref() == Some(&k.1)) {
            continue;
        }
        let titles = kinds::titles(&plan, &rows::places(&plan));
        let text = Names::new(&plan, &nxmap::geometry(&plan), &titles).file();
        if desk.doc.derive(&names, &text).is_ok() {
            desk.script.code.right.insert(names, (plan, text.into()));
        }
    }
}

type Files = Vec<(String, String)>;
pub fn host(text: &str) -> bool {
    text.lines()
        .take_while(|s| manifest::head(s).is_none())
        .filter_map(manifest::pair)
        .any(|(key, value)| {
            key == "net" && value.split_whitespace().next() == Some("host_authority")
        })
}

pub fn modern(text: &str) -> bool {
    text.lines()
        .take_while(|s| manifest::head(s).is_none())
        .filter_map(manifest::pair)
        .any(|(key, value)| key == "format" && value.trim() == "2")
}

pub fn write_rule(
    desk: &mut Desk,
    words: &str,
    file: &str,
    text: &str,
    joined: bool,
) -> Result<(), String> {
    let mut all = with_rest(desk, file, text)?;
    if super::rules::uses_rules(text) {
        let manifest = disk::MANIFEST;
        if !all.iter().any(|(f, _)| f == manifest) {
            let old = desk
                .doc
                .text(manifest)?
                .ok_or("This mod needs a mod.txt file.")?;
            all.push((manifest.into(), old.to_string()));
        }
        if let Some((_, body)) = all.iter_mut().find(|(f, _)| f == manifest) {
            if !host(body) {
                *body = manifest::set(body, "", "net", "host_authority");
            }
            if super::rules::needs_update(text) && !modern(body) {
                *body = manifest::set(body, "", "format", "2");
            }
        }
    }
    if joined {
        for (file, text) in all {
            desk.doc.join(&file, &text)?;
        }
        return Ok(());
    }
    let files: Vec<_> = all
        .iter()
        .map(|(f, t)| (f.as_str(), Some(t.as_str())))
        .collect();
    desk.doc.write_all(words, false, &files)
}

fn with_rest(desk: &mut Desk, file: &str, text: &str) -> Result<Files, String> {
    let mut all: Files = vec![(file.into(), text.into())];
    if module(file).is_none() {
        return Ok(all);
    }
    let new = desk.doc.text(file)?.is_none();
    let main = main_file(&desk.doc);
    let own = map_file(&desk.doc).filter(|own| own == file);
    if let (Some(file), Some(row)) = (own, desk.doc.map_row()) {
        let id = row.id.clone();
        let map = desk.doc.text(helper::FILE)?;
        let ours = map.as_ref().is_none_or(|m| helper::is_ours(m));
        if !new
            && (!ours
                || map.as_ref().is_some_and(|m| !helper::is_old(m))
                    && desk.doc.has(&helper::names_file(&id)))
        {
            return Ok(all);
        }
        let uses = Sheet::new(text).map(text).is_some();
        if new && ours && !uses {
            all[0].1 = format!("{}\n{text}", helper::head(&id));
        }
        if new {
            let old = desk.doc.text(&main)?.unwrap_or_default();
            all.push((
                main.clone(),
                helper::with_line(&old, module(&file).unwrap_or(&id)),
            ));
        }
        if ours && (new || uses) {
            if map.is_none_or(|m| helper::is_old(&m)) {
                all.push((helper::FILE.into(), helper::TEXT.into()));
            }
            let names = helper::names_file(&id);
            if new || desk.doc.text(&names)?.is_none() {
                all.push((names, desk.script.code.names.file()));
            }
        }
    }
    if new
        && desk.doc.manifest().script.is_empty()
        && let Some(old) = desk.doc.text(disk::MANIFEST)?
    {
        let new = manifest::set(&old, "", "script", &main);
        all.push((disk::MANIFEST.into(), new));
    }
    Ok(all)
}

pub fn write(
    desk: &mut Desk,
    words: &str,
    goes_on: bool,
    file: &str,
    text: &str,
) -> Result<(), String> {
    let all = with_rest(desk, file, text)?;
    let all: Vec<(&str, Option<&str>)> = all
        .iter()
        .map(|(file, text)| (file.as_str(), Some(text.as_str())))
        .collect();
    desk.doc.write_all(words, goes_on, &all)
}

pub fn join(desk: &mut Desk, file: &str, text: &str) -> Result<(), String> {
    for (file, text) in with_rest(desk, file, text)? {
        desk.doc.join(&file, &text)?;
    }
    Ok(())
}

pub fn has_own_helper(desk: &mut Desk) -> bool {
    let there = desk.doc.text(helper::FILE);
    there.is_ok_and(|t| t.is_some_and(|t| !helper::is_ours(&t)))
}

pub fn uses(desk: &Desk, title: &str) -> Vec<(String, usize)> {
    let mut out = vec![];
    for paper in desk.script.code.own_scripts() {
        for named in paper.sheet.things.iter().filter(|t| t.name == title) {
            let line = paper.sheet.line(named.at.start) + 1;
            out.push((paper.file.clone(), line));
        }
    }
    out
}

pub fn about(desk: &Desk, place: &Place) -> Vec<String> {
    let title = desk.title(place);
    let Some(file) = map_file(&desk.doc) else {
        return vec![];
    };
    let Some(paper) = desk.script.code.paper(&file) else {
        return vec![];
    };
    let whens = paper.sheet.whens.iter().filter(|w| w.thing == title);
    whens.map(|w| super::pieces::sentence(paper, w)).collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::doc::starts;
    use crate::live::Shape;

    fn turn(desk: &mut Desk) {
        let plan = desk.doc.plan().clone();
        desk.live.shape = Arc::new(Shape {
            version: desk.doc.version(),
            geometry: nxmap::geometry(&plan),
            titles: kinds::titles(&plan, &rows::places(&plan)),
            plan,
            ..Shape::default()
        });
        tick(desk, "");
    }

    #[cfg(unix)]
    #[test]
    fn a_renamed_thing_keeps_both_scripts_through_a_plan_link() {
        use std::fs;
        let root = std::env::temp_dir().join(format!("quarry-alias-{}", std::process::id()));
        let folder = root.join("mod");
        fs::create_dir_all(folder.join("scripts")).unwrap();
        fs::write(
            folder.join("mod.txt"),
            "[episode one]\nmaps = a b ending\n[map a]\n[map b]\n",
        )
        .unwrap();
        fs::write(
            folder.join("a.json"),
            r#"{"actors":[{"kind":"beast_hollow","at":[64,0,0]}]}"#,
        )
        .unwrap();
        std::os::unix::fs::symlink("a.json", folder.join("b.json")).unwrap();
        for map in ["a", "b"] {
            let script = format!(
                r#"local map = require("map")("{map}")
local guard = map.thing("Hollow")"#
            );
            fs::write(folder.join(format!("scripts/{map}.luau")), script).unwrap();
        }
        let mut desk = Desk {
            doc: Doc::at(root.join("home")),
            ..Desk::default()
        };
        desk.doc.open(&folder).unwrap();
        desk.doc.plan_in("b.json").unwrap();
        desk.doc.change("Rename", |p| {
            p["actors"][0]["editor"] = serde_json::json!({"name":"Guard"})
        });
        for name in ["Guard", "Hollow", "Guard"] {
            fresh(&mut desk);
            let snap = desk.doc.snapshot().unwrap();
            assert_eq!(snap.plan("a.json").unwrap(), snap.plan("b.json").unwrap());
            for map in ["a", "b"] {
                let file = format!("scripts/{map}.luau");
                assert!(
                    snap.text(&file)
                        .unwrap()
                        .unwrap()
                        .contains(&format!(r#"thing("{name}")"#))
                );
                let names = snap.text(&helper::names_file(map)).unwrap().unwrap();
                assert!(names.contains(&format!(r#"["{name}"]"#)));
            }
            desk.doc.save().unwrap();
            assert!(folder.join("b.json").is_symlink());
            assert_eq!(
                desk.doc.plan_in("a.json").unwrap(),
                desk.doc.plan_in("b.json").unwrap()
            );
            if name == "Hollow" {
                desk.doc.redo().unwrap();
            } else {
                desk.doc.undo().unwrap();
            }
        }
        drop(desk);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn maps_sharing_a_plan_have_their_own_door_scripts() {
        let root = std::env::temp_dir().join(format!("quarry-doors-{}", std::process::id()));
        let folder = disk::create(&root, "doors", &starts::ALL[2], "").unwrap();
        let about = "[episode one]\nmaps = a b ending\n[map a]\ndir = maps/map_first\n[map b]\ndir = maps/map_first\n";
        std::fs::write(folder.join("mod.txt"), about).unwrap();
        let mut desk = Desk {
            doc: Doc::at(root.join("home")),
            ..Desk::default()
        };
        desk.doc.open(&folder).unwrap();
        desk.doc.change("Gate", |plan| {
            let gate = &mut plan["doors"][0];
            gate["kind"] = "destpathvator_trig".into();
            gate["tag"] = 7.into();
            gate["editor"] = serde_json::json!({"name":"Gate"});
        });
        let script = r#"local map = require("map")("b")
map.thing("Gate"):open()"#;
        desk.doc
            .write("Script", false, "scripts/b.luau", script)
            .unwrap();
        turn(&mut desk);
        assert!(desk.script.code.sent().is_empty());
        desk.doc.select_row(Some("b".into()));
        tick(&mut desk, "");
        assert_eq!(desk.script.code.sent(), &BTreeSet::from([7]));
        for (action, opens) in [("open", true), ("close", false), ("keep_open", true)] {
            let rule = format!(
                r#"local map = require("map")("b")
map.control(map.thing("Gate"), "{action}")"#
            );
            desk.doc
                .write("Rule", false, "scripts/b.luau", &rule)
                .unwrap();
            turn(&mut desk);
            assert_eq!(desk.script.code.sent().contains(&7), opens);
        }
        desk.doc.select_row(Some("a".into()));
        tick(&mut desk, "");
        assert!(desk.script.code.sent().is_empty());
        drop(desk);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_script_keeps_its_names_when_its_map_is_opened_again() {
        let root = std::env::temp_dir().join(format!("quarry-state-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let folder = disk::create(&root, "mod", &starts::ALL[1], "").unwrap();
        let mut desk = Desk {
            doc: Doc::at(root.join("home")),
            ..Desk::default()
        };
        desk.doc.open(&folder).unwrap();
        let row = serde_json::json!({"kind": "item_redkey", "at": [0, 0, 0]});
        desk.doc
            .change("Key", |plan| rows::add(plan, "actors", row));
        turn(&mut desk);
        let old = desk.title(&Place::row("actors", 0));
        let file = map_file(&desk.doc).unwrap();
        let words = format!(
            "local map = require(\"map\")(\"first\")\nmap.thing(\"{old}\"):when(\"taken\", print)\n"
        );
        desk.doc.write("Script", false, &file, &words).unwrap();
        turn(&mut desk);
        let map = desk.doc.map().unwrap().to_owned();
        desk.doc.open_map(&map).unwrap();
        turn(&mut desk);
        assert_eq!(desk.doc.text(&file).unwrap().as_deref(), Some(&*words));
        desk.doc.change("Name", |plan| {
            plan["actors"][0]["editor"] = serde_json::json!({"name": "Way out"});
        });
        turn(&mut desk);
        let now = desk.doc.text(&file).unwrap().unwrap();
        assert!(now.contains("(\"Way out\")"), "{now}");
        desk.doc.undo();
        assert_eq!(desk.doc.text(&file).unwrap().as_deref(), Some(&*words));
        drop(desk);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn another_program_changes_the_plan_and_the_script_stays_right() {
        let root = std::env::temp_dir().join(format!("quarry-outside-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let folder = disk::create(&root, "mod", &starts::ALL[1], "").unwrap();
        let mut desk = Desk {
            doc: Doc::at(root.join("home")),
            ..Desk::default()
        };
        desk.doc.open(&folder).unwrap();
        let map = desk.doc.map().unwrap().to_owned();
        let file = map_file(&desk.doc).unwrap();
        let actors = |all: &[(&str, i64)]| {
            let row =
                |(kind, at): &(&str, i64)| serde_json::json!({"kind": kind, "at": [at, 0, 0]});
            serde_json::Value::Array(all.iter().map(row).collect())
        };
        let (one, two) = (("beast_hollow", 0), ("beast_hollow", 90));
        let (brute, soda) = (("beast_brute", 180), ("food_soda", 270));
        let names = "map.thing(\"Brute\") map.thing(\"Hollow 2\") map.thing(\"Soda\")";
        let words = format!("local map = require(\"map\")(\"first\")\n{names}\n");
        desk.doc.change("Things", |plan| {
            plan["actors"] = actors(&[one, two, brute, soda]);
        });
        desk.doc.write("Script", false, &file, &words).unwrap();
        desk.doc.save().unwrap();
        turn(&mut desk);
        let outside = |desk: &mut Desk, all: &[(&str, i64)]| {
            let path = folder.join(&map);
            let text = std::fs::read_to_string(&path).unwrap();
            let mut plan: serde_json::Value = serde_json::from_str(&text).unwrap();
            plan["actors"] = actors(all);
            std::fs::write(&path, plan.to_string()).unwrap();
            desk.doc.take_theirs(&map).unwrap();
            turn(desk);
            desk.doc.text(&file).unwrap().unwrap().to_string()
        };
        let moved = [soda, brute, two, one].map(|(kind, at)| (kind, at + 7));
        assert_eq!(outside(&mut desk, &moved), words, "other places and order");
        let new = ("beast_hollow", 900);
        let all = [
            ("food_soda", 277),
            ("beast_brute", 187),
            new,
            ("beast_hollow", 97),
        ];
        assert_eq!(outside(&mut desk, &all), words, "a Hollow 2 is there");
        let now = outside(&mut desk, &[new, all[0], all[1], all[2], all[3]]);
        assert!(now.contains("(\"Hollow 3\")"), "one more in front: {now}");
        assert!(!desk.doc.is_touched(&file) && desk.doc.is_unsaved());
        std::fs::write(folder.join(&file), "-- theirs\n").unwrap();
        assert_eq!(desk.doc.save(), Ok(0), "what another program wrote stays");
        assert_eq!(
            desk.doc.text(&file).unwrap().as_deref(),
            Some("-- theirs\n")
        );
        std::fs::write(folder.join(&file), &words).unwrap();
        desk.doc.take_theirs(&file).unwrap();
        let both = outside(&mut desk, &[new, new, all[0], all[1], all[2], all[3]]);
        assert_eq!(both, words, "the script came with the plan");
        drop(desk);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_names_are_right_when_the_plan_was_changed_while_the_mod_was_closed() {
        let root = std::env::temp_dir().join(format!("quarry-closed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let folder = disk::create(&root, "mod", &starts::ALL[1], "").unwrap();
        let open = || {
            let mut desk = Desk {
                doc: Doc::at(root.join("home")),
                ..Desk::default()
            };
            desk.doc.open(&folder).unwrap();
            desk
        };
        let mut desk = open();
        let brute = serde_json::json!({"kind": "beast_brute", "at": [0, 0, 0]});
        desk.doc
            .change("Brute", |plan| plan["actors"] = serde_json::json!([brute]));
        turn(&mut desk);
        let map = desk.doc.map().unwrap().to_owned();
        let file = map_file(&desk.doc).unwrap();
        write(&mut desk, "Script", false, &file, "p").unwrap();
        fresh(&mut desk);
        desk.doc.save().unwrap();
        fresh(&mut desk);
        assert!(!desk.doc.is_unsaved(), "nothing is new");
        desk.doc.close();
        let path = folder.join(&map);
        let plan = std::fs::read_to_string(&path).unwrap();
        let mut plan: Value = serde_json::from_str(&plan).unwrap();
        plan["actors"][0]["at"] = serde_json::json!([128, 0, 64]);
        std::fs::write(&path, plan.to_string()).unwrap();
        let mut desk = open();
        fresh(&mut desk);
        let names = helper::names_file("first");
        let now = desk.doc.text(&names).unwrap().unwrap();
        assert!(now.contains("vector.create(128, "), "{now}");
        desk.doc.save().unwrap();
        assert_eq!(
            std::fs::read_to_string(folder.join(names)).unwrap(),
            *now,
            "Save writes it"
        );
        drop(desk);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn maps_with_the_names_of_other_scripts_have_a_script_of_their_own() {
        let root = std::env::temp_dir().join(format!("quarry-names-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for id in ["map", "main", "story"] {
            let folder = disk::create(&root, id, &starts::ALL[1], "").unwrap();
            let about = folder.join(disk::MANIFEST);
            let text = std::fs::read_to_string(&about).unwrap();
            let text = text.replace("first", id);
            std::fs::write(about, text).unwrap();
            std::fs::rename(
                folder.join("maps/map_first"),
                folder.join(format!("maps/map_{id}")),
            )
            .unwrap();
            let mut desk = Desk {
                doc: Doc::at(root.join("home")),
                ..Desk::default()
            };
            desk.doc.open(&folder).unwrap();
            turn(&mut desk);
            let file = map_file(&desk.doc).unwrap();
            write(&mut desk, "Script", false, &file, "p").unwrap();
            crate::parts::story::write(&mut desk, id, id, "Once").unwrap();
            let of = |desk: &mut Desk, file: &str| desk.doc.text(file).unwrap().unwrap();
            assert_eq!(
                &*of(&mut desk, &file),
                format!("local map = require(\"map\")(\"{id}\")\n\np")
            );
            assert_eq!(&*of(&mut desk, helper::FILE), helper::TEXT);
            assert!(of(&mut desk, "scripts/story.luau").contains("ui/story/"));
            let main = of(&mut desk, MAIN);
            for name in [format!("maps/{id}"), "story".into()] {
                assert!(main.contains(&format!("require(\"{name}\")\n")), "{main}");
            }
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_story_is_shown_beside_a_script_of_that_name() {
        let root = std::env::temp_dir().join(format!("quarry-story-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let folder = disk::create(&root, "tale", &starts::ALL[1], "").unwrap();
        std::fs::create_dir(folder.join("scripts")).unwrap();
        std::fs::write(folder.join("scripts/story.luau"), "print(1)\n").unwrap();
        let mut desk = Desk {
            doc: Doc::at(root.join("home")),
            ..Desk::default()
        };
        desk.doc.open(&folder).unwrap();
        for words in ["Once", "Twice"] {
            crate::parts::story::write(&mut desk, "first", "First", words).unwrap();
        }
        let mut of = |file: &str| desk.doc.text(file).unwrap().unwrap();
        assert_eq!(&*of("scripts/story.luau"), "print(1)\n");
        assert!(of("scripts/shows_story.luau").contains("ui/story/"));
        assert_eq!(of(MAIN).matches("require(\"shows_story\")").count(), 1);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn undoing_a_first_script_keeps_its_names_off_the_disk() {
        let root = std::env::temp_dir().join(format!("quarry-undo-script-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let folder = disk::create(&root, "mod", &starts::ALL[1], "").unwrap();
        let mut desk = Desk {
            doc: Doc::at(root.join("home")),
            ..Desk::default()
        };
        desk.doc.open(&folder).unwrap();
        turn(&mut desk);
        let file = map_file(&desk.doc).unwrap();
        for immediate in [false, true] {
            desk.doc
                .change("Light", |p| p["ambient"] = serde_json::json!([0, 0, 0]));
            write(&mut desk, "Script", false, &file, "print(1)").unwrap();
            turn(&mut desk);
            desk.doc.undo();
            if !immediate {
                turn(&mut desk);
            }
            desk.doc.undo();
            fresh(&mut desk);
            desk.doc.save().unwrap();
            assert!(!folder.join(helper::names_file("first")).exists());
            assert!(!folder.join(helper::FILE).exists());
        }
        drop(desk);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_change_is_found_and_faults_move_along() {
        assert_eq!(changed("abcd", "abXcd"), (2..2, 2..3));
        assert_eq!(changed("aaa", "aa"), (2..3, 2..2));
        assert_eq!(changed("ä", "ö"), (0..2, 0..2));
        let old = "one\ntwo\nthree";
        let new = "one\nand\ntwo\nthree";
        let fault = Fault {
            at: 8..13,
            line: 2,
            words: String::new(),
            bad: true,
            thing: None,
        };
        let out = moved(&[fault], old, new, &Sheet::new(new));
        assert_eq!((out[0].at.clone(), out[0].line), (12..17, 3));
    }
}
