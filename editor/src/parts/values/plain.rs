use super::{Page, Values, lines_of};
use crate::commands::{self, Do};
use crate::desk::Desk;
use crate::look::{Theme, Tint, rgb, view};
use crate::paint::{Area, area};
use crate::parts::column::GROUPS;
use crate::parts::{map_sheet, things};
use crate::plan::fields::{self, Field};
use crate::plan::{Class, Place, class, rows, size};
use crate::tools::draft::noun;
use crate::ui::{Sheet, Style, Ui};
use serde_json::Value;

const EDGE: f32 = 16.0;
const SQUARE: f64 = 64.0;
const DEEDS: [(Do, &str, &str); 4] = [
    (Do::Go, "Go to it", "Go to"),
    (Do::Hide, "Hide it", "Hide"),
    (Do::OpenScript, "Open its script", "Script"),
    (Do::Delete, "Delete", "Delete"),
];

struct Heading<'a> {
    title: &'a str,
    sub: &'a str,
    sign: Option<Tint>,
    chosen: bool,
    link: Option<(&'a str, &'a str)>,
}

fn is_front(list: &str, class: Class, label: &str) -> bool {
    match label {
        "Kind" | "Difficulty" | "Starts" | "Walls" | "Floor" | "Ceiling" | "Opens" | "Moves"
        | "Pane" | "Colour" | "Reaches" | "Gives" | "How many" | "Sound" | "Music" | "Repeats"
        | "Needs" | "Shows" => true,
        "Texture" => list != "movers" || class == Class::Block,
        "Angle" => class == Class::Enemy || matches!(list, "start" | "exit"),
        "Brightness" => list == "lights",
        "Height" => matches!(list, "pillars" | "walls"),
        "Waits" | "Speed" => true,
        _ => false,
    }
}

fn behind(list: &str, class: Class, several: bool) -> &'static str {
    match (list, class) {
        _ if several => "Size, place and the rest",
        ("rooms", _) => "Size, place and open sky",
        ("doors", _) => "Size, place, speed and name",
        ("windows" | "triggers", _) => "Size, place and name",
        ("movers", _) => "Size, place, texture and name",
        ("start" | "exit", _) => "Name and place",
        ("lights", _) => "Place, glow and name",
        ("actors", Class::Item) => "Name, place and angle",
        ("actors", _) => "Name and place",
        _ => "Size, place and corners",
    }
}

fn of_class(class: Class) -> &'static str {
    match class {
        Class::Room => "Room",
        Class::Block => "Block",
        Class::Door => "Door",
        Class::Enemy => "Enemy",
        Class::Item => "Pick-up",
        Class::Trigger => "Trigger",
        Class::Light => "Light",
    }
}

fn upper(words: &str) -> String {
    let mut all = words.chars();
    all.next()
        .map(|c| c.to_uppercase().chain(all).collect())
        .unwrap_or_default()
}

fn measure(row: &Value, list: &str) -> Option<String> {
    let (min, max) = size::limits(list, row)?;
    let [w, h, d] = [0, 1, 2].map(|i| max[i] - min[i]);
    let whole = [w, h, d].iter().all(|v| v % SQUARE == 0.0);
    Some(if whole {
        let [w, h, d] = [w, h, d].map(|v| v / SQUARE);
        format!("{w} by {d} squares, {h} high")
    } else {
        format!("{w:.0} by {d:.0}, {h:.0} high")
    })
}

fn heading(ui: &mut Ui, room: Area, y: f32, what: &Heading) -> (f32, bool) {
    let look = ui.look();
    let above = look.theme == Theme::Above;
    let left = room.x + EDGE;
    let end = room.x + room.w - EDGE;
    let at = if above && what.chosen {
        ui.paint.fill(area(left, y + 2.0, 5.0, 22.0), look.ink);
        ui.paint
            .fill(area(left + 1.0, y + 3.0, 3.0, 20.0), view::CHOSEN);
        left + 14.0
    } else {
        if what.chosen {
            ui.paint
                .fill(area(room.x + 1.0, y, 5.0, 24.0), view::CHOSEN);
        }
        left
    };
    let (mut stop, mut hit) = (end, false);
    if let Some((name, words)) = what.link {
        stop -= ui.whole(words);
        hit = ui.link(name, [stop, y + 4.0], words, true);
        stop -= 12.0;
    }
    let title = ui.fit_in(Style::Head, what.title, stop - at);
    let lift = if above { 0.0 } else { 1.0 };
    ui.put(Style::Head, [at, y - lift], &title, look.ink);
    let mut y = y + if above { 26.0 } else { 24.0 };
    if !what.sub.is_empty() {
        let mut x = at;
        if let Some(tint) = what.sign.filter(|_| above) {
            ui.paint.fill(area(x, y + 4.0, 12.0, 12.0), rgb(0x1b_0f_15));
            ui.paint.fill(area(x + 3.0, y + 7.0, 6.0, 6.0), tint);
            x += 19.0;
        }
        for line in ui.wrap(what.sub, end - x) {
            ui.put(Style::Text, [x, y], &line, look.dim);
            y += 20.0;
        }
    }
    (y + if above { 8.0 } else { 6.0 }, hit)
}

