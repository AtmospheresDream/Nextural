use super::{Part, flat, space};
use crate::commands::Do;
use crate::desk::{Desk, Kind, Pane, Tool};
use crate::doc::{Fault, Shift, disk, keeper, manifest};
use crate::files::{Ask, Files};
use crate::plan::{Place, class, rows};
use crate::settings;
use crate::tools;
use crate::ui::Ui;
use crate::view;
use crate::view::skins::Skins;
use crate::view::wire::Wire;
use crate::window::Want;
use nxmap::Weight;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct Shared {
    pub clip: Vec<(&'static str, serde_json::Value)>,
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

fn open(path: &Path, desk: &mut Desk) -> bool {
    let done = desk.doc.open(path);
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
        Err(why) => desk.say(&why),
    }
    opened
}

fn way_to(left: &keeper::Left) -> PathBuf {
    if left.folder.join(disk::MANIFEST).is_file() {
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
            desk.say(&why);
            false
        }
    }
}

fn folder_of(desk: &Desk) -> PathBuf {
    let last = desk.recent.first().and_then(|p| p.parent()?.parent());
    last.map(Into::into).unwrap_or_default()
}

fn light(ui: &Ui, desk: &mut Desk) {
    let wanted = desk.shown.lighting && desk.shown.textures && desk.doc.map().is_some();
    let plan = (desk.doc.version(), desk.doc.plan());
    let moving = desk.doc.is_sketch();
    match desk.light.tick(&ui.gl, plan, wanted, moving) {
        Some(Ok(false)) => {
            desk.say("The full light is ready, but the map has changed since it began");
        }
        Some(Ok(true)) => {
            desk.shown.lighting = true;
            desk.say("The full light is ready. It stays until the next change.");
        }
        Some(Err(why)) if why == nxmap::STOPPED => desk.say("Stopped"),
        Some(Err(why)) => desk.say(&why),
        None => {}
    }
}

