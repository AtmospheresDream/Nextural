use super::campaign::INSIDE;
use super::flat;
use super::home;
use super::last::Known;
use super::survey::{Seen, look};
use super::work;
use crate::commands::Do;
use crate::desk::{Desk, Kind};
use crate::doc::starts::{self, ALL};
use crate::doc::{disk, manifest};
use crate::files::{Ask, Files};
use crate::keys;
use crate::look::{Theme, view};
use crate::make;
use crate::paint::{Area, area};
use crate::ui::{Field, List, Ui};
use crate::window::Want;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const TILE: [f32; 2] = [168.0, 140.0];
const LEFT: f32 = 142.0;
const FOLDER: &str = "nextural-mods";

struct Copy {
    row: manifest::MapRow,
    file: String,
    seen: Option<Arc<Seen>>,
}

struct Form {
    map: bool,
    name: String,
    folder: PathBuf,
    start: usize,
    fault: String,
    copy: Option<Copy>,
}

#[derive(Default)]
pub struct Fresh {
    form: Option<Form>,
    pub(super) seen: Vec<Seen>,
    ask: Option<Ask>,
}

pub fn picture(ui: &mut Ui, room: Area, seen: &Seen) {
    ui.paint.fill(room, view::GROUND);
    let long = |i: usize| (seen.max[i] - seen.min[i]).max(1.0);
    let across = f64::from(room.w - 12.0) / long(0);
    let place = flat::Place {
        at: [0, 1, 2].map(|i| f64::midpoint(seen.min[i], seen.max[i])),
        zoom: across.min(f64::from(room.h - 12.0) / long(2)),
    };
    let at = |p: [f64; 3]| place.to_view(Kind::Top, room, p);
    let spot = |p: &[f32; 3]| at(p.map(f64::from));
    ui.paint.clip(room);
    for [a, b, c] in &seen.fill {
        ui.paint.shape(&[spot(a), spot(b), spot(c)], INSIDE);
    }
    for [a, b] in &seen.lines {
        ui.paint.line(spot(a), spot(b), 1.0, view::ROOM);
    }
    for [min, max] in &seen.doors {
        let (a, b) = (at(*min), at(*max));
        let size = [(b[0] - a[0]).max(3.0), (b[1] - a[1]).max(3.0)];
        ui.paint
            .fill(area(a[0], a[1], size[0], size[1]), view::DOOR);
    }
    let dots = seen.enemies.iter().map(|e| (*e, view::ENEMY));
    let start = seen.start.iter().map(|s| (*s, view::ROOM));
    let exit = seen.exit.iter().map(|e| (e.0, view::LINK));
    for (p, tint) in dots.chain(start).chain(exit) {
        let [x, y] = at(p).map(f32::round);
        ui.paint.fill(area(x - 1.0, y - 1.0, 3.0, 3.0), tint);
    }
    ui.paint.unclip();
}

fn folder(desk: &Desk) -> PathBuf {
    let own = std::env::current_exe().ok();
    let own = own.as_deref().and_then(Path::parent);
    let ours = |p: &Path| own.is_some_and(|own| p.starts_with(own));
    let last = desk.recent.first().and_then(|p| p.parent()?.parent());
    if let Some(last) = last.filter(|p| p.is_dir() && !ours(p)) {
        return last.into();
    }
    usual()
}

fn usual() -> PathBuf {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
    home.map(|h| PathBuf::from(h).join(FOLDER))
        .unwrap_or_default()
}

impl Fresh {
    fn plans(&mut self) {
        if self.seen.is_empty() {
            let plans = ALL.iter().map(|s| serde_json::from_str(s.plan));
            self.seen = plans
                .map(|p| p.map_or(Seen::default(), |p| look(&p)))
                .collect();
        }
    }

    fn begin(&mut self, ui: &mut Ui, form: Form) {
        self.plans();
        ui.open_dialog("fresh");
        ui.focus_on("fresh.name", &form.name);
        self.form = Some(form);
        ui.again();
    }

