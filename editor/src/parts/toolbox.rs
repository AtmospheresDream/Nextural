use super::Part;
use super::shelf;
use crate::commands::{self, Do};
use crate::desk::{Desk, Kind as Views, Tool};
use crate::keys::{ENTER, ESC, PAD_ENTER};
use crate::paint::{Area, area};
use crate::plan::kinds::{Group, KINDS, Kind};
use crate::plan::size;
use crate::tools::{self, thing};
use crate::ui::{Field, Ghost, Side, Ui, slug};
use crate::window::Button;
use std::sync::LazyLock;

const HEAD: f32 = 19.0;
const ROW: f32 = 20.0;
const FIND: f32 = 26.0;
const FAR: f32 = 5.0;
const USUAL: [f64; 3] = [512.0, 256.0, 512.0];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Holds {
    Tool(Tool, Do),
    Kind(usize),
}

pub struct Line {
    pub name: String,
    pub words: &'static str,
    pub icon: &'static str,
    pub holds: Holds,
}

pub struct Shelves {
    pub word: &'static str,
    pub title: &'static str,
    pub lines: Vec<Line>,
}

pub static ALL: LazyLock<Vec<Shelves>> = LazyLock::new(all);

fn tool(word: &str, words: &'static str, icon: &'static str, tool: Tool, id: Do) -> Line {
    Line {
        name: word.into(),
        words,
        icon,
        holds: Holds::Tool(tool, id),
    }
}

pub fn icon_of(kind: &Kind) -> &'static str {
    match (kind.list, kind.group) {
        ("start", _) => "t.start",
        ("exit", _) => "t.exit",
        (_, Group::Enemies) => "t.enemy",
        (_, Group::Weapons) if kind.kind.starts_with("ammo") => "t.ammo",
        (_, Group::Weapons) => "t.gun",
        _ if kind.kind.ends_with("key") => "t.key",
        (_, Group::Pickups) => "t.item",
        (_, Group::Switches) => "t.switch",
        (_, Group::Boxes) => "t.trig",
        (_, Group::Sounds) => "t.sound",
        (_, Group::Scenery) => "t.crate",
        (_, Group::Furniture) => "t.table",
        (_, Group::Ends) => "t.exit",
    }
}

fn all() -> Vec<Shelves> {
    let kinds = |fits: fn(&Kind) -> bool| -> Vec<Line> {
        let own = KINDS.iter().enumerate().filter(|(_, k)| fits(k));
        let line = |(i, k): (usize, &'static Kind)| Line {
            name: slug(k.name),
            words: k.name,
            icon: icon_of(k),
            holds: Holds::Kind(i),
        };
        own.map(line).collect()
    };
    let shelf = |word, title, lines| Shelves { word, title, lines };
    let ammo = |k: &Kind| {
        k.kind.starts_with("ammo") || k.group == Group::Pickups && !k.kind.ends_with("key")
    };
    vec![
        shelf(
            "build",
            "Build",
            vec![
                tool("pointer", "Pointer", "ptr", Tool::Select, Do::Select),
                tool("room", "Room", "t.room", Tool::Room, Do::Room),
                tool("door", "Door", "t.door", Tool::Door, Do::Door),
                tool("block", "Block", "t.block", Tool::Block, Do::Block),
                tool("lift", "Lift", "t.lift", Tool::Lift, Do::Lift),
                tool("cut", "Cut", "t.cut", Tool::Cut, Do::Slice),
            ],
        ),
        shelf(
            "light",
            "Light and texture",
            vec![
                tool("light", "Light", "bulb", Tool::Light, Do::Light),
                tool("texture", "Texture", "tex", Tool::Texture, Do::Texture),
            ],
        ),
        shelf(
            "connect",
            "Connect",
            vec![tool(
                "connect",
                "Connection",
                "links",
                Tool::Connect,
                Do::Connect,
            )],
        ),
        shelf("start", "Start and exit", kinds(|k| k.group == Group::Ends)),
        shelf("enemies", "Enemies", kinds(|k| k.group == Group::Enemies)),
        shelf(
            "weapons",
            "Weapons",
            kinds(|k| k.group == Group::Weapons && !k.kind.starts_with("ammo")),
        ),
        shelf("health", "Ammunition and health", kinds(ammo)),
        shelf(
            "keys",
            "Keys",
            kinds(|k| k.group == Group::Pickups && k.kind.ends_with("key")),
        ),
        shelf("triggers", "Triggers", kinds(|k| k.group == Group::Boxes)),
        shelf(
            "switches",
            "Switches",
            kinds(|k| k.group == Group::Switches),
        ),
        shelf(
            "sounds",
            "Sounds and effects",
            kinds(|k| k.group == Group::Sounds),
        ),
        shelf("scenery", "Scenery", kinds(|k| k.group == Group::Scenery)),
        shelf(
            "furniture",
            "Furniture",
            kinds(|k| k.group == Group::Furniture),
        ),
    ]
}

