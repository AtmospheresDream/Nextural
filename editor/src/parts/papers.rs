use super::story;
use crate::desk::Desk;
use crate::doc::numbers::{self, LEVELS, Own};
use crate::doc::{Doc, disk, manifest};
use crate::files::{self, Files};
use crate::keys;
use crate::make;
use crate::paint::{Area, area};
use crate::plan::kinds::kind_words;
use crate::ui::{Field, List, Side, Tab, Ui};
use crate::window::Want;
use nxparse::gamedata::KeyInfo;
use nxparse::vfs;
use nxrun::files::{loader_file, read_plain};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

const LOOK: Duration = Duration::from_millis(1000);
const HEAD: f32 = 26.0;
const LINE: f32 = 22.0;
const LOW: f32 = 22.0;
const TABS: [&str; 2] = ["Files", "Numbers"];
const FIRST: usize = 4096;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Sort {
    Script,
    Story,
    Text,
    Numbers,
    Music,
    Sky,
    Texture,
    Sound,
    Other,
    Unread,
}

#[derive(Clone, Debug)]
struct Row {
    file: String,
    sort: Sort,
    about: String,
    says: String,
}

type Stamp = (u64, Option<SystemTime>);

#[derive(Default)]
pub struct Papers {
    last: Option<Instant>,
    rows: Vec<Row>,
    known: HashMap<String, (Stamp, String)>,
    chosen: Option<String>,
    adds: bool,
    asks: Option<(String, PathBuf)>,
    numbers: bool,
    group: usize,
    pub kinds: Vec<String>,
}

fn sort(id: &str, file: &str) -> Sort {
    let top = file.split('/').next().unwrap_or(file);
    let end = file.rsplit('.').next().unwrap_or("");
    if vfs::mod_file(id, file).is_err() && !nxparse::get::paper(file) {
        return Sort::Unread;
    }
    match (top, end) {
        ("scripts", _) => Sort::Script,
        ("ui", "txt") if file.starts_with("ui/story/") => Sort::Story,
        ("gamedata", _) => Sort::Numbers,
        ("music", _) => Sort::Music,
        ("sky", _) => Sort::Sky,
        ("mapskin", "png") => Sort::Texture,
        ("maps", "png") => Sort::Texture,
        (_, "wav") => Sort::Sound,
        (_, "ogg") => Sort::Music,
        (_, "txt" | "md") => Sort::Text,
        _ => Sort::Other,
    }
}

fn stem(file: &str) -> &str {
    let name = file.rsplit('/').next().unwrap_or(file);
    name.rsplit_once('.').map_or(name, |n| n.0)
}

fn about(doc: &Doc, file: &str, sort: Sort) -> String {
    let all = doc.manifest();
    let title = |id: &str| {
        let map = all.maps.iter().find(|m| m.id == id);
        map.map(|m| m.title.clone())
    };
    let whole = "whole mod".to_owned();
    match sort {
        Sort::Script if *file == all.script => whole,
        Sort::Script | Sort::Story => title(stem(file)).unwrap_or_default(),
        Sort::Numbers if all.numbers.iter().any(|n| n == file) => whole,
        Sort::Numbers | Sort::Unread => "not used".into(),
        Sort::Music => {
            let name = format!("@music/{}", stem(file));
            let used = all.maps.iter().find(|m| m.music == name);
            used.map(|m| m.title.clone()).unwrap_or_default()
        }
        Sort::Texture if file.starts_with("mapskin/") => whole,
        Sort::Texture => {
            let dir = file.rsplit_once('/').map_or("", |f| f.0);
            let map = all.maps.iter().find(|m| m.dir == dir);
            map.map(|m| m.title.clone()).unwrap_or_default()
        }
        _ => String::new(),
    }
}

fn first(sort: Sort, text: &str) -> String {
    if sort == Sort::Numbers {
        let all = numbers::says(text);
        let words = |(what, own): &(String, Own)| {
            let sign = if own.times { "x " } else { "" };
            format!("{what} {sign}{}", own.number)
        };
        return all.iter().map(words).collect::<Vec<_>>().join(", ");
    }
    let mut lines = text.lines().map(str::trim);
    lines
        .find(|l| !l.is_empty())
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_control())
        .take(120)
        .collect()
}

