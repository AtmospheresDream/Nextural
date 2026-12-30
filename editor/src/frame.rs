use crate::commands::{self, Do, GIFT, LAYOUT, LEVEL, LOOK, MENUS, Menu, RECENT};
use crate::desk::{Desk, GRIDS, Kind, LAYOUTS, Layout, Page, Pane, TOOLS, Tool};
use crate::files::Files;
use crate::keys;
use crate::look::{Theme, view};
use crate::paint::{Area, area};
use crate::parts::{Part, Parts, campaign, column, log};
use crate::tools::magnet::Snap;
use crate::ui::{Field, List, Row, Side, Ui};
use crate::window::{Button, Shape, Window};
use nxmap::letters;
use std::path::PathBuf;

pub mod docked;
pub mod way;

const TITLE: f32 = 22.0;
const MENU: f32 = 18.0;
const BAR: f32 = 26.0;
const TOOL: f32 = 40.0;
const STRIP: f32 = 23.0;
const STATUS: f32 = 20.0;
const GAP: f32 = 4.0;
const HEAD: f32 = 26.0;

const HEADS: [Menu; 6] = [
    Menu::File,
    Menu::Edit,
    Menu::View,
    Menu::Map,
    Menu::Tools,
    Menu::Help,
];

type Rows<'a> = Vec<(&'a str, &'a str)>;

const MOUSE: [(&str, &[(&str, &str)]); 5] = [
    (
        "In the 3D view",
        &[
            ("Look round and walk", "Right button, W A S D"),
            ("Up, down, faster", "with E, Q, Shift"),
            ("Change the speed", "Right button and wheel"),
            ("Slide sideways", "Middle button"),
            ("Keep looking round", "Z"),
            ("Take one wall", "Click it twice"),
            ("Push a wall", "Shift+drag"),
        ],
    ),
    (
        "In the flat views",
        &[
            ("Move the picture", "Middle button, Space+drag"),
            ("Zoom", "Wheel"),
            ("Let go of the magnet", "Ctrl while dragging"),
            ("Take one wall", "Click its line"),
            ("Choose what lies behind", "Click again"),
            ("Choose several", "Ctrl+click, drag a frame"),
            ("Copy", "Shift+drag"),
            ("Move by one grid step", "Arrow keys"),
            ("More commands", "Right click"),
        ],
    ),
    (
        "While you drag a handle",
        &[
            ("Any angle, no magnet", "Ctrl"),
            ("Copy with an arrow", "Shift"),
            ("Scale keeps its shape", "Shift"),
            ("Scale from the middle", "Alt"),
            ("Drop it", "Esc"),
        ],
    ),
    (
        "Something new",
        &[
            ("Keep it", "Enter"),
            ("Drop it, back to Select", "Esc"),
            ("Connect to several", "Shift+click"),
        ],
    ),
    (
        "With the Texture tool",
        &[
            ("Take a texture", "Click"),
            ("Put it on", "Right click"),
            ("Run it on round a corner", "Alt+right click"),
            ("Shift the picture", "Drag on a chosen side"),
        ],
    ),
];

fn how(classic: bool, row: (&'static str, &'static str)) -> (&'static str, &'static str) {
    match row {
        (words, "Click again") if !classic => (words, "Alt+click, Right click"),
        ("Drop it, back to Select", key) if !classic => ("Drop it, back to the Pointer", key),
        row => row,
    }
}

fn page(ui: &mut Ui, desk: &Desk) {
    if !ui.is_open("page") {
        return;
    }
    let look = ui.look();
    let mut mouse: Rows = vec![];
    for (head, all) in MOUSE {
        mouse.push((head, ""));
        mouse.extend(all.iter().map(|row| how(look.is_classic(), *row)));
    }
    let mut groups: Vec<Rows> = vec![];
    for command in commands::ALL.iter().filter(|c| !desk.key(c.id).is_empty()) {
        let name = command.called(look.theme).trim_end_matches('.');
        let row = (name, desk.key(command.id));
        match groups.iter_mut().find(|g| g[0].0 == command.group()) {
            Some(group) => group.push(row),
            None => groups.push(vec![(command.group(), ""), row]),
        }
    }
    let (mut left, mut right): (Rows, Rows) = (vec![], vec![]);
    for group in groups {
        let less = left.len() <= right.len();
        if less { &mut left } else { &mut right }.extend(group);
    }
    let narrow = !look.is_classic() && ui.size[0] < 974.0;
    if narrow {
        left.append(&mut right);
    }
    let columns = [
        (mouse, 340.0, 168.0),
        (left, 290.0, 208.0),
        (right, if narrow { 0.0 } else { 290.0 }, 208.0),
    ];
    let down = |rows: &Rows, i: usize| {
        let heads = rows.iter().take(i + 1).filter(|r| r.1.is_empty()).count();
        i as f32 * 18.0 + heads.saturating_sub(1) as f32 * 7.0
    };
    let most = columns.iter().map(|c| down(&c.0, c.0.len()));
    let most = most.fold(0.0, f32::max);
    let (mut ends, mut more) = (false, false);
    let size = [if narrow { 676.0 } else { 966.0 }, most + 80.0];
    ui.dialog("page", "Keys on one page", size, |ui, mut room| {
        let mut foot = room.bottom(24.0);
        room.bottom(8.0);
        ui.scroll("page.all", room, most, |ui, room, off| {
            let mut x = room.x;
            for (rows, wide, at) in &columns {
                for (i, (words, key)) in rows.iter().enumerate() {
                    let y = room.y - off + down(rows, i);
                    if key.is_empty() {
                        ui.bold([x, y], words, look.ink);
                    } else {
                        ui.say([x + 8.0, y], words, look.ink);
                        ui.say([x + at, y], &key.replace("Plus", "+"), look.dim);
                    }
                }
                x += wide;
            }
        });
        ends = ui.button("page.close", foot.right(80.0), "Close", true);
        foot.right(8.0);
        more = ui.button("page.keys", foot.right(110.0), "Change keys", true);
    });
    if ends {
        ui.close("page");
    } else if more {
        ui.open_dialog("keys");
    }
}

#[derive(Clone)]
enum Next {
    Quit,
    Order(Do),
    Open(PathBuf),
}

#[derive(Default)]
pub struct Frame {
    next: Option<Next>,
    asked: bool,
    now: Now,
    said: (u64, String),
    wrote: bool,
    drags: bool,
    last: Option<Pane>,
    row: usize,
    under: Option<usize>,
    catches: bool,
    before: docked::Before,
    pub done: bool,
}

type Now = (u64, u64, Page, Tool);

struct Bar<'a> {
    ui: &'a mut Ui,
    desk: &'a mut Desk,
    x: f32,
    y: f32,
}

