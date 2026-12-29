use super::{Edge, Grip, LIGHT, Look, Sign, Skin, Theme, flat, rgb, shine};

const SILVER: u32 = 0xdf_de_e3;
const GUTTER: u32 = 0x6b_6a_74;
const BLUE: u32 = 0x43_56_7c;
const BLACK: u32 = 0x00_00_00;
const WHITE: u32 = 0xff_ff_ff;

const LINE: Edge = Edge::Line(rgb(0x8a_8a_9a));
const SOFT: Edge = Edge::Soft(rgb(0x4a_52_6a));
const DOWN: Edge = Edge::Sunk(rgb(0x8a_8a_9a), rgb(WHITE));

pub const LOOK: Look = Look {
    theme: Theme::Slate,
    skin: Some(&SKIN),
    off: rgb(0x76_75_7f),
    ground: rgb(SILVER),
    ground2: rgb(0xd0_cf_d7),
    line: rgb(0xcb_ca_d3),
    line2: rgb(0x90_90_a0),
    ink: rgb(BLACK),
    dim: rgb(0x50_50_5a),
    on: rgb(0xc9_d2_e6),
    on_line: rgb(BLUE),
    title: rgb(SILVER),
    changed: rgb(0xe8_ea_f2),
    tip: rgb(0xff_ff_e1),
    fault: rgb(0xb0_1c_10),
    choice: rgb(BLUE),
    word: rgb(0x1f_3f_86),
    ..LIGHT
};

