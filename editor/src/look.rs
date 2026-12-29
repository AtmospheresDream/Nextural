pub type Tint = [u8; 4];

pub const fn rgb(hex: u32) -> Tint {
    [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255]
}

pub const fn thin(tint: Tint, part: u8) -> Tint {
    [tint[0], tint[1], tint[2], part]
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub enum Theme {
    #[default]
    Classic,
    Above,
    Inside,
}

impl Theme {
    pub const ALL: [Theme; 3] = [Theme::Above, Theme::Inside, Theme::Classic];

    pub fn word(self) -> &'static str {
        match self {
            Theme::Classic => "classic",
            Theme::Above => "above",
            Theme::Inside => "inside",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Theme::Classic => "Classic",
            Theme::Above => "Above",
            Theme::Inside => "Inside",
        }
    }

    pub fn says(self) -> &'static str {
        match self {
            Theme::Classic => "Four views and every row, as before.",
            Theme::Above => "You look down on your map. Dark is where you walk.",
            Theme::Inside => "You stand in your map. The plan opens beside it while you draw.",
        }
    }

    pub fn named(word: &str) -> Option<Theme> {
        Theme::ALL.into_iter().find(|t| t.word() == word)
    }

    pub fn look(self, dark: bool) -> Look {
        match self {
            Theme::Classic if dark => DARK,
            Theme::Classic => LIGHT,
            Theme::Above => ABOVE,
            Theme::Inside => INSIDE,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Sizes {
    pub text: f32,
    pub line: f32,
    pub row: f32,
    pub head: f32,
    pub big: f32,
    pub huge: f32,
}

impl Sizes {
    pub fn times(&self, by: f32) -> Sizes {
        Sizes {
            text: self.text * by,
            line: self.line * by,
            row: self.row * by,
            head: self.head * by,
            big: self.big * by,
            huge: self.huge * by,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Plan {
    pub filled: bool,
    pub rock: Tint,
    pub room: Tint,
    pub wall: Tint,
    pub step: Tint,
    pub edge: Tint,
    pub shut: Tint,
    pub name: Tint,
    pub out_name: Tint,
    pub grid: [Tint; 2],
    pub floor_grid: [Tint; 2],
}

#[derive(Clone, Copy)]
pub struct Look {
    pub theme: Theme,
    pub sizes: Sizes,
    pub plan: Plan,
    pub off: Tint,
    pub play: Tint,
    pub on_play: Tint,
    pub dark: bool,
    pub ground: Tint,
    pub ground2: Tint,
    pub line: Tint,
    pub line2: Tint,
    pub ink: Tint,
    pub dim: Tint,
    pub field: Tint,
    pub on: Tint,
    pub on_line: Tint,
    pub title: Tint,
    pub changed: Tint,
    pub edge: Tint,
    pub white: Tint,
    pub grey: Tint,
    pub grey2: Tint,
    pub tip: Tint,
    pub mark: Tint,
    pub word: Tint,
    pub text: Tint,
    pub number: Tint,
    pub black: Tint,
    pub fault: Tint,
    pub choice: Tint,
    pub rock: Tint,
    pub rock2: Tint,
    pub axes: [Tint; 3],
}

const CLASSIC_SIZES: Sizes = Sizes {
    text: 12.0,
    line: 16.0,
    row: 18.0,
    head: 12.0,
    big: 20.0,
    huge: 46.0,
};

const CLASSIC_PLAN: Plan = Plan {
    filled: false,
    rock: view::GROUND,
    room: view::GROUND,
    wall: view::ROOM,
    step: view::SOLID,
    edge: view::SOLID,
    shut: view::GROUND,
    name: view::NAME,
    out_name: view::NAME,
    grid: [[255, 255, 255, 22], [255, 255, 255, 51]],
    floor_grid: [[255, 255, 255, 22], [255, 255, 255, 51]],
};

pub const LIGHT: Look = Look {
    theme: Theme::Classic,
    sizes: CLASSIC_SIZES,
    plan: CLASSIC_PLAN,
    off: rgb(0x70_70_70),
    play: rgb(0xff_ff_ff),
    on_play: rgb(0x16_1616),
    dark: false,
    ground: rgb(0xf0_f0_f0),
    ground2: rgb(0xe3_e3_e3),
    line: rgb(0xd2_d2_d2),
    line2: rgb(0xa9_a9_a9),
    ink: rgb(0x16_1616),
    dim: rgb(0x70_70_70),
    field: rgb(0xff_ff_ff),
    on: rgb(0xcd_e1_f4),
    on_line: rgb(0x78_ab_d9),
    title: rgb(0xff_ff_ff),
    changed: rgb(0xe2_ee_fa),
    edge: rgb(0x3a_3e_43),
    white: rgb(0xff_ff_ff),
    grey: rgb(0xc2_c7_cc),
    grey2: rgb(0x95_9b_a1),
    tip: rgb(0xff_ff_e6),
    mark: rgb(0xff_f4_c8),
    word: rgb(0x0a_4a_a6),
    text: rgb(0x9b_3a_12),
    number: rgb(0x1c_74_49),
    black: rgb(0x2a_2a_2a),
    fault: rgb(0xbf_27_18),
    choice: rgb(0x2c_6f_b0),
    rock: rgb(0xa2_9a_8d),
    rock2: rgb(0x7d_76_6a),
    axes: [rgb(0xc2_33_23), rgb(0x2f_6f_d0), rgb(0x23_88_3a)],
};

pub const DARK: Look = Look {
    theme: Theme::Classic,
    sizes: CLASSIC_SIZES,
    plan: CLASSIC_PLAN,
    off: rgb(0x98_9c_a1),
    play: rgb(0x24_26_28),
    on_play: rgb(0xde_de_de),
    dark: true,
    ground: rgb(0x36_38_3b),
    ground2: rgb(0x2b_2d_2f),
    line: rgb(0x49_4c_50),
    line2: rgb(0x5f_63_68),
    ink: rgb(0xde_de_de),
    dim: rgb(0x98_9c_a1),
    field: rgb(0x24_26_28),
    on: rgb(0x2f_4d_69),
    on_line: rgb(0x5c_92_c4),
    title: rgb(0x2b_2d_2f),
    changed: rgb(0x2b_3b_4b),
    edge: rgb(0xcf_d4_d8),
    white: rgb(0x44_48_4c),
    grey: rgb(0x74_79_7f),
    grey2: rgb(0x56_5b_60),
    tip: rgb(0x1e_20_22),
    mark: rgb(0x40_39_1f),
    word: rgb(0x7f_b4_ee),
    text: rgb(0xe2_a0_7a),
    number: rgb(0x8f_cf_9f),
    black: rgb(0x11_11_11),
    fault: rgb(0xff_7d_69),
    choice: rgb(0x2c_6f_b0),
    rock: rgb(0x8b_84_78),
    rock2: rgb(0x5e_59_4f),
    axes: [rgb(0xff_7a_68), rgb(0x7d_b4_ff), rgb(0x62_d0_7a)],
};

pub const ABOVE: Look = Look {
    theme: Theme::Above,
    sizes: Sizes {
        text: 14.0,
        line: 20.0,
        row: 28.0,
        head: 20.0,
        big: 32.0,
        huge: 56.0,
    },
    plan: Plan {
        filled: true,
        rock: rgb(0xd5_d8_c8),
        room: rgb(0x1b_0f_15),
        wall: rgb(0x1b_0f_15),
        step: rgb(0x43_35_3d),
        edge: rgb(0x8d_80_88),
        shut: rgb(0xae_af_9f),
        name: rgb(0xd9_d2_c4),
        out_name: rgb(0x14_18_0f),
        grid: [[20, 24, 15, 19], [20, 24, 15, 43]],
        floor_grid: [[255, 255, 255, 11], [255, 255, 255, 26]],
    },
    off: rgb(0x0071_7864),
    play: rgb(0x1b_0f_15),
    on_play: rgb(0xf3_ef_e2),
    ground: rgb(0xd5_d8_c8),
    ground2: rgb(0xbc_c1_ad),
    line: rgb(0xa9_ae_9a),
    line2: rgb(0x6d_74_60),
    ink: rgb(0x14_18_0f),
    dim: rgb(0x47_4e_3f),
    field: rgb(0xd5_d8_c8),
    on: rgb(0xbc_c1_ad),
    on_line: rgb(0x14_18_0f),
    title: rgb(0xd5_d8_c8),
    changed: rgb(0xc5_c9_b6),
    edge: rgb(0x14_18_0f),
    tip: rgb(0xc5_c9_b6),
    mark: rgb(0xc5_c9_b6),
    word: rgb(0x17_49_8f),
    text: rgb(0x86_37_0f),
    number: rgb(0x1a_63_40),
    fault: rgb(0x8a_14_08),
    choice: rgb(0x1b_0f_15),
    ..LIGHT
};

pub const INSIDE: Look = Look {
    theme: Theme::Inside,
    sizes: Sizes {
        text: 13.0,
        line: 20.0,
        row: 26.0,
        head: 18.0,
        big: 28.0,
        huge: 46.0,
    },
    plan: Plan {
        filled: true,
        rock: rgb(0x4a_34_41),
        room: rgb(0x12_0a_0e),
        wall: rgb(0x9c_8a_92),
        step: rgb(0x3a_2c_34),
        edge: rgb(0x8d_80_88),
        shut: rgb(0x2e_1f_28),
        name: rgb(0xcd_bf_bd),
        out_name: rgb(0xf3_ef_e2),
        grid: [[255, 255, 255, 13], [255, 255, 255, 31]],
        floor_grid: [[255, 255, 255, 13], [255, 255, 255, 28]],
    },
    off: rgb(0x94_82_8b),
    play: rgb(0xf3_ef_e2),
    on_play: rgb(0x1b_0f_15),
    ground: rgb(0x38_23_2f),
    ground2: rgb(0x5a_3d_4e),
    line: rgb(0x5b_43_50),
    line2: rgb(0xa5_92_9b),
    ink: rgb(0xf3_ef_e2),
    dim: rgb(0xcd_bf_bd),
    field: rgb(0x38_23_2f),
    on: rgb(0x5a_3d_4e),
    on_line: rgb(0xf3_ef_e2),
    title: rgb(0x38_23_2f),
    changed: rgb(0x4a_30_40),
    edge: rgb(0xf3_ef_e2),
    tip: rgb(0x4a_30_40),
    mark: rgb(0x5a_3d_4e),
    word: rgb(0x9f_c9_ff),
    text: rgb(0xff_c0_8f),
    number: rgb(0x8f_cf_9f),
    fault: rgb(0xff_a4_96),
    choice: rgb(0x5a_3d_4e),
    ..DARK
};

pub const SHADOW: Tint = [0, 0, 0, 64];

pub mod view {
    use super::{Tint, rgb};
    pub const GROUND: Tint = rgb(0x00_00_00);
    pub const ROOM: Tint = rgb(0xd9_de_df);
    pub const SOLID: Tint = rgb(0x74_7c_81);
    pub const DOOR: Tint = rgb(0xf0_a0_43);
    pub const KEYS: [Tint; 3] = [rgb(0xff_3b_3b), rgb(0x2f_e0_7c), rgb(0x4d_8d_ff)];
    pub const ENEMY: Tint = rgb(0xff_6c_5c);
    pub const ENEMY_NAME: Tint = rgb(0xff_9d_90);
    pub const ITEM: Tint = rgb(0x6c_b4_ff);
    pub const TRIGGER: Tint = rgb(0x4f_dc_62);
    pub const LIGHT: Tint = rgb(0xf3_ec_c0);
    pub const CHOSEN: Tint = rgb(0xff_e0_00);
    pub const LINK: Tint = rgb(0xc7_9b_ff);
    pub const FAULT: Tint = rgb(0xff_4a_38);
    pub const NAME: Tint = rgb(0xae_b4_b7);
    pub const ACTIVE: Tint = rgb(0x78_ab_d9);
    pub const ARROW: Tint = rgb(0xa8_ad_b0);
}

impl Look {
    pub fn is_classic(&self) -> bool {
        self.theme == Theme::Classic
    }

    pub fn tall(&self) -> f32 {
        if self.is_classic() {
            0.0
        } else {
            self.sizes.row - 20.0
        }
    }

    pub fn icon(&self, class: &str) -> (Option<Tint>, Option<Tint>) {
        let edge = Some(self.edge);
        let solid = |hex: u32| (Some(rgb(hex)), edge);
        let bare = |hex: u32| (Some(rgb(hex)), None);
        let line = |hex: u32| (None, Some(rgb(hex)));
        match class {
            "k" => (None, edge),
            "fld" => (Some(self.field), Some(self.line2)),
            "tx" => (Some(self.ink), None),
            "w" => (Some(self.white), edge),
            "gr" => (Some(self.grey), edge),
            "gd" => (Some(self.grey2), edge),
            "rk" => (Some(self.rock), edge),
            "rkd" => (Some(self.rock2), edge),
            "y" => solid(0xff_d2_1f),
            "o" => solid(0xef_9a_36),
            "od" => solid(0xc0_6f16),
            "rd" => solid(0xe5_50_3f),
            "rdl" => solid(0xf3_89_7b),
            "rdd" => solid(0xa9_33_25),
            "br" => solid(0xc0_70_5a),
            "brl" => solid(0xd9_96_81),
            "brd" => solid(0x8d_4b_39),
            "bl" => solid(0x4d_94_d8),
            "gn" => solid(0x37_ad_4f),
            "sk" => (edge, None),
            "sw" => (Some(self.white), None),
            "sd" => (Some(self.black), None),
            "sr" => bare(0xd9_40_2f),
            "sb" => bare(0x2f_7b_c9),
            "sg" => bare(0x2b_9b_43),
            "so" => bare(0xe0_8a_22),
            "sy" => bare(0xff_d2_1f),
            "sv" => bare(0x8a_4f_d0),
            "lb" => line(0x4d_94_d8),
            "lg" => line(0x2b_9b_43),
            "lr" => line(0xd9_40_2f),
            "lm" => line(0xf0_d2_c8),
            "ls" => (None, Some(self.grey2)),
            _ => (None, None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn light(tint: Tint) -> f64 {
        let part = |v: u8| {
            let v = f64::from(v) / 255.0;
            if v <= 0.040_45 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * part(tint[0]) + 0.7152 * part(tint[1]) + 0.0722 * part(tint[2])
    }

    fn apart(a: Tint, b: Tint) -> f64 {
        let (a, b) = (light(a), light(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn words_can_be_read_on_every_ground_of_the_new_looks() {
        for look in [ABOVE, INSIDE] {
            for ground in [look.ground, look.field, look.changed, look.on, look.tip] {
                for words in [look.ink, look.dim, look.fault] {
                    assert!(apart(words, ground) >= 4.5, "{:?} {ground:?}", look.theme);
                }
            }
            for words in [look.word, look.text, look.number, look.fault] {
                assert!(
                    apart(words, look.field) >= 4.5,
                    "{:?} {words:?}",
                    look.theme
                );
            }
            assert!(apart(look.on_play, look.play) >= 4.5);
            assert!(apart(look.off, look.ground) >= 3.0);
            assert!(apart(look.line2, look.ground) >= 3.0);
            let plan = look.plan;
            assert!(apart(plan.name, plan.room) >= 4.5 && apart(plan.out_name, plan.rock) >= 4.5);
            assert!(apart(plan.out_name, plan.shut) >= 4.5);
            assert!(apart(plan.name, plan.step) >= 4.5);
            for key in view::KEYS {
                assert!(apart(key, plan.room) >= 4.5, "the name of a key: {key:?}");
            }
            for hue in [
                view::DOOR,
                view::ENEMY,
                view::ENEMY_NAME,
                view::ITEM,
                view::TRIGGER,
                view::LIGHT,
                view::LINK,
                view::CHOSEN,
            ] {
                assert!(apart(hue, plan.room) >= 4.5, "{hue:?}");
                assert!(apart(hue, plan.step) >= 4.0, "{hue:?} on a platform");
            }
        }
    }

    #[test]
    fn a_look_is_found_by_its_word() {
        for theme in Theme::ALL {
            assert_eq!(Theme::named(theme.word()), Some(theme));
            assert_eq!(theme.look(true).theme, theme);
        }
        assert_eq!(Theme::named("dark"), None);
    }
}