impl Bar<'_> {
    fn icon(&mut self, id: Do) {
        let command = commands::of(id);
        let box_ = area(self.x, self.y, 24.0, 22.0);
        let live = (self.desk.facts.opened || self.desk.sample) && command.can(self.desk);
        let on = live && command.on(self.desk);
        if self
            .ui
            .icon_button(command.word, box_, command.icon, on, live)
        {
            self.desk.order(id);
        }
        self.desk.hint(self.ui, command.word, box_, id, Side::Below);
        self.x += 24.0;
    }

    fn line(&mut self) {
        let tint = self.ui.look().line;
        self.ui.paint.down(self.x + 4.0, self.y + 3.0, 16.0, tint);
        self.x += 9.0;
    }

    fn snap(&mut self) {
        let words = Snap::ALL.map(Snap::name);
        let on = Snap::ALL.iter().position(|s| *s == self.desk.snaps());
        let box_ = area(self.x, self.y + 2.0, 116.0, 18.0);
        if let Some(i) = self
            .ui
            .drop_list("snap.to", box_, &words, on, &Field::default())
        {
            self.desk.snap_to(Snap::ALL[i]);
        }
        let says = "What things click to when they come close. Hold Ctrl to let go";
        self.ui.hint("snap.to", box_, says, "", Side::Below);
        self.x += 119.0;
    }

    fn size(&mut self) {
        let words = GRIDS.map(|g| g.to_string());
        let words = words.each_ref().map(String::as_str);
        let on = GRIDS.iter().position(|g| *g == self.desk.grid.size);
        let box_ = area(self.x, self.y + 2.0, 52.0, 18.0);
        if let Some(i) = self
            .ui
            .drop_list("grid.size", box_, &words, on, &Field::default())
        {
            self.desk.grid.size = GRIDS[i];
        }
        let keys = format!(
            "{} {}",
            self.desk.key(Do::Finer),
            self.desk.key(Do::Coarser)
        );
        self.ui
            .hint("grid.size", box_, "Grid size", &keys, Side::Below);
        self.x += 55.0;
    }
}

pub struct Rooms {
    pub views: Vec<(usize, Area)>,
    pub script: Option<Area>,
    pub across: Option<Area>,
    pub down: Option<Area>,
}

fn halves(whole: Area, part: f32, beside: bool) -> [Area; 3] {
    let long = if beside { whole.w } else { whole.h };
    let first = ((long - GAP) * part).round();
    let mut rest = whole;
    if beside {
        [rest.left(first), rest.left(GAP), rest]
    } else {
        [rest.top(first), rest.top(GAP), rest]
    }
}

pub fn rooms(whole: Area, desk: &Desk) -> Rooms {
    let mut out = Rooms {
        views: vec![],
        script: None,
        across: None,
        down: None,
    };
    let mut whole = whole;
    let script = desk.pane == Some(Pane::Script);
    let four = desk.layout == Layout::Four && desk.large.is_none();
    let under = script && (desk.wide_script || !four);
    if under {
        let [top, gap, low] = halves(whole, desk.split[1], false);
        out.script = Some(low);
        out.down = Some(gap);
        whole = top;
    }
    if let Some(slot) = desk.large {
        out.views.push((slot, whole));
    } else if desk.layout == Layout::Over {
        let [top, gap, low] = halves(whole, 0.5, false);
        out.views.extend([(0, top), (1, low)]);
        out.down.get_or_insert(gap);
    } else if under || desk.layout == Layout::Beside {
        let [left, gap, right] = halves(whole, desk.split[0], true);
        out.views.extend([(0, left), (1, right)]);
        out.across = Some(gap);
    } else {
        let [top, down, low] = halves(whole, desk.split[1], false);
        for (row, area_) in [top, low].into_iter().enumerate() {
            let [left, gap, right] = halves(area_, desk.split[0], true);
            out.views.extend([(row * 2, left), (row * 2 + 1, right)]);
            out.across = Some(area(gap.x, whole.y, GAP, whole.h));
        }
        out.down = Some(down);
        if script {
            out.script = Some(out.views.remove(2).1);
        }
    }
    out
}

fn tagged(tag: usize, desk: &mut Desk) {
    if tag == SEPARATE {
        desk.play.separate = !desk.play.separate;
        return;
    }
    let gift = tag.checked_sub(GIFT);
    if let Some(on) = gift.and_then(|i| desk.play.gifts.get_mut(i)) {
        *on = !*on;
    } else if let Some((layout, _)) = tag.checked_sub(LAYOUT).and_then(|i| LAYOUTS.get(i)) {
        desk.layout = *layout;
        desk.large = None;
    } else if let Some(theme) = tag.checked_sub(LOOK).and_then(|i| Theme::ALL.get(i)) {
        desk.theme = *theme;
    } else if tag >= LEVEL {
        desk.play.level = tag - LEVEL;
    } else if let Some(i) = tag.checked_sub(RECENT) {
        desk.dropped.extend(desk.recent.get(i).cloned());
    } else if let Some(id) = commands::at(tag) {
        if matches!(id, Do::Height | Do::SnapHeight) {
            desk.height = Default::default();
        }
        desk.order(id);
    }
}

const SEPARATE: usize = 6000;

const NEXT: [&str; 2] = ["Name of the next thing you click", "Next place you click"];

impl Frame {
    pub fn show(
        &mut self,
        ui: &mut Ui,
        window: &mut Window,
        desk: &mut Desk,
        parts: &mut Parts,
        files: &mut Files,
    ) {
        if desk.first.asks {
            parts.first.keys(ui, desk);
        }
        parts.toolbox.keys(ui, desk);
        parts.tour.keys(ui, desk);
        for part in parts.all() {
            part.tick(ui, desk, files);
        }
        parts.play.prepare(window, desk);
        if let Some(odd) = ui.odd.take() {
            desk.say(&match letters::spelled(odd) {
                Some(plain) => format!("{} {odd}. Quarry writes {plain}.", letters::LACKS),
                None => letters::about(odd),
            });
        }
        if desk.first.asks {
            let whole = area(0.0, 0.0, ui.size[0], ui.size[1]);
            parts.first.show(ui, whole, 0, desk);
            let (high, each) = if desk.theme == Theme::Classic {
                (TITLE, 47.0)
            } else {
                (docked::TITLE, docked::CAP)
            };
            self.grips(ui, window, "Quarry", high, each, vec![]);
            files.show(ui);
            self.leaves(ui, desk);
            self.orders(ui, desk, parts, files);
            parts.work.after(ui, desk);
            parts.play.finish(ui, desk);
            return;
        }
        let full = window.full();
        self.arrange(ui, Some(window), desk, parts);
        if !full && desk.theme == Theme::Classic {
            let tint = ui.look().line2;
            ui.paint.frame(area(0.0, 0.0, ui.size[0], ui.size[1]), tint);
        }
        for part in parts.all() {
            part.over(ui, desk);
        }
        files.show(ui);
        self.keys(ui, desk);
        page(ui, desk);
        self.about(ui);
        crate::tools::go::show(ui, desk);
        self.leaves(ui, desk);
        self.picks(ui, desk);
        self.shortcuts(ui, desk);
        self.orders(ui, desk, parts, files);
        parts.work.after(ui, desk);
        self.settles(ui, desk);
        parts.play.finish(ui, desk);
    }

