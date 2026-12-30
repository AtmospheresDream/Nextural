use super::{Part, flat, last, space};
use crate::code::state;
use crate::commands::Do;
use crate::desk::{Desk, Kind, Pane, Tool};
use crate::doc::{Fault, Shift, disk, keeper, manifest};
use crate::files::{Ask, Files};
use crate::look::Theme;
use crate::plan::{Place, class, kinds, rows};
use crate::settings;
use crate::tools;
use crate::ui::Ui;
use crate::view;
use crate::view::wire::Wire;
use crate::window::Want;
use nxmap::Weight;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct Shared {
    pub clip: rows::Rows,
    removed: rows::Rows,
    asked: Option<String>,
}

#[derive(Default)]
pub struct Work {
    asked: u64,
    left: Vec<keeper::Left>,
    comes: Option<keeper::Left>,
    outside: Option<String>,
    looked: bool,
    placed: Option<(PathBuf, String)>,
    views: HashMap<(PathBuf, String), ([flat::Place; 4], space::Shared)>,
    saw: (u64, u64),
    news: Vec<String>,
}

fn open(path: &Path, ui: &mut Ui, desk: &mut Desk, rescue: bool) -> bool {
    last::leaves(ui, desk);
    let done = if rescue
        && !path.exists()
        && let (Some(folder), Some(name)) =
            (path.parent(), path.file_name().and_then(|n| n.to_str()))
    {
        desk.doc.open_found(disk::Found {
            folder: folder.into(),
            plan: Some(name.into()),
        })
    } else if rescue && path.is_dir() {
        desk.doc.open_found(disk::Found {
            folder: path.into(),
            plan: None,
        })
    } else {
        desk.doc.open(path)
    };
    let opened = done.is_ok();
    match done {
        Ok(()) => {
            if let Some(folder) = desk.doc.folder().map(Path::to_path_buf) {
                let file = folder.join(disk::MANIFEST);
                let known = if file.is_file() {
                    file
                } else {
                    std::path::absolute(path).unwrap_or(path.into())
                };
                settings::remember(desk, &known);
                let name = folder.file_name().unwrap_or_default().to_string_lossy();
                let two = desk.doc.doubles().map_or(String::new(), |two| {
                    format!(
                        ". {} has two plans: {} is open, {} is left alone",
                        two.title, two.to, two.from
                    )
                });
                desk.say(&format!("Opened {name}{two}"));
            }
        }
        Err(why) => desk.fails(&why),
    }
    opened
}

fn way_to(left: &keeper::Left) -> PathBuf {
    if left.folder.join(disk::MANIFEST).is_file()
        || left.manifest.is_some()
        || left.files.iter().any(|f| f.file == disk::MANIFEST)
    {
        left.folder.clone()
    } else {
        left.folder.join(&left.map)
    }
}

pub fn open_map(file: &str, desk: &mut Desk) -> bool {
    match desk.doc.open_map(file) {
        Ok(()) => {
            desk.page = crate::desk::Page::Map;
            true
        }
        Err(why) => {
            desk.say(&why);
            false
        }
    }
}

fn is_full(why: &str) -> bool {
    let codes: &[&str] = if cfg!(windows) {
        &["112", "39"]
    } else {
        &["28"]
    };
    codes
        .iter()
        .any(|c| why.contains(&format!("(os error {c})")))
}

pub fn save(ui: &mut Ui, desk: &mut Desk) -> bool {
    crate::code::fresh(desk);
    let loose = desk.doc.unsaved().find(|f| desk.doc.is_loose(f));
    let loose = loose.map(str::to_owned);
    match desk.doc.save() {
        Ok(count) => {
            desk.facts.unsaved = false;
            desk.say(&match (count, loose) {
                (_, Some(file)) => format!("Saved, but mod.txt has no map for {file}"),
                (0, _) => "Everything is saved".to_owned(),
                (1, _) => "Saved".to_owned(),
                (n, _) => format!("Saved {n} files"),
            });
            true
        }
        Err(Fault::Changed(file)) => {
            let words = format!(
                "{file} was changed by another program since it was read here. A copy of what is replaced is kept."
            );
            ui.ask_calmly(
                "changed.save",
                "Whose changes stay?",
                &words,
                &["Mine", "Theirs", "Cancel"],
            );
            desk.work.asked = Some(file);
            false
        }
        Err(Fault::Failed(why)) => {
            if desk.doc.moved() {
                ui.ask_calmly(
                    "locate",
                    "Where is the mod now?",
                    &why,
                    &["Find folder", "Cancel"],
                );
            }
            desk.fails(&if is_full(&why) {
                "Not saved: the disk is full. Make room and save again.".into()
            } else {
                format!("Not saved: {why}")
            });
            false
        }
    }
}

