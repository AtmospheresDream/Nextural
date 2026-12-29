use super::shelf::{LEAN, Sift, sifts, tile_name, tiles_in};
use super::{Part, sample};
use crate::commands::Do;
use crate::desk::{Desk, Page, Tool};
use crate::files::{Ask, Files};
use crate::keys;
use crate::look::Theme;
use crate::paint::{Area, area};
use crate::plan::faces;
use crate::settings;
use crate::ui::{BAR, Field, Row, Side, Style, Ui};
use crate::view::about;
use crate::window::{Button, Want};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const WHERE: [&str; 5] = [
    "This map",
    "This campaign",
    "The game",
    "My own",
    "Favourites",
];
const MAP: usize = 0;
const CAMPAIGN: usize = 1;
pub const GAME: usize = 2;
const OWN: usize = 3;
const FAVOURITES: usize = 4;
const TILE: [f32; 2] = [64.0, 78.0];
const LONGEST: usize = 31;

#[derive(Default)]
pub struct Shared {
    pub from: usize,
    pub find: String,
    pub favourites: Vec<String>,
    pub replaces: Option<String>,
    waits: Option<(String, Tool)>,
    found: Option<(String, String)>,
}

pub fn pick(desk: &mut Desk, name: &str) {
    desk.browser.found = None;
    desk.browser.waits = Some((name.into(), desk.tool));
    desk.order(Do::Texture);
    desk.say("Click a texture on the right. Esc ends.");
}

pub fn picked(desk: &mut Desk, name: &str) -> Option<String> {
    let found = &mut desk.browser.found;
    found.take_if(|f| f.0 == name).map(|f| f.1)
}

pub fn waits(desk: &Desk) -> bool {
    desk.browser.waits.is_some()
}

fn ends(desk: &mut Desk) {
    if let Some((_, tool)) = desk.browser.waits.take() {
        desk.tool = tool;
    }
}

type Counts = (Arc<Value>, BTreeMap<String, usize>);

struct Swap {
    from: String,
    to: String,
    all: bool,
    asks: bool,
}

#[derive(Default)]
pub struct Browser {
    counts: HashMap<String, Counts>,
    swap: Option<Swap>,
    menu: String,
    shown: String,
}

fn number(words: &str) -> (&str, u64, &str) {
    let from = words.find(|c: char| c.is_ascii_digit());
    let (head, rest) = words.split_at(from.unwrap_or(words.len()));
    let to = rest.find(|c: char| !c.is_ascii_digit());
    let (digits, tail) = rest.split_at(to.unwrap_or(rest.len()));
    (head, digits.parse().unwrap_or(0), tail)
}

fn sorted(mut all: Vec<String>) -> Vec<String> {
    all.sort_by(|a, b| number(a).cmp(&number(b)));
    all.dedup();
    all
}

fn plain(name: &str) -> String {
    let lower = nxmap::letters::plain(name).to_lowercase();
    let word: String = lower
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .take(LONGEST)
        .collect();
    let words: Vec<&str> = word.split('_').filter(|w| !w.is_empty()).collect();
    let word = words.join("_");
    if word.is_empty() || word.starts_with("lmap") {
        format!("own_{word}").trim_end_matches('_').to_owned()
    } else {
        word
    }
}

pub fn add(folder: &Path, file: &Path) -> Result<String, String> {
    let shown = file
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let data = std::fs::read(file).map_err(|e| format!("{shown}: {e}"))?;
    if nxmap::Image::decode(&data).is_none() {
        return Err(format!(
            "{shown}: save it again as a plain PNG with 8 bits a colour"
        ));
    }
    let stem = file.file_stem().unwrap_or_default().to_string_lossy();
    let base = plain(&stem);
    for n in 1..1000 {
        let end = if n == 1 {
            String::new()
        } else {
            format!("_{n}")
        };
        let name = format!("{}{end}", &base[..base.len().min(LONGEST - end.len())]);
        let to = folder.join(format!("{name}.png"));
        match std::fs::read(&to) {
            Ok(there) if there == data => return Ok(name),
            Ok(_) => {}
            Err(_) => {
                settings::replace(&to, &data).map_err(|e| format!("{}: {e}", to.display()))?;
                return Ok(name);
            }
        }
    }
    Err(format!("{shown}: too many pictures have this name"))
}