    pub fn arrange(
        &mut self,
        ui: &mut Ui,
        window: Option<&mut Window>,
        desk: &mut Desk,
        parts: &mut Parts,
    ) {
        if desk.theme == Theme::Classic {
            self.classic(ui, window, desk, parts);
        } else {
            docked::show(self, ui, window, desk, parts);
        }
    }

    fn classic(
        &mut self,
        ui: &mut Ui,
        window: Option<&mut Window>,
        desk: &mut Desk,
        parts: &mut Parts,
    ) {
        let look = ui.look();
        let mut rest = area(0.0, 0.0, ui.size[0], ui.size[1]);
        self.title(ui, window, rest.top(TITLE), desk);
        let menu = rest.top(MENU);
        ui.paint.fill(menu, look.title);
        ui.menu("menu", area(0.0, menu.y, menu.w, menu.h), &MENUS, |i| {
            commands::rows(HEADS[i], desk)
        });
        ui.paint.across(0.0, rest.y, rest.w, look.line);
        self.bar(ui, rest.top(BAR), desk);
        ui.paint.across(0.0, rest.y, rest.w, look.line2);
        rest.top(1.0);
        let status = rest.bottom(STATUS);
        let empty = !desk.facts.opened && !desk.sample;
        if empty {
            parts.campaign.welcome(ui, rest, desk);
        }
        let side = rest.right(column::WIDE);
        if !empty {
            self.pages(ui, rest, side, desk, parts);
        }
        self.status(ui, status, desk);
    }

    fn settles(&mut self, ui: &mut Ui, desk: &mut Desk) {
        let writes = desk.pane == Some(Pane::Script);
        if writes && !self.wrote && desk.column.fresh.is_none() {
            desk.tool = Tool::Select;
            desk.column.tab = 0;
        }
        self.wrote = writes;
        let now = (desk.doc.turns(), desk.doc.picks(), desk.page, desk.tool);
        if desk.page != self.now.2 {
            desk.status.place.clear();
            desk.status.zoom.clear();
        }
        let ends = std::mem::replace(&mut self.drags, desk.doc.is_sketch()) && !self.drags;
        let said = (desk.status.count, desk.status.said.clone());
        let old = said == self.said && now != self.now && !ends;
        if (old || desk.tool != self.now.3) && !said.1.is_empty() {
            desk.say("");
            ui.again();
        }
        self.said = (desk.status.count, desk.status.said.clone());
        self.now = now;
    }

    fn pages(
        &mut self,
        ui: &mut Ui,
        mut rest: Area,
        side: Area,
        desk: &mut Desk,
        parts: &mut Parts,
    ) {
        let look = ui.look();
        desk.ready = false;
        let tools = if desk.page == Page::Map {
            rest.left(TOOL)
        } else {
            Area::default()
        };
        let dock = desk.pane.filter(|p| *p != Pane::Script).map(|_| {
            let high = desk.dock.clamp(60.0, (rest.h - 200.0).max(60.0)).round();
            rest.bottom(high)
        });
        if desk.page == Page::Map {
            let strip = rest.top(STRIP);
            self.views(ui, rest, desk, parts);
            self.tools(ui, tools, desk);
            parts.strip.show(ui, strip, 0, desk);
        } else {
            parts.campaign.show(ui, rest, campaign::PAGE, desk);
        }
        if let Some(dock) = dock {
            self.dock(ui, dock, desk, parts);
        }
        ui.paint.down(side.x, side.y, side.h, look.line);
        let mut inner = side;
        inner.left(1.0);
        ui.paint.clip(inner);
        if desk.page == Page::Map {
            parts.column.show(ui, inner, 0, desk);
        } else {
            parts.campaign.show(ui, inner, campaign::SIDE, desk);
        }
        ui.paint.unclip();
    }

    fn title(&mut self, ui: &mut Ui, window: Option<&mut Window>, bar: Area, desk: &Desk) {
        let look = ui.look();
        ui.paint.fill(bar, look.title);
        ui.paint.icon("quarry", 6.0, 3.0, 255);
        let words = Frame::words(desk);
        ui.say_in(area(28.0, 3.0, bar.w - 180.0, 16.0), &words, look.ink);
        if let Some(window) = window {
            self.grips(ui, window, &words, TITLE, 47.0, vec![]);
        }
    }

    fn words(desk: &Desk) -> String {
        let facts = &desk.facts;
        let star = if facts.unsaved { "*" } else { "" };
        match (facts.opened, facts.map && desk.page == Page::Map) {
            (false, _) => "Quarry".into(),
            (true, false) => format!("{}{star} - Quarry", facts.campaign_title),
            (true, true) => format!(
                "{}{star} - {} - Quarry",
                facts.map_title, facts.campaign_title
            ),
        }
    }

    fn grips(
        &mut self,
        ui: &mut Ui,
        window: &mut Window,
        words: &str,
        high: f32,
        each: f32,
        mut holes: Vec<[f32; 4]>,
    ) {
        let look = ui.look();
        window.title(words);
        let skin = look.skin;
        let end = if skin.is_some() { 4.0 } else { 0.0 };
        let left = ui.size[0] - (each * 3.0).min(140.0) - end;
        let free = area(0.0, 0.0, left, high);
        let touch = ui.touch("window.title", free);
        if touch.twice || !window.is_spread() && touch.press == Some(Button::Left) {
            window.toggle_full();
        }
        let y = high / 2.0;
        for (i, name) in ["small", "full", "close"].iter().enumerate() {
            let box_ = area(left + i as f32 * each, 0.0, each, high);
            holes.push([box_.x, box_.y, box_.w, box_.h]);
            let touch = ui.touch(&format!("window.{name}"), box_);
            let bad = i == 2 && touch.over;
            if let Some(skin) = skin {
                docked::cap(ui, skin, i, box_, touch.over);
            } else if touch.over {
                ui.paint
                    .fill(box_, if bad { view::FAULT } else { look.ground2 });
            }
            let ink = if bad {
                crate::look::rgb(0xff_ff_ff)
            } else {
                look.ink
            };
            match i {
                _ if skin.is_some() => {}
                0 => ui.paint.across(box_.x + 18.0, y, 10.0, ink),
                1 => ui
                    .paint
                    .frame(area(box_.x + 18.0, y - 5.0, 10.0, 10.0), ink),
                _ => {
                    let (x, y) = (box_.x + 18.0, y - 5.0);
                    ui.paint.line([x, y], [x + 10.0, y + 10.0], 1.0, ink);
                    ui.paint.line([x + 10.0, y], [x, y + 10.0], 1.0, ink);
                }
            }
            if touch.click {
                match i {
                    0 => window.minimise(),
                    1 => window.toggle_full(),
                    _ => self.leave(Next::Quit, ui),
                }
            }
        }
        let (points, dots) = window.size();
        let per = dots[0] as f32 / points[0].max(1) as f32 / ui.paint.scale();
        let free = ui.is_free();
        window.hold(if free { high } else { 0.0 }, &holes, per, 5.0);
    }

