use super::Frame;
use crate::commands::{self, Do, MENUS};
use crate::desk::{DOCK, Desk, GRIDS, Kind, Page, Pane, See, Tool};
use crate::look::{Skin, Tint, view};
use crate::paint::{Area, area};
use crate::parts::{Part, Parts, campaign, checks, column, log, shelf, toolbox};
use crate::plan::kinds::Group;
use crate::tools::draft::noun;
use crate::tools::magnet::Snap;
use crate::ui::{Field, HEAD, Row, Side, Tab, Ui};
use crate::window::Window;

pub const TITLE: f32 = 27.0;
pub const CAP: f32 = 24.0;
const MENU: f32 = 21.0;
const BAR: f32 = 27.0;
const STRIP: f32 = 25.0;
const TABS: f32 = 24.0;
const LOW: f32 = 22.0;
const STATUS: f32 = 22.0;
const GAP: f32 = 4.0;
const EXPLAIN: f32 = 58.0;
const NARROW: f32 = 1000.0;
const SHORT: f32 = 640.0;

#[derive(Default)]
pub struct Before {
    opened: bool,
    map: Option<String>,
    page: Page,
    script: bool,
    picks: u64,
}

#[derive(Clone, Copy)]
enum Piece {
    Icon(Do),
    Cut,
    Size,
    Magnet,
    Run,
    How,
}

const BANDS: [&[Piece]; 5] = [
    &[
        Piece::Icon(Do::New),
        Piece::Icon(Do::Open),
        Piece::Icon(Do::Save),
        Piece::Cut,
        Piece::Icon(Do::Undo),
        Piece::Icon(Do::Redo),
        Piece::Cut,
        Piece::Icon(Do::Cut),
        Piece::Icon(Do::Copy),
        Piece::Icon(Do::Paste),
        Piece::Icon(Do::Delete),
    ],
    &[
        Piece::Icon(Do::Grid),
        Piece::Size,
        Piece::Icon(Do::Snap),
        Piece::Magnet,
        Piece::Icon(Do::Lock),
    ],
    &[
        Piece::Icon(Do::Move),
        Piece::Icon(Do::Spin),
        Piece::Icon(Do::Scale),
    ],
    &[Piece::Run, Piece::How, Piece::Icon(Do::StopPlay)],
    &[
        Piece::Icon(Do::Turn),
        Piece::Icon(Do::FlipAcross),
        Piece::Icon(Do::FlipDeep),
        Piece::Cut,
        Piece::Icon(Do::Go),
        Piece::Icon(Do::Hide),
        Piece::Icon(Do::ShowAll),
        Piece::Icon(Do::Freeze),
    ],
];

impl Piece {
    fn wide(self) -> f32 {
        match self {
            Piece::Icon(_) | Piece::Run => 23.0,
            Piece::Cut => 8.0,
            Piece::Size => 56.0,
            Piece::Magnet => 122.0,
            Piece::How => 126.0,
        }
    }
}

fn wide(band: &[Piece]) -> f32 {
    band.iter().map(|p| p.wide()).sum::<f32>() + 16.0
}

pub fn is_bare(desk: &Desk) -> bool {
    !desk.facts.opened && !desk.sample
}

pub fn is_start(desk: &Desk) -> bool {
    desk.windows.start || is_bare(desk)
}

fn is_script(desk: &Desk) -> bool {
    !is_start(desk) && desk.page == Page::Map && desk.pane == Some(Pane::Script)
}

pub struct Docks {
    pub left: Option<Area>,
    pub right: Option<Area>,
    pub one: Option<Area>,
    pub middle: Area,
    pub dock: Option<Area>,
    pub row: Area,
}

pub fn is_folded(size: [f32; 2]) -> bool {
    size[0] < NARROW || size[1] < SHORT
}

pub fn docks(whole: Area, size: [f32; 2], desk: &Desk) -> Docks {
    let windows = &desk.windows;
    let mut rest = whole;
    let bare = is_bare(desk);
    let tools = windows.toolbox && desk.page == Page::Map && !is_start(desk);
    let side = (windows.explorer || windows.properties) && !(bare && is_folded(size));
    let mut out = Docks {
        left: None,
        right: None,
        one: None,
        middle: whole,
        dock: None,
        row: Area::default(),
    };
    let usual = match size[0] {
        1400.0.. => [208.0, 292.0],
        1200.0.. => [192.0, 264.0],
        _ => [176.0, 240.0],
    };
    let widths = [0, 1].map(|i| {
        let wide = windows.wide[i].unwrap_or(usual[i]);
        wide.clamp(150.0, (size[0] * 0.35).max(150.0)).round()
    });
    if is_folded(size) {
        if tools || side {
            out.one = Some(rest.right(widths[1].min(230.0)));
            rest.right(GAP);
        }
    } else {
        if tools {
            out.left = Some(rest.left(widths[0]));
            rest.left(GAP);
        }
        if side {
            out.right = Some(rest.right(widths[1]));
            rest.right(GAP);
        }
    }
    if !bare {
        out.row = rest.bottom(LOW);
        let open = windows.dock.unwrap_or(size[1] >= 860.0);
        if open {
            let high = desk.dock.max(110.0).min((rest.h - 200.0).max(80.0));
            out.dock = Some(rest.bottom(high.round()));
            rest.bottom(GAP);
        }
    }
    out.middle = rest;
    out
}

pub struct Views {
    pub all: Vec<(usize, Area)>,
    pub gap: Option<(Area, bool)>,
}

pub fn slot(desk: &Desk, kind: Kind) -> usize {
    desk.views.iter().position(|v| *v == kind).unwrap_or(0)
}

pub fn views(room: Area, desk: &Desk) -> Views {
    let one = |kind| Views {
        all: vec![(slot(desk, kind), room)],
        gap: None,
    };
    if desk.play.inside && desk.pane != Some(Pane::Script) {
        if !desk.play.split || room.w < 540. || room.h < 262. {
            return one(Kind::Space);
        }
        let width = (room.w - (room.h - 22.) * 4. / 3.).clamp(room.w * 0.25, room.w * 0.45);
        let [plan, _, game] = super::halves(room, width / room.w, true);
        return Views {
            all: vec![
                (slot(desk, Kind::Top), plan),
                (slot(desk, Kind::Space), game),
            ],
            gap: None,
        };
    }
    match desk.windows.see {
        See::Plan => one(Kind::Top),
        See::Space => one(Kind::Space),
        See::Front => one(Kind::Front),
        See::Side => one(Kind::Side),
        See::Split => {
            let beside = room.w > room.h * 1.25;
            let [a, gap, b] = super::halves(room, desk.windows.split, beside);
            let flat = slot(desk, desk.windows.flat);
            Views {
                all: vec![(flat, a), (slot(desk, Kind::Space), b)],
                gap: Some((gap, beside)),
            }
        }
        See::Four => {
            let [top, _, low] = super::halves(room, 0.5, false);
            let mut all = vec![];
            let kinds = [[Kind::Top, Kind::Space], [Kind::Front, Kind::Side]];
            for (half, kinds) in [top, low].into_iter().zip(kinds) {
                let [a, _, b] = super::halves(half, 0.5, true);
                all.extend([(slot(desk, kinds[0]), a), (slot(desk, kinds[1]), b)]);
            }
            Views { all, gap: None }
        }
    }
}