impl Page<'_> {
    fn class(&self, desk: &Desk) -> Option<Class> {
        if let Some((place, row)) = &desk.column.fresh {
            return Some(class(place, row));
        }
        let mut each = self
            .all
            .iter()
            .filter_map(|p| Some(class(p, rows::row(&self.plan, p)?)));
        let first = each.next()?;
        each.all(|c| c == first).then_some(first)
    }

    fn title(&self, class: Option<Class>, desk: &Desk) -> String {
        match (&desk.column.fresh, self.all.as_slice()) {
            (Some((place, row)), _) => format!("New {}", noun(place.list, row)),
            (None, [one]) => desk.title(one),
            (None, all) => {
                let group = GROUPS.iter().find(|g| Some(g.1) == class);
                let words = match group.map(|g| g.0) {
                    Some("Doors, switches") => "doors",
                    Some(words) => &words.to_lowercase(),
                    None => "things",
                };
                format!("{} {words}", all.len())
            }
        }
    }

    fn sub(&self, class: Option<Class>, desk: &Desk) -> String {
        if let Some((place, row)) = &desk.column.fresh {
            return measure(row, place.list).unwrap_or_default();
        }
        let room = |p: &Place| things::room_of(desk, p);
        let [one] = self.all[..] else {
            let mut rooms: Vec<String> = self.all.iter().filter_map(room).collect();
            rooms.sort();
            rooms.dedup();
            return match rooms.as_slice() {
                [] => String::new(),
                [room] => format!("in {room}"),
                rooms => format!("in {} rooms", rooms.len()),
            };
        };
        let Some(row) = rows::row(&self.plan, &one) else {
            return String::new();
        };
        if class == Some(Class::Room) {
            return measure(row, one.list).unwrap_or_default();
        }
        let what = match one.list {
            "actors" | "lights" | "triggers" => of_class(class.unwrap_or(Class::Item)).into(),
            "start" | "exit" => "Stands".into(),
            list => upper(&noun(list, row)),
        };
        let ends = [rows::word(row, "from"), rows::word(row, "to")];
        match room(&one) {
            _ if ends.iter().all(|e| !e.is_empty()) => {
                format!("{what} from {} to {}", ends[0], ends[1])
            }
            Some(room) => format!("{what} in {room}"),
            None => what,
        }
    }
}

fn deeds(ui: &mut Ui, room: Area, mut y: f32, desk: &mut Desk, above: bool) -> f32 {
    let look = ui.look();
    let left = room.x + EDGE;
    let mut x = left;
    if above {
        y += 8.0;
        ui.paint.across(left, y, room.w - 2.0 * EDGE, look.line);
        y += 8.0;
    }
    for (id, long, short) in DEEDS {
        let command = commands::of(id);
        let live = command.can(desk);
        let name = format!("values.{}", command.word);
        let hit = if above {
            let row = area(left, y, room.w - 2.0 * EDGE, 26.0);
            y += 26.0;
            ui.deed(&name, row, long, desk.key(id), live)
        } else {
            let wide = ui.whole(short);
            let at = [x, y];
            x += wide + 14.0;
            let spot = area(at[0], at[1], wide, 20.0);
            let hit = ui.link(&name, at, short, live);
            desk.hint(ui, &name, spot, id, crate::ui::Side::Below);
            hit
        };
        if hit {
            desk.order(id);
        }
    }
    if above { y + 8.0 } else { y + 30.0 }
}

fn shut(ui: &mut Ui, room: Area, y: &mut f32, desk: &mut Desk) -> bool {
    if !desk.column.shares {
        return false;
    }
    let high = ui.look().sizes.row;
    let row = area(room.x + EDGE, *y, room.w - 2.0 * EDGE, high);
    *y += high;
    if ui.fold("values.whole", row, "All its values", desk.column.whole) {
        desk.column.whole = !desk.column.whole;
        ui.again();
    }
    !desk.column.whole
}