    fn bar(&mut self, ui: &mut Ui, bar: Area, desk: &mut Desk) {
        let look = ui.look();
        let mut row = Bar {
            ui,
            desk,
            x: 4.0,
            y: bar.y + 2.0,
        };
        if row.desk.page == Page::Map {
            row.icon(Do::Grid);
            row.icon(Do::Snap);
            row.snap();
            if row.desk.facts.opened || row.desk.sample {
                row.size();
            }
            row.icon(Do::Lock);
            row.line();
        }
        row.icon(Do::Undo);
        row.icon(Do::Redo);
        if row.desk.page == Page::Map {
            for group in [
                &[Do::Turn, Do::Hide, Do::ShowAll][..],
                &[Do::Go, Do::One, Do::Height],
            ] {
                row.line();
                for id in group {
                    row.icon(*id);
                }
            }
        }
        if row.desk.page == Page::Map && !row.desk.sample {
            let locked = row.desk.doc.locked();
            let id = if locked { Do::Unlock } else { Do::Freeze };
            let words = if row.desk.doc.only_things() {
                "Things only"
            } else if locked {
                "Locked"
            } else {
                "Lock"
            };
            let box_ = area(row.x + 4.0, row.y, row.ui.whole(words) + 16.0, 22.0);
            if row
                .ui
                .button("bar.lock", box_, words, commands::of(id).can(row.desk))
            {
                row.desk.order(id);
            }
            row.desk.hint(row.ui, "bar.lock", box_, id, Side::Below);
        }
        let y = bar.y;
        let play = bar.w - 80.0;
        let whole = area(play, y + 3.0, 74.0, 22.0);
        let runs = commands::of(Do::StopPlay).can(desk);
        let id = if runs { Do::StopPlay } else { Do::Play };
        let (icon, words) = if runs {
            ("stop", "Stop")
        } else {
            ("play", "Play")
        };
        let (mut go, live) = (whole, commands::of(id).can(desk));
        let more = go.right(17.0);
        let touch = if live {
            ui.touch("map.play", go)
        } else {
            Default::default()
        };
        let open = ui.touch("play.more", more);
        for (box_, touch) in [(go, touch), (more, open)] {
            let hot = touch.over;
            let ground = if hot { look.changed } else { look.field };
            ui.paint.fill(box_, ground);
        }
        ui.paint.frame(whole, look.line2);
        ui.paint
            .icon(icon, play + 8.0, y + 6.0, if live { 255 } else { 84 });
        ui.bold(
            [play + 29.0, y + 6.0],
            words,
            if live { look.ink } else { look.dim },
        );
        ui.paint.down(more.x + 1.0, y + 6.0, 16.0, look.line);
        ui.arrow_down(more.x + 5.0, y + 12.0, look.edge);
        desk.hint(ui, "map.play", go, id, Side::Below);
        ui.hint(
            "play.more",
            more,
            "Play options and difficulty",
            "",
            Side::Below,
        );
        if touch.click {
            desk.order(id);
        }
        if open.press == Some(Button::Left) {
            let first = [Do::Play, Do::PlayStart];
            ui.open_popup("commands", whole, Frame::plays(first, desk), 0);
        }
        let facts = &desk.facts;
        let (icon, count) = match (facts.errors, facts.warnings) {
            (0, 0) if desk.live.is_checked(&desk.doc) => ("tick", String::new()),
            (0, 0) => ("look", String::new()),
            (0, n) => ("warn", n.to_string()),
            (e, n) => ("err", (e + n).to_string()),
        };
        let inset = if count.is_empty() { 7.0 } else { 0.0 };
        let box_ = area(play - 50.0 + inset, y + 2.0, 38.0 - inset * 2.0, 24.0);
        let touch = ui.touch("view.problems", box_);
        if desk.pane == Some(Pane::Problems) {
            ui.paint.fill(box_, look.on);
            ui.paint.frame(box_, look.on_line);
        } else if touch.over {
            ui.paint.frame(box_, look.on_line);
        }
        ui.paint.icon(icon, box_.x + 4.0, y + 6.0, 255);
        ui.say([play - 26.0, y + 6.0], &count, look.ink);
        desk.hint(ui, "view.problems", box_, Do::Problems, Side::Below);
        if touch.click {
            desk.order(Do::Problems);
        }
        ui.paint.down(play - 57.0, y + 5.0, 18.0, look.line);
        ui.paint.down(play - 90.0, y + 5.0, 18.0, look.line);
        for (id, x) in [(Do::Save, play - 84.0), (Do::Campaign, play - 118.0)] {
            let command = commands::of(id);
            let box_ = area(x, y + 2.0, 24.0, 24.0);
            let (on, live) = (command.on(desk), command.can(desk));
            let click = if live && id == Do::Save && !desk.facts.unsaved {
                ui.pale_button(command.word, box_, command.icon)
            } else {
                ui.icon_button(command.word, box_, command.icon, on, live)
            };
            if click {
                desk.order(id);
            }
            desk.hint(ui, command.word, box_, id, Side::Below);
        }
    }

    fn plays(first: [Do; 2], desk: &Desk) -> Vec<Row> {
        let [a, b] = first;
        let mut rows = commands::some(&[a, b, Do::PlayCampaign, Do::StopPlay], desk);
        rows.push(Row::bar());
        rows.push(commands::difficulty(desk));
        rows.push(commands::gifts(desk));
        rows
    }

    fn tools(&mut self, ui: &mut Ui, room: Area, desk: &mut Desk) {
        let look = ui.look();
        let mut y = room.y + 5.0;
        for (i, group) in TOOLS.iter().enumerate() {
            if i > 0 {
                ui.paint.across(6.0, y + 3.0, 28.0, look.line);
                y += 8.0;
            }
            for (tool, id, icon) in *group {
                let box_ = area(room.x + 2.0, y, 36.0, 33.0);
                let word = commands::of(*id).word;
                let touch = ui.touch(word, box_);
                if *tool == desk.tool || touch.held.is_some() {
                    ui.paint.fill(box_, look.on);
                    ui.paint.frame(box_, look.on_line);
                } else if touch.over {
                    ui.paint.frame(box_, look.on_line);
                }
                ui.paint.icon(icon, room.x + 7.0, y + 4.0, 255);
                desk.hint(ui, word, box_, *id, Side::Right);
                if touch.click {
                    desk.order(*id);
                }
                y += 34.0;
            }
        }
    }

