use super::{Edge, Grip, LIGHT, Look, Sign, Skin, Theme, flat, rgb, shine, sweep};

const SKY: u32 = 0xd3_e3_fb;
const BLUE: u32 = 0x9e_be_f5;
const DEEP: u32 = 0x00_2d_96;
const NAVY: u32 = 0x00_00_80;
const BLACK: u32 = 0x00_00_00;
const WHITE: u32 = 0xff_ff_ff;

const LINE: Edge = Edge::Line(rgb(0x6a_8c_cb));
const RING: Edge = Edge::Line(rgb(NAVY));
const SOFT: Edge = Edge::Soft(rgb(0x00_3c_74));

pub const LOOK: Look = Look {
    theme: Theme::Bluestone,
    skin: Some(&SKIN),
    off: rgb(0x6c_78_90),
    ground: rgb(SKY),
    ground2: rgb(0xc4_da_fa),
    line: rgb(0xbf_d3_f3),
    line2: rgb(0x6a_8c_cb),
    ink: rgb(BLACK),
    dim: rgb(0x3e_4c_6a),
    on: rgb(0xff_d2_90),
    on_line: rgb(DEEP),
    title: rgb(SKY),
    changed: rgb(0xff_f0_c8),
    tip: rgb(0xff_ff_e1),
    fault: rgb(0xa8_16_08),
    word: rgb(0x0a_3c_a6),
    choice: rgb(0x31_6a_c5),
    ..LIGHT
};

const SKIN: Skin = Skin {
    window: shine([0x3c_92_fc, 0x05_57_e0, 0x02_42_c0], 0.2, Edge::None, WHITE),
    plate: None,
    rim: rgb(0x02_42_c0),
    frame: Edge::None,
    caps: [
        shine(
            [0x7f_ac_f8, 0x2f_72_ec, 0x1c_52_cc],
            0.5,
            Edge::Soft(rgb(WHITE)),
            WHITE,
        ),
        shine(
            [0xa8_c8_fc, 0x4c_8c_f8, 0x30_68_e0],
            0.5,
            Edge::Soft(rgb(WHITE)),
            WHITE,
        ),
    ],
    shut: [
        shine(
            [0xf0_a0_84, 0xe0_54_30, 0xb8_38_18],
            0.5,
            Edge::Soft(rgb(WHITE)),
            WHITE,
        ),
        shine(
            [0xf8_c0_a8, 0xf0_70_48, 0xd0_50_28],
            0.5,
            Edge::Soft(rgb(WHITE)),
            WHITE,
        ),
    ],
    menu: flat(BLUE, Edge::None, BLACK),
    menu_hot: shine([0xff_ff_de, 0xff_e6_b0, 0xff_cb_88], 0.5, RING, BLACK),
    menu_open: shine(
        [0xe3_ef_ff, 0xcb_e1_fc, 0x9c_bc_ee],
        0.5,
        Edge::Line(rgb(DEEP)),
        BLACK,
    ),
    shelf: flat(BLUE, Edge::None, BLACK),
    band: shine(
        [0xe3_ef_ff, 0xcb_e1_fc, 0x7b_a4_e0],
        0.5,
        Edge::Soft(rgb(0x3b_61_9c)),
        BLACK,
    ),
    grip: Grip::Dots(rgb(0x27_41_76), rgb(WHITE)),
    cut: [rgb(0x6a_8c_cb), rgb(0xf1_f9_ff)],
    tool: [
        shine([0xff_ff_de, 0xff_e6_b0, 0xff_cb_88], 0.5, RING, BLACK),
        shine([0xff_df_9a, 0xff_c3_74, 0xff_a6_4c], 0.5, RING, BLACK),
        shine([0xfe_80_3e, 0xff_b1_6d, 0xff_df_9a], 0.5, RING, BLACK),
    ],
    push: [
        shine([WHITE, 0xf2_f6_fe, 0xcc_da_f4], 0.7, SOFT, BLACK),
        shine([0xff_fd_f3, 0xfb_ef_cf, 0xf8_b8_50], 0.8, SOFT, BLACK),
        shine([0xc0_d0_ee, 0xd4_e0_f6, 0xe8_f0_fc], 0.5, SOFT, BLACK),
    ],
    push_left: false,
    head: [
        shine([0xd6_e5_fc, 0xb4_ce_f7, 0x86_ab_e5], 0.4, Edge::None, DEEP),
        shine([0x59_87_d6, 0x2f_63_bd, 0x03_39_91], 0.2, Edge::None, WHITE),
    ],
    head_grip: Grip::None,
    pane: Edge::Line(rgb(DEEP)),
    gutter: rgb(0x86_ab_e5),
    heading: shine(
        [0xf0_f6_ff, 0xd5_e5_fd, 0xa9_c7_f4],
        0.5,
        Edge::Raised(rgb(WHITE), rgb(0x6a_8c_cb)),
        BLACK,
    ),
    tabs_row: flat(BLUE, Edge::None, BLACK),
    tabs: [
        flat(WHITE, Edge::Line(rgb(DEEP)), BLACK),
        shine([0xe3_ef_ff, 0xc4_da_fa, 0xa4_c2_f2], 0.5, LINE, BLACK),
    ],
    slant: 0.0,
    low_row: flat(0xc4_da_fa, Edge::None, BLACK),
    low: [
        shine([0xff_df_9a, 0xff_c3_74, 0xff_a6_4c], 0.5, RING, BLACK),
        flat(0xc4_da_fa, Edge::None, BLACK),
    ],
    field: [Edge::Line(rgb(0x7f_9d_b9)), Edge::Line(rgb(DEEP))],
    typing: None,
    drop: [
        shine(
            [0xe3_ef_ff, 0xc6_da_fb, 0x9c_bc_ee],
            0.5,
            Edge::Soft(rgb(0x7f_9d_d0)),
            0x10_28_60,
        ),
        shine(
            [0xff_ff_de, 0xff_e6_b0, 0xff_cb_88],
            0.5,
            Edge::Soft(rgb(NAVY)),
            0x10_28_60,
        ),
    ],
    group: shine([0xe3_ef_ff, 0xcb_e1_fc, 0xa3_c1_f0], 0.5, Edge::None, DEEP),
    section: flat(0xc4_da_fa, Edge::None, DEEP),
    signs: [Sign::Box {
        ground: rgb(WHITE),
        edge: rgb(0x6a_8c_cb),
    }; 2],
    leaf: [
        flat(0x31_6a_c5, Edge::None, WHITE),
        flat(SKY, Edge::None, BLACK),
    ],
    row: [
        shine([0xff_df_9a, 0xff_c3_74, 0xff_a6_4c], 0.5, RING, BLACK),
        flat(0xff_f0_c8, Edge::None, BLACK),
    ],
    popup: flat(0xf6_f6_f6, Edge::Line(rgb(DEEP)), BLACK),
    popup_side: sweep([0xe3_ef_ff, 0xcb_e1_fc, 0x7b_a4_e0], 0.5, Edge::None, BLACK),
    popup_row: flat(0xff_ee_c2, RING, BLACK),
    bar: flat(0xf2_f6_fd, Edge::None, BLACK),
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
    bar_lines: true,
    status: flat(BLUE, Edge::None, BLACK),
    cell: Edge::Sunk(rgb(0x6a_8c_cb), rgb(0xe3_ef_ff)),
    tip: flat(0xff_ff_e1, Edge::Line(rgb(BLACK)), BLACK),
    note: flat(0xe3_ef_ff, LINE, BLACK),
};
