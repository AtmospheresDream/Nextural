use super::{Edge, Grip, LIGHT, Look, Sign, Skin, Theme, flat, rgb};

const GREEN: u32 = 0x4c_58_44;
const DEEP: u32 = 0x3e_46_37;
const PALE: u32 = 0x5a_67_51;
const WORDS: u32 = 0xe2_e7_da;
const YELLOW: u32 = 0xe0_d0_60;
const GOLD: u32 = 0x7f_73_29;
const WHITE: u32 = 0xff_ff_ff;

const UP: Edge = Edge::Raised(rgb(0x80_80_80), rgb(0x28_2e_22));
const DOWN: Edge = Edge::Sunk(rgb(0x28_2e_22), rgb(0x80_80_80));
const LOW: Edge = Edge::Raised(rgb(0x6c_77_63), rgb(0x2f_36_29));

pub const LOOK: Look = Look {
    theme: Theme::Olivine,
    skin: Some(&SKIN),
    dark: true,
    off: rgb(0xa8_ae_9f),
    ground: rgb(GREEN),
    ground2: rgb(0x46_51_3e),
    line: rgb(0x64_6f_5a),
    line2: rgb(0x7b_84_71),
    ink: rgb(WORDS),
    dim: rgb(0xc8_cf_bc),
    field: rgb(DEEP),
    on: rgb(0x6b_66_30),
    on_line: rgb(0xc4_b5_50),
    title: rgb(GREEN),
    changed: rgb(0x4a_54_42),
    edge: rgb(0xd8_de_d3),
    outline: rgb(0x16_19_12),
    white: rgb(0xf0_f2_ea),
    grey: rgb(0xb9_bf_b0),
    grey2: rgb(0x87_8e_7e),
    tip: rgb(0x34_3b_2e),
    mark: rgb(0x5d_5a_2a),
    word: rgb(YELLOW),
    text: rgb(0xf0_b8_90),
    number: rgb(0xa9_d8_9a),
    black: rgb(0x20_24_1c),
    fault: rgb(0xff_bd_b0),
    choice: rgb(GOLD),
    axes: [rgb(0xff_a0_90), rgb(0x9c_c8_ff), rgb(0x8c_e0_9c)],
    ..LIGHT
};

const SKIN: Skin = Skin {
    window: flat(GREEN, Edge::None, WHITE),
    plate: Some(flat(0x8d_98_80, DOWN, WORDS)),
    rim: rgb(GREEN),
    frame: Edge::Raised(rgb(0x80_80_80), rgb(0x14_17_10)),
    caps: [flat(GREEN, UP, 0xc8_cf_bc), flat(PALE, UP, WHITE)],
    shut: [flat(GREEN, UP, 0xc8_cf_bc), flat(PALE, UP, WHITE)],
    menu: flat(GREEN, Edge::None, WORDS),
    menu_hot: flat(PALE, UP, WHITE),
    menu_open: flat(DEEP, DOWN, WHITE),
    shelf: flat(GREEN, Edge::None, WORDS),
    band: flat(GREEN, LOW, WHITE),
    grip: Grip::Ridge(rgb(0x2f_36_29), rgb(0x80_80_80)),
    cut: [rgb(0x2f_36_29), rgb(0x6c_77_63)],
    tool: [
        flat(PALE, UP, WHITE),
        flat(0x35_3c_2f, DOWN, YELLOW),
        flat(0x2f_36_29, DOWN, YELLOW),
    ],
    push: [
        flat(GREEN, UP, WHITE),
        flat(PALE, UP, WHITE),
        flat(DEEP, DOWN, WHITE),
    ],
    push_left: true,
    head: [flat(GREEN, UP, WORDS), flat(GREEN, UP, YELLOW)],
    head_grip: Grip::None,
    pane: DOWN,
    gutter: rgb(GREEN),
    heading: flat(GREEN, UP, WORDS),
    tabs_row: flat(GREEN, Edge::None, WORDS),
    tabs: [flat(GREEN, UP, YELLOW), flat(0x44_4f_3c, LOW, 0xd4_da_ca)],
    slant: 0.0,
    low_row: flat(GREEN, Edge::None, WORDS),
    low: [
        flat(0x35_3c_2f, DOWN, YELLOW),
        flat(GREEN, Edge::None, 0xd4_da_ca),
    ],
    field: [DOWN, Edge::Sunk(rgb(0x14_17_10), rgb(0xc4_b5_50))],
    typing: None,
    drop: [
        flat(DEEP, Edge::None, 0xc8_cf_bc),
        flat(DEEP, Edge::None, YELLOW),
    ],
    group: flat(0x44_4f_3c, LOW, WORDS),
    section: flat(GREEN, Edge::None, WORDS),
    signs: [Sign::Box {
        ground: rgb(0x35_3c_2f),
        edge: rgb(0x80_80_80),
    }; 2],
    leaf: [flat(GOLD, Edge::None, WHITE), flat(PALE, Edge::None, WHITE)],
    row: [
        flat(GOLD, Edge::None, WHITE),
        flat(GREEN, Edge::None, WORDS),
    ],
    popup: flat(GREEN, Edge::Raised(rgb(0x80_80_80), rgb(0x14_17_10)), WORDS),
    popup_side: flat(GREEN, Edge::None, WORDS),
    popup_row: flat(GOLD, Edge::None, WHITE),
    bar: flat(0x44_4f_3c, Edge::None, WORDS),
    thumb: [flat(GREEN, UP, 0xd8_de_d3), flat(PALE, UP, WHITE)],
    bar_wide: 16.0,
    bar_ends: true,
    bar_lines: false,
    status: flat(GREEN, Edge::None, WORDS),
    cell: Edge::Sunk(rgb(0x2f_36_29), rgb(0x6c_77_63)),
    tip: flat(0xc4_b5_50, Edge::Line(rgb(0x14_17_10)), 0x14_17_10),
    note: flat(GREEN, DOWN, WORDS),
};