    fn views(&mut self, ui: &mut Ui, whole: Area, desk: &mut Desk, parts: &mut Parts) {
        let rooms = rooms(whole, desk);
        let both = match (rooms.across, rooms.down) {
            (Some(a), Some(b)) if a.h > whole.h - 1.0 => Some(area(a.x, b.y, GAP, GAP)),
            _ => None,
        };
        let mut shape = None;
        let list = [
            ("split.both", both),
            ("split.across", rooms.across),
            ("split.down", rooms.down),
        ];
        for (i, (name, gap)) in list.into_iter().enumerate() {
            let Some(gap) = gap else {
                continue;
            };
            let touch = ui.touch(name, gap);
            if touch.over || touch.held.is_some() {
                shape.get_or_insert([Shape::Move, Shape::Across, Shape::Down][i]);
            }
            if touch.held == Some(Button::Left) {
                let spot = [0, 1].map(|k| {
                    let (from, long) = if k == 0 {
                        (whole.x, whole.w)
                    } else {
                        (whole.y, whole.h)
                    };
                    ((ui.mouse[k] - from) / long.max(1.0)).clamp(0.12, 0.88)
                });
                for (k, part) in spot.into_iter().enumerate() {
                    if i == 0 || i == k + 1 {
                        desk.split[k] = part;
                    }
                }
            }
            if touch.twice {
                desk.split = [0.5; 2];
            }
        }
        if !rooms.views.iter().any(|v| v.0 == desk.active) {
            desk.active = rooms.views[0].0;
        }
        self.under = None;
        for (slot, room) in rooms.views {
            let kind = desk.views[slot];
            let layer = ui.paint.layer(1);
            let label = format!("view.{}.name", slot + 1);
            ui.view_name(&label, [room.x, room.y], kind.name(), || {
                Frame::kinds(kind, desk)
            });
            ui.paint.layer(layer);
            if let Some(i) = ui.picked(&label) {
                match Kind::ALL.get(i) {
                    Some(next) => {
                        let other = desk.views.iter().position(|v| v == next).unwrap_or(slot);
                        desk.views.swap(slot, other);
                    }
                    None => desk.orders.extend(commands::at(i - 100)),
                }
                desk.active = slot;
            }
            if ui.over(room) {
                self.under = Some(slot);
            }
            let kind = desk.views[slot];
            let part: &mut dyn Part = if kind == Kind::Space {
                &mut parts.space
            } else {
                &mut parts.flat
            };
            ui.paint.clip(room);
            part.show(ui, room, slot, desk);
            ui.paint.unclip();
            if desk.active == slot {
                ui.paint.frame(room, view::ACTIVE);
            }
        }
        if let Some(room) = rooms.script {
            self.script(ui, room, desk, parts);
        }
        if let Some(shape) = shape {
            ui.cursor = shape;
        }
    }

    fn kinds(kind: Kind, desk: &Desk) -> Vec<Row> {
        let names = Kind::ALL.iter().enumerate();
        let mut rows: Vec<Row> = names
            .map(|(i, k)| Row {
                mark: *k == kind,
                ..Row::new(k.name(), i)
            })
            .collect();
        rows.push(Row::bar());
        let more = if kind == Kind::Space {
            [Do::One, Do::Grid3, Do::Arrows]
        } else {
            [Do::One, Do::Grid, Do::Snap]
        };
        for mut row in commands::some(&more, desk) {
            row.tag += 100;
            rows.push(row);
        }
        rows
    }

    fn script(&mut self, ui: &mut Ui, room: Area, desk: &mut Desk, parts: &mut Parts) {
        if desk.script.rules && !desk.sample {
            ui.paint.clip(room);
            parts.script.show(ui, room, 0, desk);
            ui.paint.unclip();
            return;
        }
        let look = ui.look();
        let mut rest = room;
        let classic = look.is_classic();
        let whole = rest.top(25.0);
        ui.paint.fill(whole, look.ground);
        ui.paint.clip(whole);
        let short = whole.w < 420.0;
        let tabs = ["This thing", "This map", "Whole mod"];
        if let Some(tab) = ui.tabs("script", whole, &tabs, desk.script.tab, true) {
            desk.script.tab = tab;
        }
        let down = ((whole.h - 24.0) / 2.0).floor();
        let head = area(whole.x, whole.y + down, whole.w, 25.0);
        let mut x = head.x + 6.0;
        for words in tabs {
            x += ui.whole(words) + 18.0;
        }
        x += if short { 4.0 } else { 24.0 };
        for id in [Do::ScriptName, Do::ScriptPlace] {
            let command = commands::of(id);
            let wide = if short {
                24.0
            } else {
                ui.whole(command.name) + 28.0
            };
            let box_ = area(x, head.y + 2.0, wide, 20.0);
            let touch = ui.touch(command.word, box_);
            if touch.over {
                ui.paint.frame(box_, look.on_line);
            }
            ui.paint.icon(command.icon, x + 4.0, head.y + 4.0, 255);
            if !short {
                ui.say([x + 22.0, head.y + 5.0], command.name, look.ink);
            }
            let words = NEXT[usize::from(id != Do::ScriptName)];
            ui.hint(command.word, box_, words, "", Side::Below);
            if touch.click {
                desk.order(id);
            }
            x += if short { 24.0 } else { wide + 6.0 };
        }
        let mut right = head;
        for (word, icon, id) in [
            ("script.close", "x", None),
            ("script.wide", "wide", Some(Do::ScriptWide)),
            ("script.out", "out", Some(Do::ScriptOut)),
        ] {
            if !classic && id != Some(Do::ScriptOut)
                || right.x + right.w - 24.0 < x && id == Some(Do::ScriptOut)
            {
                continue;
            }
            let box_ = area(right.right(24.0).x, head.y + 1.0, 24.0, 22.0);
            let on = id.is_some_and(|id| commands::of(id).on(desk));
            if ui.icon_button(word, box_, icon, on, true) {
                desk.order(id.unwrap_or(Do::Script));
            }
            let words = id.map_or("Close", |id| commands::of(id).name);
            ui.hint(word, box_, words, "", Side::Below);
        }
        let wide = ui.wide(&desk.script.file);
        let at = right.x + right.w - wide - 7.0;
        if at > x + 8.0 {
            ui.say([at, head.y + 5.0], &desk.script.file, look.dim);
        }
        ui.paint.unclip();
        if !classic {
            ui.paint.clip(rest);
            parts.script.show(ui, rest, 0, desk);
            ui.paint.unclip();
            return;
        }
        let most = if desk.log.lines.is_empty() {
            47.0
        } else {
            90.0
        };
        let high = (rest.h * 0.3).min(most);
        let log = rest.bottom(high);
        let line = rest.bottom(20.0);
        ui.paint.clip(rest);
        parts.script.show(ui, rest, 0, desk);
        ui.paint.unclip();
        ui.paint.fill(line, look.ground);
        ui.paint.across(line.x, line.y, line.w, look.line2);
        let words = if desk.log.run.is_empty() {
            "Last run"
        } else {
            &desk.log.run
        };
        ui.say([line.x + 8.0, line.y + 2.0], words, look.ink);
        let after = line.x + 28.0 + ui.whole(words);
        ui.say([after, line.y + 2.0], &desk.log.level, look.dim);
        ui.paint.clip(log);
        parts.log.show(ui, log, log::SCRIPTS, desk);
        ui.paint.unclip();
    }

