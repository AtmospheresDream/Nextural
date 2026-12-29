use super::browser;
use super::strip::{ANGLE, CUTS, DOORS, FREE, LAYS, LEVELS, OVER_ZERO, ROOMS};
use crate::commands::{self, Do};
use crate::desk::{Desk, Tool};
use crate::paint::{Area, area};
use crate::tools::draft::RESTS;
use crate::tools::preview::{self, Action};
use crate::tools::{
    block::SHAPES,
    handles::{self, Mode},
    lift::KINDS,
};
use crate::ui::{Field, Number, Style, Ui};

const GAP: f32 = 22.0;
const VALUE: f32 = 76.0;
const ROW: f32 = 26.0;

#[derive(Clone, Copy, PartialEq)]
enum Way {
    Line,
    Down,
    Size,
}

#[derive(Clone, Copy, PartialEq)]
enum Share {
    Modes,
    Main,
    Rest,
}

struct Row<'a> {
    ui: &'a mut Ui,
    x: f32,
    y: f32,
    left: f32,
    right: f32,
    way: Way,
    live: bool,
    rows: usize,
}

pub fn says(desk: &Desk) -> [&'static str; 3] {
    let some = !desk.doc.chosen().is_empty();
    if desk.preview.is_some() {
        return [
            "Green marks what will be there.",
            "Green marks it",
            "Enter does it. Esc drops it.",
        ];
    }
    if desk.column.fresh.is_some() && desk.draft.rests {
        return RESTS;
    }
    if desk.column.fresh.is_some() {
        return [
            "Enter keeps it. Esc drops it.",
            "Enter keeps it",
            "Esc drops it.",
        ];
    }
    match desk.tool {
        Tool::Select if some => match desk.strip.mode {
            Mode::Move => [
                "Drag it or an arrow. Shift copies.",
                "Drag it or an arrow",
                "Shift copies. E turns, R scales.",
            ],
            Mode::Turn if handles::by_quarters(desk) => [
                "Drag a ring. This turns by 90 degrees.",
                "Drag a ring to turn it",
                "It turns by 90 degrees. W moves.",
            ],
            Mode::Turn => [
                "Drag a ring to turn it.",
                "Drag a ring to turn it",
                "Ctrl for any angle. W moves.",
            ],
            Mode::Scale => [
                "Drag a square to scale it.",
                "Drag a square to scale it",
                "Shift keeps its shape. W moves.",
            ],
        },
        Tool::Select => [
            "Click a thing to choose it.",
            "Click a thing",
            "In a view, or in the list at the right.",
        ],
        Tool::Room => match desk.strip.room {
            1 => [
                "Click the corners of a room.",
                "Click the corners",
                "Enter keeps it. Esc drops it.",
            ],
            2 => [
                "Drag a box to cut out a round room.",
                "Drag a box on the plan",
                "The round room fits into it.",
            ],
            3 => [
                "Click the way of the tunnel.",
                "Click the way",
                "Enter keeps it. Esc drops it.",
            ],
            4 => [
                "Drag a box to dig a pit.",
                "Drag a box in a room",
                "The floor goes down there.",
            ],
            _ => [
                "Drag a box to cut out a room.",
                "Drag a box on the plan",
                "It stays when you let go. A square of 64 is as wide as the player.",
            ],
        },
        Tool::Door => [
            "Click a wall between two rooms.",
            "Click a wall between two rooms",
            "Esc ends.",
        ],
        Tool::Block => [
            "Drag a box to put up a block.",
            "Drag a box on the plan",
            "Esc drops it.",
        ],
        Tool::Lift => [
            "Drag a box where the lift stands.",
            "Drag a box on the plan",
            "Esc drops it.",
        ],
        Tool::Thing => [
            "Click puts it down. Drag turns it.",
            "Click puts it down",
            "Drag turns it. Esc ends.",
        ],
        Tool::Light => [
            "Click where a lamp should hang.",
            "Click where a lamp should hang",
            "Esc ends.",
        ],
        Tool::Connect if some => [
            "Now click what it sets off.",
            "Now click what it sets off",
            "Esc ends.",
        ],
        Tool::Connect => [
            "Click a thing, then what it sets off.",
            "Click a thing, then what it sets off",
            "Esc ends.",
        ],
        Tool::Texture => [
            "Right click a wall in 3D to put it on.",
            "Right click a wall",
            "It puts the texture on.",
        ],
        Tool::Cut => [
            "Drag a line where it should be cut.",
            "Drag a line on the plan",
            "Enter cuts. Esc drops it.",
        ],
    }
}

