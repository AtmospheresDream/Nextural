pub type Tint = [u8; 4];

pub const fn rgb(hex: u32) -> Tint {
    [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255]
}

pub const fn thin(tint: Tint, part: u8) -> Tint {
    [tint[0], tint[1], tint[2], part]
}

#[derive(Clone, Copy)]
pub struct Look {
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

pub const LIGHT: Look = Look {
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