    fn dock(&mut self, ui: &mut Ui, room: Area, desk: &mut Desk, parts: &mut Parts) {
        let look = ui.look();
        let pull = ui.touch("split.dock", area(room.x, room.y - 2.0, room.w, 4.0));
        let mut rest = room;
        let whole = rest.top(HEAD);
        ui.paint.fill(whole, look.ground);
        ui.paint.across(whole.x, whole.y, whole.w, look.line2);
        let page = usize::from(desk.pane == Some(Pane::Log));
        if let Some(tab) = ui.tabs("dock", whole, &["Problems", "Log"], page, true) {
            desk.pane = Some([Pane::Problems, Pane::Log][tab]);
        }
        let about = if page == 0 {
            &desk.checks.about
        } else {
            &desk.log.run
        };
        let down = ((whole.h - HEAD) / 2.0).floor();
        ui.say([whole.x + 134.0, whole.y + 6.0 + down], about, look.dim);
        let box_ = area(whole.x + whole.w - 24.0, whole.y + 2.0 + down, 22.0, 22.0);
        if ui.icon_button("dock.close", box_, "x", false, true) {
            desk.pane = None;
        }
        ui.paint.clip(rest);
        if page == 0 {
            parts.checks.show(ui, rest, 0, desk);
        } else {
            parts.log.show(ui, rest, log::ALL, desk);
        }
        ui.paint.unclip();
        if pull.over || pull.held.is_some() {
            ui.cursor = Shape::Down;
        }
        if pull.held == Some(Button::Left) {
            desk.dock = (room.y + room.h - ui.mouse[1]).clamp(60.0, 600.0);
        }
    }

    fn status(&mut self, ui: &mut Ui, bar: Area, desk: &mut Desk) {
        let look = ui.look();
        let y = bar.y;
        ui.paint.fill(bar, look.ground);
        ui.paint.across(bar.x, y, bar.w, look.line2);
        let up = ui.touch("status.last", area(0.0, y + 1.0, 18.0, 19.0));
        let down = desk.pane.is_some();
        let (a, b) = if down {
            (y + 8.0, y + 13.0)
        } else {
            (y + 13.0, y + 8.0)
        };
        let tint = if up.over { look.on_line } else { look.edge };
        ui.paint.shape(&[[5.0, a], [14.0, a], [9.5, b]], tint);
        if up.click {
            match desk.pane {
                Some(_) => desk.pane = None,
                None => desk.pane = self.last.or(Some(Pane::Script)),
            }
        }
        if desk.pane.is_some() {
            self.last = desk.pane;
        }
        let words = [
            if desk.script.rules && desk.pane == Some(Pane::Script) {
                (Pane::Script, Do::Rules, "Rules", 18.0, 45.0, 24.0)
            } else {
                (Pane::Script, Do::Script, "Script", 18.0, 45.0, 24.0)
            },
            (Pane::Problems, Do::Problems, "Problems", 64.0, 63.0, 70.0),
            (Pane::Log, Do::Log, "Log", 128.0, 33.0, 134.0),
        ];
        for (pane, id, name, x, w, at) in words {
            let box_ = area(x, y + 1.0, w, 18.0);
            let key = format!("status.{}", name.to_lowercase());
            let touch = ui.touch(&key, box_);
            if desk.pane == Some(pane) && (pane != Pane::Script || desk.page == Page::Map) {
                ui.paint.fill(box_, look.on);
                ui.paint.frame(box_, look.on_line);
            } else if touch.over {
                ui.paint.frame(box_, look.on_line);
            }
            ui.say([at, y + 2.0], name, look.ink);
            desk.hint(ui, &key, box_, id, Side::Below);
            if touch.click {
                desk.order(id);
            }
        }
        for x in [63.0, 127.0] {
            ui.paint.down(x, y + 4.0, 13.0, look.line);
        }
        let hidden = desk.facts.hidden;
        let more = match (desk.status.more.is_empty(), hidden) {
            (true, 1..) => format!("{hidden} hidden"),
            _ => desk.status.more.clone(),
        };
        let status = &desk.status;
        let position = desk.script.position.as_deref();
        let said = if status.said.is_empty() {
            position.unwrap_or_else(|| desk.words())
        } else {
            desk.words()
        };
        let place = position
            .filter(|_| !status.said.is_empty())
            .unwrap_or(&status.place);
        let short = (164.0 + 430.0 + 190.0 + 170.0 + 96.0 + 90.0 - bar.w).max(0.0);
        let mut x = 164.0;
        let mut message = said;
        let short_name;
        let mut end = x + ui.whole(message) + 20.0;
        let mut choose_game = false;
        if desk.game.is_none()
            && !desk.sample
            && desk.light.part().is_none()
            && status.chosen.is_empty()
            && position.is_none()
        {
            let words = "Zortch was not found. Choose Tools, Folder of Zortch.";
            let wide = ui.whole(words) + 16.0;
            if end + wide > bar.w && message.starts_with("Opened ") {
                short_name = ui.fit(message, bar.w - x - wide - 20.0);
                message = &short_name;
                end = x + ui.whole(message) + 20.0;
            }
            let at = if message.is_empty() { x } else { end };
            if at + wide <= bar.w {
                let link = area(at, y + 1.0, wide, 18.0);
                let touch = ui.touch("status.game", link);
                if touch.over {
                    ui.paint.fill(link, look.changed);
                }
                ui.paint.down(at, y + 4.0, 13.0, look.line);
                ui.say([at + 8.0, y + 2.0], words, look.word);
                choose_game = touch.click;
                end = at + wide;
            }
        }
        let cells = [message, &status.chosen, place, &status.zoom, &more];
        for (words, wide) in
            cells
                .into_iter()
                .zip([(430.0 - short).max(60.0), 190.0, 170.0, 96.0, 400.0])
        {
            let first = x == 164.0;
            if !words.is_empty() && (first || x >= end) {
                let room = if first { (end - x).max(wide) } else { wide };
                ui.paint.down(x, y + 4.0, 13.0, look.line);
                ui.say_in(area(x + 8.0, y + 2.0, room - 12.0, 16.0), words, look.ink);
            }
            x += wide;
        }
        if choose_game {
            desk.order(Do::Game);
        }
        if let Some(part) = desk.light.part() {
            let mut rest = bar;
            let mut end = rest.right(300.0);
            ui.paint
                .fill(area(end.x, y + 1.0, end.w, end.h - 1.0), look.ground);
            let stop = end.right(56.0);
            let stop = area(stop.x, y + 1.0, 52.0, 18.0);
            if ui.button("light.stop", stop, "Stop", true) {
                if desk.play.state == crate::parts::play::State::Makes {
                    desk.order(Do::StopPlay);
                }
                desk.light.stops();
                desk.say("Stopped");
            }
            let words = format!("Light of the game, {:.0} %", part * 100.0);
            ui.say([end.x + 8.0, y + 2.0], &words, look.ink);
            let line = area(end.x + 124.0, y + 6.0, 112.0, 8.0);
            ui.paint.fill(line, look.field);
            ui.paint
                .fill(area(line.x, line.y, line.w * part, line.h), look.on_line);
            ui.paint.frame(line, look.line2);
        }
    }