fn see_of(kind: Kind) -> See {
    match kind {
        Kind::Space => See::Space,
        Kind::Top => See::Plan,
        Kind::Front => See::Front,
        Kind::Side => See::Side,
    }
}

pub fn swap(under: Option<usize>, desk: &mut Desk) {
    let windows = &mut desk.windows;
    windows.see = match windows.see {
        See::Split | See::Four => {
            let slot = under.unwrap_or(desk.active).min(3);
            see_of(desk.views[slot])
        }
        _ => See::Split,
    };
}

pub fn own(id: Do, ui: &mut Ui, desk: &mut Desk) -> bool {
    let is_shown = desk.is_shown(Pane::Problems) || desk.is_shown(Pane::Log);
    let windows = &mut desk.windows;
    let tab = match id {
        Do::Problems => 0,
        Do::Log => 1,
        Do::Output => 2,
        Do::MapProperties => {
            windows.properties = true;
            windows.front = 2;
            desk.column.tab = 1;
            fronts(Doc::Map, desk);
            ui.shut.remove("values.light");
            ui.reveal("values.map", 0.0, 0.0, 0.0);
            return true;
        }
        Do::Toolbox | Do::Explorer | Do::Properties => {
            let (open, at) = match id {
                Do::Toolbox => (&mut windows.toolbox, 0),
                Do::Explorer => (&mut windows.explorer, 1),
                _ => (&mut windows.properties, 2),
            };
            *open = !*open;
            if *open {
                windows.front = at;
            }
            return true;
        }
        Do::StartPage => {
            windows.start = !windows.start;
            return true;
        }
        _ => return false,
    };
    let here = is_shown && windows.tab == tab;
    windows.dock = Some(!here);
    windows.tab = tab;
    true
}

fn sorts(before: &mut Before, desk: &mut Desk) {
    let map = desk.doc.map().map(str::to_owned);
    if let Some(pane @ (Pane::Problems | Pane::Log)) = desk.pane {
        desk.windows.dock = Some(true);
        desk.windows.tab = usize::from(pane == Pane::Log);
        desk.pane = before.script.then_some(Pane::Script);
    }
    let script = desk.pane == Some(Pane::Script);
    let opened = desk.facts.opened;
    let chosen = desk.doc.chosen().len();
    let windows = &mut desk.windows;
    if opened && (!before.opened || map != before.map)
        || script && !before.script
        || desk.page != before.page
    {
        windows.start = false;
    }
    let picks = desk.doc.picks();
    let picked = picks != before.picks && chosen > 0 && desk.tool == Tool::Select;
    let shares = desk.page == Page::Publish && before.page != Page::Publish;
    if picked && windows.front == 0 || shares {
        windows.front = 2;
    }
    if !opened && before.opened {
        windows.docs = [true, false, false];
    }
    windows.docs[0] |= !opened || windows.start;
    if script && !before.script && chosen == 0 {
        desk.script.tab = desk.script.tab.max(1);
    }
    windows.docs[1] |= script;
    windows.docs[2] |= desk.page != Page::Map;
    *before = Before {
        opened,
        map,
        page: desk.page,
        script,
        picks,
    };
}

pub fn show(
    frame: &mut Frame,
    ui: &mut Ui,
    window: Option<&mut Window>,
    desk: &mut Desk,
    parts: &mut Parts,
) {
    let look = ui.look();
    let Some(skin) = look.skin else {
        return;
    };
    sorts(&mut frame.before, desk);
    let mut rest = area(0.0, 0.0, ui.size[0], ui.size[1]);
    let free = window.as_ref().is_none_or(|w| !w.full());
    title(frame, ui, window, rest.top(TITLE), desk);
    if free {
        for side in [rest.left(3.0), rest.right(3.0), rest.bottom(3.0)] {
            ui.paint.fill(side, skin.rim);
        }
        let whole = area(0.0, 0.0, ui.size[0], ui.size[1]);
        ui.paint.edge(whole, skin.frame);
    }
    let menu = rest.top(MENU);
    ui.slab(menu, &skin.menu);
    let heads = area(menu.x + 3.0, menu.y, menu.w - 3.0, menu.h);
    ui.menu("menu", heads, &MENUS, |i| {
        commands::rows(super::HEADS[i], desk)
    });
    bars(ui, rest.top(BAR), desk);
    let map = desk.page == Page::Map && !is_start(desk);
    if map {
        strip(ui, rest.top(STRIP), desk, parts);
    }
    status(ui, rest.bottom(STATUS), desk);
    rest.top(2.0);
    rest.bottom(1.0);
    rest.left(2.0);
    rest.right(2.0);
    let docks = docks(rest, ui.size, desk);
    around(ui, rest.shrink(-2.0), docks.middle, skin.gutter);
    desk.ready = false;
    if let Some(room) = docks.left {
        toolbox(ui, room, desk, parts);
        let gap = area(room.x + room.w, room.y, GAP, room.h);
        let by = ui.split("split.toolbox", gap, true);
        if by != 0.0 {
            desk.windows.wide[0] = Some((room.w + by).clamp(150.0, 460.0));
        }
    }
    if let Some(room) = docks.right {
        let gap = area(room.x - GAP, room.y, GAP, room.h);
        let by = ui.split("split.side", gap, true);
        if by != 0.0 {
            desk.windows.wide[1] = Some((room.w - by).clamp(150.0, 520.0));
        }
        side(ui, room, desk, parts);
    }
    if let Some(room) = docks.one {
        one(ui, room, desk, parts);
    }
    document(frame, ui, docks.middle, desk, parts);
    if let Some(room) = docks.dock {
        dock(ui, room, desk, parts);
        let gap = area(room.x, room.y - GAP, room.w, GAP);
        let by = ui.split("split.dock", gap, false);
        if by != 0.0 {
            desk.dock = (room.h - by).clamp(80.0, 600.0);
        }
    }
    if docks.row.h > 0.0 {
        dock_tabs(ui, docks.row, docks.dock.is_some(), desk);
    }
}