fn folder_of(desk: &Desk) -> PathBuf {
    let last = desk.recent.first().and_then(|p| p.parent()?.parent());
    last.map(Into::into).unwrap_or_default()
}

fn light(ui: &Ui, desk: &mut Desk) {
    let wanted = desk.doc.map().is_some()
        && !desk.skins.library.busy()
        && !desk.sample
        && desk.live.is_fresh(&desk.doc)
        && desk.live.shape.geometry.mesh.triangles.len() <= 131_072;
    let plan = (desk.doc.version(), desk.doc.plan());
    let moving = desk.doc.is_sketch();
    match desk.light.tick(&ui.gl, plan, wanted, moving, desk.space.at) {
        Some(Ok(false)) => {
            desk.say("The map has changed. Quarry will update the light.");
        }
        Some(Ok(true)) => {
            desk.shown.lighting = true;
            desk.say("This is the light of the game now. It stays until the next change.");
        }
        Some(Err(why)) if why == nxmap::STOPPED => desk.say("Stopped"),
        Some(Err(why)) => desk.say(&why),
        None => {}
    }
}

impl Work {
    fn recovers(&mut self, ui: &mut Ui, desk: &mut Desk, files: &mut Files) {
        if !self.looked {
            self.looked = true;
            if !desk.sample {
                self.left = desk.doc.left();
            }
        }
        if let Some(answer) = files.take("rescue.folder")
            && let Some(mut left) = self.comes.take()
        {
            if let Some(folder) = answer {
                left.folder = folder;
                desk.dropped.push(way_to(&left));
                self.comes = Some(left);
            } else {
                desk.say("Quarry asks for it again at the next start.");
            }
        }
        if let Some(answer) = ui.answer("rescue") {
            let left = self.left.remove(0);
            match answer {
                0 => {
                    if left.folder.is_dir() {
                        desk.dropped.push(way_to(&left));
                    } else {
                        files.ask(Ask {
                            name: "rescue.folder",
                            title: "Where is the mod now?",
                            want: Want::Folder,
                            kinds: &[],
                            ending: "",
                            folder: left.folder.parent().unwrap_or(&left.folder).into(),
                            file: String::new(),
                        });
                    }
                    self.comes = Some(left);
                }
                1 => {
                    desk.doc.put_away(left);
                    let copies = settings::data().join("copies");
                    desk.say(&format!("Put aside in {}", copies.display()));
                }
                _ => desk.say("Quarry asks for it again at the next start."),
            }
        }
        if self.comes.is_some() {
            return;
        }
        if let Some(left) = self.left.first()
            && ui.is_free()
        {
            let text = disk::read(&left.folder.join(disk::MANIFEST));
            let title = manifest::read(&text.ok().flatten().unwrap_or_default()).title;
            let name = left.folder.file_name().unwrap_or_default();
            let name = Some(title)
                .filter(|t| !t.is_empty())
                .unwrap_or_else(|| name.to_string_lossy().into_owned());
            let path = way_to(left);
            let words = if left.folder.is_dir() && !path.exists() {
                format!(
                    "{} is missing. Go on to restore it at its old name when you save.",
                    left.map
                )
            } else if left.folder.is_dir() {
                format!("Quarry ended without saving. The changes to {name} are still there.")
            } else {
                format!(
                    "The folder {name} is missing. Choose its new location to recover your changes."
                )
            };
            ui.ask(
                "rescue",
                "Go on with the work from last time?",
                &words,
                &["Go on", "Put it aside"],
            );
        }
    }

    fn goes_on(&mut self, path: &Path, opened: bool, desk: &mut Desk) {
        let Some(mut left) = self.comes.take_if(|l| way_to(l) == path) else {
            return;
        };
        let why = std::mem::take(&mut desk.status.said);
        let there = desk.doc.folder() == Some(&left.folder);
        let done = if there {
            if !path.exists()
                && path == left.folder.join(&left.map)
                && let Some(saved) = left.files.iter_mut().find(|f| f.file == left.map)
            {
                saved.base = None;
            }
            if !left.folder.join(disk::MANIFEST).exists()
                && let Some(text) = left.manifest.take()
            {
                left.files.push(keeper::Rescued {
                    file: disk::MANIFEST.into(),
                    text: Some(text),
                    base: None,
                    comes: None,
                });
            }
            desk.doc.go_on(&left.map, &left.files)
        } else {
            Err(why.clone())
        };
        if let Err(why) = done {
            let place = left.dir().display();
            let why = why.trim_end_matches('.');
            desk.say(&format!("{why}. The work from last time stays in {place}."));
            return;
        }
        desk.say(&if opened {
            "The work from last time is back. Undo takes it away again.".into()
        } else {
            let why = why.trim_end_matches('.');
            format!("The work from last time is back. On the disk {why}. Save asks first.")
        });
        desk.doc.resumed(left);
    }