    fn keys(&mut self, ui: &mut Ui, desk: &mut Desk) {
        if !ui.is_open("keys") {
            self.catches = false;
            return;
        }
        let look = ui.look();
        let high = (ui.size[1] - 60.0).min(640.0);
        let all: Vec<_> = commands::shown(desk).collect();
        ui.dialog("keys", "Keys", [484.0, high], |ui, mut room| {
            let mut foot = room.bottom(24.0);
            room.bottom(8.0);
            ui.paint.frame(room.shrink(-1.0), look.line2);
            ui.paint.fill(room, look.field);
            let list = List {
                high: 19.0,
                count: all.len(),
                chosen: Some(self.row),
                lined: true,
            };
            let catches = self.catches;
            let pick = ui.list("keys.list", room, &list, |ui, i, row, on| {
                ui.say([row.x + 8.0, row.y + 1.0], all[i].group(), look.dim);
                ui.say(
                    [row.x + 84.0, row.y + 1.0],
                    all[i].called(look.theme).trim_end_matches('.'),
                    look.ink,
                );
                let key = if on && catches {
                    "press a key"
                } else {
                    desk.key(all[i].id)
                };
                ui.say([row.x + 314.0, row.y + 1.0], key, look.ink);
            });
            if self.catches
                && let Some((code, mods)) = ui.any_key()
            {
                self.catches = false;
                if let Some(key) = keys::write(code, mods).filter(|_| code != keys::ESC) {
                    let id = all[self.row].id;
                    let before = all.iter().find(|c| c.id != id && desk.key(c.id) == key);
                    if let Some(before) = before {
                        desk.keys.insert(before.id, String::new());
                        let name = before.called(look.theme);
                        desk.say(&format!("{key} was the key for: {name}"));
                    }
                    desk.keys.insert(id, key);
                }
            }
            if let Some(pick) = pick {
                self.catches = pick.twice;
                self.row = pick.row;
            }
            let close = ui.button("keys.close", foot.right(80.0), "Close", true);
            if ui.button("keys.change", foot.left(90.0), "Change", true) {
                self.catches = true;
            }
            foot.left(8.0);
            if ui.button("keys.none", foot.left(80.0), "No key", true) {
                desk.keys.insert(all[self.row].id, String::new());
            }
            foot.left(8.0);
            if ui.button("keys.usual", foot.left(90.0), "All as before", true) {
                desk.keys.clear();
            }
            if close {
                ui.close("keys");
            }
        });
    }

    fn about(&mut self, ui: &mut Ui) {
        let look = ui.look();
        ui.dialog("about", "About", [360.0, 150.0], |ui, mut room| {
            let version = concat!(
                "Quarry ",
                env!("CARGO_PKG_VERSION"),
                ", the map editor of Nextural"
            );
            ui.say_in(room.top(18.0), version, look.ink);
            ui.say_in(
                room.top(18.0),
                "Not made by the makers of Zortch.",
                look.ink,
            );
            ui.say_in(
                room.top(18.0),
                "Licences: THIRD_PARTY_LICENSES.md",
                look.dim,
            );
            let mut foot = room.bottom(24.0);
            if ui.button("about.close", foot.right(80.0), "Close", true) {
                ui.close("about");
            }
        });
    }

    fn leave(&mut self, next: Next, ui: &mut Ui) {
        (self.next, self.asked) = (Some(next), false);
        ui.again();
    }

    pub fn quit(&mut self, ui: &mut Ui) {
        self.leave(Next::Quit, ui);
    }

    fn asks(&mut self, ui: &mut Ui, desk: &Desk) {
        if ui.is_open("question") {
            return;
        }
        if std::mem::replace(&mut self.asked, true) {
            self.next = None;
            return;
        }
        let name = if desk.facts.map {
            &desk.facts.map_title
        } else {
            &desk.facts.campaign_title
        };
        let words = format!("{name} has changes that are not saved.");
        ui.ask(
            "leave",
            "Save the changes?",
            &words,
            &["Save", "Do not save", "Cancel"],
        );
        ui.again();
    }

    fn leaves(&mut self, ui: &mut Ui, desk: &mut Desk) {
        for path in std::mem::take(&mut desk.dropped) {
            self.leave(Next::Open(path), ui);
        }
        match ui.answer("leave") {
            Some(0) => {
                desk.order(Do::Save);
                return;
            }
            Some(1) => desk.facts.unsaved = false,
            Some(_) => self.next = None,
            None => {}
        }
        if self.next.is_none() || !desk.orders.is_empty() {
            return;
        }
        if desk.facts.unsaved {
            self.asks(ui, desk);
            return;
        }
        match self.next.take() {
            Some(Next::Quit) => self.done = true,
            Some(Next::Order(id)) => desk.order(id),
            Some(Next::Open(path)) => desk.wanted.push(path),
            None => {}
        }
        ui.again();
    }

    fn picks(&mut self, ui: &mut Ui, desk: &mut Desk) {
        let picked = [ui.picked("menu"), ui.picked("commands")];
        for tag in picked.into_iter().flatten() {
            tagged(tag, desk);
            ui.again();
        }
    }

