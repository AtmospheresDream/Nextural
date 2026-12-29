use super::Part;
use crate::commands::Do;
use crate::desk::{Desk, Tool};
use crate::paint::{Area, area};
use crate::tools::handles::{self, Mode};
use crate::tools::preview::{self, Action};
use crate::tools::{block::SHAPES, lift::KINDS};
use crate::ui::{Field, Number, Side, Ui};

pub const LEVELS: [&str; 7] = [
    "all",
    "Pushover up",
    "Warrior up",
    "Dominator up",
    "Subjugator up",
    "Maxed up",
    "Not That Maxed",
];
pub const DOORS: [&str; 5] = ["Door", "Gate", "Opening", "Window", "Balcony"];

pub struct Shared {
    pub select_wall: bool,
    pub mixed_size: [bool; 2],
    pub size_set: [bool; 2],
    pub one_wall: bool,
    pub mode: Mode,
    pub turn_by: f64,
    pub room: usize,
    pub door: usize,
    pub frame: bool,
    pub frame_width: f64,
    pub frame_depth: f64,
    pub frame_texture: String,
    pub block: usize,
    pub steps: f64,
    pub sides: f64,
    pub corners: f64,
    pub lift: usize,
    pub speed: f64,
    pub wait: f64,
    pub angle: f64,
    pub level: usize,
    pub tint: [u8; 3],
    pub bright: f64,
    pub reach: f64,
    pub shift: [f64; 2],
    pub size: [f64; 2],
    pub turn: f64,
    pub lay: Option<Lay>,
    pub keep_one: bool,
    pub lit: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lay {
    Fit,
    Left,
    Middle,
    Right,
    Top,
    Bottom,
}

impl Default for Shared {
    fn default() -> Self {
        Shared {
            select_wall: false,
            mixed_size: [false; 2],
            size_set: [false; 2],
            one_wall: false,
            mode: Mode::Move,
            turn_by: 15.0,
            room: 0,
            door: 0,
            frame: false,
            frame_width: 32.0,
            frame_depth: 16.0,
            frame_texture: String::new(),
            block: 0,
            steps: 8.0,
            sides: 8.0,
            corners: 12.0,
            lift: 0,
            speed: 128.0,
            wait: 3.0,
            angle: 0.0,
            level: 0,
            tint: [255, 240, 210],
            bright: 100.0,
            reach: 1024.0,
            shift: [0.0; 2],
            size: [512.0; 2],
            turn: 0.0,
            lay: None,
            keep_one: false,
            lit: true,
        }
    }
}

#[derive(Default)]
pub struct Strip {}

struct Row<'a> {
    ui: &'a mut Ui,
    x: f32,
    y: f32,
    live: bool,
}

const FREE: Number = Number {
    unit: "",
    step: 1.0,
    least: f64::NEG_INFINITY,
    most: f64::INFINITY,
    places: 2,
};

