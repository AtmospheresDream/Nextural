use super::{Part, campaign, flat, papers, work};
use crate::commands::Do;
use crate::desk::{Desk, Page};
use crate::keys;
use crate::live::Body;
use crate::paint::{Area, area};
use crate::plan::{Class, Place, kinds, rows};
use crate::tools::sides;
use crate::ui::{Leaves, Pick, Row, Side, Ui, slug};
use crate::view;
use crate::window::Button;

const HIGH: f32 = 18.0;
const STEP: f32 = 16.0;
const BAR: f32 = 25.0;
const LEFT: f32 = 5.0;

#[derive(Clone, PartialEq, Debug)]
enum What {
    Mod,
    Fold,
    Map(String, String),
    Body(Place),
    Side(Place, String),
    File(String),
    Numbers,
}

struct Leaf {
    name: String,
    words: String,
    icon: &'static str,
    deep: usize,
    open: Option<bool>,
    what: What,
    bold: bool,
    dim: bool,
}

struct Thing {
    place: Place,
    words: String,
    icon: &'static str,
    room: Option<usize>,
}

#[derive(Default)]
pub struct Explorer {
    made: Option<(u64, u64, String)>,
    rooms: Vec<(Place, String)>,
    things: Vec<Thing>,
    chosen: (u64, Option<Place>),
    goes: Option<Place>,
    grown: Option<String>,
    asked: Option<(String, String)>,
}

const MAPS: &str = "explorer.of-maps";
const MAP: &str = "explorer.of-map";

fn icon(body: &Body) -> &'static str {
    match (body.place.list, body.class) {
        ("start", _) => "t.start",
        ("exit", _) => "t.exit",
        ("movers", Class::Door) => "t.door",
        ("movers", _) => "t.lift",
        (_, Class::Room) => "t.room",
        (_, Class::Block) => "t.block",
        (_, Class::Door) if body.place.list == "actors" => "t.switch",
        (_, Class::Door) => "t.door",
        (_, Class::Enemy) => "t.enemy",
        (_, Class::Item) => "t.item",
        (_, Class::Trigger) => "t.trig",
        (_, Class::Light) => "bulb",
    }
}

fn rank(class: Class) -> u8 {
    match class {
        Class::Room => 0,
        Class::Door => 1,
        Class::Enemy => 2,
        Class::Item => 3,
        Class::Trigger => 4,
        Class::Block => 5,
        Class::Light => 6,
    }
}

fn first(desk: &Desk) -> Option<Place> {
    let first = desk.doc.chosen().first().copied();
    first.or_else(|| desk.doc.chosen_sides().first().map(|s| s.0))
}

fn first_large(words: &str) -> String {
    let mut words = words.to_owned();
    if let Some(first) = words.get(..1).map(str::to_uppercase) {
        words.replace_range(..1, &first);
    }
    words
}

pub fn is_open(desk: &Desk, name: &str, usual: bool) -> bool {
    let open = &desk.windows.open;
    if usual {
        !open.contains(&format!("-{name}"))
    } else {
        open.contains(name)
    }
}

fn turns(desk: &mut Desk, name: &str, usual: bool) {
    let key = if usual {
        format!("-{name}")
    } else {
        name.to_owned()
    };
    if !desk.windows.open.remove(&key) {
        desk.windows.open.insert(key);
    }
}

pub fn opens(desk: &mut Desk, name: &str) {
    desk.windows.open.remove(&format!("-{name}"));
    desk.windows.open.insert(name.to_owned());
}

fn usual(name: &str) -> bool {
    matches!(
        name,
        "explorer.maps" | "explorer.rooms" | "explorer.scripts"
    ) || name.starts_with("explorer.map.")
}

