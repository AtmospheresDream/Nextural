use super::{Edge, Grip, LIGHT, Look, Sign, Skin, Theme, Typing, flat, rgb, shine};

const GREY: u32 = 0xac_a8_a7;
const LIST: u32 = 0xbd_ba_b9;
const PALE: u32 = 0xc4_c1_c0;
const WHITE: u32 = 0xf2_f0_ef;
const COAL: u32 = 0x36_34_35;
const STEEL: u32 = 0x89_9a_a4;
const BLUE: u32 = 0x56_6e_86;
const BLACK: u32 = 0x00_00_00;

const UP: Edge = Edge::Raised(rgb(0xdc_da_d9), rgb(0x4a_47_46));
const DOWN: Edge = Edge::Sunk(rgb(0x4a_47_46), rgb(0xe6_e4_e3));
const LOW: Edge = Edge::Raised(rgb(0xd0_cd_cc), rgb(0x78_74_73));
const BUTTON: Edge = Edge::Deep([
    rgb(0xe2_e0_df),
    rgb(0x33_31_30),
    rgb(0xc6_c3_c2),
    rgb(0x82_7e_7d),
]);
const PRESSED: Edge = Edge::Deep([
    rgb(0x33_31_30),
    rgb(0xe2_e0_df),
    rgb(0x82_7e_7d),
    rgb(0xc6_c3_c2),
]);

pub const LOOK: Look = Look {
    theme: Theme::Granite,
    skin: Some(&SKIN),
    off: rgb(0x58_55_54),
    ground: rgb(GREY),
    ground2: rgb(0xa1_9d_9c),
    line: rgb(0x98_94_93),
    line2: rgb(0x6a_66_65),
    ink: rgb(BLACK),
    dim: rgb(0x34_31_30),
    field: rgb(LIST),
    on: rgb(WHITE),
    on_line: rgb(0x3c_55_70),
    title: rgb(GREY),
    changed: rgb(0xcb_c8_c7),
    edge: rgb(0x24_22_21),
    outline: rgb(0x24_22_21),
    tip: rgb(0xe8_e4_c8),
    mark: rgb(0xe8_d8_80),
    word: rgb(0x14_32_70),
    text: rgb(0x6a_22_06),
    number: rgb(0x0c_46_20),
    fault: rgb(0x6a_0a_00),
    choice: rgb(BLUE),
    ..LIGHT
};

const SKIN: Skin = Skin {
    window: shine(
        [0x74_8c_a4, 0x5a_72_8a, 0x4a_60_76],
        0.2,
        Edge::None,
        0xff_ff_ff,
    ),
    plate: None,
    rim: rgb(0x4a_60_76),
    frame: Edge::Raised(rgb(0x8e_a6_bc), rgb(0x22_30_3e)),
    caps: [flat(0xb4_b1_b0, UP, BLACK), flat(0xd0_ce_cd, UP, BLACK)],
    shut: [flat(0xb4_b1_b0, UP, BLACK), flat(0xd0_ce_cd, UP, BLACK)],
    menu: flat(GREY, Edge::None, BLACK),
    menu_hot: flat(PALE, UP, BLACK),
    menu_open: flat(BLUE, Edge::Line(rgb(0x24_22_21)), 0xff_ff_ff),
    shelf: flat(GREY, Edge::None, BLACK),
    band: flat(GREY, LOW, BLACK),
    grip: Grip::None,
    cut: [rgb(0x78_74_73), rgb(0xd0_cd_cc)],
    tool: [
        flat(PALE, UP, BLACK),
        flat(WHITE, DOWN, BLACK),
        flat(0xdc_da_d9, DOWN, BLACK),
    ],
    push: [
        flat(0xb8_b5_b4, BUTTON, BLACK),
        flat(PALE, BUTTON, BLACK),
        flat(WHITE, PRESSED, BLACK),
    ],
    push_left: false,
    head: [
        flat(STEEL, Edge::Raised(rgb(0xb7_c5_ce), rgb(0x46_54_5e)), BLACK),
        flat(
            BLUE,
            Edge::Raised(rgb(0x90_a8_be), rgb(0x24_34_44)),
            0xff_ff_ff,
        ),
    ],
    head_grip: Grip::None,
    pane: Edge::Raised(rgb(0xd0_cd_cc), rgb(0x33_31_30)),
    gutter: rgb(0x7c_78_77),
    heading: flat(0xb4_b1_b0, UP, BLACK),
    tabs_row: flat(0x7c_78_77, Edge::None, BLACK),
    tabs: [flat(GREY, UP, BLACK), flat(0x94_90_8f, LOW, BLACK)],
    slant: 0.0,
    low_row: flat(GREY, Edge::None, BLACK),
    low: [flat(WHITE, DOWN, BLACK), flat(GREY, Edge::None, BLACK)],
    field: [
        Edge::Sunk(rgb(0x12_11_11), rgb(0xe2_e0_df)),
        Edge::Sunk(rgb(0x12_11_11), rgb(0xff_ff_ff)),
    ],
    typing: Some(Typing {
        ground: rgb(COAL),
        ink: rgb(0xf4_f2_f1),
        dim: rgb(0xb8_b5_b3),
        line: rgb(0x55_52_52),
        changed: rgb(0x45_42_43),
    }),
    drop: [flat(0x98_94_93, UP, BLACK), flat(PALE, UP, BLACK)],
    group: flat(STEEL, Edge::Raised(rgb(0xb7_c5_ce), rgb(0x46_54_5e)), BLACK),
    section: flat(PALE, Edge::None, BLACK),
    signs: [
        Sign::Arrow,
        Sign::Box {
            ground: rgb(0xdc_da_d9),
            edge: rgb(0x4a_47_46),
        },
    ],
    leaf: [
        flat(BLUE, Edge::None, 0xff_ff_ff),
        flat(0xdc_da_d9, Edge::None, BLACK),
    ],
    row: [
        flat(WHITE, DOWN, BLACK),
        flat(0xcb_c8_c7, Edge::None, BLACK),
    ],
    popup: flat(LIST, Edge::Raised(rgb(0xec_ea_e9), rgb(0x24_22_21)), BLACK),
    popup_side: flat(GREY, Edge::None, BLACK),
    popup_row: flat(BLUE, Edge::None, 0xff_ff_ff),
    bar: flat(0x90_8c_8b, Edge::None, BLACK),
    thumb: [flat(0xb8_b5_b4, UP, BLACK), flat(0xd0_ce_cd, UP, BLACK)],
    bar_wide: 15.0,
    bar_ends: true,
    bar_lines: false,
    status: flat(GREY, Edge::None, BLACK),
    cell: Edge::Sunk(rgb(0x78_74_73), rgb(0xd0_cd_cc)),
    tip: flat(0xff_ff_dc, Edge::Line(rgb(BLACK)), BLACK),
    note: flat(LIST, DOWN, BLACK),
};
