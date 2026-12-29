use super::{Edge, Grip, LIGHT, Look, Sign, Skin, Theme, Tint, flat, rgb, shine};

pub const LOOK: Look = Look {
    theme: Theme::Sandstone,
    skin: Some(&SKIN),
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

const SKIN: Skin = Skin {
    window: shine(
        [0x4b_8a_e0, 0x2c_69_c6, 0x24_58_ac],
        0.2,
        Edge::None,
        0xff_ff_ff,
    ),
    plate: None,
    rim: rgb(0x24_58_ac),
    frame: Edge::None,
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
    push_left: false,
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
    head_grip: Grip::None,
    pane: Edge::Line(STONE_LINE),
    gutter: rgb(0xe2_df_ce),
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
    typing: None,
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
    signs: [Sign::Box {
        ground: rgb(0xff_ff_ff),
        edge: rgb(0x7b_86_94),
    }; 2],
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
    bar_lines: true,
    status: flat(STONE, Edge::None, 0x00_00_00),
    cell: Edge::Sunk(STONE_LINE, rgb(0xff_ff_ff)),
    tip: flat(0xff_ff_e1, Edge::Line(rgb(0x00_00_00)), 0x00_00_00),
    note: flat(STONE, Edge::Line(STONE_LINE), 0x00_00_00),
};