pub fn home(name: &str) -> Option<(&'static str, usize)> {
    let own = |l: &Line| matches!(l.holds, Holds::Tool(_, id) if commands::of(id).word == name);
    let tool = |s: &'static Shelves| Some((s.word, s.lines.iter().position(own)? + 1));
    if let Some(home) = ALL.iter().find_map(tool) {
        return Some(home);
    }
    let mut parts = name.strip_prefix("toolbox.")?.split('.');
    let word = parts.next()?;
    let shelf = ALL.iter().find(|s| s.word == word)?;
    let line = parts.next();
    let at = line.and_then(|l| shelf.lines.iter().position(|one| one.name == l));
    Some((shelf.word, at.map_or(0, |i| i + 1)))
}

#[derive(Default)]
pub struct Toolbox {
    drags: Option<Holds>,
}

struct Row {
    shelf: usize,
    line: Option<usize>,
    y: f32,
}

type Others = &'static [(&'static str, &'static str)];

const LINES: Others = &[
    ("room", "wall walls floor ceiling hall corridor space"),
    ("block", "box pillar column stairs stair steps ramp slope"),
    ("lift", "elevator platform"),
    ("light", "lamp lamps bulb bright dark"),
    ("texture", "wall walls picture pictures skin paint"),
    ("connect", "link wire signal"),
    ("player-start", "spawn begin"),
    ("exit", "end finish goal"),
];
const GROUPS: Others = &[
    ("enemies", "monster monsters enemy foe foes beast"),
    ("weapons", "gun guns weapon"),
    ("health", "ammo medkit heal food armor"),
    ("triggers", "trigger zone area"),
    ("switches", "switch"),
    ("sounds", "sound effect"),
];
const FAINT: u8 = 4;

fn others(all: Others, name: &str) -> &'static str {
    all.iter().find(|o| o.0 == name).map_or("", |o| o.1)
}

fn far(shelf: &Shelves, line: &Line, find: &[&str]) -> Option<u8> {
    let own = line.words.to_lowercase();
    let title = if shelf.word == "health" {
        "ammunition".into()
    } else {
        shelf.title.to_lowercase()
    };
    let says = match line.holds {
        Holds::Kind(i) => KINDS[i].says.to_lowercase(),
        Holds::Tool(..) => String::new(),
    };
    let known = [
        &own,
        &title,
        others(GROUPS, shelf.word),
        others(LINES, &line.name),
    ];
    let known: Vec<&str> = known.into_iter().flat_map(str::split_whitespace).collect();
    let one = |word: &&str| match word {
        word if *word == "health" && shelf.word == "health" && says.contains("health") => Some(0),
        word if known.contains(word) => Some(0),
        word if own.starts_with(*word) => Some(1),
        word if own.contains(*word) => Some(2),
        word if known.iter().any(|k| k.starts_with(*word)) => Some(3),
        word if says.contains(*word) => Some(FAINT),
        _ => None,
    };
    let all: Option<Vec<u8>> = find.iter().map(one).collect();
    Some(all?.into_iter().max().unwrap_or(0))
}

type Found = (usize, u8, Vec<(usize, u8)>);