pub fn cap(ui: &mut Ui, skin: &Skin, i: usize, box_: Area, over: bool) {
    let slabs = if i == 2 { &skin.shut } else { &skin.caps };
    let slab = &slabs[usize::from(over)];
    let box_ = area(box_.x + 1.0, box_.y + 3.0, box_.w - 2.0, 21.0);
    ui.slab(box_, slab);
    let [x, y] = [box_.x + 6.0, box_.y + 6.0];
    match i {
        0 => ui.paint.fill(area(x, y + 7.0, 7.0, 3.0), slab.ink),
        1 => {
            ui.paint.frame(area(x, y, 10.0, 10.0), slab.ink);
            ui.paint.fill(area(x, y, 10.0, 3.0), slab.ink);
        }
        _ => {
            for by in [0.0, 1.0] {
                ui.cross([x + by, y + 0.5], 9.0, slab.ink);
            }
        }
    }
}

pub fn around(ui: &mut Ui, whole: Area, hole: Area, tint: Tint) {
    let mut rest = whole;
    let sides = [
        rest.left(hole.x - whole.x),
        rest.right(whole.x + whole.w - hole.x - hole.w),
        rest.top(hole.y - whole.y),
        rest.bottom(whole.y + whole.h - hole.y - hole.h),
    ];
    for side in sides {
        ui.paint.fill(side, tint);
    }
}

fn title(frame: &mut Frame, ui: &mut Ui, window: Option<&mut Window>, bar: Area, desk: &Desk) {
    let ink = ui.title(bar);
    ui.paint.icon("quarry", 7.0, bar.y + 6.0, 255);
    let words = Frame::words(desk);
    ui.bold_in(area(29.0, bar.y + 6.0, bar.w - 130.0, 16.0), &words, ink);
    if let Some(window) = window {
        frame.grips(ui, window, &words, TITLE, CAP, vec![]);
    }
}

fn bars(ui: &mut Ui, row: Area, desk: &mut Desk) {
    let Some(skin) = ui.skin() else {
        return;
    };
    ui.slab(row, &skin.shelf);
    let mut x = row.x + 2.0;
    for band in BANDS {
        let long = wide(band);
        if x + long > row.x + row.w {
            break;
        }
        let box_ = area(x, row.y + 1.0, long, row.h - 2.0);
        let mut at = ui.band(box_);
        for piece in band {
            let place = area(at, row.y + 2.0, piece.wide(), row.h - 4.0);
            piece_of(ui, *piece, place, desk);
            at += piece.wide();
        }
        x += long + 2.0;
    }
}

fn piece_of(ui: &mut Ui, piece: Piece, room: Area, desk: &mut Desk) {
    match piece {
        Piece::Cut => ui.cut_line(room.x + 3.0, room.y + 3.0, room.h - 6.0),
        Piece::Icon(id) => {
            let command = commands::of(id);
            let on = command.on(desk) && !matches!(id, Do::StopPlay);
            let live = command.can(desk);
            let icon = commands::picture(id);
            if ui.icon_button(command.word, room, icon, on, live) {
                desk.order(id);
            }
            desk.hint(ui, command.word, room, id, Side::Below);
        }
        Piece::Size => {
            let words = GRIDS.map(|g| g.to_string());
            let words = words.each_ref().map(String::as_str);
            let on = GRIDS.iter().position(|g| *g == desk.grid.size);
            let box_ = area(room.x + 1.0, room.y + 2.0, room.w - 4.0, 19.0);
            if let Some(i) = ui.drop_list("grid.size", box_, &words, on, &Field::default()) {
                desk.grid.size = GRIDS[i];
            }
            let keys = format!("{} {}", desk.key(Do::Finer), desk.key(Do::Coarser));
            ui.hint("grid.size", box_, "Grid size", &keys, Side::Below);
        }
        Piece::Magnet => {
            let words = Snap::ALL.map(Snap::name);
            let on = Snap::ALL.iter().position(|s| *s == desk.snaps());
            let box_ = area(room.x + 1.0, room.y + 2.0, room.w - 4.0, 19.0);
            if let Some(i) = ui.drop_list("snap.to", box_, &words, on, &Field::default()) {
                desk.snap_to(Snap::ALL[i]);
            }
            let says = "What things click to when they come close. Hold Ctrl to let go";
            ui.hint("snap.to", box_, says, "", Side::Below);
        }
        Piece::Run => {
            ui.name("play", area(room.x, room.y, room.w + 126.0, room.h));
            let id = runs(desk);
            let live = commands::of(Do::Play).can(desk);
            if ui.icon_button("map.play", room, "play", false, live) {
                desk.order(id);
            }
            if desk.play.resumes(&desk.doc) {
                ui.hint(
                    "map.play",
                    room,
                    "Play the changed map where the player stood",
                    resume_key(desk, id),
                    Side::Below,
                );
            } else {
                desk.hint(ui, "map.play", room, id, Side::Below);
            }
        }
        Piece::How => {
            let box_ = area(room.x + 1.0, room.y + 2.0, room.w - 4.0, 19.0);
            let shown = if desk.play.resumes(&desk.doc) {
                "From the player"
            } else if desk.windows.from_start {
                "From the start"
            } else {
                "From the camera"
            };
            ui.name("play.more", box_);
            let rows = || plays(desk);
            let pick = ui.drop_rows("play.how", box_, Some(shown), rows, &Field::default());
            ui.hint(
                "play.how",
                box_,
                "Choose where to play, the difficulty and what to carry",
                "",
                Side::Below,
            );
            match pick {
                Some(i @ 0..=2) => {
                    desk.play.from_player = i == 2;
                    if i != 2 {
                        desk.windows.from_start = i == 0;
                    }
                    ui.again();
                }
                Some(tag) => super::tagged(tag, desk),
                None => {}
            }
        }
    }
}

fn resume_key(desk: &Desk, id: Do) -> &str {
    desk.key(id)
}

#[test]
fn the_resume_hint_follows_the_play_key() {
    let mut desk = Desk::default();
    for key in ["F7", ""] {
        desk.keys.insert(Do::Play, key.into());
        assert_eq!(resume_key(&desk, Do::Play), key);
    }
}

pub fn runs(desk: &Desk) -> Do {
    if desk.windows.from_start && !desk.play.resumes(&desk.doc) {
        Do::PlayStart
    } else {
        Do::Play
    }
}