impl Row<'_> {
    fn icon(&mut self, name: &str, icon: &str, hint: &str, on: bool) -> bool {
        let box_ = area(self.x, self.y, 24.0, 22.0);
        self.x += 24.0;
        let name = format!("strip.{name}");
        let hit = self.ui.icon_button(&name, box_, icon, on, true);
        self.ui.hint(&name, box_, hint, "", Side::Below);
        hit
    }

    fn button(&mut self, name: &str, words: &str, on: bool) -> bool {
        let wide = self.ui.whole(words) + 16.0;
        let box_ = area(self.x, self.y + 1.0, wide, 20.0);
        self.x += wide + 4.0;
        self.ui.button(name, box_, words, on)
    }

    fn mode(&mut self, desk: &mut Desk, id: Do, name: &str, on: bool) {
        let crate::commands::Command {
            name: words, icon, ..
        } = crate::commands::of(id);
        let wide = self.ui.whole(words) + 28.0;
        let box_ = area(self.x, self.y, wide, 22.0);
        self.x += wide;
        if self.ui.word_button(name, box_, icon, words, on) {
            desk.order(id);
        }
        desk.hint(self.ui, name, box_, id, Side::Below);
    }

    fn command(&mut self, desk: &mut Desk, id: Do, words: &str) {
        let cmd = crate::commands::of(id);
        let start = self.x;
        if self.button(cmd.word, words, cmd.can(desk)) {
            desk.order(id);
        }
        desk.hint(
            self.ui,
            cmd.word,
            area(start, self.y, self.x - start, 22.0),
            id,
            Side::Below,
        );
    }

    fn preview(&mut self, desk: &mut Desk, right: f32) {
        let Some(p) = desk.preview.as_mut() else {
            return;
        };
        match &mut p.action {
            Action::Repeat(r) => {
                self.words("Copies");
                self.number(
                    "count",
                    &mut r.count,
                    40.0,
                    Number {
                        least: 1.0,
                        most: r.most as f64,
                        places: 0,
                        ..FREE
                    },
                );
                r.count = r.count.round();
                for (axis, label) in [(0, "Across"), (2, "Deep"), (1, "Up")] {
                    self.words(label);
                    self.number(
                        &format!("step.{axis}"),
                        &mut r.step[axis],
                        55.0,
                        Number {
                            least: -32000.0,
                            most: 32000.0,
                            step: f64::from(desk.grid.size),
                            ..FREE
                        },
                    );
                }
                let (distance, length) = r.length(&desk.live.shape, desk.doc.chosen());
                if let Some(why) = r.problem() {
                    self.words(why);
                } else {
                    let both = format!("Last +{distance:.1}   Length {length:.1}");
                    let buttons = self.ui.whole("Apply") + self.ui.whole("Cancel") + 58.0;
                    if self.x + self.ui.whole(&both) + buttons <= right {
                        self.words(&both);
                    } else {
                        self.words(&format!("Length {length:.1}"));
                    }
                }
            }
            Action::Paint(f) => {
                self.words("Click a face for direction");
                self.bar();
                let name = if desk.column.texture.is_empty() {
                    "Choose a texture"
                } else {
                    &desk.column.texture
                };
                let name = self.ui.fit(name, 140.0);
                self.words(&name);
                self.words(&format!("{} matching faces", f.count()));
            }
            Action::Drop(all) => {
                self.words(&format!("Drop {} onto the marked surfaces", all.len()));
            }
        }
        self.bar();
        let ready = desk.preview.as_ref().is_some_and(|p| p.ready(desk));
        if self.button("preview.apply", "Apply", ready) {
            preview::apply(desk);
            self.ui.again();
        }
        if self.button("preview.cancel", "Cancel", true) {
            preview::cancel(desk);
            self.ui.again();
        }
    }

    fn bar(&mut self) {
        let tint = self.ui.look().line;
        self.ui.paint.down(self.x + 4.0, self.y + 3.0, 16.0, tint);
        self.x += 9.0;
    }

    fn words(&mut self, words: &str) {
        let tint = self.ui.look().ink;
        self.ui.say([self.x + 5.0, self.y + 3.0], words, tint);
        self.x += self.ui.whole(words) + 9.0;
    }

    fn number(&mut self, name: &str, value: &mut f64, wide: f32, kind: Number) {
        let box_ = area(self.x, self.y + 2.0, wide, 18.0);
        self.x += wide + 3.0;
        let name = format!("strip.{name}");
        if let Some(next) = self.ui.number(
            &name,
            box_,
            *value,
            &kind,
            &Field {
                live: self.live,
                ..Field::default()
            },
        ) {
            *value = next;
        }
    }

    fn list(&mut self, name: &str, value: &mut usize, wide: f32, items: &[&str]) {
        let box_ = area(self.x, self.y + 2.0, wide, 18.0);
        self.x += wide + 3.0;
        let name = format!("strip.{name}");
        if let Some(next) = self
            .ui
            .drop_list(&name, box_, items, Some(*value), &Field::default())
        {
            *value = next;
        }
    }

    fn check(&mut self, name: &str, words: &str, on: &mut bool) {
        let at = [self.x + 4.0, self.y + 5.0];
        self.x += self.ui.whole(words) + 30.0;
        let name = format!("strip.{name}");
        if self.ui.check(&name, at, words, *on, None) {
            *on = !*on;
        }
    }

    fn whole_or_wall(&mut self, one_wall: &mut bool) {
        if self.icon("whole", "whole", "The whole thing", !*one_wall) {
            *one_wall = false;
        }
        if self.icon("wall", "wall", "One wall", *one_wall) {
            *one_wall = true;
        }
    }
}