    pub fn new_mod(&mut self, ui: &mut Ui, desk: &Desk) {
        self.begin(
            ui,
            Form {
                map: false,
                name: String::new(),
                folder: folder(desk),
                start: 2,
                fault: String::new(),
                copy: None,
            },
        );
    }

    pub fn new_map(&mut self, ui: &mut Ui, desk: &mut Desk, seen: Option<Arc<Seen>>) {
        let at = desk.campaign.selected(desk);
        let copy = at.and_then(|i| desk.doc.maps().nth(i));
        let copy = copy.map(|(row, file)| (row.clone(), file.to_owned()));
        let copy = copy.map(|(row, file)| {
            let own = || desk.doc.plan_in(&file).ok().map(|p| Arc::new(look(&p)));
            let seen = seen.or_else(own);
            Copy { row, file, seen }
        });
        let name = if desk.theme == Theme::Classic {
            String::new()
        } else {
            free_name(desk)
        };
        self.begin(
            ui,
            Form {
                map: true,
                name,
                folder: PathBuf::new(),
                start: 1,
                fault: String::new(),
                copy,
            },
        );
    }

    pub fn tick(&mut self, files: &mut Files) {
        if let Some(ask) = self.ask.take() {
            files.ask(ask);
        }
        if let Some(Some(path)) = files.take("fresh.folder")
            && let Some(form) = &mut self.form
        {
            form.folder = path;
        }
    }

    pub(super) fn begins_with(&mut self, ui: &mut Ui, desk: &Desk, start: usize) {
        self.new_mod(ui, desk);
        if let Some(form) = &mut self.form {
            form.start = start;
        }
    }

    pub fn welcome(&mut self, ui: &mut Ui, room: Area, desk: &mut Desk) {
        self.plans();
        desk.last.tick(ui, &desk.recent, desk.doc.turns());
        if !ui.look().is_classic() {
            home::show(self, ui, room, desk);
            return;
        }
        let look = ui.look();
        ui.paint.fill(room, look.field);
        let mut rest = room.shrink(28.0);
        rest.w = rest.w.min(1360.0);
        let more = desk.tour.goes_on();
        let (first, about) = match (&more, desk.first.fault.as_str()) {
            (Some(words), _) => ("Go on...", words.as_str()),
            (None, "") => ("Make your first map...", home::STEPS),
            (None, why) => ("Make your first map...", why),
        };
        for (id, name, words, says) in [
            (Do::FirstMap, "welcome.first", first, about.to_owned()),
            (
                Do::New,
                "welcome.new",
                "New mod...",
                "Click a plan below to start with it.".into(),
            ),
            (
                Do::Open,
                "welcome.open",
                "Open...",
                "The mod.txt of a mod, or a single plan".into(),
            ),
        ] {
            let mut line = rest.top(24.0);
            rest.top(8.0);
            let button = line.left(LEFT);
            if ui.button(name, button, words, true) {
                desk.order(id);
            }
            line.left(14.0);
            ui.say_in(area(line.x, line.y + 4.0, line.w, 16.0), &says, look.dim);
        }
        if let Some(words) = crate::testbed::lacks(desk.game.as_deref()) {
            let line = rest.top(24.0);
            ui.say_in(area(line.x, line.y + 4.0, line.w, 16.0), words, look.fault);
            rest.top(8.0);
        }
        if desk.game.is_none() {
            let mut line = rest.top(24.0);
            rest.top(8.0);
            if ui.button("welcome.game", line.left(LEFT), "Folder of Zortch...", true) {
                desk.order(Do::Game);
            }
            line.left(14.0);
            let says = match desk.first.no_game.as_str() {
                "" => format!("{} {}", home::LOST, home::WITHOUT),
                why => why.to_owned(),
            };
            ui.say_in(area(line.x, line.y + 4.0, line.w, 16.0), &says, look.ink);
        }
        rest.top(10.0);
        let width = ((rest.w - 12.0) / 4.0).floor().max(144.0);
        let height = ((rest.h - 100.0) / 2.0).floor().clamp(112.0, 224.0);
        let plans = rest.top(2.0 * height + 4.0);
        let pick = ui.tiles(
            "welcome.starts",
            plans,
            [width, height],
            ALL.len(),
            None,
            |ui, i, tile, _| {
                if ui.over(tile) {
                    ui.paint.fill(tile, look.changed);
                }
                let mut rest = tile.shrink(4.0);
                let title = rest.bottom(23.0);
                picture(ui, rest, &self.seen[i]);
                ui.bold([title.x, title.y + 4.0], ALL[i].title, look.ink);
                let key = format!("welcome.starts.{i}");
                ui.hint(&key, tile, ALL[i].about, "", crate::ui::Side::Below);
            },
        );
        if let Some(pick) = pick {
            self.begins_with(ui, desk, pick.row);
        }
        if desk.last.known.is_empty() {
            return;
        }
        rest.top(14.0);
        let head = rest.top(24.0);
        ui.bold([head.x, head.y], "Open again", look.ink);
        let list = List {
            high: 26.0,
            count: desk.last.known.len(),
            chosen: None,
            lined: true,
        };
        let known = &desk.last.known;
        let pick = ui.list("welcome.recent", rest, &list, |ui, i, line, _| {
            let Known { path, title, .. } = &known[i];
            let y = line.y + 5.0;
            if ui.over(line) {
                ui.paint.fill(line, look.changed);
            }
            ui.say_in(area(line.x + 8.0, y, 230.0, 16.0), title, look.ink);
            let rest = area(line.x + 250.0, y, line.w - 260.0, 16.0);
            ui.say_in(rest, &path.to_string_lossy(), look.dim);
        });
        if let Some(pick) = pick {
            desk.wanted.push(known[pick.row].path.clone());
            ui.again();
        }
    }