    fn outside(&mut self, ui: &mut Ui, desk: &mut Desk) {
        let answers = [
            (ui.answer("changed"), self.outside.clone()),
            (ui.answer("changed.save"), desk.work.asked.clone()),
        ];
        for (i, answer) in answers.into_iter().enumerate() {
            let (Some(answer), Some(file)) = answer else {
                continue;
            };
            let done = match answer {
                0 => desk.doc.keep_mine(&file),
                1 => desk.doc.take_theirs(&file),
                _ => Ok(()),
            };
            if i == 0 {
                self.outside = None;
            } else {
                desk.work.asked = None;
            }
            match done {
                Err(why) => desk.fails(&why),
                Ok(()) if i == 0 && answer > 1 => {
                    desk.say("Nothing is replaced. Save asks again.");
                }
                Ok(()) if i == 1 && answer < 2 => {
                    save(ui, desk);
                }
                Ok(()) => {}
            }
        }
        let news = desk.doc.news();
        if let Some(file) = news.iter().find(|f| desk.doc.is_touched(f))
            && !ui.hands_rest()
        {
            desk.say(&format!(
                "{file} was changed by another program too. Save asks whose changes stay."
            ));
        }
        self.news.extend(news);
        for shift in desk.doc.shifts() {
            let Shift {
                title, from, to, ..
            } = &shift;
            if let Some(folder) = desk.doc.folder() {
                let [old, new] = [from, to].map(|file| (folder.to_path_buf(), file.clone()));
                if let Some(view) = self.views.remove(&old) {
                    self.views.insert(new.clone(), view);
                }
                self.placed = self.placed.take().map(|p| if p == old { new } else { p });
            }
            desk.say(&if shift.both {
                format!("{title} has two plans now. Quarry goes on with {to}, {from} is left alone")
            } else {
                format!("{from} is now {to}. Quarry goes on there")
            });
        }
        if self.outside.is_some() || !ui.is_free() || desk.doc.is_sketch() {
            return;
        }
        if self.news.is_empty() {
            return;
        }
        let rests = ui.hands_rest();
        let doc = &desk.doc;
        let ready = |f: &String| rests || !doc.is_touched(f);
        let Some(file) = self.news.iter().rposition(ready) else {
            return;
        };
        ui.again();
        let file = self.news.remove(file);
        if !desk.doc.is_changed(&file) {
            return;
        }
        if desk.doc.is_touched(&file) {
            let words = match desk.doc.second_of(&file) {
                Some(first) => format!(
                    "This map has two plans now, {first} and {file}. Quarry goes on with {file} and leaves the other alone. Mine keeps what you see here, Theirs takes what {file} holds."
                ),
                None => format!(
                    "{file} was changed by another program, and you have changes in it too. Nothing is written before you save."
                ),
            };
            ui.ask_calmly(
                "changed",
                "Whose changes stay?",
                &words,
                &["Mine", "Theirs"],
            );
            self.outside = Some(file);
        } else {
            match desk.doc.take_theirs(&file) {
                Ok(()) if desk.doc.map().is_some_and(|m| desk.doc.is_loose(m)) => {
                    let map = desk.doc.map().unwrap_or_default();
                    desk.say(&format!(
                        "mod.txt was changed outside and has no map for {map}"
                    ));
                }
                Ok(()) => desk.say(&format!(
                    "{file} was changed outside and is up to date here"
                )),
                Err(why) => desk.fails(&why),
            }
        }
    }

    fn places(&mut self, desk: &mut Desk) {
        let now = desk
            .doc
            .folder()
            .zip(desk.doc.map())
            .map(|(f, m)| (f.to_path_buf(), m.to_owned()));
        if let Some(placed) = &self.placed {
            let view = (desk.flat.places, desk.space);
            if now.as_ref() == Some(placed) {
                self.views.insert(placed.clone(), view);
                return;
            }
        }
        desk.live.opening_eye = now
            .as_ref()
            .and_then(|p| self.views.get(p))
            .map(|(_, eye)| eye.at);
        if now.is_some() && desk.live.shape.version != desk.doc.version() {
            return;
        }
        self.placed = now;
        let known = self.placed.as_ref().and_then(|p| self.views.get(p));
        if let Some((places, eye)) = known {
            (desk.flat.places, desk.space) = (*places, *eye);
            return;
        }
        Work::starts(desk);
    }