fn size(bytes: u64) -> String {
    match bytes {
        0..1_000_000 => format!("{} KB", bytes.div_ceil(1000)),
        _ => format!("{:.1} MB", bytes as f64 / 1e6),
    }
}

fn target(id: &str, path: &Path) -> Result<String, String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let name = name.to_lowercase().replace(' ', "_");
    let end = name.rsplit('.').next().unwrap_or("");
    let folder = match end {
        "png" => "mapskin",
        "ogg" => "music",
        "wav" => "assets/data3/sound_dyn",
        "luau" => "scripts",
        "gd" => "gamedata",
        "txt" => "ui",
        "md" if nxparse::get::paper(&name) => return Ok(name),
        _ => {
            return Err(format!(
                "The game does not read {name}. Pictures are .png, music is .ogg, sounds are .wav."
            ));
        }
    };
    let file = format!("{folder}/{name}");
    match vfs::mod_file(id, &file) {
        Ok(_) => Ok(file),
        Err(_) => Err(format!(
            "{name} is no name for the game. Use letters, digits and _ only."
        )),
    }
}

fn listed(desk: &mut Desk, file: &str, on: bool) -> Result<Option<String>, String> {
    let mut all = desk.doc.manifest().numbers.clone();
    if all.iter().any(|f| f == file) == on {
        return Ok(None);
    }
    all.retain(|f| f != file);
    if on {
        all.push(file.into());
    }
    let text = desk.doc.text(disk::MANIFEST)?;
    let text = text.ok_or("There is no mod.txt here yet.")?;
    Ok(Some(manifest::set(&text, "", "gamedata", &all.join(", "))))
}

fn beside(doc: &Doc, file: &str) -> String {
    let (name, end) = file.rsplit_once('.').unwrap_or((file, ""));
    let mut names = (2..).map(|n| format!("{name}_{n}.{end}"));
    names.find(|n| !doc.has(n)).unwrap_or_default()
}

fn add(desk: &mut Desk, file: &str, path: &Path) -> Result<(), String> {
    let words = format!("Add {}", file.rsplit('/').next().unwrap_or(file));
    let list = if file.ends_with(".gd") {
        listed(desk, file, true)?
    } else {
        None
    };
    let list = list.as_deref().map(|t| (disk::MANIFEST, Some(t)));
    let mut all: Vec<_> = list.into_iter().collect();
    let end = file.rsplit('.').next().unwrap_or("");
    if !matches!(end, "luau" | "gd" | "txt" | "md") {
        return desk
            .doc
            .bring(&words, &all, &[(file.into(), path.into())], &[]);
    }
    let text = disk::read(path)?.ok_or("There is no such file.")?;
    all.push((file, Some(&text)));
    desk.doc.write_all(&words, false, &all)
}

pub fn open(desk: &mut Desk, file: &str) {
    desk.script.go = Some((file.into(), 1));
}

impl Papers {
    fn look(&mut self, ui: &mut Ui, desk: &mut Desk) {
        let rest = self.last.map_or(LOOK, |t| t.elapsed());
        if rest < LOOK {
            ui.wake_in(LOOK - rest);
            return;
        }
        self.last = Some(Instant::now());
        let Some(folder) = desk.doc.folder().map(Path::to_path_buf) else {
            return;
        };
        let id = desk.doc.id();
        let mut names = vec![];
        let _ = make::walk(&folder, "", 0, &mut names);
        let unsaved: Vec<String> = desk.doc.unsaved().map(str::to_owned).collect();
        names.retain(|n| !unsaved.contains(n) && !desk.doc.gone().contains(n));
        let mut rows = vec![];
        let built = |file: &str| {
            let name = file.rsplit('/').next().unwrap_or(file);
            make::BUILT.contains(&name)
        };
        for (file, open) in names
            .into_iter()
            .map(|n| (n, false))
            .chain(unsaved.into_iter().map(|n| (n, true)))
        {
            if disk::is_plan(&file) || file == disk::MANIFEST || loader_file(&file) || built(&file)
            {
                continue;
            }
            let sort = sort(&id, &file);
            let readable = matches!(
                sort,
                Sort::Script | Sort::Story | Sort::Text | Sort::Numbers
            );
            let says = if open {
                let Ok(Some(text)) = desk.doc.text(&file) else {
                    continue;
                };
                first(sort, &text)
            } else {
                let path = folder.join(&file);
                let meta = std::fs::metadata(&path);
                let stamp = meta.map_or((0, None), |m| (m.len(), m.modified().ok()));
                match self.known.get(&file).filter(|k| k.0 == stamp) {
                    Some(known) => known.1.clone(),
                    None => {
                        let says = if readable {
                            let text = read_plain(&path, 64 << 20).unwrap_or_default();
                            let most = if sort == Sort::Numbers {
                                usize::MAX
                            } else {
                                FIRST
                            };
                            let text = String::from_utf8_lossy(&text[..text.len().min(most)]);
                            first(sort, &text)
                        } else {
                            size(stamp.0)
                        };
                        self.known.insert(file.clone(), (stamp, says.clone()));
                        says
                    }
                }
            };
            let says = if desk.doc.comes().contains_key(&file) {
                "a new one comes when you save".into()
            } else {
                says
            };
            rows.push(Row {
                about: about(&desk.doc, &file, sort),
                file,
                sort,
                says,
            });
        }
        rows.sort_by(|a, b| (a.sort, &a.file).cmp(&(b.sort, &b.file)));
        self.rows = rows;
    }