pub fn picture(ui: &mut Ui, desk: &mut Desk, name: &str, room: Area) {
    let look = ui.look();
    ui.paint.fill(room, crate::look::rgb(0x14_16_18));
    let missing = desk.skins.is_missing(name);
    if let Some(image) = desk.skins.tile(name) {
        let [w, h] = image.size.map(|v| v as f32);
        let part = (room.w / w).min(room.h / h);
        let (w, h) = ((w * part).round(), (h * part).round());
        let at = area(
            (room.x + (room.w - w) / 2.0).round(),
            (room.y + (room.h - h) / 2.0).round(),
            w,
            h,
        );
        ui.paint.image(image, at, [0.0, 0.0, 1.0, 1.0]);
    } else if missing {
        let [x, y] = room.middle();
        ui.say([x - 3.0, y - 8.0], "?", look.dim);
    }
}

impl Browser {
    fn count(&mut self, desk: &mut Desk, file: &str) -> &BTreeMap<String, usize> {
        let plan = if desk.doc.map() == Some(file) {
            Some(desk.doc.kept().clone())
        } else {
            desk.doc.plan_in(file).ok()
        };
        let plan = plan.unwrap_or_default();
        let known = self.counts.entry(file.into()).or_default();
        if !Arc::ptr_eq(&known.0, &plan) {
            *known = (plan.clone(), faces::used(&plan));
        }
        &known.1
    }

    fn used(&mut self, desk: &mut Desk, all: bool) -> BTreeMap<String, usize> {
        let mut files: Vec<String> = desk.doc.map().map(str::to_owned).into_iter().collect();
        if all {
            for (_, file) in desk.doc.maps() {
                if !files.iter().any(|f| f == file) {
                    files.push(file.to_owned());
                }
            }
        }
        let mut out: BTreeMap<String, usize> = BTreeMap::new();
        for file in files {
            for (name, count) in self.count(desk, &file) {
                *out.entry(name.clone()).or_insert(0) += count;
            }
        }
        for piece in &desk.live.shape.draw.pieces {
            out.entry(piece.skin.clone()).or_insert(1);
        }
        out.remove("");
        out
    }