impl Explorer {
    fn reads(&mut self, desk: &Desk) {
        let shape = &desk.live.shape;
        let map = desk.doc.map().unwrap_or_default().to_owned();
        let made = Some((desk.doc.version(), shape.stamp(), map));
        if self.made == made {
            return;
        }
        self.made = made;
        let rooms: Vec<_> = shape
            .bodies
            .iter()
            .filter(|b| b.class == Class::Room)
            .collect();
        self.rooms = rooms
            .iter()
            .filter_map(|b| desk.now(b.place))
            .map(|p| (p, desk.title(&p)))
            .collect();
        self.rooms
            .sort_by_cached_key(|(p, words)| (p.list != "rooms", words.to_lowercase()));
        let mut all: Vec<(u8, Thing)> = vec![];
        for body in shape.bodies.iter().filter(|b| b.class != Class::Room) {
            let Some(place) = desk.now(body.place).filter(|p| p.part.is_none()) else {
                continue;
            };
            let row = rows::row(desk.doc.plan(), &place);
            let kind = row.map_or("", |r| rows::word(r, "kind"));
            let room = view::room_among(rooms.iter().copied(), body.middle())
                .and_then(|r| desk.now(r.place));
            let room = room.or_else(|| {
                let from = rows::row(desk.doc.plan(), &place).map(|r| rows::word(r, "from"));
                let from = from.filter(|f| !f.is_empty())?;
                let named = |p: &Place| {
                    let row = rows::row(desk.doc.plan(), p);
                    row.is_some_and(|r| rows::word(r, "name") == from)
                };
                self.rooms.iter().map(|r| r.0).find(named)
            });
            let room = room.and_then(|r| self.rooms.iter().position(|one| one.0 == r));
            let thing = Thing {
                place,
                words: desk.title(&place),
                icon: match kinds::of(place.list, kind) {
                    Some(kind) => super::toolbox::icon_of(kind),
                    None => icon(body),
                },
                room,
            };
            all.push((rank(body.class), thing));
        }
        all.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.words.cmp(&b.1.words)));
        self.things = all.into_iter().map(|t| t.1).collect();
        self.things.dedup_by_key(|t| t.place);
    }

    fn follows(&mut self, desk: &mut Desk) {
        let first = first(desk);
        let picks = desk.doc.picks();
        if self.chosen == (picks, first) {
            return;
        }
        let Some(place) = first else {
            self.chosen = (picks, first);
            return;
        };
        let known = place.list == "rooms" || self.things.iter().any(|t| t.place == place);
        if !known && !desk.live.is_fresh(&desk.doc) {
            return;
        }
        self.chosen = (picks, first);
        self.goes = first;
        let room = if place.list == "rooms" {
            desk.doc
                .chosen_sides()
                .first()
                .and_then(|_| self.rooms.iter().position(|r| r.0 == place))
        } else {
            let thing = self.things.iter().find(|t| t.place == place);
            if thing.is_some_and(|t| t.room.is_none()) {
                opens(desk, "explorer.loose");
            }
            thing.and_then(|t| t.room)
        };
        if let Some((_, words)) = room.and_then(|i| self.rooms.get(i)) {
            opens(desk, &format!("explorer.room.{}", slug(words)));
        }
    }

    fn leaves(&mut self, desk: &Desk) -> Vec<Leaf> {
        let mut out: Vec<Leaf> = vec![];
        let mut add = |name: String, words: &str, icon, deep, open: bool, what| {
            let leaf = Leaf {
                open: open.then(|| is_open(desk, &name, usual(&name))),
                name,
                words: words.into(),
                icon,
                deep,
                what,
                bold: false,
                dim: false,
            };
            let shows = leaf.open == Some(true);
            out.push(leaf);
            shows
        };
        let title = &desk.facts.campaign_title;
        add("explorer.mod".into(), title, "quarry", 0, false, What::Mod);
        let maps: Vec<(String, String, String)> = desk
            .doc
            .maps()
            .map(|(row, file)| (row.id.clone(), row.title.clone(), file.to_owned()))
            .collect();
        let here = desk.doc.map_row().map(|m| m.id.clone());
        let words = format!("Maps ({})", maps.len());
        let alone = maps.is_empty() && desk.facts.map;
        let mut bolds = vec![];
        if add(
            "explorer.maps".into(),
            &words,
            "t.folder",
            1,
            true,
            What::Fold,
        ) {
            let own = (String::new(), desk.facts.map_title.clone(), String::new());
            let own = alone.then_some(own);
            for (id, title, file) in maps.into_iter().chain(own) {
                let on = desk.facts.map && (here.as_ref() == Some(&id) || id.is_empty());
                let name = format!("explorer.map.{}", slug(&title));
                bolds.push((name.clone(), on));
                let title = if on { &desk.facts.map_title } else { &title };
                if !add(name, title, "t.map", 2, on, What::Map(id, file)) {
                    continue;
                }
                let words = format!("Rooms ({})", self.rooms.len());
                let rooms = std::mem::take(&mut self.rooms);
                if add(
                    "explorer.rooms".into(),
                    &words,
                    "t.folder",
                    3,
                    true,
                    What::Fold,
                ) {
                    for (i, (place, words)) in rooms.iter().enumerate() {
                        let name = format!("explorer.room.{}", slug(words));
                        let what = What::Body(*place);
                        if !add(name.clone(), words, "t.room", 4, true, what) {
                            continue;
                        }
                        for side in sides::all(desk, *place).iter() {
                            let icon = match side.name.as_str() {
                                "floor" => "t.floor",
                                "ceiling" => "t.ceiling",
                                _ => "wall",
                            };
                            let what = What::Side(*place, side.name.clone());
                            let name = format!("{name}.{}", side.name);
                            add(name, &first_large(&side.words), icon, 5, false, what);
                        }
                        for thing in self.things.iter().filter(|t| t.room == Some(i)) {
                            let name = format!("explorer.thing.{}", slug(&thing.words));
                            let what = What::Body(thing.place);
                            add(name, &thing.words, thing.icon, 5, false, what);
                        }
                    }
                }
                self.rooms = rooms;
                let loose: Vec<&Thing> = self.things.iter().filter(|t| t.room.is_none()).collect();
                if !loose.is_empty() {
                    let words = format!("In no room ({})", loose.len());
                    let name = "explorer.loose".to_owned();
                    if add(name, &words, "t.folder", 3, true, What::Fold) {
                        for thing in loose {
                            let name = format!("explorer.thing.{}", slug(&thing.words));
                            let what = What::Body(thing.place);
                            add(name, &thing.words, thing.icon, 4, false, what);
                        }
                    }
                }
            }
        }
        let files: Vec<String> = desk
            .doc
            .files()
            .filter(|f| f.ends_with(".luau"))
            .map(str::to_owned)
            .collect();
        let words = format!("Scripts ({})", files.len());
        let some = !files.is_empty();
        if add(
            "explorer.scripts".into(),
            &words,
            "t.folder",
            1,
            some,
            What::Fold,
        ) {
            for file in files {
                let short = file.trim_start_matches("scripts/");
                let name = format!("explorer.script.{}", slug(short.trim_end_matches(".luau")));
                add(name, short, "scr", 2, false, What::File(file.clone()));
            }
        }
        add(
            "explorer.numbers".into(),
            "Numbers",
            "num",
            1,
            false,
            What::Numbers,
        );
        for leaf in &mut out {
            leaf.bold = bolds.iter().any(|b| b.1 && b.0 == leaf.name);
            leaf.dim = matches!(leaf.what, What::Body(p) if desk.doc.is_hidden(&p));
        }
        out
    }

    fn asks(&mut self, ui: &mut Ui, leaf: &Leaf, desk: &mut Desk) {
        let row = |words, icon, tag| Row {
            icon,
            ..Row::new(words, tag)
        };
        let live = |on: bool, row: Row| Row { off: !on, ..row };
        let spot = area(ui.mouse[0], ui.mouse[1], 0.0, 0.0);
        match &leaf.what {
            What::Fold if leaf.name == "explorer.maps" => {
                let rows = vec![
                    row("New map...", "t.new-map", 0),
                    row("Add a map from a file...", "add", 1),
                    Row::bar(),
                    row("All maps of this mod", "camp", 2),
                ];
                ui.open_popup(MAPS, spot, rows, 0);
            }
            What::Map(id, file) if !id.is_empty() => {
                let [up, down] = campaign::Shared::can(desk, id);
                let rows = vec![
                    row("Open", "t.map", 0),
                    Row::bar(),
                    live(up, row("Earlier in the mod", "up", 1)),
                    live(down, row("Later in the mod", "dn", 2)),
                    row("Remove this map", "bin", 3),
                    Row::bar(),
                    row("All maps of this mod", "camp", 4),
                ];
                self.asked = Some((id.clone(), file.clone()));
                ui.open_popup(MAP, spot, rows, 0);
            }
            What::Body(place) => {
                if !desk.doc.is_chosen(place) {
                    crate::tools::select::choose(desk, *place, false);
                }
                flat::popup(ui, desk);
            }
            What::Side(place, side) => {
                if !is_on(leaf, desk) {
                    sides::choose(desk, *place, side, false);
                }
                flat::popup(ui, desk);
            }
            _ => {}
        }
    }

    fn answers(&mut self, ui: &mut Ui, desk: &mut Desk) {
        let whole = |desk: &mut Desk| {
            desk.windows.start = false;
            desk.page = Page::Campaign;
        };
        match ui.picked(MAPS) {
            Some(0) => desk.order(Do::NewMap),
            Some(1) => desk.campaign.asks = Some(("add", String::new())),
            Some(_) => whole(desk),
            None => {}
        }
        let Some((tag, (id, file))) = ui.picked(MAP).zip(self.asked.clone()) else {
            return;
        };
        match tag {
            0 => opens_map(&id, &file, desk),
            1..=3 => desk.campaign.asks = Some((["up", "down", "remove"][tag - 1], id)),
            _ => whole(desk),
        }
        ui.again();
    }

    fn picks(&self, ui: &mut Ui, leaf: &Leaf, pick: &Pick, desk: &mut Desk) {
        let more = keys::ctrl(ui.mods);
        match &leaf.what {
            What::Mod if pick.twice => desk.page = Page::Campaign,
            What::Map(id, file) if pick.twice => opens_map(id, file, desk),
            What::Body(place) => {
                crate::tools::select::choose(desk, *place, more);
                if pick.twice {
                    desk.page = Page::Map;
                    view::go(desk, &[*place]);
                }
            }
            What::Side(place, side) => {
                sides::choose(desk, *place, side, more);
                if pick.twice {
                    desk.page = Page::Map;
                    sides::go(desk);
                }
            }
            What::File(file) if pick.twice => papers::open(desk, file),
            What::Numbers if pick.twice => {
                desk.page = Page::Campaign;
                desk.campaign.numbers = true;
            }
            _ => return,
        }
        ui.again();
    }

    fn bar(ui: &mut Ui, row: Area, desk: &mut Desk) {
        let Some(skin) = ui.skin() else {
            return;
        };
        ui.slab(row, &skin.shelf);
        let mut x = row.x + 3.0;
        let mine = [
            Do::NewMap,
            Do::Find,
            Do::Go,
            Do::Hide,
            Do::ShowAll,
            Do::Campaign,
        ];
        for id in mine {
            if matches!(id, Do::Find | Do::Hide | Do::Campaign) {
                ui.cut_line(x + 3.0, row.y + 4.0, 16.0);
                x += 8.0;
            }
            let command = crate::commands::of(id);
            let name = format!("explorer.bar.{}", command.word.replace('.', "-"));
            let box_ = area(x, row.y + 1.0, 23.0, 22.0);
            let icon = crate::commands::picture(id);
            if ui.icon_button(&name, box_, icon, false, command.can(desk)) {
                desk.order(id);
            }
            desk.hint(ui, &name, box_, id, Side::Below);
            x += 23.0;
        }
    }
}