    pub fn starts(desk: &mut Desk) {
        let shape = desk.live.shape.clone();
        let structure = shape
            .bodies
            .iter()
            .filter(|b| b.place.list != "lights" && !(shape.partial && b.place.list == "exit"));
        let limits = view::around(structure);
        desk.flat.bare = limits.is_none() && desk.theme != Theme::Classic;
        if let Some(limits) = limits {
            view::fit(desk, limits, false);
            let start = desk.doc.row(&Place::whole("start"));
            let at = start.and_then(|s| rows::numbers::<3>(s.get("at")));
            if let Some(at) = at {
                let angle = start.and_then(|s| s.get("angle")?.as_f64()).unwrap_or(0.0);
                (desk.space.yaw, desk.space.pitch) = ((-angle).rem_euclid(360.0), -6.0);
                let ahead = desk.space.ahead();
                let head = [at[0], at[1] + 128.0, at[2]];
                let step = [ahead[0] * 48.0, 0.0, ahead[2] * 48.0];
                desk.space.at = view::walk::goes(&shape, head, step);
            } else {
                view::look_at(desk, limits, false);
            }
        }
    }

    pub fn stands(ui: &mut Ui, desk: &mut Desk) {
        if desk.skins.library.tick(&mut desk.doc, desk.game.as_ref()) {
            desk.light.textures(crate::view::skins::Textures {
                game: desk.game.clone(),
                files: desk.skins.library.files.clone(),
            });
            desk.live.assets(
                desk.skins
                    .library
                    .files
                    .textures()
                    .map(str::to_owned)
                    .collect(),
            );
        }
        light(ui, desk);
        let painted = desk.doc.kept().get("pictures");
        let sky = desk.doc.map_row().map_or("", |m| m.sky.as_str());
        let (game, own) = (desk.game.as_ref(), desk.doc.folder());
        if desk.sky.tick(
            ui,
            &mut desk.log,
            game,
            own,
            sky,
            desk.skins.library.version,
        ) {
            ui.again();
        }
        if desk.models.tick(
            ui,
            &mut desk.log,
            desk.game.as_ref(),
            &desk.skins.library.files,
        ) {
            ui.again();
        }
        desk.live.fit(&desk.models);
        if desk
            .skins
            .tick(ui, &mut desk.log, own, desk.game.as_ref(), painted)
        {
            ui.again();
        }
        if desk.wire.is_none() {
            desk.wire = Wire::new(&ui.gl).ok();
        }
        tools::tick(ui, desk);
        Work::facts(desk);
    }

    pub fn facts(desk: &mut Desk) {
        let doc = &desk.doc;
        let facts = &mut desk.facts;
        facts.opened = doc.is_open();
        facts.map = doc.map().is_some();
        facts.campaign_title = doc.title();
        let title = doc.map_row().map(|m| m.title.clone());
        let file = || doc.map().unwrap_or_default().to_owned();
        facts.map_title = title.unwrap_or_else(file);
        facts.chosen = doc.chosen().len() + doc.chosen_sides().len();
        facts.undo = doc.undo_words().map(str::to_owned);
        facts.redo = doc.redo_words().map(str::to_owned);
        facts.unsaved = doc.is_unsaved();
        facts.copied = facts.map && (!desk.work.clip.is_empty() || desk.sides.has_look());
        facts.hidden = doc.hidden().len();
        let scripts = &desk.script.faults;
        let in_scripts = |bad| scripts.iter().filter(|f| f.3 == bad).count();
        facts.errors = desk.live.count(Weight::Error) + in_scripts(true);
        facts.warnings = desk.live.count(Weight::Warning) + in_scripts(false) + desk.checks.silent;
        if let Some(row) = tools::draft::row(desk) {
            let new = tools::draft::noun(tools::draft::list(desk).unwrap_or(""), row);
            let facts = &mut desk.facts;
            facts.chosen = 1;
            facts.undo = Some(format!("New {new}"));
            facts.unsaved = true;
            desk.status.chosen = format!("New {new}");
            return;
        }
        desk.status.chosen = match (doc.chosen(), doc.chosen_sides()) {
            ([one], _) => desk.title(one),
            ([], []) => String::new(),
            ([], _) => tools::sides::title(desk),
            (all, _) => format!("{} things", all.len()),
        };
    }

    pub fn after(&mut self, ui: &mut Ui, desk: &mut Desk) {
        if desk.sample {
            return;
        }
        desk.skins.submit();
        let sent = desk.script.code.sent();
        if let Some(time) = desk.live.send(&desk.doc, sent, desk.game.as_ref()) {
            ui.wake_in(time);
        }
        let now = (desk.doc.version(), desk.doc.picks());
        if now != self.saw {
            self.saw = now;
            ui.again();
        }
    }
}

fn chosen_words(desk: &Desk, what: &str) -> String {
    tools::select::words(desk, what)
}