const SKIN: Skin = Skin {
    window: shine(
        [0xfa_fa_fc, 0xd2_d3_de, 0xae_af_c1],
        0.4,
        Edge::None,
        0x0e_10_10,
    ),
    plate: None,
    rim: rgb(0xae_af_c1),
    frame: Edge::Line(rgb(0x6b_6c_80)),
    caps: [
        shine(
            [WHITE, 0xe4_e4_ec, 0xbf_c0_cf],
            0.5,
            Edge::Soft(rgb(0x7d_7e_93)),
            0x3a_3c_50,
        ),
        shine(
            [WHITE, 0xf4_f4_f8, 0xd6_d7_e2],
            0.5,
            Edge::Soft(rgb(0x5a_5c_72)),
            0x1e_20_30,
        ),
    ],
    shut: [
        shine(
            [0xea_9a_80, 0xd2_56_37, 0xb0_3d_20],
            0.5,
            Edge::Soft(rgb(0x7a_30_1c)),
            WHITE,
        ),
        shine(
            [0xf6_b7_a2, 0xe8_6f_50, 0xcb_4f_30],
            0.5,
            Edge::Soft(rgb(0x7a_30_1c)),
            WHITE,
        ),
    ],
    menu: flat(0xec_eb_f0, Edge::None, BLACK),
    menu_hot: flat(BLUE, Edge::None, WHITE),
    menu_open: flat(BLUE, Edge::None, WHITE),
    shelf: flat(SILVER, Edge::None, BLACK),
    band: shine(
        [0xfa_fa_fc, 0xe8_e8_ee, 0xcd_cd_d8],
        0.5,
        Edge::Soft(rgb(0xa9_a9_b8)),
        BLACK,
    ),
    grip: Grip::Dots(rgb(0x85_85_96), rgb(WHITE)),
    cut: [rgb(0xa9_a9_b8), rgb(WHITE)],
    tool: [
        flat(0xf6_f6_fa, Edge::Line(rgb(0x85_85_96)), BLACK),
        flat(WHITE, Edge::Line(rgb(0x3a_3a_46)), BLACK),
        flat(0xc4_c8_d6, Edge::Line(rgb(0x3a_3a_46)), BLACK),
    ],
    push: [
        shine([WHITE, 0xf2_f2_f6, 0xcf_cf_da], 0.7, SOFT, BLACK),
        shine([0xff_fd_f3, 0xfb_ef_cf, 0xf0_c4_65], 0.8, SOFT, BLACK),
        shine([0xc8_c8_d4, 0xd8_d8_e0, 0xe8_e8_ee], 0.5, SOFT, BLACK),
    ],
    push_left: false,
    head: [
        shine([0x66_69_78, 0x52_55_63, 0x42_44_51], 0.4, Edge::None, WHITE),
        shine([0x5c_72_9c, 0x45_5a_84, 0x35_47_6c], 0.4, Edge::None, WHITE),
    ],
    head_grip: Grip::Dots(rgb(0x24_25_2e), rgb(0x9c_9f_ae)),
    pane: Edge::Line(rgb(0x3f_3f_4a)),
    gutter: rgb(GUTTER),
    heading: shine(
        [WHITE, 0xec_ec_f1, 0xd3_d3_dd],
        0.6,
        Edge::Raised(rgb(WHITE), rgb(0xa9_a9_b8)),
        BLACK,
    ),
    tabs_row: flat(GUTTER, Edge::None, WHITE),
    tabs: [
        flat(0xf4_f4_f7, Edge::Line(rgb(0x2e_2e_38)), BLACK),
        flat(0xb4_b4_c0, Edge::Line(rgb(0x3f_3f_4a)), BLACK),
    ],
    slant: -12.0,
    low_row: flat(SILVER, Edge::None, BLACK),
    low: [
        flat(WHITE, LINE, BLACK),
        flat(SILVER, Edge::None, 0x3a_3a_46),
    ],
    field: [LINE, Edge::Line(rgb(BLUE))],
    typing: None,
    drop: [
        shine(
            [0xf6_f6_fa, 0xe0_e1_ea, 0xc6_c7_d6],
            0.5,
            Edge::Soft(rgb(0x9a_9b_ad)),
            0x2a_2c_3e,
        ),
        shine(
            [WHITE, 0xee_ee_f4, 0xd6_d7_e2],
            0.5,
            Edge::Soft(rgb(BLUE)),
            0x2a_2c_3e,
        ),
    ],
    group: shine(
        [0x6e_73_86, 0x62_67_79, 0x53_57_68],
        0.5,
        Edge::Raised(rgb(0x98_9c_ac), rgb(0x34_36_42)),
        WHITE,
    ),
    section: flat(0xd3_d2_da, Edge::None, BLACK),
    signs: [
        Sign::Arrow,
        Sign::Box {
            ground: rgb(WHITE),
            edge: rgb(0x7d_7e_93),
        },
    ],
    leaf: [
        flat(BLUE, Edge::None, WHITE),
        flat(0xd3_d2_da, Edge::None, BLACK),
    ],
    row: [
        flat(0xc9_d2_e6, Edge::Line(rgb(BLUE)), BLACK),
        flat(0xe8_ea_f2, Edge::None, BLACK),
    ],
    popup: flat(WHITE, Edge::Line(rgb(0x5a_5c_72)), BLACK),
    popup_side: flat(0xe6_e6_ec, Edge::None, BLACK),
    popup_row: flat(BLUE, Edge::None, WHITE),
    bar: flat(0xf0_f0_f4, Edge::None, BLACK),
    thumb: [
        shine(
            [0xfa_fa_fc, 0xe0_e1_ea, 0xc6_c7_d6],
            0.5,
            Edge::Soft(rgb(0x8a_8b_9e)),
            0x5a_5c_72,
        ),
        shine(
            [WHITE, 0xee_ee_f4, 0xd6_d7_e2],
            0.5,
            Edge::Soft(rgb(0x5a_5c_72)),
            0x5a_5c_72,
        ),
    ],
    bar_wide: 16.0,
    bar_ends: true,
    bar_lines: true,
    status: flat(SILVER, Edge::None, BLACK),
    cell: DOWN,
    tip: flat(0xff_ff_e1, Edge::Line(rgb(BLACK)), BLACK),
    note: flat(0xec_eb_f0, LINE, BLACK),
};