fn plays(desk: &Desk) -> Vec<Row> {
    let from = desk.windows.from_start;
    let player = desk.play.resumes(&desk.doc);
    let mut rows = vec![
        Row {
            mark: from && !player,
            name: "map.play-start",
            ..Row::new("From the start", 0)
        },
        Row {
            mark: !from && !player,
            name: "map.play",
            ..Row::new("From the camera", 1)
        },
        Row::bar(),
        commands::of(Do::PlayCampaign).row(desk),
        Row::bar(),
        commands::difficulty(desk),
        commands::gifts(desk),
        Row::bar(),
        Row {
            mark: desk.play.separate,
            name: "play.separate",
            ..Row::new("In a window of its own", super::SEPARATE)
        },
    ];
    if desk.play.can_try(&desk.doc) {
        rows.insert(
            2,
            Row {
                mark: player,
                name: "play.player",
                ..Row::new("From the player", 2)
            },
        );
    }
    rows
}

fn strip(ui: &mut Ui, row: Area, desk: &mut Desk, parts: &mut Parts) {
    let Some(skin) = ui.skin() else {
        return;
    };
    ui.slab(row, &skin.shelf);
    let band = area(row.x + 2.0, row.y, row.w - 4.0, row.h - 1.0);
    let mut at = ui.band(band);
    let line = toolbox::in_hand(desk);
    if let Some(line) = line {
        let box_ = area(at + 1.0, row.y + 3.0, 18.0, 18.0);
        toolbox::picture(ui, desk, line, box_);
    }
    let words = line.map_or("", |l| l.words);
    let name = area(at + 22.0, row.y + 4.0, 120.0, 16.0);
    ui.bold_in(name, words, skin.band.ink);
    at += 22.0 + ui.long_bold(words).min(120.0) + 6.0;
    ui.cut_line(at, row.y + 4.0, 16.0);
    let room = area(at + 2.0, row.y + 1.0, row.x + row.w - at - 4.0, 22.0);
    ui.paint.clip(row);
    parts.strip.show(ui, room, 0, desk);
    ui.paint.unclip();
}

fn toolbox(ui: &mut Ui, room: Area, desk: &mut Desk, parts: &mut Parts) {
    ui.name("toolbox", room);
    let mut rest = room;
    let on = desk.tool != Tool::Select;
    if ui.window_head("toolbox", rest.top(HEAD), "Toolbox", on) {
        desk.windows.toolbox = false;
    }
    ui.paint.clip(rest);
    if is_script(desk) && !desk.sample && !desk.script.rules {
        let high = parts.column.pieces_high().min(rest.h * 0.55).round();
        let mut own = rest.top(high + 23.0);
        let open = !desk.windows.folded.contains("script");
        if ui.group_head("toolbox.script", own.top(19.0), "Script", open) {
            if open {
                desk.windows.folded.insert("script");
            } else {
                desk.windows.folded.remove("script");
            }
            ui.again();
        }
        if open {
            ui.paint.fill(own, ui.look().ground);
            own.top(3.0);
            ui.paint.clip(own);
            parts.column.show(ui, own, column::PIECES, desk);
            ui.paint.unclip();
        } else {
            let more = high + 4.0;
            rest = area(rest.x, rest.y - more, rest.w, rest.h + more);
        }
    }
    parts.toolbox.show(ui, rest, 0, desk);
    ui.paint.unclip();
    edges(ui, room);
}

fn edges(ui: &mut Ui, room: Area) {
    if let Some(skin) = ui.skin() {
        ui.paint.edge(room, skin.pane);
    }
}

fn explorer(ui: &mut Ui, room: Area, desk: &mut Desk, parts: &mut Parts) {
    ui.name("explorer", room);
    let mut rest = room;
    let on = ui.has_focus("explorer.tree");
    if ui.window_head("explorer", rest.top(HEAD), "Map Explorer", on) {
        desk.windows.explorer = false;
    }
    ui.paint.clip(rest);
    parts.explorer.show(ui, rest, 0, desk);
    ui.paint.unclip();
    edges(ui, room);
}

fn properties(ui: &mut Ui, room: Area, desk: &mut Desk, parts: &mut Parts) {
    ui.name("properties", room);
    let mut rest = room;
    let look = ui.look();
    let skins = desk.page == Page::Map && !is_start(desk) && desk.tool == Tool::Texture;
    if desk.windows.textures != skins {
        desk.windows.textures = skins;
        desk.browser.begins = skins;
        desk.windows.front = if skins { 3 } else { desk.windows.front.min(2) };
    }
    let name = if skins && desk.windows.front == 3 {
        "Textures"
    } else {
        "Properties"
    };
    if ui.window_head("properties", rest.top(HEAD), name, false) {
        desk.windows.properties = false;
    }
    if skins {
        let row = rest.bottom(LOW);
        let tabs = [
            Tab::new("properties.tab", "Properties", "t.props"),
            Tab::new("textures", "Textures", "tex"),
        ];
        if let Some(skin) = ui.skin() {
            ui.slab(row, &skin.low_row);
        }
        let now = usize::from(desk.windows.front == 3);
        if let (Some(to), _) = ui.low_tabs(row, &tabs, Some(now)) {
            desk.windows.front = if to == 1 { 3 } else { 2 };
            ui.again();
        }
        if now == 1 {
            ui.paint.fill(rest, look.ground);
            ui.paint.clip(rest);
            parts.column.show(ui, rest, column::TEXTURES, desk);
            ui.paint.unclip();
            edges(ui, room);
            return;
        }
    }
    let map = desk.page == Page::Map && desk.facts.opened;
    let foot = (rest.h > 200.0).then(|| rest.bottom(EXPLAIN));
    ui.paint.fill(rest, look.ground);
    ui.paint.clip(rest);
    if map || desk.sample {
        parts.column.show(ui, rest, column::PROPERTIES, desk);
    } else {
        let row = rest.top(24.0);
        let box_ = area(row.x + 2.0, row.y + 2.0, row.w - 4.0, 20.0);
        ui.paint.fill(box_, look.field);
        ui.paint.frame(box_, look.line2);
        let words = desk.facts.campaign_title.clone();
        let line = area(box_.x + 5.0, box_.y + 2.0, box_.w - 8.0, 16.0);
        ui.say_in(line, &words, look.ink);
    }
    if !map && desk.facts.opened {
        parts.campaign.show(ui, rest, campaign::SIDE, desk);
    }
    ui.paint.unclip();
    if let Some(foot) = foot {
        explains(ui, foot, desk);
    }
    edges(ui, room);
}