fn found(desk: &Desk) -> Vec<Found> {
    let find = desk.windows.find.to_lowercase();
    let words: Vec<&str> = find.split_whitespace().collect();
    let mut all: Vec<Found> = vec![];
    for (i, shelf) in ALL.iter().enumerate() {
        let lines = shelf.lines.iter().enumerate();
        let lines: Vec<(usize, u8)> = lines
            .filter_map(|(at, line)| Some((at, far(shelf, line, &words)?)))
            .collect();
        if let Some(best) = lines.iter().map(|l| l.1).min() {
            all.push((i, best, lines));
        }
    }
    all.sort_by_key(|(shelf, score, lines)| {
        let exact = lines.iter().any(|(i, _)| {
            ALL[*shelf].lines[*i]
                .words
                .eq_ignore_ascii_case(find.trim())
        });
        (*score, !exact)
    });
    if all.first().is_some_and(|shelf| shelf.1 < FAINT) {
        for shelf in &mut all {
            shelf.2.retain(|line| line.1 < FAINT);
        }
        all.retain(|shelf| !shelf.2.is_empty());
    }
    all
}

fn rows(desk: &Desk) -> (Vec<Row>, f32) {
    let shut = |word| desk.windows.find.trim().is_empty() && desk.windows.folded.contains(word);
    let (mut out, mut y) = (vec![], 0.0);
    for (shelf, _, lines) in found(desk) {
        out.push(Row {
            shelf,
            line: None,
            y,
        });
        y += HEAD;
        if shut(ALL[shelf].word) {
            continue;
        }
        for (line, _) in lines {
            out.push(Row {
                shelf,
                line: Some(line),
                y,
            });
            y += ROW;
        }
        y += 2.0;
    }
    (out, y)
}

fn nearest(desk: &Desk) -> Option<&'static Line> {
    let find = desk.windows.find.trim().to_lowercase();
    if find.is_empty() {
        return None;
    }
    let all = found(desk).into_iter();
    let lines = all.flat_map(|(shelf, _, lines)| {
        let own = move |(line, far)| (far, &ALL[shelf].lines[line]);
        lines.into_iter().map(own)
    });
    let first = |(far, line): &(u8, &Line)| {
        let words = line.words.to_lowercase();
        (*far, words != find, !words.starts_with(&find))
    };
    lines.min_by_key(first).map(|l| l.1)
}

fn says(line: &Line, desk: &mut Desk) -> String {
    match line.holds {
        Holds::Tool(tool, _) => desk.helps(tool).into(),
        Holds::Kind(i) => shelf::describe(
            &KINDS[i],
            desk.doc
                .health_after(&desk.skins.library.files.data)
                .get(KINDS[i].kind)
                .copied(),
        ),
    }
}

fn takes(holds: Holds, desk: &mut Desk) {
    if holds == Holds::Tool(Tool::Block, Do::Block) {
        let find = desk.windows.find.trim().to_lowercase();
        let named = |s: &(&str, &str, &str)| find.len() > 2 && s.0.starts_with(&find);
        if let Some(shape) = tools::block::SHAPES.iter().position(named) {
            desk.strip.block = shape;
        }
    }
    match holds {
        Holds::Tool(_, id) => desk.order(id),
        Holds::Kind(i) => {
            desk.tool = Tool::Thing;
            thing::take(desk, i);
        }
    }
}

pub fn in_hand(desk: &Desk) -> Option<&'static Line> {
    let mut lines = ALL.iter().flat_map(|s| &s.lines);
    lines.find(|l| is_on(l.holds, desk))
}

fn is_on(holds: Holds, desk: &Desk) -> bool {
    match holds {
        Holds::Tool(tool, _) => desk.tool == tool,
        Holds::Kind(i) => desk.tool == Tool::Thing && desk.column.kind == i,
    }
}

pub fn picture(ui: &mut Ui, desk: &mut Desk, line: &Line, box_: Area) {
    if let Holds::Kind(i) = line.holds
        && shelf::is_pictured(&KINDS[i])
        && let Some(image) = desk.models.preview(&KINDS[i])
    {
        ui.model(image, box_);
        return;
    }
    let inner = box_.shrink(1.0);
    ui.paint.icon(line.icon, inner.x, inner.y, 255);
}