impl Values {
    pub(super) fn plain(&mut self, ui: &mut Ui, room: Area, desk: &mut Desk) -> f32 {
        self.counts(desk);
        let above = ui.look().theme == Theme::Above;
        let high = ui.look().sizes.row;
        let mut page = Page::new(&self.used.1, desk);
        let all = page.all.clone();
        let fresh = desk.column.fresh.is_some();
        let kind = page.class(desk);
        let class = kind.unwrap_or(Class::Item);
        let list = all.first().map_or("", |p| p.list);
        let what = Heading {
            title: &page.title(kind, desk),
            sub: &page.sub(kind, desk),
            sign: kind
                .filter(|c| *c != Class::Room)
                .and_then(|c| GROUPS.iter().find(|g| g.1 == c))
                .map(|g| g.2),
            chosen: true,
            link: (!fresh).then_some(("column.map", "Map")),
        };
        let (mut y, hit) = heading(ui, room, room.y, &what);
        if hit {
            desk.column.tab = 1;
            ui.again();
        }
        if !fresh && shut(ui, room, &mut y, desk) {
            return y + 4.0 - room.y;
        }
        if !above && !fresh {
            y = deeds(ui, room, y, desk, false);
        }
        let fields = match &desk.column.fresh {
            Some((place, row)) => fields::of(place, row),
            None => fields::shared(&page.plan, &all),
        };
        let (front, back): (Vec<Field>, Vec<Field>) =
            fields.iter().partition(|f| is_front(list, class, f.label));
        let named = matches!(class, Class::Room | Class::Block) && list != "actors";
        let part = |y: f32| area(room.x, y, room.w, room.h);
        let mut sheet = Sheet::new(ui, "values", part(y));
        if named {
            page.name(&mut sheet, desk);
        }
        if matches!(class, Class::Room | Class::Block) {
            page.height(&mut sheet, desk);
        }
        for field in &front {
            page.field(&mut sheet, *field, desk);
        }
        page.path(&mut sheet, desk);
        if fresh && list == "rooms" {
            for (i, (room, on)) in desk.draft.doors.clone().iter().take(3).enumerate() {
                let label = if i == 0 { "Door" } else { "" };
                let line = sheet.bare(label, 1, false);
                let key = format!("values.door.{i}");
                let at = [line.x + 4.0, line.y + 3.0];
                if sheet.ui.check(&key, at, &format!("to {room}"), *on, None) {
                    desk.draft.turns = Some(room.clone());
                    sheet.ui.again();
                }
            }
        }
        y = sheet.y;
        if let ([one], false) = (all.as_slice(), fresh) {
            self.ties.show(ui, room, &mut y, *one, desk);
        }
        let fold = |ui: &mut Ui, y: &mut f32, i: usize, words: &str, desk: &mut Desk| {
            let row = area(room.x + EDGE, *y, room.w - 2.0 * EDGE, high);
            *y += high;
            let name = ["values.more", "values.inside", "values.all"][i];
            if ui.fold(name, row, words, desk.column.more[i]) {
                desk.column.more[i] = !desk.column.more[i];
                ui.again();
            }
            desk.column.more[i]
        };
        if fold(ui, &mut y, 0, behind(list, class, all.len() > 1), desk) {
            let mut sheet = Sheet::new(ui, "values", part(y));
            if !named {
                page.name(&mut sheet, desk);
            }
            page.frame(&mut sheet, desk);
            for field in &back {
                page.field(&mut sheet, *field, desk);
            }
            page.rim(&mut sheet, &mut self.square, desk);
            page.others(&mut sheet, &fields, desk);
            y = sheet.y;
        }
        let few = if all.len() > 1 {
            page.few(desk)
        } else {
            vec![]
        };
        if !few.is_empty()
            && fold(ui, &mut y, 2, &format!("All {} by name", all.len()), desk)
            && let Some((place, _)) = lines_of(ui, room, &mut y, "Things", &few)
        {
            desk.doc.choose(&[place]);
            ui.again();
        }
        if let ([one], false, "rooms") = (all.as_slice(), fresh, list)
            && fold(ui, &mut y, 1, "Doors and things in it", desk)
        {
            self.holds(ui, room, &mut y, *one, desk);
        }
        if above && !fresh {
            y = deeds(ui, room, y, desk, true);
        }
        y + 8.0 - room.y
    }

    pub(super) fn plain_sides(&mut self, ui: &mut Ui, room: Area, desk: &mut Desk) -> f32 {
        self.counts(desk);
        let (title, sub) = match desk.doc.chosen_sides() {
            [(place, side)] => (upper(side), format!("Side of {}", desk.title(place))),
            all => (format!("{} sides", all.len()), String::new()),
        };
        let what = Heading {
            title: &title,
            sub: &sub,
            sign: None,
            chosen: true,
            link: Some(("column.map", "Map")),
        };
        let (mut y, hit) = heading(ui, room, room.y, &what);
        if hit {
            desk.column.tab = 1;
            ui.again();
        }
        if shut(ui, room, &mut y, desk) {
            return y + 4.0 - room.y;
        }
        let rest = area(room.x, y, room.w, room.h);
        y - room.y + self.sides.show(ui, rest, &self.used.1, desk) + 8.0
    }

    pub(super) fn plain_map(&mut self, ui: &mut Ui, room: Area, desk: &mut Desk) -> f32 {
        let some = !desk.doc.chosen().is_empty() || !desk.doc.chosen_sides().is_empty();
        let Some(file) = desk.doc.map().map(str::to_owned) else {
            let what = Heading {
                title: "No map is open",
                sub: "Choose one on the campaign page.",
                sign: None,
                chosen: false,
                link: None,
            };
            return heading(ui, room, room.y, &what).0 - room.y;
        };
        let title = desk.facts.map_title.clone();
        let what = Heading {
            title: &title,
            sub: if some {
                "The whole map"
            } else {
                "Nothing is chosen."
            },
            sign: None,
            chosen: false,
            link: some.then_some(("column.selected", "Back")),
        };
        let (y, hit) = heading(ui, room, room.y, &what);
        if hit {
            desk.column.tab = 0;
            ui.again();
        }
        let rest = area(room.x, y, room.w, room.h);
        y - room.y + map_sheet::show(ui, "values", rest, desk, &file) + 8.0
    }
}