    pub fn again(&mut self) {
        self.last = None;
    }

    pub fn tick(&mut self, ui: &mut Ui, desk: &mut Desk, files: &mut Files) {
        if std::mem::take(&mut self.adds) {
            files.ask(files::Ask {
                name: "add.file",
                title: "Add a file to the mod",
                want: Want::Open,
                kinds: &[
                    ("Files for a mod", "png;ogg;wav;luau;gd;txt;md"),
                    ("All files", "*"),
                ],
                ending: "",
                folder: PathBuf::new(),
                file: String::new(),
            });
        }
        if let Some(answer) = ui.answer("add.there")
            && let Some((file, path)) = self.asks.take()
        {
            match answer {
                0 => self.add(file, &path, desk),
                1 => self.add(beside(&desk.doc, &file), &path, desk),
                _ => {}
            }
        }
        let Some(Some(path)) = files.take("add.file") else {
            return;
        };
        let known = |file: String| {
            let mut all = self.rows.iter().map(|r| &r.file);
            all.find(|f| f.eq_ignore_ascii_case(&file))
                .cloned()
                .unwrap_or(file)
        };
        match target(&desk.doc.id(), &path).map(known) {
            Ok(file) if desk.doc.has(&file) => {
                let words =
                    format!("{file} is in the mod already. Save keeps a copy of what is replaced.");
                let buttons = ["Replace", "Keep both", "Cancel"];
                ui.ask("add.there", "Replace the file?", &words, &buttons);
                self.asks = Some((file, path));
                ui.again();
            }
            Ok(file) => self.add(file, &path, desk),
            Err(why) => desk.fails(&why),
        }
    }

    fn add(&mut self, file: String, path: &Path, desk: &mut Desk) {
        let there = desk.doc.has(&file);
        let done = add(desk, &file, path);
        self.again();
        match done {
            Ok(()) => {
                desk.say(&if there {
                    format!("{file} is replaced when you save. Undo keeps the old one.")
                } else {
                    format!("Added as {file}")
                });
                self.chosen = Some(file);
            }
            Err(why) => desk.fails(&why),
        }
    }

    fn remove(&mut self, desk: &mut Desk) {
        let Some(file) = self.chosen.take() else {
            return;
        };
        let name = file.rsplit('/').next().unwrap_or(&file).to_owned();
        let words = format!("Remove {name}");
        let list = listed(desk, &file, false).ok().flatten();
        let texts = list.as_deref().map(|t| (disk::MANIFEST, Some(t)));
        let texts: Vec<_> = texts.into_iter().collect();
        let done = desk
            .doc
            .bring(&words, &texts, &[], std::slice::from_ref(&file));
        self.again();
        desk.say(&match done {
            Ok(()) => format!("{name} is removed. Undo brings it back."),
            Err(why) => why,
        });
    }