    pub fn show(&mut self, ui: &mut Ui, desk: &mut Desk) {
        let Some(form) = &mut self.form else {
            return;
        };
        let seen = &self.seen;
        let (mut goes, mut asks, mut ends) = (false, false, false);
        let title = if form.map { "New map" } else { "New mod" };
        let high = match (form.map, form.copy.is_some() && !ui.look().is_classic()) {
            (true, true) => 416.0 + TILE[1],
            (true, false) => 416.0,
            (false, _) => 446.0,
        };
        let stays = ui.dialog("fresh", title, [708.0, high], |ui, mut room| {
            let tint = ui.look();
            let style = |hint| Field {
                hint,
                live: true,
                ..Field::default()
            };
            let mut line = room.top(22.0);
            let label = line.left(58.0);
            ui.say([label.x, label.y + 3.0], "Name", tint.ink);
            const ENTER: [u32; 2] = [keys::ENTER, keys::PAD_ENTER];
            let fields = ["fresh.name", "fresh.folder", "fresh.starts"];
            let enter = fields.iter().any(|f| ui.pressed_in(f, &ENTER))
                || ENTER.iter().any(|k| ui.key(*k).is_some());
            let hint = if form.map { "The Cellar" } else { "My Mod" };
            if let Some(name) = ui.field(
                "fresh.name",
                line,
                &form.name,
                &Field {
                    game: true,
                    ..style(hint)
                },
            ) {
                form.name = name;
                form.fault.clear();
            }
            room.top(8.0);
            if !form.map {
                let mut line = room.top(22.0);
                let label = line.left(58.0);
                ui.say([label.x, label.y + 3.0], "Folder", tint.ink);
                asks = ui.button("fresh.look", line.right(90.0), "Choose...", true);
                line.right(8.0);
                let words = form.folder.to_string_lossy().into_owned();
                if let Some(path) = ui.field("fresh.folder", line, &words, &style("")) {
                    form.folder = path.into();
                }
                room.top(8.0);
            }
            let mut foot = room.bottom(24.0);
            room.bottom(8.0);
            let says = room.bottom(18.0);
            room.bottom(4.0);
            let count = ALL.len() + usize::from(form.copy.is_some());
            let pick = ui.tiles(
                "fresh.starts",
                room,
                TILE,
                count,
                Some(form.start),
                |ui, i, tile, _| {
                    let mut rest = tile.shrink(3.0);
                    let below = rest.bottom(18.0);
                    let copy = form.copy.as_ref();
                    let (words, seen) = match ALL.get(i) {
                        Some(start) => (start.title.to_owned(), seen.get(i)),
                        None => (
                            copy.map_or(String::new(), |c| format!("Copy of {}", c.row.title)),
                            copy.and_then(|c| c.seen.as_deref()),
                        ),
                    };
                    match seen {
                        Some(seen) => picture(ui, rest, seen),
                        None => ui.paint.fill(rest, view::GROUND),
                    }
                    ui.say_in(below, &words, tint.ink);
                },
            );
            if let Some(pick) = pick {
                form.start = pick.row;
                goes |= pick.twice;
            }
            let about = ALL.get(form.start).map_or("", |s| s.about);
            let id = disk::id_of(&form.name);
            let words = match (
                form.fault.is_empty(),
                form.map || form.name.trim().is_empty(),
            ) {
                (false, _) => form.fault.clone(),
                (true, true) => about.to_owned(),
                (true, false) => format!("Makes {}", form.folder.join(id).display()),
            };
            ui.say_in(
                says,
                &words,
                match (form.fault.is_empty(), tint.is_classic()) {
                    (true, _) => tint.dim,
                    (false, false) => tint.fault,
                    (false, true) => tint.ink,
                },
            );
            ends = ui.button("fresh.cancel", foot.right(80.0), "Cancel", true);
            foot.right(8.0);
            let some = !starts::title_ok(&form.name).is_empty();
            goes |= ui.button("fresh.go", foot.right(80.0), "Create", some) || enter;
            goes &= some;
        });
        if goes {
            let done = if form.map {
                make_map(desk, form)
            } else {
                disk::create(
                    &form.folder,
                    form.name.trim(),
                    &ALL[form.start.min(ALL.len() - 1)],
                    &desk.campaign.author,
                )
                .map(|folder| desk.wanted.push(folder))
            };
            match done {
                Ok(()) => ends = true,
                Err(why) => form.fault = why,
            }
            ui.again();
        } else if asks {
            self.ask = Some(Ask {
                name: "fresh.folder",
                title: "Folder for the new mod",
                want: Want::Folder,
                kinds: &[],
                ending: "",
                folder: form.folder.clone(),
                file: String::new(),
            });
            ui.again();
        }
        if ends || !stays {
            ui.close("fresh");
            self.form = None;
        }
    }
}