fn short(words: &'static str) -> &'static str {
    match words {
        "Room with corners" => "Corners",
        "Fit to the wall" => "Fit",
        words => words,
    }
}

impl Row<'_> {
    fn goes(&mut self, wide: f32) -> [f32; 2] {
        let at = [self.x, self.y];
        self.rows += 1;
        match self.way {
            Way::Down => self.y += ROW,
            _ => self.x += wide + GAP,
        }
        at
    }

    fn pick(&mut self, name: &str, words: &str, on: bool) -> bool {
        let wide = self.ui.bold_wide(words);
        let at = self.goes(wide);
        let name = format!("strip.{name}");
        match self.way {
            Way::Size => false,
            Way::Down => self.ui.radio(&name, [at[0] + 1.0, at[1] + 6.0], words, on),
            Way::Line => {
                let hit = self.ui.word(&name, at, words, on, true);
                if on {
                    let ink = self.ui.look().ink;
                    self.ui
                        .paint
                        .fill(area(at[0], at[1] + 29.0, wide, 5.0), ink);
                }
                hit
            }
        }
    }

    fn tick(&mut self, name: &str, words: &str, on: &mut bool) {
        let wide = self.ui.whole(words) + 22.0;
        let at = self.goes(wide);
        let down = f32::from(u8::from(self.way == Way::Down));
        let name = format!("strip.{name}");
        if self.way != Way::Size
            && self
                .ui
                .tick_word(&name, [at[0] + down, at[1] + 3.0 * down], words, *on)
        {
            *on = !*on;
        }
    }

    fn deed(&mut self, name: &str, words: &str, live: bool) -> bool {
        let wide = self.ui.whole(words);
        let at = self.goes(wide);
        let down = 3.0 * f32::from(u8::from(self.way == Way::Down));
        self.way != Way::Size && self.ui.link(name, [at[0], at[1] + down], words, live)
    }

    fn command(&mut self, desk: &mut Desk, id: Do) {
        let cmd = commands::of(id);
        if self.deed(cmd.word, cmd.name, cmd.can(desk)) {
            desk.order(id);
        }
    }

    fn says(&mut self, words: &str) {
        let ink = self.ui.look().dim;
        if self.way == Way::Down {
            let room = self.right - self.left;
            for line in self.ui.wrap(words, room) {
                self.ui.put(Style::Text, [self.left, self.y], &line, ink);
                self.y += 20.0;
            }
            self.y += 4.0;
            return;
        }
        let wide = self.ui.whole(words);
        let at = self.goes(wide);
        if self.way == Way::Line {
            self.ui.put(Style::Text, at, words, ink);
        }
    }

    fn cell(&mut self, label: &str, wide: f32) -> Option<Area> {
        let before = if label.is_empty() {
            0.0
        } else {
            self.ui.whole(label) + 8.0
        };
        let at = self.goes(before + wide);
        let dim = self.ui.look().dim;
        match self.way {
            Way::Size => None,
            Way::Line => {
                self.ui.put(Style::Text, at, label, dim);
                Some(area(at[0] + before - 4.0, at[1] - 1.0, wide + 4.0, 20.0))
            }
            Way::Down => {
                self.ui.put(Style::Text, [at[0], at[1] + 3.0], label, dim);
                let x = self.left + VALUE.max(before);
                Some(area(x - 4.0, at[1] + 2.0, self.right - x + 4.0, 20.0))
            }
        }
    }

    fn number(&mut self, name: &str, label: &str, value: &mut f64, kind: Number) {
        let Some(box_) = self.cell(label, 44.0) else {
            return;
        };
        let style = Field {
            live: self.live,
            ..Field::default()
        };
        let name = format!("strip.{name}");
        if let Some(next) = self.ui.number(&name, box_, *value, &kind, &style) {
            *value = next;
        }
    }

    fn list(&mut self, name: &str, label: &str, value: &mut usize, items: &[&str]) {
        let wide = items.iter().map(|w| self.ui.whole(w)).fold(0.0, f32::max) + 20.0;
        let Some(box_) = self.cell(label, wide) else {
            return;
        };
        let style = Field {
            bare: true,
            ..Field::default()
        };
        let line = self.ui.look().line2;
        let low = box_.y + box_.h;
        let name = format!("strip.{name}");
        let next = self.ui.drop_list(&name, box_, items, Some(*value), &style);
        self.ui.paint.across(box_.x + 4.0, low, box_.w - 4.0, line);
        if let Some(next) = next {
            *value = next;
        }
    }

    fn preview(&mut self, desk: &mut Desk) {
        let Some(p) = desk.preview.as_mut() else {
            return;
        };
        match &mut p.action {
            Action::Repeat(r) => {
                let most = Number {
                    least: 1.0,
                    most: r.most as f64,
                    places: 0,
                    ..FREE
                };
                self.number("count", "Copies", &mut r.count, most);
                r.count = r.count.round();
                for (axis, label) in [(0, "Across"), (2, "Deep"), (1, "Up")] {
                    let far = Number {
                        least: -32000.0,
                        most: 32000.0,
                        step: f64::from(desk.grid.size),
                        ..FREE
                    };
                    self.number(&format!("step.{axis}"), label, &mut r.step[axis], far);
                }
                let (_, length) = r.length(&desk.live.shape, desk.doc.chosen());
                match r.problem() {
                    Some(why) => self.says(why),
                    None if self.way == Way::Down => self.says(&format!("Length {length:.1}")),
                    None => {}
                }
            }
            Action::Paint(f) => {
                let name = if desk.column.texture.is_empty() {
                    "Choose a texture"
                } else {
                    &desk.column.texture
                };
                let words = format!("{name}, {} sides match", f.count());
                self.says(&words);
            }
            Action::Drop(all) => self.says(&format!("{} things", all.len())),
        }
        let ready = desk.preview.as_ref().is_some_and(|p| p.ready(desk));
        if self.deed("preview.apply", "Apply", ready) {
            preview::apply(desk);
            self.ui.again();
        }
        if self.deed("preview.cancel", "Cancel", true) {
            preview::cancel(desk);
            self.ui.again();
        }
    }

    fn whole_or_wall(&mut self, one_wall: &mut bool) {
        for (name, words, one) in [("whole", "Whole thing", false), ("wall", "One wall", true)] {
            if self.pick(name, words, *one_wall == one) {
                *one_wall = one;
            }
        }
    }

    fn select(&mut self, share: Share, desk: &mut Desk) {
        let set = &mut desk.strip;
        if share == Share::Modes {
            for (mode, id, name) in handles::MODES {
                let name = name.trim_start_matches("strip.");
                if self.pick(name, commands::of(id).name, set.mode == mode) {
                    desk.orders.push(id);
                }
            }
        }
        if share == Share::Rest {
            self.whole_or_wall(&mut set.select_wall);
            let by = Number {
                least: 1.0,
                most: 180.0,
                ..ANGLE
            };
            self.number("turn-by", "Turn by", &mut set.turn_by, by);
            let mut things = desk.doc.only_things();
            self.tick("things", "Things only", &mut things);
            if things != desk.doc.only_things() {
                desk.order(Do::OnlyThings);
            }
            self.command(desk, Do::DropThings);
            self.command(desk, Do::Repeat);
        }
    }

    fn door(&mut self, share: Share, desk: &mut Desk) {
        let set = &mut desk.strip;
        if share == Share::Main {
            self.list("door", "Kind", &mut set.door, &DOORS);
            self.tick("frame", "Frame", &mut set.frame);
        }
        if share == Share::Rest && set.frame {
            for (name, label, value, least) in [
                ("frame-width", "Width", &mut set.frame_width, 4.0),
                ("frame-depth", "Depth", &mut set.frame_depth, 1.0),
            ] {
                let kind = Number {
                    least,
                    most: 512.0,
                    step: 4.0,
                    ..FREE
                };
                self.number(name, label, value, kind);
            }
            let style = Field {
                hint: "opening",
                ..Field::default()
            };
            if let Some(box_) = self.cell("Texture", 92.0)
                && let Some(name) =
                    self.ui
                        .field("strip.frame-texture", box_, &set.frame_texture, &style)
            {
                set.frame_texture = name.trim().to_owned();
            }
            if self.deed("strip.frame-browse", "Browse...", true) {
                browser::pick(desk, "door.frame");
            }
        }
    }

    fn texture(&mut self, share: Share, desk: &mut Desk) {
        let set = &mut desk.strip;
        if share == Share::Main {
            self.whole_or_wall(&mut set.one_wall);
        }
        if share != Share::Rest {
            return;
        }
        let size = Number {
            least: 1.0,
            step: 16.0,
            ..FREE
        };
        self.number("shift.0", "Shift", &mut set.shift[0], FREE);
        self.number("shift.1", "up", &mut set.shift[1], FREE);
        for (i, label) in ["Size", "by"].into_iter().enumerate() {
            let mut value = if set.mixed_size[i] {
                f64::NAN
            } else {
                set.size[i]
            };
            let old = value;
            self.number(&format!("size.{i}"), label, &mut value, size);
            if value != old && !value.is_nan() {
                set.size_set[i] = set.mixed_size[i];
                set.size[i] = value;
            }
        }
        self.number("turn", "Turn", &mut set.turn, ANGLE);
        for (name, words, lay) in LAYS {
            if self.deed(&format!("strip.{name}"), short(words), true) {
                set.lay = Some(lay);
            }
        }
        self.command(desk, Do::PaintFacing);
    }

    fn all(&mut self, share: Share, desk: &mut Desk) {
        let main = share == Share::Main;
        let set = &mut desk.strip;
        let sides = |most| Number {
            least: 3.0,
            most,
            places: 0,
            ..FREE
        };
        match desk.tool {
            Tool::Select => self.select(share, desk),
            Tool::Door => self.door(share, desk),
            Tool::Texture => self.texture(share, desk),
            _ if !main => {}
            Tool::Room => {
                for (i, (name, words)) in ROOMS.into_iter().enumerate() {
                    if self.pick(name, short(words), set.room == i) {
                        set.room = i;
                    }
                }
                if set.room == 2 {
                    self.number("corners", "Sides", &mut set.corners, sides(32.0));
                }
                if set.room < 3 {
                    self.tick("lit", "With a light", &mut set.lit);
                }
            }
            Tool::Block => {
                for (i, (_, name, words)) in SHAPES.into_iter().enumerate() {
                    if self.pick(name, words, set.block == i) {
                        set.block = i;
                    }
                }
                if set.block == 1 {
                    self.number("sides", "Sides", &mut set.sides, sides(24.0));
                }
                if set.block == 2 {
                    let steps = Number {
                        least: 1.0,
                        ..sides(256.0)
                    };
                    self.number("steps", "Steps", &mut set.steps, steps);
                }
            }
            Tool::Lift => {
                let kinds = KINDS.map(|k| k.1);
                self.list("lift", "Kind", &mut set.lift, &kinds);
                self.number("speed", "Speed", &mut set.speed, OVER_ZERO);
                let seconds = Number {
                    unit: " s",
                    step: 1.0,
                    ..OVER_ZERO
                };
                self.number("wait", "Waits", &mut set.wait, seconds);
            }
            Tool::Thing => {
                self.number("angle", "Angle", &mut set.angle, ANGLE);
                self.list("difficulty", "Difficulty", &mut set.level, &LEVELS);
            }
            Tool::Light => {
                if let Some(box_) = self.cell("Colour", 44.0) {
                    let box_ = area(box_.x + 4.0, box_.y + 2.0, 44.0, 16.0);
                    if let Some(tint) = self.ui.swatch("strip.colour", box_, set.tint) {
                        set.tint = tint;
                    }
                }
                let part = Number {
                    unit: "%",
                    step: 10.0,
                    ..OVER_ZERO
                };
                self.number("brightness", "Brightness", &mut set.bright, part);
                self.number("reach", "Reach", &mut set.reach, OVER_ZERO);
            }
            Tool::Cut => {
                for (name, _, words, one) in CUTS {
                    if self.pick(name, words, set.keep_one == one) {
                        set.keep_one = one;
                    }
                }
            }
            Tool::Connect => {}
        }
    }
}