    pub fn show(&mut self, ui: &mut Ui, room: Area, desk: &mut Desk) {
        let look = ui.look();
        self.look(ui, desk);
        self.numbers |= std::mem::take(&mut desk.campaign.numbers);
        let mut rest = room;
        let head = rest.top(HEAD);
        ui.paint.fill(head, look.ground);
        if let Some(skin) = look.skin {
            let row = rest.bottom(LOW);
            ui.slab(row, &skin.low_row);
            let tabs = [
                Tab::new("papers.files", TABS[0], "t.folder"),
                Tab::new("papers.numbers", TABS[1], "num"),
            ];
            let on = usize::from(self.numbers);
            ui.bold([head.x + 8.0, head.y + 5.0], TABS[on], look.ink);
            if let (Some(to), _) = ui.low_tabs(row, &tabs, Some(on)) {
                self.numbers = to == 1;
                ui.again();
            }
        }
        let bare = TABS.into_iter().enumerate();
        for (i, words) in bare.filter(|_| look.is_classic()) {
            let on = self.numbers == (i == 1);
            let box_ = area(
                head.x + 6.0 + i as f32 * 52.0,
                head.y + 3.0,
                50.0 + i as f32 * 14.0,
                20.0,
            );
            let touch = ui.touch(&format!("papers.{}", words.to_lowercase()), box_);
            if touch.press.is_some() {
                self.numbers = i == 1;
            }
            let at = [box_.x + 4.0, box_.y + 2.0];
            if on {
                ui.bold(at, words, look.ink);
            } else {
                ui.say(at, words, if touch.over { look.ink } else { look.dim });
            }
        }
        if self.numbers {
            self.values(ui, head, rest, desk);
        } else {
            self.files(ui, head, rest, desk);
        }
    }

    fn files(&mut self, ui: &mut Ui, head: Area, mut rest: Area, desk: &mut Desk) {
        let look = ui.look();
        let chosen = self.chosen.clone();
        let at = chosen.and_then(|c| self.rows.iter().position(|r| r.file == c));
        let mut ask = "";
        let buttons = [
            (
                "add",
                "add",
                126.0,
                "Add a file: picture, music, sound, script",
                true,
            ),
            ("remove", "x", 150.0, "Remove this file", at.is_some()),
        ];
        let back = if look.is_classic() { 0.0 } else { 80.0 };
        for (word, icon, x, hint, live) in buttons {
            let key = format!("files.{word}");
            let box_ = area(head.x + x - back, head.y + 2.0, 22.0, 22.0);
            if ui.icon_button(&key, box_, icon, false, live) {
                ask = word;
            }
            ui.hint(&key, box_, hint, "", Side::Below);
        }
        if let Some(why) = desk.skins.library.files.issues.first() {
            let line = rest.top(LINE);
            ui.say_in(line, why, look.ink);
            ui.hint("files.needs", line, why, "", Side::Below);
        }
        let scripts = &desk.skins.library.files.scripts;
        if !scripts.is_empty() {
            let text = format!("Scripts in use – {}", scripts.join(", "));
            let line = rest.top(LINE);
            ui.say_in(line, &text, look.dim);
            ui.hint("files.scripts", line, &text, "", Side::Below);
        }
        let wide = rest.w;
        let part = |x: f32| (x * wide).round();
        let cells = [0.0, part(0.42), part(0.64)];
        let heads = [
            ("File", 0.0),
            ("For", cells[1]),
            ("What is in it", cells[2]),
        ];
        ui.heads(rest.top(21.0), &heads);
        ui.paint.fill(rest, look.field);
        let list = List {
            high: LINE,
            count: self.rows.len(),
            chosen: at,
            lined: true,
        };
        let rows = &self.rows;
        let pick = ui.list("campaign.files", rest, &list, |ui, i, line, _| {
            let row = &rows[i];
            let y = line.y + 2.0;
            let icon = match row.sort {
                Sort::Script => "scr",
                Sort::Numbers => "num",
                Sort::Texture | Sort::Sky => "tool.tex",
                _ => "note",
            };
            ui.paint.icon(icon, line.x + 6.0, y, 255);
            let tint = if row.sort == Sort::Unread {
                look.dim
            } else {
                look.ink
            };
            for (at, end, words) in [
                (cells[0] + 26.0, cells[1], &row.file),
                (cells[1] + 7.0, cells[2], &row.about),
                (cells[2] + 7.0, line.w, &row.says),
            ] {
                ui.say_in(area(line.x + at, y, end - at - 4.0, 16.0), words, tint);
            }
        });
        if self.rows.is_empty() {
            let words = "Scripts, texts, music and pictures of the mod stand here.";
            ui.say_in(
                area(rest.x + 8.0, rest.y + 6.0, rest.w - 16.0, 16.0),
                words,
                look.dim,
            );
        }
        if let Some(pick) = pick {
            let row = &self.rows[pick.row];
            self.chosen = Some(row.file.clone());
            let text = matches!(
                row.sort,
                Sort::Script | Sort::Story | Sort::Text | Sort::Numbers
            );
            if pick.twice && text {
                open(desk, &row.file.clone());
            }
            ui.again();
        }
        if ui.pressed_in("campaign.files", &[keys::DELETE]) {
            ask = "remove";
        }
        match ask {
            "add" => {
                self.adds = true;
                ui.again();
            }
            "remove" => self.remove(desk),
            _ => {}
        }
    }