impl Toolbox {
    fn drop(&self, holds: Holds, ui: &mut Ui, desk: &mut Desk) {
        let spot = ui.mouse;
        let views = desk.views.into_iter().zip(desk.windows.rooms);
        let mut under = views.filter(|(_, room)| room.has(spot));
        let Some((kind, room)) = under.next() else {
            desk.tool = Tool::Select;
            return;
        };
        let draws = matches!(holds, Holds::Tool(Tool::Room | Tool::Block | Tool::Lift, _));
        desk.windows.returns = true;
        match holds {
            Holds::Tool(Tool::Select | Tool::Texture | Tool::Connect | Tool::Cut, _) => {
                desk.windows.returns = false;
            }
            _ if draws && kind == Views::Space => {
                let ray = desk.space.ray(room, spot);
                let hit = desk.strikes(desk.space.at, ray).map(|h| h.at);
                let at =
                    hit.unwrap_or_else(|| [0, 1, 2].map(|i| desk.space.at[i] + ray[i] * 1024.0));
                self.builds(holds, at, desk);
            }
            _ if draws => {
                let zoom = desk.flat.places[kind as usize].zoom;
                let (a, b, _) = kind.axes();
                let half = [a, b].map(|i| (USUAL[i] * zoom / 2.0).clamp(12.0, 160.0) as f32);
                let from = [spot[0] - half[0], spot[1] - half[1]];
                let to = [spot[0] + half[0], spot[1] + half[1]];
                ui.acts_out(&[
                    Ghost::Press(from),
                    Ghost::Move(spot),
                    Ghost::Move(to),
                    Ghost::Release(to),
                ]);
            }
            _ => ui.acts_out(&[Ghost::Press(spot), Ghost::Release(spot)]),
        }
    }

    fn builds(&self, holds: Holds, at: [f64; 3], desk: &mut Desk) {
        let half = USUAL.map(|v| v / 4.0);
        let min = [at[0] - half[0], at[1], at[2] - half[2]].map(|v| desk.snapped(v));
        let max = [0, 1, 2].map(|i| min[i] + half[i] * 2.0);
        match holds {
            Holds::Tool(Tool::Room, _) => tools::room::cut(desk, (min, max)),
            Holds::Tool(Tool::Block, _) => {
                let list = tools::block::SHAPES[desk.strip.block.min(3)].0;
                let row = size::of_box(list, (min, max), [0.0; 2]);
                tools::draft::begin(desk, list, row);
                tools::draft::keep(desk);
            }
            _ => {
                desk.windows.returns = false;
                desk.say("Drop a lift onto the plan, there it has a floor to stand on.");
            }
        }
    }

    pub fn keys(&self, ui: &Ui, desk: &mut Desk) {
        if ui.hears(ESC) {
            desk.windows.find.clear();
        }
    }

    fn finds(&mut self, ui: &mut Ui, top: Area, desk: &mut Desk) {
        let style = Field {
            hint: "Search the Toolbox",
            icon: "look",
            live: true,
            ..Field::default()
        };
        let mut box_ = area(top.x + 4.0, top.y + 4.0, top.w - 8.0, 19.0);
        let find = desk.windows.find.clone();
        let mut empties = ui.pressed_in("toolbox.find", &[ESC]);
        if !find.is_empty() {
            let end = box_.right(19.0);
            empties |= ui.icon_button("toolbox.clear", end, "", false, true);
            ui.cross([end.x + 5.5, end.y + 5.5], 8.0, ui.look().ink);
            ui.hint(
                "toolbox.clear",
                end,
                "Show everything again",
                "Esc",
                Side::Below,
            );
        }
        let entered = ui.pressed_in("toolbox.find", &[ENTER, PAD_ENTER]);
        if let Some(new) = ui.field("toolbox.find", box_, &find, &style) {
            desk.windows.find = new;
        }
        if entered && let Some(line) = nearest(desk) {
            takes(line.holds, desk);
        }
        if empties {
            desk.windows.find.clear();
            ui.again();
        }
    }
}