fn row(ui: &mut Ui, area_: Area, way: Way, live: bool) -> Row<'_> {
    Row {
        ui,
        x: area_.x,
        y: area_.y,
        left: area_.x,
        right: area_.x + area_.w,
        way,
        live,
        rows: 0,
    }
}

fn size(ui: &mut Ui, share: Share, desk: &mut Desk) -> (f32, usize) {
    let mut size = row(ui, Area::default(), Way::Size, false);
    size.all(share, desk);
    (size.x, size.rows)
}

fn frame_texture(ui: &mut Ui, desk: &mut Desk) {
    if let Some(name) = browser::picked(desk, "door.frame") {
        desk.strip.frame_texture = name;
        ui.again();
    }
}

pub fn least(ui: &mut Ui, desk: &mut Desk) -> f32 {
    let (modes, _) = size(ui, Share::Modes, desk);
    let (_, rest) = size(ui, Share::Rest, desk);
    let (_, main) = size(ui, Share::Main, desk);
    let more = if main + rest > 0 {
        ui.word_list_wide("More")
    } else {
        0.0
    };
    modes + more
}

pub fn line(ui: &mut Ui, area_: Area, desk: &mut Desk) {
    frame_texture(ui, desk);
    if desk.preview.is_some() {
        row(ui, area_, Way::Line, true).preview(desk);
        return;
    }
    let [modes, main, more] =
        [Share::Modes, Share::Main, Share::Rest].map(|share| size(ui, share, desk));
    let list = if more.1 > 0 {
        ui.word_list_wide("More")
    } else {
        0.0
    };
    let whole = modes.0 + main.0 + list <= area_.w;
    let mut line = row(ui, area_, Way::Line, false);
    line.all(Share::Modes, desk);
    if whole {
        line.all(Share::Main, desk);
    }
    let at = [line.x, line.y];
    if whole {
        options(ui, at, "More", &[Share::Rest], more.1, desk);
    } else {
        let shares = [Share::Main, Share::Rest];
        options(ui, at, "More", &shares, main.1 + more.1, desk);
    }
}