fn hides(desk: &mut Desk, rest: bool) {
    let all = if rest {
        let mut own = desk.doc.chosen().to_vec();
        own.extend(tools::sides::places(desk));
        let mut keep = own.clone();
        let shape = desk.live.shape.clone();
        if let Some((min, max)) = view::limits(&shape, &own) {
            let inside = |b: &&crate::live::Body| {
                b.class != crate::plan::Class::Room
                    && (0..3).all(|i| {
                        let m = b.middle()[i];
                        m >= min[i] - 1.0 && m <= max[i] + 1.0
                    })
            };
            keep.extend(shape.bodies.iter().filter(inside).map(|b| b.place));
        }
        let mut all = rows::places(desk.doc.kept());
        all.retain(|p| !keep.contains(p));
        all
    } else {
        desk.doc.chosen().to_vec()
    };
    desk.doc.hide(&all);
    let count = desk.doc.hidden().len();
    let key = desk.key(Do::ShowAll).to_owned();
    desk.say(&match (count, key.as_str()) {
        (_, "") => format!("{count} hidden"),
        (1, key) => format!("1 hidden. {key} shows it again."),
        (_, key) => format!("{count} hidden. {key} shows them again."),
    });
}

fn same_kind(desk: &mut Desk) {
    let plan = desk.doc.kept().clone();
    let mark = |place: &Place| {
        let row = rows::row(&plan, place)?;
        Some((
            place.list,
            rows::word(row, "kind").to_owned(),
            class(place, row),
        ))
    };
    let marks: Vec<_> = desk.doc.chosen().iter().filter_map(mark).collect();
    let mut all = rows::places(&plan);
    all.retain(|p| mark(p).is_some_and(|m| marks.contains(&m)));
    desk.doc.choose(&all);
    desk.say(&format!("{} chosen", desk.doc.chosen().len()));
}

fn remove(desk: &mut Desk, words: &str, cut: bool) -> usize {
    let all = desk.doc.chosen().to_vec();
    desk.doc.change(words, |plan| {
        let (count, removed) = rows::remove_with(plan, &all, desk.script.code.sent());
        if cut {
            desk.work.removed = removed;
        }
        count
    })
}

fn paste(desk: &mut Desk) {
    let step = f64::from(desk.grid.size.max(16));
    let by = match desk.views[desk.active] {
        Kind::Space | Kind::Top => [step, 0.0, step],
        Kind::Front => [step, step, 0.0],
        Kind::Side => [0.0, step, step],
    };
    let mut clip = desk.work.clip.clone();
    let lock = desk.lock;
    let cut = state::pasting(&desk.doc);
    let how = if cut {
        clip.retain(|(_, row)| !kinds::is_helper(row));
        clip.extend(desk.work.removed.iter().cloned());
        rows::Paste::Cut
    } else {
        rows::Paste::Copy(desk.script.code.sent())
    };
    let new = desk.doc.change("Paste", |plan| {
        let new = rows::put(plan, clip, by, lock, how);
        if cut {
            let titles = crate::plan::kinds::titles(plan, &rows::places(plan));
            let mut taken: std::collections::HashSet<_> = titles
                .into_iter()
                .filter(|(p, _)| !new.contains(p))
                .map(|(_, name)| name)
                .collect();
            for (place, (_, old)) in new.iter().zip(&desk.work.clip) {
                if let Some(name) = rows::note(old, "name").and_then(|n| n.as_str())
                    && let Some(row) = rows::row_mut(plan, place)
                {
                    let name = rows::free_name(name, |s| taken.contains(s));
                    taken.insert(name.clone());
                    rows::set_note(row, "name", Some(name.into()));
                }
            }
        }
        new
    });
    if cut {
        state::pasted(&mut desk.doc, &new);
    }
    desk.doc.choose_pasted(&new);
}

impl Part for Work {
    fn tick(&mut self, ui: &mut Ui, desk: &mut Desk, files: &mut Files) {
        if desk.sample {
            if let Some(Some(path)) = files.take("zip") {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                desk.say(&format!("Would write {name}"));
            }
            let opened = files.take("open").flatten();
            desk.wanted.extend(opened);
            if desk.wanted.is_empty() {
                return;
            }
            desk.sample = false;
        }
        if let Some(Some(path)) = files.take("open") {
            if desk.doc.version() == self.asked {
                desk.wanted.push(path);
            } else {
                desk.dropped.push(path);
            }
        }
        if ui.answer("locate") == Some(0) {
            files.ask(Ask {
                name: "locate.folder",
                title: "Choose the original mod folder",
                want: Want::Folder,
                kinds: &[],
                ending: "",
                folder: folder_of(desk),
                file: String::new(),
            });
        }
        if let Some(Some(folder)) = files.take("locate.folder") {
            match desk.doc.locate(&folder) {
                Ok(()) => {
                    let manifest = folder.join(disk::MANIFEST);
                    if manifest.is_file() {
                        settings::remember(desk, &manifest);
                    }
                    save(ui, desk);
                }
                Err(why) => desk.fails(&why),
            }
        }
        if let Some(Some(path)) = files.take("copy") {
            crate::code::fresh(desk);
            let words = match desk.doc.copy_to(&path) {
                Ok(()) => {
                    let name = path.file_name().unwrap_or_default();
                    format!("Copied to {}", name.to_string_lossy())
                }
                Err(why) => why,
            };
            desk.say(&words);
        }
        for path in std::mem::take(&mut desk.wanted) {
            let rescue = self.comes.as_ref().is_some_and(|l| way_to(l) == path);
            let opened = open(&path, ui, desk, rescue);
            self.goes_on(&path, opened, desk);
        }
        desk.doc.lock = desk.lock;
        if desk.column.texture.is_empty() && desk.doc.map().is_some() {
            let wall = rows::word(desk.doc.kept(), "wall");
            desk.column.texture = if wall.is_empty() { "tile514" } else { wall }.into();
        }
        self.recovers(ui, desk, files);
        self.outside(ui, desk);
        if let Some(why) = desk.doc.fault() {
            desk.say(&why);
        }
        desk.live.take(&desk.doc);
        self.places(desk);
        Work::stands(ui, desk);
        self.saw = (desk.doc.version(), desk.doc.picks());
    }