impl Part for Toolbox {
    fn tick(&mut self, ui: &mut Ui, desk: &mut Desk, _: &mut crate::files::Files) {
        if let Some(holds) = self.drags {
            if ui.holds() {
                ui.carries();
            } else {
                self.drags = None;
                self.drop(holds, ui, desk);
            }
            ui.again();
        } else if desk.windows.returns && !ui.is_held() && ui.is_still() {
            desk.windows.returns = false;
            if desk.tool != Tool::Select {
                desk.tool = Tool::Select;
                ui.again();
            }
        }
    }

    fn show(&mut self, ui: &mut Ui, area_: Area, _: usize, desk: &mut Desk) {
        let look = ui.look();
        let Some(skin) = look.skin else {
            return;
        };
        ui.paint.fill(area_, look.ground);
        let mut rest = area_;
        self.finds(ui, rest.top(FIND), desk);
        ui.name("toolbox.list", rest);
        let (all, whole) = rows(desk);
        if all.is_empty() {
            let words = "Nothing has that name.";
            ui.say([rest.x + 8.0, rest.y + 6.0], words, look.dim);
            return;
        }
        if let Some((word, at)) = desk.windows.wants.as_deref().and_then(home) {
            let near = |at: usize| {
                let own = |r: &&Row| ALL[r.shelf].word == word && r.line.map_or(0, |l| l + 1) == at;
                all.iter().find(own)
            };
            if let Some(row) = near(at).or_else(|| near(0)) {
                ui.reveal("toolbox", (row.y - 60.0).max(0.0), 150.0, rest.h);
            }
            desk.windows.wants = None;
        }
        let mut turns = None;
        ui.scroll("toolbox", rest, whole, |ui, room, off| {
            for row in &all {
                let y = room.y + row.y - off;
                if y > room.y + room.h || y + HEAD + 2.0 < room.y {
                    continue;
                }
                let shelf = &ALL[row.shelf];
                let Some(at) = row.line else {
                    let open =
                        !desk.windows.find.is_empty() || !desk.windows.folded.contains(shelf.word);
                    let name = format!("toolbox.{}", shelf.word);
                    if ui.group_head(&name, area(room.x, y, room.w, HEAD), shelf.title, open) {
                        turns = Some(shelf.word);
                    }
                    continue;
                };
                let line = &shelf.lines[at];
                let box_ = area(room.x, y, room.w, ROW);
                let name = format!("toolbox.{}.{}", shelf.word, line.name);
                let touch = ui.touch(&name, box_);
                if let Holds::Tool(_, id) = line.holds {
                    ui.name(commands::of(id).word, box_);
                }
                let on = is_on(line.holds, desk);
                let mark = area(box_.x + 1.0, box_.y, box_.w - 2.0, box_.h);
                let mut ink = look.ink;
                if let Some(slab) = match (on, touch.over) {
                    (true, _) => Some(&skin.row[0]),
                    (_, true) => Some(&skin.tool[0]),
                    _ => None,
                } {
                    ui.slab(mark, slab);
                    ink = slab.ink;
                }
                picture(
                    ui,
                    desk,
                    line,
                    area(box_.x + 14.0, box_.y + 1.0, 18.0, 18.0),
                );
                let mut words = area(box_.x + 38.0, box_.y + 2.0, box_.w - 42.0, 16.0);
                if let Holds::Tool(_, id) = line.holds {
                    let key = desk.key(id).to_owned();
                    let wide = ui.wide(&key);
                    if room.w > 190.0 {
                        let at = [box_.x + box_.w - wide - 6.0, box_.y + 2.0];
                        let lit = ink != look.ink;
                        ui.say(at, &key, if lit { ink } else { look.dim });
                        words.w -= wide + 8.0;
                    }
                }
                ui.say_in(words, line.words, ink);
                if touch.over && self.drags.is_none() {
                    let says = says(line, desk);
                    ui.hint(&name, box_, &says, "", Side::Right);
                }
                if touch.press == Some(Button::Left) {
                    takes(line.holds, desk);
                }
                let far = [0, 1].map(|i| (ui.mouse[i] - touch.from[i]).abs());
                if touch.held == Some(Button::Left) && far[0].max(far[1]) > FAR {
                    self.drags = Some(line.holds);
                    ui.again();
                }
            }
        });
        if let Some(word) = turns {
            if !desk.windows.folded.remove(word) {
                desk.windows.folded.insert(word);
            }
            ui.again();
        }
    }