impl Work {
    fn recovers(&mut self, ui: &mut Ui, desk: &mut Desk) {
        if !self.looked {
            self.looked = true;
            if !desk.sample {
                self.left = desk.doc.left();
            }
        }
        if let Some(answer) = ui.answer("rescue") {
            let left = self.left.remove(0);
            match answer {
                0 => {
                    desk.dropped.push(way_to(&left));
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
            let words =
                format!("Quarry ended without saving. The changes to {name} are still there.");
            ui.ask(
                "rescue",
                "Go on with the work from last time?",
                &words,
                &["Go on", "Put it aside"],
            );
        }
    }

    fn goes_on(&mut self, path: &Path, opened: bool, desk: &mut Desk) {
        let Some(left) = self.comes.take_if(|l| way_to(l) == path) else {
            return;
        };
        let why = std::mem::take(&mut desk.status.said);
        let there = desk.doc.folder() == Some(&left.folder);
        let done = if there {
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
        desk.doc.put_away(left);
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
                Err(why) => desk.say(&why),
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
                Err(why) => desk.say(&why),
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
        if now.is_some() && !desk.live.is_fresh(&desk.doc) {
            return;
        }
        self.placed = now;
        let known = self.placed.as_ref().and_then(|p| self.views.get(p));
        if let Some((places, eye)) = known {
            (desk.flat.places, desk.space) = (*places, *eye);
            return;
        }
        let shape = desk.live.shape.clone();
        let structure = shape.bodies.iter().filter(|b| b.place.list != "lights");
        if let Some(limits) = view::around(structure) {
            view::fit(desk, limits, false);
            let start = desk.doc.row(&Place::whole("start"));
            let at = start.and_then(|s| rows::numbers::<3>(s.get("at")));
            if let Some(at) = at {
                let angle = start.and_then(|s| s.get("angle")?.as_f64()).unwrap_or(0.0);
                (desk.space.yaw, desk.space.pitch) = ((-angle).rem_euclid(360.0), -6.0);
                let ahead = desk.space.ahead();
                desk.space.at = [0, 1, 2].map(|i| at[i] + ahead[i] * 48.0);
                desk.space.at[1] = at[1] + 128.0;
            } else {
                view::look_at(desk, limits, false);
            }
        }
    }

    fn facts(desk: &mut Desk) {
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
        facts.copied = facts.map && !desk.work.clip.is_empty();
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
            ([], [(place, side)]) => format!("{}, {side}", desk.title(place)),
            ([], []) => String::new(),
            ([], sides) => format!("{} sides", sides.len()),
            (all, _) => format!("{} things", all.len()),
        };
    }

    pub fn after(&mut self, ui: &mut Ui, desk: &mut Desk) {
        if desk.sample {
            return;
        }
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
        let own = desk.doc.chosen().to_vec();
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
    desk.say(&format!("{count} hidden"));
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
    desk.say(&format!("{} chosen", all.len()));
}

fn paste(desk: &mut Desk) {
    let step = f64::from(desk.grid.size.max(16));
    let by = match desk.views[desk.active] {
        Kind::Space | Kind::Top => [step, 0.0, step],
        Kind::Front => [step, step, 0.0],
        Kind::Side => [0.0, step, step],
    };
    let clip = desk.work.clip.clone();
    let lock = desk.lock;
    let new = desk
        .doc
        .change("Paste", |plan| rows::put(plan, clip, by, lock));
    desk.doc.choose(&new);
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
            let opened = open(&path, desk);
            self.goes_on(&path, opened, desk);
        }
        desk.doc.lock = desk.lock;
        if desk.column.texture.is_empty() && desk.doc.map().is_some() {
            let wall = rows::word(desk.doc.kept(), "wall");
            desk.column.texture = if wall.is_empty() { "tile514" } else { wall }.into();
        }
        self.recovers(ui, desk);
        self.outside(ui, desk);
        if let Some(why) = desk.doc.fault() {
            desk.say(&why);
        }
        desk.live.take(&desk.doc);
        self.places(desk);
        light(ui, desk);
        let folders = Skins::folders(desk.doc.folder(), desk.doc.map());
        let painted = desk.doc.kept().get("pictures");
        let sky = desk.doc.map_row().map_or("", |m| m.sky.as_str());
        let (game, own) = (desk.game.as_ref(), desk.doc.folder());
        if desk.sky.tick(&ui.gl, game, own, sky) {
            ui.again();
        }
        if desk.models.tick(&ui.gl, desk.game.as_ref()) {
            ui.again();
        }
        desk.live.fit(&desk.models);
        if desk
            .skins
            .tick(&ui.gl, folders, desk.game.as_ref(), painted)
        {
            ui.again();
        }
        if desk.wire.is_none() {
            desk.wire = Wire::new(&ui.gl).ok();
        }
        tools::tick(ui, desk);
        Work::facts(desk);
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
                if desk.light.part().is_none() {
                    let plan = desk.doc.kept().clone();
                    desk.light.starts(&plan);
                    desk.say("The full light is worked out. You can go on meanwhile.");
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
                desk.work.clip = rows::copies(desk.doc.kept(), desk.doc.chosen());
                let count = desk.work.clip.len();
                if id == Do::Cut && count > 0 {
                    let words = chosen_words(desk, "Cut");
                    let all = desk.doc.chosen().to_vec();
                    desk.doc.change(&words, |plan| rows::remove(plan, &all));
                } else {
                    desk.say(&format!("{count} copied"));
                }
            }
            Do::Paste => paste(desk),
            Do::Delete => {
                let words = chosen_words(desk, "Delete");
                let all = desk.doc.chosen().to_vec();
                let gone = desk.doc.change(&words, |plan| rows::remove(plan, &all));
                desk.say(&match gone.saturating_sub(all.len()) {
                    0 => words,
                    more => format!("{words}, and {more} that need it"),
                });
            }
            Do::Group | Do::Ungroup => {
                let all = desk.doc.chosen().to_vec();
                let on = id == Do::Group;
                let words = if on { "Group" } else { "Ungroup" };
                desk.doc
                    .change(words, |plan| rows::set_group(plan, &all, on));
                desk.say(&format!("{words}: {} things", all.len()));
            }
            Do::SameKind => same_kind(desk),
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