    fn values(&mut self, ui: &mut Ui, head: Area, mut rest: Area, desk: &mut Desk) {
        let look = ui.look();
        let groups: Vec<&str> = ["Enemies", "Player", "Weapons", "Pick-ups"]
            .into_iter()
            .chain(LEVELS.iter().map(|l| l.1))
            .collect();
        let box_ = area(head.x + 130.0, head.y + 4.0, 130.0, 18.0);
        let style = Field::default();
        if let Some(to) = ui.drop_list("numbers.group", box_, &groups, Some(self.group), &style) {
            self.group = to;
        }
        let mut all: Vec<(String, KeyInfo)> = nxparse::gamedata::keys()
            .filter(|k| match self.group {
                0 => k.section.starts_with("beast_"),
                1 => k.section == "player",
                2 => k.section.starts_with("gun_") || matches!(k.section, "kick" | "blast"),
                3 => {
                    !k.section.starts_with("beast_")
                        && !k.section.starts_with("gun_")
                        && !k.section.starts_with("skill.")
                        && !matches!(k.section, "kick" | "blast" | "player")
                }
                n => k.section == LEVELS[n - 4].0,
            })
            .map(|k| {
                let words = numbers::words(k.key);
                let words = if matches!(self.group, 0 | 2 | 3) {
                    format!(
                        "{}, {}",
                        kind_words("actors", k.section),
                        words.replace('_', " ")
                    )
                } else {
                    words.to_owned()
                };
                (words, k)
            })
            .collect();
        if matches!(self.group, 0 | 2 | 3) {
            let far = |k: &KeyInfo| !self.kinds.iter().any(|kind| kind == k.section);
            all.sort_by(|a, b| (far(&a.1), &a.0).cmp(&(far(&b.1), &b.0)));
        }
        let names = desk.doc.manifest().numbers.clone();
        let mut texts: Vec<(String, std::sync::Arc<str>)> = vec![];
        for name in names {
            if let Ok(Some(text)) = desk.doc.text(&name) {
                texts.push((name, text));
            }
        }
        let middle = if desk.skins.library.files.before.is_empty() {
            82.0
        } else {
            110.0
        };
        let end = (rest.w * 0.7).round();
        let cells = [0.0, (rest.w * 0.5).round().min(end - middle).max(0.), end];
        let heads = [
            ("What", 0.0),
            (
                if desk.skins.library.files.before.is_empty() {
                    "In the game"
                } else {
                    "Before this mod"
                },
                cells[1],
            ),
            ("In this mod", cells[2]),
        ];
        ui.heads(rest.top(21.0), &heads);
        ui.paint.fill(rest, look.field);
        let mut change = None;
        let whole = LINE * all.len() as f32;
        ui.scroll("campaign.numbers", rest, whole, |ui, room, off| {
            let first = (off / LINE) as usize;
            let last = first + (room.h / LINE) as usize + 2;
            for (i, (words, info)) in all.iter().enumerate().take(last).skip(first) {
                let line = area(room.x, room.y + i as f32 * LINE - off, room.w, LINE);
                let y = line.y + 2.0;
                let own = texts.iter().rev().find_map(|(name, text)| {
                    Some((name, numbers::get(text, info.section, info.key)?))
                });
                ui.say_in(
                    area(line.x + 8.0, y, cells[1] - 12.0, 16.0),
                    words,
                    look.ink,
                );
                let baseline = desk
                    .skins
                    .library
                    .files
                    .before
                    .get(&(info.section, info.key))
                    .copied()
                    .unwrap_or(info.vanilla);
                let game = numbers::shown(info, baseline);
                ui.hint(
                    &format!("numbers.tip.{i}"),
                    area(line.x, y, cells[1], 16.),
                    info.about,
                    "",
                    Side::Below,
                );
                let game = if info.scales_with_difficulty {
                    format!("{game}, by difficulty")
                } else {
                    game
                };
                let wide = cells[2] - cells[1] - 10.0;
                ui.say_in(
                    area(line.x + cells[1] + 7.0, y, wide, 16.0),
                    &game,
                    look.dim,
                );
                let shown = own.map(|o| o.1.shown(info)).unwrap_or_default();
                let style = Field {
                    bare: true,
                    changed: own.is_some(),
                    hint: "as it is",
                    ..Field::default()
                };
                let name = format!("numbers.{}.{}", info.section, info.key);
                let box_ = area(line.x + cells[2], line.y, line.w - cells[2], LINE - 1.0);
                if let Some(new) = ui.field(&name, box_, &shown, &style) {
                    change = Some((i, new, own.map(|o| o.0.clone())));
                }
                ui.paint
                    .across(line.x, line.y + LINE - 1.0, line.w, look.line);
            }
        });
        if let Some((i, new, from)) = change {
            let (words, info) = &all[i];
            let done = Own::read(&new, info).and_then(|own| {
                let last = texts.last().map(|t| t.0.clone());
                let file = from.or(last).unwrap_or_else(|| numbers::FILE.into());
                let text = desk.doc.text(&file)?.unwrap_or_default();
                let text = numbers::set(&text, info.section, info.key, own);
                let list = listed(desk, &file, true)?;
                let mut all = vec![(file.as_str(), Some(text.as_str()))];
                all.extend(list.as_deref().map(|t| (disk::MANIFEST, Some(t))));
                desk.doc.write_all(words, false, &all)
            });
            match done {
                Ok(()) => {
                    self.again();
                    desk.say(&format!(
                        "{words}: {}",
                        if new.trim().is_empty() {
                            "as in the game"
                        } else {
                            new.trim()
                        }
                    ));
                }
                Err(why) => desk.fails(&why),
            }
            ui.again();
        }
    }
}