    fn over(&mut self, ui: &mut Ui, desk: &mut Desk) {
        let Some(holds) = self.drags else {
            return;
        };
        let line = ALL.iter().flat_map(|s| &s.lines).find(|l| l.holds == holds);
        if let Some(line) = line {
            let layer = ui.paint.layer(3);
            let at = area(ui.mouse[0] + 10.0, ui.mouse[1] + 12.0, 18.0, 18.0);
            picture(ui, desk, line, at);
            ui.paint.layer(layer);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_kind_and_every_tool_stands_in_the_toolbox_once() {
        let lines: Vec<&Line> = ALL.iter().flat_map(|s| &s.lines).collect();
        let kinds = |l: &&Line| match l.holds {
            Holds::Kind(i) => Some(i),
            Holds::Tool(..) => None,
        };
        let kinds: Vec<usize> = lines.iter().filter_map(kinds).collect();
        assert_eq!(kinds.len(), KINDS.len());
        assert_eq!(kinds.iter().collect::<HashSet<_>>().len(), KINDS.len());
        let tools = crate::desk::TOOLS.iter().copied().flatten();
        for (tool, ..) in tools.filter(|t| t.0 != Tool::Thing) {
            let own = |l: &&&Line| matches!(l.holds, Holds::Tool(t, _) if t == *tool);
            assert_eq!(lines.iter().filter(own).count(), 1, "{tool:?}");
        }
    }

    #[test]
    fn every_line_has_a_name_of_its_own_and_is_found_by_it() {
        let mut names = HashSet::new();
        for shelf in ALL.iter() {
            for (i, line) in shelf.lines.iter().enumerate() {
                let name = format!("toolbox.{}.{}", shelf.word, line.name);
                assert_eq!(home(&name), Some((shelf.word, i + 1)), "{name}");
                assert!(names.insert(name));
            }
        }
        assert_eq!(home("toolbox.enemies").unwrap(), ("enemies", 0));
        assert_eq!(home("tool.connect").unwrap(), ("connect", 1));
        assert!(home("toolbox.cows").is_none() && home("explorer.maps").is_none());
    }

    #[test]
    fn typing_leaves_the_lines_that_fit_and_opens_their_groups() {
        let mut desk = Desk::default();
        let closed = rows(&desk).0.len();
        assert!(closed < 40);
        desk.windows.find = "shotgun".into();
        let (some, _) = rows(&desk);
        let names = some
            .iter()
            .filter_map(|r| Some(ALL[r.shelf].lines[r.line?].words));
        let names: Vec<_> = names.collect();
        assert!(
            names.contains(&"Shotgun") && names.contains(&"Shotgun brute"),
            "{names:?}"
        );
        assert_eq!(nearest(&desk).unwrap().words, "Shotgun");
    }

    #[test]
    fn the_search_knows_what_people_call_things() {
        let mut desk = Desk::default();
        for (find, shelf, first, count) in [
            ("monster", "enemies", "Gunbot", 0),
            ("enemy", "enemies", "Gunbot", 0),
            ("lamp", "light", "Light", 2),
            ("wall", "build", "Room", 2),
            ("stairs", "build", "Block", 1),
            ("spawn", "start", "Player start", 1),
            ("gun", "weapons", "Pistol", 0),
            ("health", "health", "Burger", 0),
            ("shotgun", "weapons", "Shotgun", 0),
            ("first aid", "health", "First-aid kit", 1),
        ] {
            desk.windows.find = find.into();
            let rows = rows(&desk).0;
            assert_eq!(ALL[rows[0].shelf].word, shelf, "{find}");
            let lines = rows.iter().filter_map(|r| Some((r.shelf, r.line?)));
            let lines: Vec<&str> = lines.map(|(s, l)| ALL[s].lines[l].words).collect();
            assert!(lines.contains(&first), "{find} {lines:?}");
            assert!(count == 0 || lines.len() == count, "{find} {lines:?}");
        }
        desk.windows.find = "monster".into();
        assert_eq!(rows(&desk).0.len(), ALL[4].lines.len() + 1);
    }
}