fn opens_map(id: &str, file: &str, desk: &mut Desk) {
    desk.windows.start = false;
    desk.page = Page::Map;
    let on = desk.doc.map_row().is_some_and(|m| m.id == id) || id.is_empty();
    if !on && work::open_map(file, desk) {
        desk.doc.select_row(Some(id.to_owned()));
    }
}

fn is_on(leaf: &Leaf, desk: &Desk) -> bool {
    match &leaf.what {
        What::Body(place) => desk.doc.is_chosen(place),
        What::Side(place, side) => {
            let mut all = desk.doc.chosen_sides().iter();
            all.any(|(p, s)| p == place && s == side)
        }
        _ => false,
    }
}

impl Part for Explorer {
    fn show(&mut self, ui: &mut Ui, area_: Area, _: usize, desk: &mut Desk) {
        let look = ui.look();
        let mut rest = area_;
        Explorer::bar(ui, rest.top(BAR), desk);
        ui.paint.across(rest.x, rest.y - 1.0, rest.w, look.line);
        ui.paint.fill(rest, look.field);
        ui.name("explorer.tree", rest);
        if !desk.facts.opened {
            let words = "No mod is open. The maps, rooms and scripts of a mod are listed here.";
            for (i, words) in ui.wrap(words, rest.w - 16.0).iter().enumerate() {
                let y = rest.y + 5.0 + i as f32 * 16.0;
                ui.say([rest.x + 8.0, y], words, look.dim);
            }
            return;
        }
        self.reads(desk);
        self.follows(desk);
        if let Some(name) = desk.windows.wants.take_if(|n| n.starts_with("explorer.")) {
            let mut up = name.as_str();
            while let Some((above, _)) = up.rsplit_once('.') {
                if above.matches('.').count() > 1 {
                    opens(desk, above);
                }
                up = above;
            }
            let at = self.leaves(desk).iter().position(|l| l.name == name);
            if let Some(at) = at {
                ui.reveal("explorer.tree", at as f32 * HIGH, HIGH, rest.h);
            }
        }
        let leaves = self.leaves(desk);
        if let Some(at) = self
            .grown
            .take()
            .and_then(|name| leaves.iter().position(|l| l.name == name))
        {
            let deep = leaves[at].deep;
            let kids = leaves[at + 1..]
                .iter()
                .take_while(|l| l.deep > deep)
                .count();
            let high = (kids + 1) as f32 * HIGH;
            ui.reveal("explorer.tree", at as f32 * HIGH, high, rest.h);
        }
        let mut chosen = leaves.iter().position(|l| is_on(l, desk));
        if let Some(place) = self.goes.take() {
            let own = |l: &Leaf| matches!(l.what, What::Body(p) if p == place) || is_on(l, desk);
            let at = leaves.iter().rposition(|l| own(l) && is_on(l, desk));
            if let Some(at) = at.or_else(|| leaves.iter().position(own)) {
                ui.reveal("explorer.tree", at as f32 * HIGH, HIGH, rest.h);
                ui.again();
            }
        }
        if chosen.is_none() {
            chosen = leaves.iter().position(|l| l.name == ui.row);
        }
        let mut rails = vec![0u32; leaves.len()];
        let mut below = 0u32;
        for (i, leaf) in leaves.iter().enumerate().rev() {
            below &= (2u32 << leaf.deep) - 1;
            rails[i] = below;
            below |= 1 << leaf.deep;
        }
        let list = Leaves {
            high: HIGH,
            count: leaves.len(),
            chosen,
        };
        let mut turned = None;
        let mut asks = None;
        let here = ui.has_focus("explorer.tree");
        let pick = ui.leaves("explorer.tree", rest, &list, |ui, i, row| {
            let leaf = &leaves[i];
            ui.name(&leaf.name, row);
            let x = row.x + LEFT + leaf.deep as f32 * STEP;
            ui.rails(row, LEFT, STEP, leaf.deep, rails[i]);
            if let Some(open) = leaf.open {
                let mark = area(x - 4.0, row.y, 16.0, row.h);
                ui.name(&format!("{}.open", leaf.name), mark);
                if let Some(skin) = look.skin {
                    ui.sign([x - 1.0, row.y + 4.0], open, skin.signs[1], look.edge);
                }
                if ui.over(mark) && ui.presses() == Some(Button::Left) {
                    turned = Some(i);
                }
            }
            if ui.over(row) && ui.presses() == Some(Button::Right) {
                asks = Some(i);
            }
            ui.paint.icon(leaf.icon, x + 12.0, row.y + 1.0, 255);
            let wide = if leaf.bold {
                ui.long_bold(&leaf.words)
            } else {
                ui.whole(&leaf.words)
            };
            let room = row.x + row.w - x - 34.0;
            let box_ = area(x + 31.0, row.y + 1.0, wide.min(room) + 4.0, HIGH - 2.0);
            let on = is_on(leaf, desk) || leaf.name == ui.row && desk.doc.chosen().is_empty();
            let mut ink = if leaf.dim { look.dim } else { look.ink };
            if let Some(skin) = look.skin.filter(|_| on) {
                ui.slab(box_, &skin.leaf[usize::from(!here)]);
                ink = skin.leaf[usize::from(!here)].ink;
            }
            let words = area(box_.x + 2.0, row.y + 1.0, box_.w - 3.0, 16.0);
            if leaf.bold {
                ui.bold_in(words, &leaf.words, ink);
            } else {
                ui.say_in(words, &leaf.words, ink);
            }
        });
        if let Some(i) = turned {
            let name = leaves[i].name.clone();
            turns(desk, &name, usual(&name));
            self.grown = Some(name);
            ui.again();
            return;
        }
        if let Some(pick) = pick {
            let leaf = &leaves[pick.row];
            ui.row.clone_from(&leaf.name);
            if pick.twice && matches!(leaf.what, What::Fold) {
                turns(desk, &leaf.name, usual(&leaf.name));
            }
            self.picks(ui, leaf, &pick, desk);
            self.chosen = (desk.doc.picks(), first(desk));
        }
        if let Some(i) = asks {
            ui.row.clone_from(&leaves[i].name);
            self.asks(ui, &leaves[i], desk);
        }
        self.answers(ui, desk);
        let turned = ui.folds("explorer.tree", chosen.and_then(|i| leaves[i].open));
        if let Some(i) = chosen.filter(|_| turned) {
            let name = leaves[i].name.clone();
            turns(desk, &name, usual(&name));
            ui.again();
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::doc::{Doc, starts};
    use std::collections::BTreeSet;

    fn shown() -> (Explorer, Desk) {
        let start = &starts::ALL[3];
        let mut desk = Desk {
            doc: Doc::shown(start.title, start.plan),
            ..Desk::default()
        };
        desk.facts.map = true;
        desk.live.send(&desk.doc, &BTreeSet::new(), None);
        for _ in 0..500 {
            desk.live.take(&desk.doc);
            if desk.live.is_fresh(&desk.doc) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let mut one = Explorer::default();
        one.reads(&desk);
        (one, desk)
    }

    #[test]
    fn a_room_opens_into_its_sides_and_what_stands_in_it() {
        let (mut one, mut desk) = shown();
        let closed = one.leaves(&desk).len();
        let room = one.leaves(&desk).into_iter().find(|l| l.icon == "t.room");
        let room = room.unwrap();
        assert_eq!(room.open, Some(false));
        opens(&mut desk, &room.name);
        let all = one.leaves(&desk);
        assert!(all.len() >= closed + 6);
        for side in ["north", "floor", "ceiling"] {
            let name = format!("{}.{side}", room.name);
            assert!(all.iter().any(|l| l.name == name), "{name}");
        }
    }

    #[test]
    fn what_is_chosen_in_a_view_opens_its_room() {
        let (mut one, mut desk) = shown();
        let thing = one.things.iter().find(|t| t.room.is_some()).unwrap();
        let (place, words) = (thing.place, thing.words.clone());
        desk.doc.choose(&[place]);
        one.follows(&mut desk);
        let name = format!("explorer.thing.{}", slug(&words));
        assert!(one.leaves(&desk).iter().any(|l| l.name == name));
    }

    #[test]
    fn a_side_reads_like_a_sentence() {
        let (mut one, mut desk) = shown();
        let (_, words) = one.rooms[0].clone();
        opens(&mut desk, &format!("explorer.room.{}", slug(&words)));
        let all = one.leaves(&desk);
        for words in ["North wall", "Floor", "Ceiling"] {
            assert!(all.iter().any(|l| l.words == words), "{words}");
        }
    }
}