    fn order(&mut self, id: Do, ui: &mut Ui, desk: &mut Desk, files: &mut Files) -> bool {
        if desk.sample {
            if id == Do::MakeZip {
                files.ask(Ask {
                    name: "zip",
                    title: "Make ZIP",
                    want: Want::Save,
                    kinds: &[("ZIP archive", "zip")],
                    ending: "zip",
                    folder: std::env::temp_dir(),
                    file: "ember_station.zip".into(),
                });
                return true;
            }
            if id != Do::Open {
                return false;
            }
        }
        if tools::order(id, ui, desk) {
            return true;
        }
        match id {
            Do::FullLight => {
                let plan = desk.doc.kept().clone();
                if desk.light.start(&plan, true) {
                    desk.say("Quarry works out the light of the game. You can go on building.");
                } else {
                    desk.say("The light could not start. Try again.");
                }
            }
            Do::Open => {
                self.asked = desk.doc.version();
                let last = desk.recent.first().and_then(|p| p.parent());
                files.ask(Ask {
                    name: "open",
                    title: "Open a mod",
                    want: Want::Open,
                    kinds: &[("Mod", "txt"), ("All files", "*")],
                    ending: "",
                    folder: last.map(Into::into).unwrap_or_default(),
                    file: String::new(),
                });
            }
            Do::Save => {
                save(ui, desk);
            }
            Do::SaveCopy => {
                files.ask(Ask {
                    name: "copy",
                    title: "Folder for the copy",
                    want: Want::Save,
                    kinds: &[],
                    ending: "",
                    folder: folder_of(desk),
                    file: format!("{}_copy", desk.doc.id()),
                });
            }
            Do::Close if desk.doc.is_open() => {
                last::leaves(ui, desk);
                desk.doc.close();
                desk.pane = desk.pane.filter(|p| *p == Pane::Script);
                desk.say("");
            }
            Do::Undo | Do::Redo => {
                let undo = id == Do::Undo;
                let words = if undo {
                    desk.doc.undo()
                } else {
                    desk.doc.redo()
                };
                if let Some(words) = words {
                    let what = if undo { "Undone" } else { "Done again" };
                    desk.say(&format!("{what}: {words}"));
                }
            }
            Do::Copy | Do::Cut => {
                state::cutting(&mut desk.doc, id == Do::Cut);
                desk.sides.forgets();
                desk.work.clip = if id == Do::Cut {
                    rows::selected(desk.doc.kept(), desk.doc.chosen())
                } else {
                    desk.doc.copy_selection()
                };
                let count = desk.work.clip.len();
                if id == Do::Cut && count > 0 {
                    let words = chosen_words(desk, "Cut");
                    remove(desk, &words, true);
                } else {
                    desk.say(&format!("{count} copied"));
                }
            }
            Do::Paste => paste(desk),
            Do::Delete => {
                let words = chosen_words(desk, "Delete");
                let names = chosen_words(desk, "").trim().to_owned();
                let count = desk.doc.chosen().len();
                let room = desk.doc.chosen().iter().any(|p| p.list == "rooms");
                let gone = remove(desk, &words, false);
                if room && desk.theme != Theme::Classic {
                    desk.say(&match (count, gone.saturating_sub(count)) {
                        (1, 0) => format!("{names} is gone. Ctrl+Z brings it back."),
                        (1, 1) => {
                            format!(
                                "{names} is gone, and 1 that needs it. Ctrl+Z brings both back."
                            )
                        }
                        (1, more) => format!(
                            "{names} is gone, and {more} that need it. Ctrl+Z brings them back."
                        ),
                        _ => format!("{names} are gone. Ctrl+Z brings them back."),
                    });
                    return true;
                }
                desk.say(&match gone.saturating_sub(count) {
                    0 => words,
                    1 => format!("{words}, and 1 that needs it"),
                    more => format!("{words}, and {more} that need it"),
                });
            }
            Do::Group | Do::Ungroup => {
                let all = desk.doc.chosen().to_vec();
                let on = id == Do::Group;
                let words = if on { "Group" } else { "Ungroup" };
                desk.doc
                    .change(words, |plan| rows::set_group(plan, &all, on));
                desk.say(&chosen_words(desk, words));
            }
            Do::SameKind => same_kind(desk),
            Do::Freeze | Do::FreezeKind => {
                desk.doc.freeze(id == Do::FreezeKind);
                desk.say(&format!("Locked. {} unlocks all.", desk.key(Do::Unlock)));
            }
            Do::OnlyThings => {
                desk.doc.toggle_things();
                desk.say(if desk.doc.only_things() {
                    "A click takes only things now, also through walls."
                } else {
                    "A click takes walls again."
                });
            }
            Do::Unlock => {
                desk.doc.unlock();
                desk.say("Everything is unlocked.");
            }
            Do::Hide | Do::HideRest => hides(desk, id == Do::HideRest),
            Do::ShowAll => {
                desk.doc.show_all();
                desk.say("Nothing is hidden");
            }
            Do::Go => {
                let mut all = desk.doc.chosen().to_vec();
                all.extend(desk.doc.chosen_sides().iter().map(|s| s.0));
                view::go(desk, &all);
            }
            Do::GoTo => {
                ui.open_dialog("go-to");
                ui.focus("go-to.0");
            }
            Do::Reset => {
                self.placed = None;
                self.views.clear();
                return false;
            }
            Do::Select => {
                tools::drop(desk);
                desk.tool = Tool::Select;
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::code::sheet::Sheet;
    use crate::doc::Doc;
    use crate::parts::values;
    use std::fs;

    const SCRIPT: &str = "scripts/rooms.luau";

    fn rooms(test: &str, run: impl FnOnce(&mut Desk)) {
        let root = std::env::temp_dir().join(format!("quarry-{test}-{}", std::process::id()));
        let folder = root.join("mod");
        fs::create_dir_all(folder.join("scripts")).unwrap();
        fs::write(
            folder.join("mod.txt"),
            include_str!("../../../examples/two_rooms/mod.txt"),
        )
        .unwrap();
        fs::write(
            folder.join("plan.json"),
            include_str!("../../../examples/two_rooms/plan.json"),
        )
        .unwrap();
        fs::write(folder.join(SCRIPT), "local map = require(\"map\")(\"rooms\")\nlocal first = map.thing(\"Hollow\")\nlocal second = map.thing(\"Hollow 2\")\n").unwrap();
        let mut desk = Desk {
            doc: Doc::at(root.join("home")),
            ..Desk::default()
        };
        desk.doc.open(&folder).unwrap();
        run(&mut desk);
        desk.doc.end();
        fs::remove_dir_all(root).unwrap();
    }

    fn hollow(desk: &Desk, x: i64) -> Place {
        let actors = desk.doc.kept()["actors"].as_array().unwrap();
        Place::row(
            "actors",
            actors
                .iter()
                .position(|r| r["kind"] == "beast_hollow" && r["at"][0] == x)
                .unwrap(),
        )
    }

    fn cut(desk: &mut Desk) {
        let place = hollow(desk, 384);
        desk.doc.choose(&[place]);
        state::cutting(&mut desk.doc, true);
        desk.work.clip = rows::selected(desk.doc.kept(), &[place]);
        remove(desk, "Cut", true);
    }

    fn check(desk: &mut Desk, first: i64) {
        state::fresh(desk);
        desk.doc.save().unwrap();
        let folder = desk.doc.folder().unwrap().to_owned();
        desk.doc.open(&folder).unwrap();
        let names = desk.doc.text("scripts/names/rooms.luau").unwrap().unwrap();
        let script = desk.doc.text(SCRIPT).unwrap().unwrap();
        let sheet = Sheet::new(&script);
        assert_eq!(sheet.things.len(), 2);
        for (thing, x) in sheet.things.iter().zip([first, -384]) {
            assert_eq!(
                thing.name,
                crate::plan::kinds::title(desk.doc.kept(), &hollow(desk, x))
            );
            let line = names
                .lines()
                .find(|s| s.contains(&format!("[\"{}\"]", thing.name)))
                .unwrap();
            assert!(line.contains(&format!("vector.create({x},")), "{line}");
        }
    }

    #[test]
    fn pasted_names_are_ready_before_the_next_frame() {
        rooms("instant", |desk| {
            cut(desk);
            paste(desk);
            check(desk, 448);
        });
    }

    #[test]
    fn a_cut_follows_the_plan_to_its_new_file() {
        rooms("cut-moved", |desk| {
            state::tick(desk, SCRIPT);
            cut(desk);
            let folder = desk.doc.folder().unwrap();
            fs::create_dir_all(folder.join("maps/map_rooms")).unwrap();
            let file = "maps/map_rooms/plan.txt";
            fs::rename(folder.join("plan.json"), folder.join(file)).unwrap();
            for _ in 0..200 {
                desk.doc.news();
                if desk.doc.map() == Some(file) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            assert_eq!(desk.doc.map(), Some(file));
            paste(desk);
            desk.doc.undo();
            paste(desk);
            check(desk, 448);
        });
    }

    #[test]
    fn a_cut_keeps_the_signal_a_script_sends_but_a_copy_gets_its_own() {
        rooms("cut-signal", |desk| {
            let a = hollow(desk, 384);
            let b = hollow(desk, -384);
            desk.doc.change("Connect", |plan| {
                rows::row_mut(plan, &a).unwrap()["sends"] = 77.into();
                rows::row_mut(plan, &b).unwrap()["tag"] = 77.into();
            });
            desk.doc
                .write(
                    "Script",
                    false,
                    SCRIPT,
                    r#"world.trigger("1") world.trigger("77")"#,
                )
                .unwrap();
            state::tick(desk, SCRIPT);
            desk.doc.choose(&[a, b]);
            state::cutting(&mut desk.doc, true);
            desk.work.clip = rows::selected(desk.doc.kept(), &[a, b]);
            remove(desk, "Cut", true);
            for signal in [77, 2] {
                paste(desk);
                let added = desk.doc.chosen();
                assert_eq!(desk.doc.row(&added[0]).unwrap()["sends"], signal);
                assert_eq!(desk.doc.row(&added[1]).unwrap()["tag"], signal);
            }
        });
    }

    #[test]
    fn undoing_paste_keeps_the_cut_on_the_clipboard() {
        rooms("paste-again", |desk| {
            cut(desk);
            paste(desk);
            desk.doc.undo();
            let script = desk.doc.text(SCRIPT).unwrap().unwrap();
            let sheet = Sheet::new(&script);
            assert_eq!(sheet.things[0].name, "Hollow (deleted)");
            assert_eq!(sheet.things[1].name, "Hollow");
            paste(desk);
            check(desk, 448);
        });
    }

    #[test]
    fn undoing_cut_makes_the_next_paste_a_copy() {
        rooms("paste-copy", |desk| {
            cut(desk);
            desk.doc.undo();
            assert!(!state::pasting(&desk.doc));
            paste(desk);
            check(desk, 384);
        });
    }

    #[test]
    fn taking_a_cut_name_does_not_take_its_script() {
        rooms("taken-name", |desk| {
            let first = hollow(desk, 384);
            desk.doc
                .change("Name", |p| values::rename(p, &first, "ABC"));
            cut(desk);
            let other = hollow(desk, -384);
            desk.doc
                .change("Name", |p| values::rename(p, &other, "ABC"));
            paste(desk);
            check(desk, 448);
        });
    }

    #[test]
    fn a_room_cannot_rename_an_actor_in_a_script() {
        rooms("room-name", |desk| {
            let first = hollow(desk, 384);
            desk.doc
                .change("Name", |p| values::rename(p, &first, "landing"));
            let script = desk.doc.text(SCRIPT).unwrap();
            desk.doc.change("Room", |p| {
                values::rename(p, &Place::row("rooms", 0), "arrival")
            });
            assert_eq!(desk.doc.text(SCRIPT).unwrap(), script);
        });
    }

    #[test]
    fn saved_renames_leave_expressions_and_decode_quoted_names() {
        rooms("literals", |desk| {
            let first = hollow(desk, 384);
            let other = hollow(desk, -384);
            desk.doc.change("Names", |p| {
                values::rename(p, &other, "Hollow 2");
                values::rename(p, &first, "A\"B");
            });
            for (name, script, expected) in [
                ("Hollow", r#"map.thing("A\x22B")"#, r#"map.thing("Hollow")"#),
                (
                    "Guard",
                    r#"map.thing("Hollow") map.thing("Hollow" .. " 2")"#,
                    r#"map.thing("Guard") map.thing("Hollow" .. " 2")"#,
                ),
            ] {
                desk.doc.write("Script", false, SCRIPT, script).unwrap();
                desk.doc.change("Name", |p| values::rename(p, &first, name));
                state::fresh(desk);
                desk.doc.save().unwrap();
                assert_eq!(
                    fs::read_to_string(desk.doc.folder().unwrap().join(SCRIPT)).unwrap(),
                    expected
                );
            }
        });
    }
}