fn options(ui: &mut Ui, at: [f32; 2], words: &str, shares: &[Share], rows: usize, desk: &mut Desk) {
    if rows == 0 {
        return;
    }
    if let Some(spot) = ui.word_list("strip.more", at, words) {
        ui.open_panel("strip.options", spot);
    }
    let high = rows as f32 * ROW + 20.0;
    ui.bare_panel("strip.options", [220.0, high], |ui, room| {
        let room = area(room.x + 4.0, room.y, room.w - 8.0, room.h);
        let mut all = row(ui, room, Way::Down, false);
        for share in shares {
            all.all(*share, desk);
        }
    });
}

pub fn column(ui: &mut Ui, area_: Area, desk: &mut Desk) -> f32 {
    frame_texture(ui, desk);
    if desk.preview.is_some() {
        let mut all = row(ui, area_, Way::Down, true);
        all.preview(desk);
        return all.y;
    }
    let thing = desk.tool == Tool::Thing;
    let (words, share) = if thing {
        ("Angle, difficulty", Share::Main)
    } else {
        ("More", Share::Rest)
    };
    let mut all = row(ui, area_, Way::Down, false);
    all.all(Share::Modes, desk);
    if !thing {
        all.all(Share::Main, desk);
    }
    let y = all.y;
    let (_, more) = size(ui, share, desk);
    options(ui, [area_.x, y + 4.0], words, &[share], more, desk);
    y + if more > 0 { 30.0 } else { 0.0 }
}