    fn shortcuts(&mut self, ui: &mut Ui, desk: &mut Desk) {
        for command in commands::ALL {
            let Some(key) = command.keys(desk).filter(|_| !command.waits(desk)) else {
                continue;
            };
            if ui.shortcut(key) && command.can(desk) {
                desk.order(command.id);
            }
        }
        if ui.key(keys::ESC).is_some() {
            desk.tool = Tool::Select;
        }
        if !desk.facts.map || desk.page != Page::Map || ui.is_held() {
            return;
        }
        for letter in (b'a'..=b'z').filter(|l| !b"wasdeqr".contains(l)) {
            if ui.key(letter.into()).is_some() {
                desk.say(&commands::silent(letter, desk));
            }
        }
    }

    fn orders(&mut self, ui: &mut Ui, desk: &mut Desk, parts: &mut Parts, files: &mut Files) {
        for id in std::mem::take(&mut desk.orders) {
            ui.again();
            let command = commands::of(id);
            if !command.can(desk) {
                continue;
            }
            let leaves = matches!(id, Do::New | Do::FirstMap | Do::Open | Do::Close);
            let stays = id == Do::FirstMap && desk.tour.stays(desk);
            if leaves && !stays && desk.facts.unsaved {
                self.leave(Next::Order(id), ui);
                continue;
            }
            let mut taken = false;
            for part in parts.all() {
                taken |= part.order(id, ui, desk, files);
                if taken {
                    break;
                }
            }
            if !taken && !self.own(id, ui, desk) {
                desk.say(&format!(
                    "{}: not built yet",
                    command.name.trim_end_matches('.')
                ));
            }
            if id == Do::Save && desk.facts.unsaved {
                self.next = None;
            }
        }
    }

    fn own(&mut self, id: Do, ui: &mut Ui, desk: &mut Desk) -> bool {
        let turn =
            |pane: Pane, now: Option<Pane>| if now == Some(pane) { None } else { Some(pane) };
        match id {
            Do::Grid => desk.grid.on = !desk.grid.on,
            Do::Snap => desk.snap_to(match desk.snaps() {
                Snap::Off => desk.magnet.again,
                _ => Snap::Off,
            }),
            Do::SnapParts => desk.snap_to(Snap::Parts),
            Do::SnapBoth => desk.snap_to(Snap::Both),
            Do::Lock => desk.lock = !desk.lock,
            Do::Finer => desk.finer(-1),
            Do::Coarser => desk.finer(1),
            Do::Grid3 => desk.grid3 = !desk.grid3,
            Do::Arrows => desk.arrows = !desk.arrows,
            Do::Dark => desk.dark = !desk.dark,
            Do::One if desk.theme != Theme::Classic => docked::swap(self.under, desk),
            Do::One => {
                desk.large = if desk.large.is_some() {
                    None
                } else {
                    desk.active = self.under.unwrap_or(desk.active);
                    Some(desk.active)
                }
            }
            Do::Script => desk.pane = turn(Pane::Script, desk.pane),
            id if desk.theme != Theme::Classic && docked::own(id, ui, desk) => {}
            Do::Problems => desk.pane = turn(Pane::Problems, desk.pane),
            Do::Log => desk.pane = turn(Pane::Log, desk.pane),
            Do::ScriptWide => desk.wide_script = !desk.wide_script,
            Do::Campaign => {
                desk.page = if desk.page == Page::Campaign {
                    Page::Map
                } else {
                    Page::Campaign
                };
            }
            Do::Larger | Do::Smaller => {
                let by = if id == Do::Larger { 1.0 } else { -1.0 };
                desk.letters = ((desk.letters * 8.0).round() + by).clamp(6.0, 32.0) / 8.0;
                let words = format!("Letters {:.0} percent", desk.letters * 100.0);
                desk.say(&words);
            }
            Do::Reset => {
                let new = Desk::default();
                desk.views = new.views;
                (desk.active, desk.large, desk.layout) = (new.active, None, new.layout);
                (desk.split, desk.dock) = (new.split, new.dock);
                (desk.pane, desk.wide_script, desk.letters) = (None, false, 1.0);
                desk.windows = new.windows;
            }
            Do::Keys => ui.open_dialog("keys"),
            Do::HelpKeys => ui.open_dialog("page"),
            Do::About => ui.open_dialog("about"),
            Do::Close if !desk.facts.opened => {
                self.leave(Next::Quit, ui);
            }
            id => match Tool::of(id) {
                Some(tool) => desk.tool = tool,
                None => return false,
            },
        }
        true
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn whole() -> Area {
        area(40.0, 90.0, 1668.0, 970.0)
    }

    #[test]
    fn the_page_about_keys_has_every_key_and_no_other() {
        let page = include_str!("../../docs/editor/keys.md");
        let row = |(words, key): (&str, &str)| format!("| {words} | {key} |");
        let mouse = MOUSE.iter().flat_map(|(_, all)| *all);
        for one in mouse.map(|r| row(how(false, *r))) {
            assert!(page.lines().any(|l| l == one), "missing: {one}");
        }
        let keyed = commands::ALL.iter().filter(|c| !c.key.is_empty());
        let keyed = keyed.map(|c| row((c.called(Theme::Sandstone).trim_end_matches('.'), c.key)));
        let mut keyed: Vec<String> = keyed.collect();
        let own = page.split("## The keys").nth(1).unwrap();
        let own = own.split("### In the script window").next().unwrap();
        let head = |l: &&str| l.starts_with("| ") && !l.starts_with("| What") && !l.contains("---");
        let mut told: Vec<&str> = own.lines().filter(head).collect();
        keyed.sort();
        told.sort_unstable();
        assert_eq!(told, keyed);
    }

    #[test]
    fn four_views_stand_as_in_the_picture() {
        let rooms = rooms(whole(), &Desk::default());
        let want = [
            (0, area(40.0, 90.0, 832.0, 483.0)),
            (1, area(876.0, 90.0, 832.0, 483.0)),
            (2, area(40.0, 577.0, 832.0, 483.0)),
            (3, area(876.0, 577.0, 832.0, 483.0)),
        ];
        assert_eq!(rooms.views, want);
        assert!(rooms.script.is_none());
    }

    #[test]
    fn the_script_takes_the_lower_left_view_or_the_whole_width() {
        let mut desk = Desk {
            pane: Some(Pane::Script),
            ..Desk::default()
        };
        let some = rooms(whole(), &desk);
        assert_eq!(some.script, Some(area(40.0, 577.0, 832.0, 483.0)));
        assert_eq!(
            some.views.iter().map(|v| v.0).collect::<Vec<_>>(),
            [0, 1, 3]
        );
        desk.wide_script = true;
        let some = rooms(whole(), &desk);
        assert_eq!(some.script, Some(area(40.0, 577.0, 1668.0, 483.0)));
        assert_eq!(some.views.len(), 2);
        desk.large = Some(3);
        assert_eq!(
            rooms(whole(), &desk).views,
            [(3, area(40.0, 90.0, 1668.0, 483.0))]
        );
    }
}