pub fn story_row(ui: &mut crate::ui::Sheet, desk: &mut Desk, map: &str, title: &str) {
    let old = desk.doc.text(&story::file(map)).ok().flatten();
    let old = old.unwrap_or_default();
    let words = ui.long_words("Story", old.trim_end(), 4);
    let lines = story::lines(words.as_deref().unwrap_or(&old));
    if lines > 0 {
        let look = ui.ui.look();
        let full = lines > story::ROOM;
        let words = format!("{lines} of {} lines", story::ROOM);
        ui.below(3, &words, if full { look.fault } else { look.dim });
    }
    let Some(words) = words else {
        return;
    };
    if let Err(why) = story::write(desk, map, title, &words) {
        desk.say(&why);
    } else if lines > story::ROOM {
        desk.say(&format!(
            "The screen has room for {} lines of the story, this one has {lines}. All of it is kept.",
            story::ROOM
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_goes_where_the_game_looks_for_it() {
        let go = |name: &str| target("demo", Path::new(name)).unwrap_or_else(|_| "no".into());
        assert_eq!(go("/a/Rust Wall.PNG"), "mapskin/rust_wall.png");
        assert_eq!(go("/a/theme.ogg"), "music/theme.ogg");
        assert!(go("/a/bell.wav").ends_with("sound_dyn/bell.wav"));
        assert_eq!(go("/a/README.md"), "readme.md");
        assert_eq!(
            (go("/a/x.jpg"), go("/a/Größe.png")),
            ("no".into(), "no".into())
        );
        for file in [
            "mapskin/a.png",
            "music/a.ogg",
            "ui/story/a.txt",
            "scripts/a.luau",
        ] {
            assert_ne!(sort("demo", file), Sort::Unread, "{file}");
        }
        assert_eq!(sort("demo", "notes.odt"), Sort::Unread);
    }
}
