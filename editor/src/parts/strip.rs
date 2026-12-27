use super::Part;
use crate::desk::{Desk, Tool};
use crate::paint::{Area, area};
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
    pub one_wall: bool,
    pub turning: bool,
    pub turn_by: f64,
    pub room: usize,
    pub door: usize,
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
            one_wall: false,
            turning: false,
            turn_by: 15.0,
            room: 0,
            door: 0,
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
        if let Some(next) = self
            .ui
            .number(&name, box_, *value, &kind, &Field::default())
        {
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
        let set = &mut desk.strip;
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
        };
        match desk.tool {
            Tool::Select => {
                row.whole_or_wall(&mut set.one_wall);
                row.bar();
                if row.icon("move", "move", "Move", !set.turning) {
                    set.turning = false;
                }
                if row.icon("turn", "rot", "Turn", set.turning) {
                    set.turning = true;
                }
                row.bar();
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
                row.number("shift.0", &mut set.shift[0], 44.0, FREE);
                row.number("shift.1", &mut set.shift[1], 44.0, FREE);
                row.x += 6.0;
                row.words("Size");
                let size = Number {
                    least: 1.0,
                    step: 16.0,
                    ..FREE
                };
                row.number("size.0", &mut set.size[0], 44.0, size);
                row.number("size.1", &mut set.size[1], 44.0, size);
                row.x += 6.0;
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
            }
            Tool::Cut => {
                for (name, icon, words, one) in [
                    ("both", "wall", "Keep both sides", false),
                    ("one", "whole", "Keep one side", true),
                ] {
                    if row.icon(name, icon, words, set.keep_one == one) {
                        set.keep_one = one;
                    }
                }
            }
        }
    }
}