    fn names(&mut self, desk: &mut Desk) -> (Vec<String>, Option<usize>) {
        let from = desk.browser.from.min(WHERE.len() - 1);
        let game = |desk: &Desk| {
            let all = desk.skins.own.iter().chain(&desk.skins.stock);
            sorted(all.cloned().collect())
        };
        let all = match from {
            MAP | CAMPAIGN => {
                let used = self.used(desk, from == CAMPAIGN);
                let mut all: Vec<(String, usize)> = used.into_iter().collect();
                all.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| number(&a.0).cmp(&number(&b.0))));
                all.into_iter().map(|a| a.0).collect()
            }
            GAME => sorted(desk.skins.stock.clone()),
            OWN => sorted(desk.skins.own.clone()),
            _ => desk.browser.favourites.clone(),
        };
        let find = desk.browser.find.trim().to_lowercase();
        let hit = |n: &String| about::fits(n, &find);
        let mut some: Vec<String> = all.into_iter().filter(hit).collect();
        let used = some.len();
        if find.is_empty() || (used > 0 && !matches!(from, MAP | CAMPAIGN)) {
            return (some, None);
        }
        let more: Vec<String> = game(desk).into_iter().filter(hit).collect();
        some.extend(
            more.into_iter()
                .filter(|n| !some.contains(n))
                .collect::<Vec<_>>(),
        );
        (some, Some(used))
    }

    fn found(desk: &Desk, all: usize, used: usize) -> String {
        match (all, used, desk.browser.from) {
            (0, _, _) => "Nothing found".into(),
            (_, 0, MAP | CAMPAIGN) => "Not used here. In the game:".into(),
            (_, 0, _) => "Not in this list. In the game:".into(),
            (_, 1, _) => "The first is used here".into(),
            (_, n, _) => format!("The first {n} are used here"),
        }
    }

    fn lacks(desk: &Desk) -> &'static str {
        match desk.browser.from {
            GAME if desk.game.is_none() => "Zortch was not found on this computer.",
            GAME => "The textures are being read.",
            OWN => {
                "Add your own with Tools, Add your own pictures. PNG files can also be dropped on the window."
            }
            FAVOURITES => "A right click on a texture makes it a favourite.",
            _ => "No texture is used yet.",
        }
    }

    fn tells(ui: &mut Ui, desk: &Desk, name: &str, i: usize, box_: Area) {
        let size = desk.skins.size(name);
        let size = size.map_or(String::new(), |[w, h]| format!("{w} x {h}"));
        let words = about::words(name);
        let mut says = name.to_owned();
        if !words.is_empty() {
            says += ": ";
            says += &words[..words.len().min(4)].join(", ");
        }
        let key = format!("browser.tiles.{i}");
        ui.hint(&key, box_, &says, &size, Side::Below);
    }

    fn asks(&mut self, ui: &mut Ui, desk: &Desk, name: String) {
        let on = desk.browser.favourites.contains(&name);
        let words = if on {
            "Not a favourite any more"
        } else {
            "Add to the favourites"
        };
        let rows = vec![
            Row::new(words, 0),
            Row::new("Choose the things with it", 1),
            Row::bar(),
            Row::new("Replace it everywhere...", 2),
        ];
        self.menu = name;
        let spot = area(ui.mouse[0], ui.mouse[1], 0.0, 0.0);
        ui.open_popup("browser.menu", spot, rows, 0);
    }

    fn plain(&mut self, ui: &mut Ui, area_: Area, desk: &mut Desk) {
        let look = ui.look();
        let above = look.theme == Theme::Above;
        let what = Sift {
            name: "browser",
            names: &WHERE,
            words: &[],
            on: desk.browser.from.min(WHERE.len() - 1),
        };
        let (mut room, pick) = sifts(ui, area_, &what, &mut desk.browser.find);
        if let Some(pick) = pick {
            desk.browser.from = pick;
        }
        let hand = desk.column.texture.clone();
        if !above && !hand.is_empty() {
            let line = room.top(24.0);
            let size = desk.skins.size(&hand);
            let size = size.map_or(String::new(), |[w, h]| format!("{w} x {h}"));
            let end = [line.x + line.w, line.y - 2.0];
            let from = ui.put_end(Style::Text, end, &size, look.dim);
            let words = ui.fit_in(Style::Bold, &hand, from - 8.0 - line.x);
            ui.put(Style::Bold, [line.x, line.y - 2.0], &words, look.ink);
        }
        let (names, used) = self.names(desk);
        let words = match used {
            Some(used) => Browser::found(desk, names.len(), used),
            None if names.is_empty() => Browser::lacks(desk).into(),
            None => String::new(),
        };
        if !words.is_empty() {
            for line in ui.wrap(&words, room.w) {
                let line_ = room.top(20.0);
                ui.put(Style::Text, [line_.x, line_.y], &line, look.dim);
            }
            room.top(4.0);
        }
        let (room, size, gap) = if above {
            let (room, size) = tiles_in(room);
            (room, size, 10.0)
        } else {
            let across = if area_.w >= 200.0 { 3.0 } else { 2.0 };
            let room = area(room.x - 3.0, room.y - 3.0, room.w + 16.0, room.h + 3.0);
            let step = ((room.w - BAR) / across).floor();
            (room, [step; 2], 7.0)
        };
        let step = size[0];
        let chosen = names.iter().position(|n| *n == hand);
        if self.shown != hand {
            let across = ((room.w - BAR) / step) as usize;
            let row = chosen.map(|i| i / across);
            ui.follow("browser.tiles", row, size[1], room.h);
            self.shown.clone_from(&hand);
        }
        let (mut menu, mut over) = (None, None);
        let tiles = "browser.tiles";
        let pick = ui.tiles(tiles, room, size, names.len(), chosen, |ui, i, box_, on| {
            let name = &names[i];
            let touch = ui.touch(&format!("browser.tiles.{i}"), box_);
            if touch.over {
                over = Some((i, box_));
            }
            if touch.drop == Some(Button::Right) && touch.over {
                menu = Some(name.clone());
            }
            let wide = step - gap;
            let [x, y] = if above { [LEAN, 0.0] } else { [2.0, 3.0] };
            let square = area(box_.x + x, box_.y + y, wide, wide);
            picture(ui, desk, name, square);
            if above {
                tile_name(ui, square, name, on);
            } else if on {
                ui.paint.ring(square.shrink(-3.0), 2.0, look.ink);
            }
        });
        if let Some((i, box_)) = over {
            Browser::tells(ui, desk, &names[i], i, box_);
        }
        if let Some(pick) = pick {
            self.takes(ui, desk, &names[pick.row], pick.twice);
        }
        if let Some(name) = menu {
            self.asks(ui, desk, name);
        }
    }

    fn takes(&mut self, ui: &mut Ui, desk: &mut Desk, name: &str, twice: bool) {
        desk.column.texture = name.into();
        if let Some((what, tool)) = desk.browser.waits.take() {
            desk.browser.found = Some((what, name.into()));
            desk.tool = tool;
        } else if desk.preview.is_some() {
            desk.say("The green sides get the texture. Apply paints them, Esc drops it.");
        } else if twice {
            crate::tools::texture::put_on_chosen(desk);
        } else {
            desk.say(&format!("Right click in the 3D view puts {name} on"));
        }
        ui.again();
    }

    fn favourite(desk: &mut Desk, name: &str) {
        let all = &mut desk.browser.favourites;
        if all.iter().any(|n| n == name) {
            all.retain(|n| n != name);
            desk.say(&format!("{name} is no favourite any more"));
        } else {
            all.push(name.into());
            desk.say(&format!("{name} is a favourite"));
        }
    }

    fn menus(&mut self, ui: &mut Ui, desk: &mut Desk) {
        let Some(tag) = ui.picked("browser.menu") else {
            return;
        };
        let name = self.menu.clone();
        match tag {
            0 => Browser::favourite(desk, &name),
            1 => crate::tools::texture::choose_with(desk, &name),
            _ => {
                desk.browser.replaces = Some(name);
                desk.order(Do::Replace);
            }
        }
        ui.again();
    }

    fn swaps(&mut self, ui: &mut Ui, desk: &mut Desk) {
        let Some(mut swap) = self.swap.take() else {
            return;
        };
        if !std::mem::replace(&mut swap.asks, true) {
            ui.open_dialog("replace");
            ui.focus("replace.to");
        }
        let used = self.used(desk, swap.all);
        let known = |desk: &Desk, name: &str| {
            let mut all = desk.skins.own.iter().chain(&desk.skins.stock);
            matches!(name, "fullblack" | "fullwhite") || all.any(|n| n == name)
        };
        let counts = [false, true].map(|all| {
            let mut files: Vec<String> = desk.doc.map().map(str::to_owned).into_iter().collect();
            if all {
                files = desk.doc.maps().map(|m| m.1.to_owned()).collect();
            }
            let mut sum = 0;
            for file in &files {
                sum += self.count(desk, file).get(&swap.from).copied().unwrap_or(0);
            }
            (sum, files)
        });
        let (mut done, mut ended) = (false, false);
        let stays = ui.dialog(
            "replace",
            "Replace a texture everywhere",
            [372.0, 410.0],
            |ui, mut room| {
                let ink = ui.look().ink;
                let top = room.top(268.0);
                let names = [("from", &mut swap.from, 0.0), ("to", &mut swap.to, 200.0)];
                for (i, (key, name, x)) in names.into_iter().enumerate() {
                    let x = top.x + x;
                    ui.say([x, top.y], ["Replace", "with"][i], ink);
                    let find = name.to_lowercase();
                    let exact = known(desk, name) || used.contains_key(name);
                    let filter = |n: &&String| exact || about::fits(n, &find);
                    let choices = if i == 0 {
                        sorted(used.keys().filter(filter).cloned().collect())
                    } else {
                        let all = desk.skins.own.iter().chain(&desk.skins.stock);
                        let mut matches: Vec<_> = all.filter(filter).cloned().collect();
                        matches.extend(
                            ["fullblack", "fullwhite"]
                                .into_iter()
                                .map(str::to_owned)
                                .filter(|n| exact || about::fits(n, &find)),
                        );
                        sorted(matches)
                    };
                    if exact {
                        picture(ui, desk, name, area(x, top.y + 20.0, 100.0, 100.0));
                    } else if !choices.is_empty() {
                        ui.say([x, top.y + 60.0], "Choose a picture below", ui.look().dim);
                    } else {
                        ui.say([x, top.y + 60.0], "No matches", ui.look().dim);
                    }
                    let style = Field {
                        live: true,
                        hint: "Name or description",
                        ..Field::default()
                    };
                    let box_ = area(x, top.y + 126.0, 150.0, 20.0);
                    if let Some(new) = ui.field(&format!("replace.{key}"), box_, name, &style) {
                        *name = new.trim().to_owned();
                        ui.again();
                    }
                    let list = crate::ui::List {
                        high: 36.0,
                        count: choices.len(),
                        chosen: choices.iter().position(|n| n == name),
                        lined: false,
                    };
                    let place = area(x, top.y + 151.0, 150.0, 108.0);
                    let pick = ui.list(
                        &format!("replace.{key}.list"),
                        place,
                        &list,
                        |ui, j, mut line, _| {
                            let skin = &choices[j];
                            picture(ui, desk, skin, line.left(36.0).shrink(2.0));
                            ui.say_in(
                                area(line.x + 3.0, line.y + 10.0, line.w - 4.0, 16.0),
                                skin,
                                ink,
                            );
                        },
                    );
                    if let Some(pick) = pick {
                        name.clone_from(&choices[pick.row]);
                        ui.again();
                    }
                }
                room.top(8.0);
                for (i, words) in ["In this map", "In all maps"].iter().enumerate() {
                    let line = room.top(20.0);
                    let words = format!("{words} ({})", counts[i].0);
                    let name = ["replace.map", "replace.all"][i];
                    if ui.radio(name, [line.x, line.y + 2.0], &words, swap.all == (i == 1)) {
                        swap.all = i == 1;
                    }
                }
                let mut foot = room.bottom(24.0);
                ended = ui.button("replace.cancel", foot.right(80.0), "Cancel", true);
                foot.right(8.0);
                let can = counts[usize::from(swap.all)].0 > 0
                    && swap.from != swap.to
                    && known(desk, &swap.to);
                done = ui.button("replace.go", foot.right(80.0), "Replace", can);
            },
        );
        if done {
            let files = counts[usize::from(swap.all)].1.clone();
            let words = format!("Replace {} with {}", swap.from, swap.to);
            let made = desk.doc.change_in(&words, &files, |plan| {
                faces::replace(plan, &swap.from, &swap.to)
            });
            match made {
                Ok(1) => desk.say(&format!("{words} once")),
                Ok(count) => desk.say(&format!("{words}: {count} times")),
                Err(why) => desk.fails(&why),
            }
        }
        if done || ended {
            ui.close("replace");
            ui.again();
        } else if stays {
            self.swap = Some(swap);
        }
    }

    fn adds(desk: &mut Desk, files: &[PathBuf]) {
        let Some(folder) = desk.doc.folder().map(|f| f.join("mapskin")) else {
            return;
        };
        let (mut added, mut faults) = (vec![], vec![]);
        for file in files {
            match add(&folder, file) {
                Ok(name) => added.push(name),
                Err(why) => faults.push(why),
            }
        }
        if let Some(last) = added.last() {
            desk.column.texture.clone_from(last);
            desk.browser.from = OWN;
            desk.browser.find.clear();
            desk.skins.look_again();
            if desk.facts.map && desk.page == Page::Map {
                desk.order(Do::Texture);
            }
        }
        desk.say(&match (faults.first(), added.as_slice()) {
            (Some(why), _) => why.clone(),
            (None, [one]) => format!("{one} is in the folder mapskin of the mod and in your hand"),
            (None, all) => format!(
                "{} pictures are in the folder mapskin of the mod",
                all.len()
            ),
        });
    }
}