impl Part for Strip {
    fn show(&mut self, ui: &mut Ui, area_: Area, _: usize, desk: &mut Desk) {
        let angle = Number {
            step: 15.0,
            least: -360.0,
            most: 360.0,
            ..FREE
        };
        let over_zero = Number {
            least: 0.0,
            step: 16.0,
            ..FREE
        };
        let mut row = Row {
            ui,
            x: area_.x + 4.0,
            y: area_.y,
            live: desk.preview.is_some(),
        };
        if desk.preview.is_some() {
            row.preview(desk, area_.x + area_.w);
            return;
        }
        let set = &mut desk.strip;
        let narrow = area_.w < 680.0;
        match desk.tool {
            Tool::Select => {
                row.whole_or_wall(&mut set.select_wall);
                row.bar();
                let now = set.mode;
                for (mode, id, name) in handles::MODES {
                    row.mode(desk, id, name, now == mode);
                }
                row.bar();
                let set = &mut desk.strip;
                row.words("Turn by");
                row.number(
                    "turn-by",
                    &mut set.turn_by,
                    38.0,
                    Number {
                        least: 1.0,
                        most: 180.0,
                        ..angle
                    },
                );
                row.bar();
                let mut things = desk.doc.only_things();
                row.check("things", "Pick things only", &mut things);
                if things != desk.doc.only_things() {
                    desk.order(Do::OnlyThings);
                }
                row.command(desk, Do::DropThings, "Drop...");
                row.command(desk, Do::Repeat, "Repeat...");
            }
            Tool::Room => {
                let all = [
                    ("box", "Box"),
                    ("corn", "Room with corners"),
                    ("round", "Round"),
                    ("tun", "Tunnel"),
                    ("pit", "Pit"),
                ];
                for (i, (icon, words)) in all.iter().enumerate() {
                    if row.icon(icon, icon, words, set.room == i) {
                        set.room = i;
                    }
                }
                if set.room == 2 {
                    row.bar();
                    row.words("Sides");
                    let sides = Number {
                        least: 3.0,
                        most: 32.0,
                        places: 0,
                        ..FREE
                    };
                    row.number("corners", &mut set.corners, 38.0, sides);
                }
                if set.room < 3 {
                    row.bar();
                    row.check("lit", "With a light", &mut set.lit);
                }
            }
            Tool::Door => {
                row.words("Kind");
                row.list("door", &mut set.door, 100.0, &DOORS);
                row.bar();
                row.check("frame", "Frame", &mut set.frame);
                if set.frame {
                    for (name, label, value, min) in [
                        ("frame-width", "Width", &mut set.frame_width, 4.0),
                        ("frame-depth", "Depth", &mut set.frame_depth, 1.0),
                    ] {
                        row.words(label);
                        row.number(
                            name,
                            value,
                            48.0,
                            Number {
                                least: min,
                                most: 512.0,
                                step: 4.0,
                                ..FREE
                            },
                        );
                    }
                    row.words("Texture");
                    let width = if narrow { 80.0 } else { 104.0 };
                    let field = area(row.x, row.y + 2.0, width, 18.0);
                    row.x += width + 4.0;
                    let style = Field {
                        hint: "opening",
                        ..Field::default()
                    };
                    if let Some(name) =
                        row.ui
                            .field("strip.frame-texture", field, &set.frame_texture, &style)
                    {
                        set.frame_texture = name.trim().to_owned();
                    }
                    if let Some(name) = super::browser::picked(desk, "door.frame") {
                        desk.strip.frame_texture = name;
                        row.ui.again();
                    }
                    if row.button("strip.frame-browse", "Browse...", true) {
                        super::browser::pick(desk, "door.frame");
                    }
                }
            }
            Tool::Block => {
                for (i, (_, icon, words)) in SHAPES.iter().enumerate() {
                    if row.icon(icon, icon, words, set.block == i) {
                        set.block = i;
                    }
                }
                if set.block == 1 {
                    row.bar();
                    row.words("Sides");
                    let sides = Number {
                        least: 3.0,
                        most: 24.0,
                        places: 0,
                        ..FREE
                    };
                    row.number("sides", &mut set.sides, 38.0, sides);
                }
                if set.block == 2 {
                    row.bar();
                    row.words("Steps");
                    row.number(
                        "steps",
                        &mut set.steps,
                        38.0,
                        Number {
                            least: 1.0,
                            most: 256.0,
                            places: 0,
                            ..FREE
                        },
                    );
                }
            }
            Tool::Lift => {
                row.words("Kind");
                let kinds = KINDS.map(|k| k.1);
                row.list("lift", &mut set.lift, 132.0, &kinds);
                row.x += 6.0;
                row.words("Speed");
                row.number("speed", &mut set.speed, 44.0, over_zero);
                row.x += 6.0;
                row.words("Waits");
                row.number(
                    "wait",
                    &mut set.wait,
                    44.0,
                    Number {
                        unit: "s",
                        step: 1.0,
                        ..over_zero
                    },
                );
            }
            Tool::Thing => {
                row.words("Angle");
                row.number("angle", &mut set.angle, 38.0, angle);
                row.x += 6.0;
                row.words("Difficulty");
                row.list("difficulty", &mut set.level, 116.0, &LEVELS);
            }
            Tool::Light => {
                row.words("Colour");
                let box_ = area(row.x, row.y + 2.0, 44.0, 18.0);
                row.x += 47.0;
                if let Some(tint) = row.ui.swatch("strip.colour", box_, set.tint) {
                    set.tint = tint;
                }
                row.x += 6.0;
                row.words("Brightness");
                row.number(
                    "brightness",
                    &mut set.bright,
                    50.0,
                    Number {
                        unit: "%",
                        step: 10.0,
                        ..over_zero
                    },
                );
                row.x += 6.0;
                row.words("Reach");
                row.number("reach", &mut set.reach, 50.0, over_zero);
            }
            Tool::Connect => {}
            Tool::Texture => {
                row.whole_or_wall(&mut set.one_wall);
                row.bar();
                row.words("Shift");
                let shift = if narrow { 38.0 } else { 44.0 };
                row.number("shift.0", &mut set.shift[0], shift, FREE);
                row.number("shift.1", &mut set.shift[1], shift, FREE);
                let gap = if narrow { 0.0 } else { 6.0 };
                row.x += gap;
                row.words("Size");
                let size = Number {
                    least: 1.0,
                    step: 16.0,
                    ..FREE
                };
                for i in 0..2 {
                    let width = if narrow { 42.0 } else { 48.0 };
                    let box_ = area(row.x, row.y + 2.0, width, 18.0);
                    row.x += width + 3.0;
                    let value = if set.mixed_size[i] {
                        f64::NAN
                    } else {
                        set.size[i]
                    };
                    if let Some(next) = row.ui.number(
                        &format!("strip.size.{i}"),
                        box_,
                        value,
                        &size,
                        &Field::default(),
                    ) {
                        set.size_set[i] = set.mixed_size[i];
                        set.size[i] = next;
                    }
                }
                row.x += gap;
                row.words("Turn");
                row.number("turn", &mut set.turn, 38.0, angle);
                row.bar();
                let all = [
                    ("fit", "Fit to the wall", Lay::Fit),
                    ("al", "To the left", Lay::Left),
                    ("ac", "To the centre", Lay::Middle),
                    ("ar", "To the right", Lay::Right),
                    ("at", "To the top", Lay::Top),
                    ("ab", "To the bottom", Lay::Bottom),
                ];
                for (icon, words, lay) in all {
                    if row.icon(icon, icon, words, false) {
                        set.lay = Some(lay);
                    }
                }
                row.bar();
                let label = if narrow { "Match..." } else { "Match faces..." };
                row.command(desk, Do::PaintFacing, label);
            }
            Tool::Cut => {
                for (name, icon, words, one) in [
                    ("both", "cut-both", "Keep both sides", false),
                    ("one", "cut-one", "Keep one side", true),
                ] {
                    if row.icon(name, icon, words, set.keep_one == one) {
                        set.keep_one = one;
                    }
                }
            }
        }
    }
}