fn explains(ui: &mut Ui, room: Area, desk: &mut Desk) {
    let Some(skin) = ui.skin() else {
        return;
    };
    ui.paint.fill(room, ui.look().ground);
    let box_ = area(room.x + 2.0, room.y + 3.0, room.w - 4.0, room.h - 5.0);
    ui.slab(box_, &skin.note);
    ui.name("properties.explain", box_);
    let (head, mut words) = ui.explains.clone().unwrap_or_else(|| about(desk));
    if !words.ends_with('.') {
        words.push('.');
    }
    let ink = skin.note.ink;
    let line = area(box_.x + 5.0, box_.y + 2.0, box_.w - 10.0, 16.0);
    ui.bold_in(line, &head, ink);
    let all = ui.wrap(&words, line.w);
    for (i, words) in all.iter().take(2).enumerate() {
        let mut words = words.clone();
        if i == 1 && all.len() > 2 {
            words = ui.fit(&format!("{words} {}", all[2..].join(" ")), line.w);
        }
        ui.say([line.x, line.y + 17.0 + i as f32 * 16.0], &words, ink);
    }
}

fn about(desk: &mut Desk) -> (String, String) {
    if !desk.facts.opened {
        let words = "What you choose in a map shows here, and you change it here.";
        return ("Properties".into(), words.into());
    }
    if desk.page != Page::Map {
        let words = match desk.page {
            Page::Publish => "Quarry checks every map and packs the mod into one file.",
            _ => "The titles and the order of its maps. Click a line to read what it is for.",
        };
        return (desk.facts.campaign_title.clone(), words.into());
    }
    if desk.column.tab == 1 {
        let words = "Change the light, sky and textures for the whole map.";
        return ("The whole map".into(), words.into());
    }
    if let Some((place, row)) = &desk.column.fresh {
        let words = "Change it here, or pull a white square. Enter keeps it, Esc drops it.";
        return (format!("New {}", noun(place.list, row)), words.into());
    }
    match desk.doc.chosen() {
        [place] => {
            let place = *place;
            let row = crate::plan::rows::row(desk.doc.plan(), &place);
            let kind = row.map_or("", |r| crate::plan::rows::word(r, "kind"));
            let words = match crate::plan::kinds::of(place.list, kind) {
                Some(kind) => {
                    let health = desk
                        .doc
                        .health_after(&desk.skins.library.files.data)
                        .get(kind.kind)
                        .copied();
                    let words = shelf::describe(kind, health);
                    match kind.group {
                        _ if words != kind.name => words,
                        Group::Weapons | Group::Pickups => {
                            format!("{words}. The player takes it by walking over it.")
                        }
                        _ => format!("{words}. Click a row to read what it is for."),
                    }
                }
                None => crate::plan::about::thing(place.list).into(),
            };
            (desk.title(&place), words)
        }
        [] => match desk.doc.chosen_sides().len() {
            0 => (
                "The whole map".into(),
                "Click something in the map to see its properties here.".into(),
            ),
            1 => (
                crate::tools::sides::title(desk),
                "Only this wall, floor or ceiling changes. Ctrl and a click take more.".into(),
            ),
            count => (
                format!("{count} sides"),
                "A change here goes to each of them.".into(),
            ),
        },
        _ => (
            "Several things".into(),
            "A change here goes to all of them.".into(),
        ),
    }
}

fn side(ui: &mut Ui, room: Area, desk: &mut Desk, parts: &mut Parts) {
    let shown = [desk.windows.explorer, desk.windows.properties];
    match shown {
        [true, true] => {
            let [top, gap, low] = super::halves(room, desk.windows.part, false);
            explorer(ui, top, desk, parts);
            let by = ui.split("split.explorer", gap, false);
            if by != 0.0 {
                let part = desk.windows.part + by / room.h.max(1.0);
                desk.windows.part = part.clamp(0.15, 0.8);
            }
            properties(ui, low, desk, parts);
        }
        [true, false] => explorer(ui, room, desk, parts),
        _ => properties(ui, room, desk, parts),
    }
}

fn one(ui: &mut Ui, room: Area, desk: &mut Desk, parts: &mut Parts) {
    let Some(skin) = ui.skin() else {
        return;
    };
    let tools = desk.windows.toolbox && desk.page == Page::Map && !is_start(desk);
    let shown = [tools, desk.windows.explorer, desk.windows.properties];
    let mut rest = room;
    let row = rest.bottom(LOW);
    ui.slab(row, &skin.low_row);
    let mut on = desk.windows.front.min(2);
    if !shown[on] {
        on = shown.iter().position(|s| *s).unwrap_or(2);
    }
    let short = ["Toolbox", "Explorer", "Properties"];
    let all: Vec<usize> = (0..3).filter(|i| shown[*i]).collect();
    let names = ["toolbox.tab", "explorer.tab", "properties.front"];
    let tabs: Vec<Tab> = all
        .iter()
        .map(|i| Tab::new(names[*i], short[*i], ""))
        .collect();
    let now = all.iter().position(|i| *i == on);
    if let (Some(to), _) = ui.low_tabs(row, &tabs, now) {
        desk.windows.front = all[to];
        ui.again();
    }
    match on {
        0 => toolbox(ui, rest, desk, parts),
        1 => explorer(ui, rest, desk, parts),
        _ => properties(ui, rest, desk, parts),
    }
}

