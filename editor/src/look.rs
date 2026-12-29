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
    Sandstone,
}

const GONE: [&str; 2] = ["above", "inside"];

impl Theme {
    pub const ALL: [Theme; 2] = [Theme::Sandstone, Theme::Classic];

    pub fn word(self) -> &'static str {
        match self {
            Theme::Classic => "classic",
            Theme::Sandstone => "sandstone",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Theme::Classic => "Classic",
            Theme::Sandstone => "Sandstone",
        }
    }

    pub fn says(self) -> &'static str {
        match self {
            Theme::Classic => {
                "The window of Quarry 0.1: four views, tools at the left, values at the right."
            }
            Theme::Sandstone => {
                "Everything has a name. The Toolbox has what you build with, the Map Explorer lists your map, and Properties changes it."
            }
        }
    }

    pub fn named(word: &str) -> Option<Theme> {
        if GONE.contains(&word) {
            return Some(Theme::Sandstone);
        }
        Theme::ALL.into_iter().find(|t| t.word() == word)
    }

    pub fn look(self, dark: bool) -> Look {
        match self {
            Theme::Classic if dark => DARK,
            Theme::Classic => LIGHT,
            Theme::Sandstone => SANDSTONE,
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
}

impl Sizes {
    pub fn times(&self, by: f32) -> Sizes {
        Sizes {
            text: self.text * by,
            line: self.line * by,
            row: self.row * by,
            head: self.head * by,
            big: self.big * by,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Edge {
    None,
    Line(Tint),
    Soft(Tint),
    Raised(Tint, Tint),
    Sunk(Tint, Tint),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Slab {
    pub tints: [Tint; 3],
    pub part: f32,
    pub edge: Edge,
    pub ink: Tint,
}

pub const fn flat(tint: u32, edge: Edge, ink: u32) -> Slab {
    Slab {
        tints: [rgb(tint); 3],
        part: 0.5,
        edge,
        ink: rgb(ink),
    }
}

pub const fn shine(tints: [u32; 3], part: f32, edge: Edge, ink: u32) -> Slab {
    Slab {
        tints: [rgb(tints[0]), rgb(tints[1]), rgb(tints[2])],
        part,
        edge,
        ink: rgb(ink),
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Grip {
    None,
    Dots(Tint, Tint),
    Ridge(Tint, Tint),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sign {
    Box,
    Arrow,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Skin {
    pub window: Slab,
    pub caps: [Slab; 2],
    pub shut: [Slab; 2],
    pub menu: Slab,
    pub menu_hot: Slab,
    pub menu_open: Slab,
    pub shelf: Slab,
    pub band: Slab,
    pub grip: Grip,
    pub cut: [Tint; 2],
    pub tool: [Slab; 3],
    pub push: [Slab; 3],
    pub head: [Slab; 2],
    pub heading: Slab,
    pub tabs_row: Slab,
    pub tabs: [Slab; 2],
    pub slant: f32,
    pub low_row: Slab,
    pub low: [Slab; 2],
    pub field: [Edge; 2],
    pub drop: [Slab; 2],
    pub group: Slab,
    pub section: Slab,
    pub sign: Sign,
    pub leaf: [Slab; 2],
    pub row: [Slab; 2],
    pub popup: Slab,
    pub popup_side: Slab,
    pub popup_row: Slab,
    pub bar: Slab,
    pub thumb: [Slab; 2],
    pub bar_wide: f32,
    pub bar_ends: bool,
    pub status: Slab,
    pub cell: Edge,
    pub tip: Slab,
    pub note: Slab,
}

#[derive(Clone, Copy)]
pub struct Look {
    pub theme: Theme,
    pub sizes: Sizes,
    pub skin: Option<&'static Skin>,
    pub off: Tint,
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
};

pub const LIGHT: Look = Look {
    theme: Theme::Classic,
    sizes: CLASSIC_SIZES,
    skin: None,
    off: rgb(0x70_70_70),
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
    skin: None,
    off: rgb(0x98_9c_a1),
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

pub const SANDSTONE: Look = Look {
    theme: Theme::Sandstone,
    skin: Some(&SANDSTONE_SKIN),
    off: rgb(0x7d_79_69),
    ground: rgb(0xec_e9_d8),
    ground2: rgb(0xe2_df_ce),
    line: rgb(0xd9_d5_c3),
    line2: rgb(0xac_a8_99),
    ink: rgb(0x00_00_00),
    dim: rgb(0x55_52_47),
    field: rgb(0xff_ff_ff),
    on: rgb(0xc1_d2_ee),
    on_line: rgb(0x31_6a_c5),
    title: rgb(0xec_e9_d8),
    changed: rgb(0xe3_eb_f8),
    tip: rgb(0xff_ff_e1),
    mark: rgb(0xff_f4_c8),
    choice: rgb(0x31_6a_c5),
    fault: rgb(0xb0_1c_10),
    ..LIGHT
};

const BLUE: u32 = 0x31_6a_c5;
const STONE: u32 = 0xec_e9_d8;
const STONE_LINE: Tint = rgb(0xac_a8_99);
const FIELD_LINE: Tint = rgb(0x7f_9d_b9);

const SANDSTONE_SKIN: Skin = Skin {
    window: shine(
        [0x4b_8a_e0, 0x2c_69_c6, 0x24_58_ac],
        0.2,
        Edge::None,
        0xff_ff_ff,
    ),
    caps: [
        shine(
            [0x7f_ac_ee, 0x3f_78_d2, 0x2b_60_ba],
            0.5,
            Edge::Soft(rgb(0xc6_d8_f5)),
            0xff_ff_ff,
        ),
        shine(
            [0xa5_c6_f6, 0x5a_92_e4, 0x41_78_cf],
            0.5,
            Edge::Soft(rgb(0xff_ff_ff)),
            0xff_ff_ff,
        ),
    ],
    shut: [
        shine(
            [0xea_9a_80, 0xd2_56_37, 0xb0_3d_20],
            0.5,
            Edge::Soft(rgb(0xf4_d5_cb)),
            0xff_ff_ff,
        ),
        shine(
            [0xf6_b7_a2, 0xe8_6f_50, 0xcb_4f_30],
            0.5,
            Edge::Soft(rgb(0xff_ff_ff)),
            0xff_ff_ff,
        ),
    ],
    menu: flat(0xf1_ef_e2, Edge::None, 0x00_00_00),
    menu_hot: flat(0xc1_d2_ee, Edge::Line(rgb(BLUE)), 0x00_00_00),
    menu_open: flat(0xf9_f8_f4, Edge::Line(rgb(0x8a_86_7a)), 0x00_00_00),
    shelf: flat(0xe5_e3_d4, Edge::None, 0x00_00_00),
    band: shine(
        [0xfb_fa_f7, 0xec_e8_e0, 0xc7_c5_b0],
        0.5,
        Edge::Soft(rgb(0xb4_b1_9c)),
        0x00_00_00,
    ),
    grip: Grip::Dots(rgb(0x9b_98_84), rgb(0xff_ff_ff)),
    cut: [rgb(0xb5_b2_9e), rgb(0xff_ff_ff)],
    tool: [
        flat(0xc1_d2_ee, Edge::Line(rgb(BLUE)), 0x00_00_00),
        flat(0xe1_e6_e8, Edge::Line(rgb(BLUE)), 0x00_00_00),
        flat(0x98_b5_e2, Edge::Line(rgb(0x1f_4d_96)), 0x00_00_00),
    ],
    push: [
        shine(
            [0xff_ff_ff, 0xf4_f3_ee, 0xdc_d8_ca],
            0.75,
            Edge::Soft(rgb(0x3f_5f_86)),
            0x00_00_00,
        ),
        shine(
            [0xff_fd_f3, 0xfb_ef_cf, 0xf0_c4_65],
            0.8,
            Edge::Soft(rgb(0x3f_5f_86)),
            0x00_00_00,
        ),
        shine(
            [0xd6_d2_c2, 0xe2_df_d2, 0xec_ea_e0],
            0.5,
            Edge::Soft(rgb(0x3f_5f_86)),
            0x00_00_00,
        ),
    ],
    head: [
        shine(
            [0xd6_d2_c5, 0xcc_c7_ba, 0xc2_bd_ae],
            0.5,
            Edge::None,
            0x00_00_00,
        ),
        shine(
            [0x3a_72_cc, 0x2d_66_c3, 0x25_58_ae],
            0.4,
            Edge::None,
            0xff_ff_ff,
        ),
    ],
    heading: shine(
        [0xfa_f9_f4, STONE, 0xda_d6_c4],
        0.7,
        Edge::Raised(rgb(0xff_ff_ff), STONE_LINE),
        0x00_00_00,
    ),
    tabs_row: flat(0xe2_df_ce, Edge::None, 0x00_00_00),
    tabs: [
        flat(0xff_ff_ff, Edge::Line(FIELD_LINE), 0x00_00_00),
        shine(
            [0xfd_fc_f8, 0xf3_f1_e7, 0xe9_e6_d8],
            0.5,
            Edge::Line(STONE_LINE),
            0x00_00_00,
        ),
    ],
    slant: 14.0,
    low_row: flat(0xe2_df_ce, Edge::None, 0x00_00_00),
    low: [
        flat(0xff_ff_ff, Edge::Line(STONE_LINE), 0x00_00_00),
        flat(0xe2_df_ce, Edge::None, 0x4a_47_3d),
    ],
    field: [Edge::Line(FIELD_LINE), Edge::Line(rgb(BLUE))],
    drop: [
        shine(
            [0xe4_ed_fd, 0xcb_dc_f8, 0xb2_c9_f0],
            0.5,
            Edge::Soft(rgb(0x9d_b4_da)),
            0x2a_3f_63,
        ),
        shine(
            [0xfb_fd_ff, 0xdd_e9_fd, 0xc2_d6_f8],
            0.5,
            Edge::Soft(rgb(BLUE)),
            0x2a_3f_63,
        ),
    ],
    group: shine(
        [0xf0_ee_e2, 0xe1_dd_cc, 0xcf_cb_b8],
        0.5,
        Edge::None,
        0x00_00_00,
    ),
    section: flat(0xe9_e6_d6, Edge::None, 0x00_00_00),
    sign: Sign::Box,
    leaf: [
        flat(BLUE, Edge::None, 0xff_ff_ff),
        flat(0xec_e9_d8, Edge::None, 0x00_00_00),
    ],
    row: [
        flat(0xc1_d2_ee, Edge::Line(rgb(BLUE)), 0x00_00_00),
        flat(0xe3_eb_f8, Edge::None, 0x00_00_00),
    ],
    popup: flat(0xfd_fd_fb, Edge::Line(rgb(0x8a_86_7a)), 0x00_00_00),
    popup_side: flat(0xe9_e6_d9, Edge::None, 0x00_00_00),
    popup_row: flat(0xc1_d2_ee, Edge::Line(rgb(BLUE)), 0x00_00_00),
    bar: flat(0xf4_f3_ec, Edge::None, 0x00_00_00),
    thumb: [
        shine(
            [0xe0_ea_fe, 0xc9_d9_fb, 0xb4_c9_f3],
            0.5,
            Edge::Soft(rgb(0x93_ad_dc)),
            0x4d_61_85,
        ),
        shine(
            [0xf4_f8_ff, 0xdb_e7_ff, 0xc3_d6_fc],
            0.5,
            Edge::Soft(rgb(0x5d_82_c4)),
            0x4d_61_85,
        ),
    ],
    bar_wide: 16.0,
    bar_ends: true,
    status: flat(STONE, Edge::None, 0x00_00_00),
    cell: Edge::Sunk(STONE_LINE, rgb(0xff_ff_ff)),
    tip: flat(0xff_ff_e1, Edge::Line(rgb(0x00_00_00)), 0x00_00_00),
    note: flat(STONE, Edge::Line(STONE_LINE), 0x00_00_00),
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
    fn words_can_be_read_on_every_ground_of_the_new_themes() {
        for look in Theme::ALL.map(|t| t.look(false)) {
            let Some(skin) = look.skin else {
                continue;
            };
            for ground in [
                look.ground,
                look.ground2,
                look.field,
                look.changed,
                look.tip,
            ] {
                for words in [look.ink, look.dim, look.fault] {
                    assert!(apart(words, ground) >= 4.5, "{:?} {ground:?}", look.theme);
                }
            }
            for words in [look.word, look.text, look.number, look.fault] {
                assert!(apart(words, look.field) >= 4.5, "{words:?}");
            }
            assert!(apart(look.off, look.ground) >= 3.0 && apart(look.off, look.field) >= 3.0);
            let single = [
                skin.window,
                skin.menu,
                skin.menu_hot,
                skin.menu_open,
                skin.band,
                skin.heading,
                skin.group,
                skin.section,
                skin.popup,
                skin.popup_row,
                skin.status,
                skin.tip,
                skin.note,
            ];
            let pairs = [skin.head, skin.tabs, skin.low, skin.leaf, skin.row];
            let more = [skin.tool, skin.push];
            let all = single.iter().chain(pairs.iter().flatten());
            for slab in all.chain(more.iter().flatten()) {
                let brow = usize::from(slab.part < 0.25);
                for ground in &slab.tints[brow..2] {
                    assert!(apart(slab.ink, *ground) >= 4.5, "{slab:?}");
                }
            }
        }
    }

    #[test]
    fn a_look_is_found_by_its_word() {
        for theme in Theme::ALL {
            assert_eq!(Theme::named(theme.word()), Some(theme));
            assert_eq!(theme.look(true).theme, theme);
        }
        for old in GONE {
            assert_eq!(Theme::named(old), Some(Theme::Sandstone));
        }
        assert_eq!(Theme::named("dark"), None);
    }
}