pub fn first_map(desk: &Desk) -> Result<PathBuf, String> {
    let root = usual();
    let free = |name: &String| !root.join(disk::id_of(name)).exists();
    let more = (2..1000).map(|n| format!("My first map {n}"));
    let mut names = std::iter::once("My first map".to_owned()).chain(more);
    let name = names.find(free).ok_or("There are too many first maps.")?;
    let made = disk::create(&root, &name, &ALL[0], &desk.campaign.author);
    made.map_err(|why| {
        let to = root.join(disk::id_of(&name));
        format!("Quarry cannot make {}. {why}", to.display())
    })
}

fn free_name(desk: &Desk) -> String {
    let maps = &desk.doc.manifest().maps;
    let mut names = (maps.len() + 1..).map(|n| format!("Map {n}"));
    let free = |name: &String| maps.iter().all(|m| m.title != *name);
    names.find(free).unwrap_or_default()
}

fn free_id(desk: &Desk, title: &str) -> String {
    let taken = |id: &str| {
        let there = |f: &Path| f.join(format!("maps/map_{id}")).exists();
        desk.doc.maps().any(|m| m.0.id == id) || desk.doc.folder().is_some_and(there)
    };
    manifest::local_id(title, &taken)
}

fn make_map(desk: &mut Desk, form: &Form) -> Result<(), String> {
    let title = starts::title_ok(&form.name);
    let root = desk.doc.folder().map(PathBuf::from);
    let id = free_id(desk, &title);
    let after = desk
        .campaign
        .selected(desk)
        .map(|i| desk.doc.manifest().maps[i].id.clone());
    let text = desk.doc.text(disk::MANIFEST)?;
    let text = text.ok_or("There is no mod.txt here yet.")?;
    let mut bring = vec![];
    let (plan, text) = match ALL.get(form.start) {
        Some(start) => (
            starts::fresh(start.plan, true)?,
            starts::section(&text, &id, &title, start.sky),
        ),
        None => {
            let copy = form.copy.as_ref().ok_or("There is no map to copy.")?;
            let row = &copy.row;
            let plan = desk.doc.text(&copy.file)?;
            let plan = plan.ok_or_else(|| format!("There is no {} yet.", copy.file))?;
            let mut text = starts::section(&text, &id, &title, &row.sky);
            for (key, value) in [("bgm", &row.music), ("sun", &row.sun)] {
                text = manifest::set(&text, &format!("map {id}"), key, value);
            }
            if let Some(root) = &root {
                let beside = root.join(&row.dir);
                let own = make::own_pictures(&beside).into_iter();
                let own = own.map(|name| (format!("maps/map_{id}/{name}"), beside.join(name)));
                bring = own.collect();
            }
            (starts::fresh(&plan, false)?, text)
        }
    };
    let words = format!("New map {title}");
    let file = put_map(desk, &words, (&id, &plan, &text), &bring, after.as_deref())?;
    work::open_map(&file, desk);
    desk.say(&format!("{title} is made. Save keeps it."));
    Ok(())
}