impl Part for Browser {
    fn tick(&mut self, ui: &mut Ui, desk: &mut Desk, files: &mut Files) {
        if desk.sample {
            return;
        }
        if desk.doc.is_open() {
            let picture =
                |p: &PathBuf| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("png"));
            let (own, rest) = std::mem::take(&mut desk.dropped)
                .into_iter()
                .partition::<Vec<_>, _>(picture);
            desk.dropped = rest;
            let chosen = files.take_all("pictures").unwrap_or_default();
            let all: Vec<PathBuf> = own.into_iter().chain(chosen).collect();
            if !all.is_empty() {
                Browser::adds(desk, &all);
                ui.again();
            }
        }
        if waits(desk) && desk.tool != Tool::Texture && !desk.orders.contains(&Do::Texture) {
            desk.browser.waits = None;
        }
        if waits(desk) && (ui.key(keys::ESC).is_some() || !desk.facts.map) {
            ends(desk);
            desk.say("");
        }
        self.menus(ui, desk);
    }

    fn over(&mut self, ui: &mut Ui, desk: &mut Desk) {
        self.swaps(ui, desk);
    }

    fn show(&mut self, ui: &mut Ui, area_: Area, _: usize, desk: &mut Desk) {
        if desk.sample {
            sample::shelf(ui, area_, desk);
            return;
        }
        let look = ui.look();
        if !look.is_classic() {
            self.plain(ui, area_, desk);
            return;
        }
        let mut room = area_;
        let top = room.top(32.0);
        let box_ = area(top.x + 8.0, top.y + 7.0, 102.0, 18.0);
        let from = desk.browser.from.min(WHERE.len() - 1);
        if let Some(new) = ui.drop_list("browser.from", box_, &WHERE, Some(from), &Field::default())
        {
            desk.browser.from = new;
        }
        let style = Field {
            hint: "find",
            icon: "look",
            live: true,
            ..Field::default()
        };
        let box_ = area(top.x + 114.0, top.y + 7.0, top.w - 121.0, 18.0);
        let find = desk.browser.find.clone();
        if let Some(new) = ui.field("browser.find", box_, &find, &style) {
            desk.browser.find = new;
        }
        let words = "A name, or what it shows: rust, lamp, grate";
        if desk.browser.find.is_empty() {
            ui.hint("browser.find", box_, words, "", Side::Above);
        }
        let foot = room.bottom(24.0);
        let (names, used) = self.names(desk);
        if let Some(used) = used {
            let words = Browser::found(desk, names.len(), used);
            ui.say([room.x + 8.0, room.y], &words, look.dim);
            room.top(18.0);
        } else if names.is_empty() {
            let lines = ui.wrap(Browser::lacks(desk), room.w - 16.0);
            for (i, line) in lines.iter().enumerate() {
                ui.say(
                    [room.x + 8.0, room.y + 4.0 + 16.0 * i as f32],
                    line,
                    look.dim,
                );
            }
        }
        let hand = desk.column.texture.clone();
        let chosen = names.iter().position(|n| *n == hand);
        let (mut menu, mut over) = (None, None);
        room.left(5.0);
        let pick = ui.tiles(
            "browser.tiles",
            room,
            TILE,
            names.len(),
            chosen,
            |ui, i, box_, on| {
                let name = &names[i];
                let touch = ui.touch(&format!("browser.tiles.{i}"), box_);
                if touch.over {
                    over = Some((i, box_));
                }
                if touch.drop == Some(Button::Right) && touch.over {
                    menu = Some(name.clone());
                }
                let square = area(box_.x, box_.y, 62.0, 62.0);
                picture(ui, desk, name, square);
                if on {
                    ui.paint.ring(square.shrink(-1.0), 2.0, look.on_line);
                }
                let tint = if on { look.ink } else { look.dim };
                let line = area(box_.x, box_.y + 61.0, 62.0, 16.0);
                ui.say_in(line, name, tint);
            },
        );
        if let Some((i, box_)) = over {
            Browser::tells(ui, desk, &names[i], i, box_);
        }
        if let Some(pick) = pick {
            self.takes(ui, desk, &names[pick.row], pick.twice);
        }
        if let Some(name) = menu {
            self.asks(ui, desk, name);
        }
        ui.paint.across(foot.x, foot.y, foot.w, look.line);
        if !hand.is_empty() {
            let on = desk.browser.favourites.contains(&hand);
            let star = area(foot.x + 4.0, foot.y + 1.0, 24.0, 22.0);
            let icon = if on { "star.on" } else { "star" };
            if ui.icon_button("browser.star", star, icon, false, true) {
                Browser::favourite(desk, &hand);
            }
            ui.hint("browser.star", star, "Favourite", "", Side::Below);
            let size = desk.skins.size(&hand);
            let size = size.map_or(String::new(), |[w, h]| format!("{w} x {h}"));
            let wide = ui.whole(&size);
            let line = area(foot.x + 32.0, foot.y + 5.0, foot.w - wide - 48.0, 16.0);
            ui.say_in(line, &hand, look.ink);
            ui.say(
                [foot.x + foot.w - wide - 8.0, foot.y + 5.0],
                &size,
                look.dim,
            );
        }
    }

    fn order(&mut self, id: Do, ui: &mut Ui, desk: &mut Desk, files: &mut Files) -> bool {
        match id {
            Do::AddPictures => files.ask(Ask {
                name: "pictures",
                title: "Add your own pictures",
                want: Want::Many,
                kinds: &[("PNG pictures", "png")],
                ending: "",
                folder: std::env::var_os("HOME").map(Into::into).unwrap_or_default(),
                file: String::new(),
            }),
            Do::Replace => {
                let hand = desk.column.texture.clone();
                let from = desk.browser.replaces.take();
                let from = from.unwrap_or_else(|| hand.clone());
                self.swap = Some(Swap {
                    to: if from == hand { String::new() } else { hand },
                    from,
                    all: false,
                    asks: false,
                });
                ui.again();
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

    #[test]
    fn names_with_numbers_stand_in_the_order_people_expect() {
        let all = ["tile10", "door", "tile2b", "tile2", "tile2"].map(str::to_owned);
        assert_eq!(sorted(all.to_vec()), ["door", "tile2", "tile2b", "tile10"]);
    }

    #[test]
    fn a_picture_gets_a_name_the_game_takes_and_replaces_none() {
        let home = std::env::temp_dir().join(format!("quarry-pictures-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let image = |tint: u8| nxmap::Image {
            width: 2,
            height: 2,
            pixels: vec![[tint; 4]; 4],
        };
        let to = home.join("mapskin");
        let put = |name: &str, tint: u8| {
            let file = home.join(name);
            std::fs::write(&file, image(tint).encode()).unwrap();
            add(&to, &file)
        };
        assert_eq!(put("Größe Wand.png", 1).unwrap(), "groesse_wand");
        assert_eq!(put("Größe Wand.png", 1).unwrap(), "groesse_wand");
        assert_eq!(put("Größe Wand.png", 2).unwrap(), "groesse_wand_2");
        assert_eq!(put("lmap.png", 2).unwrap(), "own_lmap");
        assert_eq!(
            put(&format!("{}.png", "a".repeat(60)), 2).unwrap().len(),
            31
        );
        std::fs::write(home.join("no.png"), b"text").unwrap();
        assert!(add(&to, &home.join("no.png")).is_err());
        assert_eq!(std::fs::read_dir(&to).unwrap().count(), 4);
        std::fs::remove_dir_all(home).unwrap();
    }
}