fn document(frame: &mut Frame, ui: &mut Ui, room: Area, desk: &mut Desk, parts: &mut Parts) {
    let Some(skin) = ui.skin() else {
        return;
    };
    let mut rest = room;
    let row = rest.top(TABS);
    ui.slab(row, &skin.tabs_row);
    let whole = area(rest.x, rest.y - 1.0, rest.w, rest.h + 1.0);
    let line = match skin.tabs[0].edge {
        crate::look::Edge::Line(tint) => tint,
        _ => ui.look().line2,
    };
    if skin.slant <= 0.0 {
        ui.paint.frame(whole, line);
    }
    let on = front(desk);
    let all = docs(desk);
    let tabs: Vec<Tab> = all.iter().map(|d| doc_tab(*d, desk)).collect();
    let at = all.iter().position(|d| *d == on).unwrap_or(0);
    if let Some(to) = ui.doc_tabs(row, &tabs, at) {
        fronts(all[to], desk);
        ui.again();
    }
    if !is_bare(desk) && (on != Doc::Map || all.len() > 1) {
        let box_ = area(row.x + row.w - 21.0, row.y + 4.0, 17.0, 17.0);
        let ink = skin.tabs_row.ink;
        if ui.icon_button("doc.close", box_, "", false, true) {
            closes(on, desk);
            ui.again();
        }
        ui.cross([box_.x + 5.0, box_.y + 5.0], 7.0, ink);
        ui.hint("doc.close", box_, "Close this page", "", Side::Below);
    }
    if skin.slant > 0.0 {
        ui.paint.frame(whole, line);
    }
    let inner = area(rest.x + 1.0, rest.y, rest.w - 2.0, rest.h - 1.0);
    ui.paint.clip(inner);
    match on {
        Doc::Mod if desk.play.inside && !desk.play.from_map => parts.play.picture(ui, inner, desk),
        Doc::Start => parts.campaign.welcome(ui, inner, desk),
        Doc::Script => script(frame, ui, inner, desk, parts),
        Doc::Mod => parts.campaign.show(ui, inner, campaign::PAGE, desk),
        Doc::Map => {
            ui.name("map", inner);
            let mut inner = inner;
            let row = inner.bottom(LOW);
            map(frame, ui, inner, desk, parts);
            view_tabs(ui, row, desk);
        }
    }
    ui.paint.unclip();
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Doc {
    Start,
    Map,
    Script,
    Mod,
}

fn front(desk: &Desk) -> Doc {
    if is_start(desk) {
        Doc::Start
    } else if desk.page != Page::Map {
        Doc::Mod
    } else if desk.pane == Some(Pane::Script) {
        Doc::Script
    } else {
        Doc::Map
    }
}

fn docs(desk: &Desk) -> Vec<Doc> {
    let [start, script, whole] = desk.windows.docs;
    let bare = is_bare(desk);
    let mut out = vec![];
    if start || bare {
        out.push(Doc::Start);
    }
    if !bare {
        out.push(Doc::Map);
        if script {
            out.push(Doc::Script);
        }
        if whole {
            out.push(Doc::Mod);
        }
    }
    out
}

fn doc_tab(doc: Doc, desk: &Desk) -> Tab {
    let star = |words: &str| {
        if desk.facts.unsaved {
            format!("{words}*")
        } else {
            words.to_owned()
        }
    };
    match doc {
        Doc::Start => Tab::new("doc.start", "Start Page", "t.start-page"),
        Doc::Map if desk.facts.map => Tab::new("doc.map", &star(&desk.facts.map_title), "t.map"),
        Doc::Map => Tab::new("doc.map", "No map", "t.map"),
        Doc::Script => {
            let file = desk.script.file.trim_start_matches("scripts/");
            Tab::new(
                "doc.script",
                if desk.script.rules {
                    "Rules"
                } else if file.is_empty() {
                    "Script"
                } else {
                    file
                },
                "scr",
            )
        }
        Doc::Mod if desk.page == Page::Publish => {
            let words = if desk.campaign.zips {
                "Make ZIP"
            } else {
                "Publish"
            };
            Tab::new("doc.campaign", words, "out")
        }
        Doc::Mod => Tab::new("doc.campaign", "All maps", "camp"),
    }
}

fn fronts(doc: Doc, desk: &mut Desk) {
    desk.windows.start = doc == Doc::Start;
    match doc {
        Doc::Start => {}
        Doc::Map => (desk.page, desk.pane) = (Page::Map, None),
        Doc::Script => (desk.page, desk.pane) = (Page::Map, Some(Pane::Script)),
        Doc::Mod if desk.page == Page::Map => desk.page = Page::Campaign,
        Doc::Mod => {}
    }
}

fn closes(doc: Doc, desk: &mut Desk) {
    match doc {
        Doc::Start => desk.windows.docs[0] = false,
        Doc::Script => desk.windows.docs[1] = false,
        Doc::Mod => desk.windows.docs[2] = false,
        Doc::Map => {
            let last = docs(desk).into_iter().rfind(|d| *d != Doc::Map);
            if let Some(next) = last {
                fronts(next, desk);
            }
            return;
        }
    }
    fronts(Doc::Map, desk);
}

const TABS_OF: [(&str, &str, &str, See); 6] = [
    ("tab.plan", "Plan", "t.plan", See::Plan),
    ("tab.split", "Split", "t.split", See::Split),
    ("tab.3d", "3D", "t.space", See::Space),
    ("tab.front", "Front", "", See::Front),
    ("tab.side", "Side", "", See::Side),
    ("tab.four", "All four", "", See::Four),
];

fn view_tabs(ui: &mut Ui, row: Area, desk: &mut Desk) {
    let Some(skin) = ui.skin() else {
        return;
    };
    ui.slab(row, &skin.low_row);
    if desk.play.inside {
        let tabs = [
            Tab::new("play.whole", "Game", "t.space"),
            Tab::new("play.split", "Game and plan", "t.split"),
        ];
        let (to, _) = ui.low_tabs(row, &tabs, Some(usize::from(desk.play.split)));
        if let Some(to) = to {
            desk.play.split = to == 1;
            ui.again();
        }
        return;
    }
    let tabs = TABS_OF.map(|t| Tab::new(t.0, t.1, t.2));
    let on = TABS_OF.iter().position(|t| t.3 == desk.windows.see);
    let (to, end) = ui.low_tabs(row, &tabs, on);
    if let Some(to) = to {
        desk.windows.see = TABS_OF[to].3;
        desk.windows.flat = match desk.windows.see {
            See::Front => Kind::Front,
            See::Side => Kind::Side,
            _ => Kind::Top,
        };
        ui.again();
    }
    let words = "Show";
    let wide = ui.whole(words) + 24.0;
    let box_ = area(row.x + row.w - wide - 4.0, row.y + 1.0, wide, row.h - 3.0);
    if box_.x < end + 8.0 {
        return;
    }
    let touch = ui.touch("view.shown", box_);
    if touch.over || ui.is_open("view.shows") {
        ui.slab(box_, &skin.tool[0]);
    }
    let hot = touch.over || ui.is_open("view.shows");
    let [ink, edge] = match hot {
        true => [skin.tool[0].ink; 2],
        false => [skin.low_row.ink, ui.look().edge],
    };
    ui.say([box_.x + 6.0, box_.y + 1.0], words, ink);
    ui.arrow_down(box_.x + wide - 13.0, box_.y + 8.0, edge);
    let says = "What the views draw: rooms, enemies, names and so on";
    ui.hint("view.shown", box_, says, "", Side::Above);
    if touch.click {
        ui.open_panel("view.shows", box_);
    }
    ui.panel("view.shows", [226.0, 138.0], |ui, room| {
        let room = area(room.x - 6.0, room.y - 4.0, room.w + 8.0, room.h);
        column::shown(ui, room, desk);
    });
}

fn map(frame: &mut Frame, ui: &mut Ui, room: Area, desk: &mut Desk, parts: &mut Parts) {
    let shown = views(room, desk);
    desk.windows.rooms = [Area::default(); 4];
    frame.under = None;
    if let Some((gap, beside)) = shown.gap {
        if let Some(skin) = ui.skin() {
            ui.paint.fill(gap, skin.gutter);
        }
        let by = ui.split("split.views", gap, beside);
        if by != 0.0 {
            let long = if beside { room.w } else { room.h };
            let part = desk.windows.split + by / long.max(1.0);
            desk.windows.split = part.clamp(0.15, 0.85);
        }
    }
    if !desk.play.inside && !shown.all.iter().any(|v| v.0 == desk.active) {
        desk.active = shown.all[0].0;
    }
    for (slot, room) in shown.all {
        let kind = desk.views[slot];
        if desk.play.inside && desk.pane != Some(Pane::Script) && kind == Kind::Space {
            parts.play.picture(ui, room, desk);
            continue;
        }
        let layer = ui.paint.layer(usize::from(ui.is_free()));
        let label = format!("view.{}.name", slot + 1);
        ui.view_name(&label, [room.x, room.y], kind.name(), || {
            Frame::kinds(kind, desk)
        });
        ui.paint.layer(layer);
        if let Some(i) = ui.picked(&label) {
            match Kind::ALL.get(i) {
                Some(next) if desk.windows.see == See::Split && *next != Kind::Space => {
                    desk.windows.flat = *next;
                }
                Some(next) => desk.windows.see = see_of(*next),
                None => desk.orders.extend(commands::at(i - 100)),
            }
            ui.again();
        }
        if ui.over(room) {
            frame.under = Some(slot);
        }
        desk.windows.rooms[slot] = room;
        let part: &mut dyn Part = if kind == Kind::Space {
            &mut parts.space
        } else {
            &mut parts.flat
        };
        ui.paint.clip(room);
        part.show(ui, room, slot, desk);
        if kind == Kind::Top
            && desk.play.inside
            && let Some(at) = desk.play.here(&desk.doc)
        {
            let [x, y] = desk.flat.places[slot].to_view(kind, room, at);
            ui.paint
                .fill(area(x - 5., y - 5., 10., 10.), ui.look().on_line);
            ui.paint
                .frame(area(x - 5., y - 5., 10., 10.), ui.look().ink);
            ui.hint(
                "play.player",
                area(x - 6., y - 6., 12., 12.),
                "Player",
                "",
                Side::Above,
            );
        }
        ui.paint.unclip();
        if desk.active == slot {
            ui.paint.frame(room, view::ACTIVE);
        }
    }
}

fn script(frame: &mut Frame, ui: &mut Ui, room: Area, desk: &mut Desk, parts: &mut Parts) {
    let Some(skin) = ui.skin() else {
        return;
    };
    let mut rest = room;
    let row = rest.bottom(LOW);
    ui.slab(row, &skin.low_row);
    let tabs = [
        Tab::new(
            "script.alone",
            if desk.script.rules { "Rules" } else { "Script" },
            "scr",
        ),
        Tab::new("script.split", "Beside the map", "t.split"),
    ];
    let (to, _) = ui.low_tabs(row, &tabs, Some(usize::from(!desk.wide_script)));
    if to.is_some() {
        desk.wide_script = !desk.wide_script;
        ui.again();
    }
    if desk.wide_script {
        frame.script(ui, rest, desk, parts);
        return;
    }
    let [text, gap, beside] = super::halves(rest, desk.split[0].clamp(0.3, 0.7), true);
    ui.paint.fill(gap, skin.gutter);
    frame.script(ui, text, desk, parts);
    let by = ui.split("split.script", gap, true);
    if by != 0.0 {
        desk.split[0] = (desk.split[0] + by / rest.w.max(1.0)).clamp(0.3, 0.7);
    }
    ui.name("map", beside);
    map(frame, ui, beside, desk, parts);
}

fn dock(ui: &mut Ui, room: Area, desk: &mut Desk, parts: &mut Parts) {
    ui.name("dock", room);
    let mut rest = room;
    let tab = desk.windows.tab.min(2);
    if tab == 0 {
        ui.name("dock.faults", room);
    }
    let words = match desk.checks.about.as_str() {
        about if tab == 0 && !about.is_empty() => format!("Problems in {about}"),
        _ => DOCK[tab].into(),
    };
    if ui.window_head("dock", rest.top(HEAD), &words, false) {
        desk.windows.dock = Some(false);
        ui.again();
    }
    let look = ui.look();
    ui.paint.fill(rest, look.field);
    ui.paint.clip(rest);
    match tab {
        0 => {
            if !desk.facts.map || desk.checks.about.is_empty() {
                ui.paint.fill(rest, look.field);
            }
            parts.checks.show(ui, rest, 0, desk);
        }
        1 => parts.log.show(ui, rest, log::ALL, desk),
        _ => parts.log.show(ui, rest, log::SCRIPTS, desk),
    }
    ui.paint.unclip();
    edges(ui, room);
}

fn dock_tabs(ui: &mut Ui, row: Area, open: bool, desk: &mut Desk) {
    let Some(skin) = ui.skin() else {
        return;
    };
    ui.slab(row, &skin.low_row);
    let facts = &desk.facts;
    let count = facts.errors + facts.warnings;
    let (icon, words) = match (facts.errors, count) {
        (0, 0) if !checks::waits(desk) => ("tick", "Problems".to_owned()),
        (0, 0) => ("look", "Problems".to_owned()),
        (0, n) => ("warn", format!("Problems ({n})")),
        (_, n) => ("err", format!("Problems ({n})")),
    };
    let tabs = [
        Tab::new("dock.problems", &words, icon),
        Tab::new("dock.log", DOCK[1], "note"),
        Tab::new("dock.output", DOCK[2], "scr"),
    ];
    let on = open.then(|| desk.windows.tab.min(2));
    let (to, _) = ui.low_tabs(row, &tabs, on);
    if let Some(box_) = ui.place("dock.problems") {
        ui.name("problems", box_);
    }
    if let Some(to) = to {
        desk.windows.tab = to;
        desk.windows.dock = Some(true);
        ui.again();
    }
}

fn status(ui: &mut Ui, bar: Area, desk: &mut Desk) {
    let look = ui.look();
    let Some(skin) = look.skin else {
        return;
    };
    ui.name("status", bar);
    ui.slab(bar, &skin.status);
    ui.paint.across(bar.x, bar.y, bar.w, skin.cut[1]);
    let hidden = desk.facts.hidden;
    let more = match (desk.status.more.is_empty(), hidden) {
        (true, 1..) => format!("{hidden} hidden"),
        _ => desk.status.more.clone(),
    };
    let start = is_start(desk);
    let place = match &desk.script.position {
        Some(place) if is_script(desk) => place.clone(),
        _ if start => String::new(),
        _ => desk.status.place.clone(),
    };
    let zoom = if start {
        String::new()
    } else {
        desk.status.zoom.clone()
    };
    let mut rest = area(bar.x + 2.0, bar.y + 2.0, bar.w - 4.0, bar.h - 3.0);
    let grip = rest.right(16.0);
    if desk.play.state == crate::parts::play::State::Rest
        && !desk.play.failed
        && let Some([x, y, z]) = desk.play.here(&desk.doc)
    {
        let button = rest.right(106.);
        if ui.button("play.visit", button, "Go to player", true) {
            desk.space.at = [x, y + 141., z];
            desk.play.player = None;
            desk.windows.see = See::Space;
            fronts(Doc::Map, desk);
            desk.say("The camera is where the player stood.");
        }
        ui.hint(
            "play.visit",
            button,
            "Move the camera to where you stopped playing",
            "",
            Side::Above,
        );
    }
    for i in 0..3 {
        for k in 0..=i {
            let at = [
                grip.x + 3.0 + i as f32 * 4.0,
                grip.y + 14.0 - k as f32 * 4.0,
            ];
            ui.paint
                .fill(area(at[0] + 1.0, at[1] + 1.0, 2.0, 2.0), skin.cut[1]);
            ui.paint.fill(area(at[0], at[1], 2.0, 2.0), look.line2);
        }
    }
    if let Some(part) = desk.light.part()
        && !(desk.play.inside && desk.play.part.is_some())
    {
        let mut cell = rest.right(286.0);
        cell.left(2.0);
        ui.paint.edge(cell, skin.cell);
        let words = format!("Light  {:.0}%", part * 100.0);
        ui.say([cell.x + 6.0, cell.y + 1.0], &words, look.ink);
        let line = area(cell.x + 146.0, cell.y + 4.0, 80.0, 11.0);
        ui.paint.fill(line, look.field);
        let done = area(line.x, line.y, line.w * part, line.h);
        ui.paint.fill(done, look.on_line);
        ui.paint.frame(line, look.line2);
        let stop = area(cell.x + 232.0, cell.y + 1.0, 48.0, 17.0);
        if ui.button("light.stop", stop, "Stop", true) {
            if desk.play.state == crate::parts::play::State::Makes {
                desk.order(Do::StopPlay);
            }
            desk.light.stops();
            desk.say("Stopped");
        }
    }
    let short = bar.w < 1200.0;
    let wides = if short {
        [104.0, 84.0, 150.0]
    } else {
        [180.0, 100.0, 190.0]
    };
    for (words, wide) in [&more, &zoom, &place].into_iter().zip(wides) {
        let mut cell = rest.right(wide);
        cell.left(2.0);
        ui.paint.edge(cell, skin.cell);
        ui.say_in(
            area(cell.x + 5.0, cell.y + 1.0, cell.w - 8.0, 16.0),
            words,
            look.ink,
        );
    }
    ui.paint.edge(rest, skin.cell);
    let lost = desk.game.is_none() && !desk.sample && !start;
    let words = if desk.status.said.is_empty() && start {
        "Ready"
    } else {
        desk.words()
    }
    .to_owned();
    let ink = if desk.status.bad {
        look.fault
    } else {
        look.ink
    };
    let mut line = area(rest.x + 5.0, rest.y + 1.0, rest.w - 10.0, 16.0);
    if lost && desk.status.said.is_empty() {
        let words = "Zortch was not found. Click here to choose its folder.";
        let wide = ui.whole(words) + 12.0;
        if wide + 200.0 < line.w {
            let box_ = line.right(wide);
            let touch = ui.touch("status.game", box_);
            ui.say([box_.x + 6.0, box_.y], words, look.word);
            if touch.click {
                desk.order(Do::Game);
            }
        }
    }
    ui.say_in(line, &words, ink);
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn open() -> Desk {
        let mut desk = Desk::default();
        desk.facts.opened = true;
        desk.facts.map = true;
        desk
    }

    #[test]
    fn nothing_overlaps_in_any_window() {
        let desk = open();
        for [w, h] in [
            [860.0, 540.0],
            [1024.0, 700.0],
            [1280.0, 720.0],
            [1600.0, 1000.0],
            [1920.0, 1080.0],
        ] {
            let whole = area(0.0, 104.0, w, h - 126.0);
            let docks = docks(whole, [w, h], &desk);
            let all = [docks.left, docks.right, docks.one, docks.dock];
            let mut all: Vec<Area> = all.into_iter().flatten().collect();
            all.extend([docks.middle, docks.row]);
            for (i, a) in all.iter().enumerate() {
                assert_eq!(a.cross(&whole), *a, "{w} {h}");
                for b in &all[i + 1..] {
                    let over = a.cross(b);
                    assert!(over.w <= 0.0 || over.h <= 0.0, "{w} {h} {a:?} {b:?}");
                }
            }
            assert!(
                docks.middle.w >= 560.0 && docks.middle.h >= 300.0,
                "{w} {h}"
            );
            assert_eq!(docks.one.is_some(), is_folded([w, h]));
        }
    }

    #[test]
    fn a_small_window_still_has_the_bars_that_matter() {
        let long: f32 = BANDS[..4].iter().map(|b| wide(b) + 2.0).sum();
        assert!(long <= 850.0, "{long}");
        let all: f32 = BANDS.iter().map(|b| wide(b) + 2.0).sum();
        assert!(all <= 1014.0, "{all}");
    }

    #[test]
    fn the_plan_stands_beside_3d_in_a_wide_room_and_above_it_in_a_high_one() {
        let desk = open();
        let wide = views(area(0.0, 0.0, 1000.0, 600.0), &desk).all;
        assert_eq!((wide[0].0, wide[1].0), (1, 0));
        assert!(wide[0].1.w < wide[1].1.x + 1.0 && wide[0].1.y == wide[1].1.y);
        let high = views(area(0.0, 0.0, 600.0, 600.0), &desk).all;
        assert!(high[1].1.y > high[0].1.h);
    }

    #[test]
    fn a_closed_document_goes_back_to_the_map() {
        let mut desk = open();
        let mut before = Before::default();
        sorts(&mut before, &mut desk);
        assert_eq!(front(&desk), Doc::Map);
        desk.pane = Some(Pane::Script);
        sorts(&mut before, &mut desk);
        assert_eq!(front(&desk), Doc::Script);
        desk.pane = Some(Pane::Problems);
        sorts(&mut before, &mut desk);
        assert_eq!((front(&desk), desk.windows.dock), (Doc::Script, Some(true)));
        closes(Doc::Script, &mut desk);
        assert_eq!(front(&desk), Doc::Map);
        assert!(!docs(&desk).contains(&Doc::Script));
        fronts(Doc::Start, &mut desk);
        assert_eq!(front(&desk), Doc::Start);
    }
}