fn put_map(
    desk: &mut Desk,
    words: &str,
    (id, plan, text): (&str, &str, &str),
    bring: &[(String, PathBuf)],
    after: Option<&str>,
) -> Result<String, String> {
    let mut order = desk.doc.manifest().episodes.clone();
    let place = after.and_then(|after| {
        order.iter_mut().find_map(|e| {
            let at = e.maps.iter().position(|m| m == after)?;
            Some((e, at + 1))
        })
    });
    match place {
        Some((episode, at)) => episode.maps.insert(at, id.into()),
        None => match order.last_mut() {
            Some(last) => last.maps.push(id.into()),
            None => order.push(manifest::Episode {
                id: "one".into(),
                title: desk.doc.title(),
                maps: vec![id.into()],
            }),
        },
    }
    let text = manifest::arrange(text, &order);
    let file = format!("maps/map_{id}/{}", disk::PLAN);
    let files = [
        (file.as_str(), Some(plan)),
        (disk::MANIFEST, Some(text.as_str())),
    ];
    desk.doc.bring(words, &files, bring, &[])?;
    desk.campaign.chosen = Some(file.clone());
    desk.campaign.chosen_id = Some(id.to_owned());
    Ok(file)
}

pub fn add_map(desk: &mut Desk, path: &Path) -> Result<(), String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    if !disk::is_plan(&name) {
        return Err("That is no map. Choose a plan.txt or a plan in a .json file.".into());
    }
    let plan = disk::read(path)?.ok_or("There is no such file.")?;
    if serde_json::from_str::<serde_json::Value>(plan.trim_start_matches('\u{feff}'))
        .is_ok_and(|p| p.get("rooms").is_none())
    {
        return Err(format!("{name} is no map: it has no rooms."));
    }
    let parent = path.parent().unwrap_or(path);
    let named = if name == disk::PLAN {
        let dir = parent.file_name().unwrap_or_default().to_string_lossy();
        dir.trim_start_matches("map_").to_owned()
    } else {
        name.trim_end_matches(".json").to_owned()
    };
    let title = starts::title_ok(&named.replace('_', " "));
    let id = free_id(desk, &title);
    let text = desk.doc.text(disk::MANIFEST)?;
    let text = text.ok_or("There is no mod.txt here yet.")?;
    let text = starts::section(&text, &id, &title, "");
    let bring: Vec<(String, PathBuf)> = make::own_pictures(parent)
        .into_iter()
        .map(|name| (format!("maps/map_{id}/{name}"), parent.join(&name)))
        .collect();
    let words = format!("Add {title}");
    put_map(desk, &words, (&id, &plan, &text), &bring, None)?;
    desk.say(&format!("{title} is added"));
    Ok(())
}
