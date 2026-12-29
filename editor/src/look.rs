mod bluestone;
mod granite;
mod olivine;
mod sandstone;
mod slate;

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
    Olivine,
    Granite,
    Slate,
    Bluestone,
}

const GONE: [&str; 2] = ["above", "inside"];

impl Theme {
    pub const ALL: [Theme; 6] = [
        Theme::Sandstone,
        Theme::Olivine,
        Theme::Granite,
        Theme::Slate,
        Theme::Bluestone,
        Theme::Classic,
    ];

    pub fn word(self) -> &'static str {
        match self {
            Theme::Classic => "classic",
            Theme::Sandstone => "sandstone",
            Theme::Olivine => "olivine",
            Theme::Granite => "granite",
            Theme::Slate => "slate",
            Theme::Bluestone => "bluestone",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Theme::Classic => "Classic",
            Theme::Sandstone => "Sandstone",
            Theme::Olivine => "Olivine",
            Theme::Granite => "Granite",
            Theme::Slate => "Slate",
            Theme::Bluestone => "Bluestone",
        }
    }

    pub fn told(self) -> &'static str {
        match self {
            Theme::Classic => "Classic, as in 0.1",
            Theme::Sandstone => "Sandstone, light",
            Theme::Olivine => "Olivine, green",
            Theme::Granite => "Granite, grey",
            Theme::Slate => "Slate, silver",
            Theme::Bluestone => "Bluestone, blue",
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
            Theme::Olivine => {
                "The same window in olive green with light words, as the tools for shooters looked in 2004."
            }
            Theme::Granite => {
                "The same window in middle grey with dark fields, as the 3D programs had it."
            }
            Theme::Slate => {
                "The same window in silver, and every part of it hangs under a dark bar."
            }
            Theme::Bluestone => {
                "The same window in bright blue, and what is on or chosen is orange."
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
            Theme::Sandstone => sandstone::LOOK,
            Theme::Olivine => olivine::LOOK,
            Theme::Granite => granite::LOOK,
            Theme::Slate => slate::LOOK,
            Theme::Bluestone => bluestone::LOOK,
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
    Deep([Tint; 4]),
}

impl Edge {
    pub fn tint(self) -> Option<Tint> {
        match self {
            Edge::None => None,
            Edge::Line(tint) | Edge::Soft(tint) | Edge::Raised(_, tint) | Edge::Sunk(tint, _) => {
                Some(tint)
            }
            Edge::Deep([light, dark, ..]) => Some(if light[1] < dark[1] { light } else { dark }),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Slab {
    pub tints: [Tint; 3],
    pub part: f32,
    pub across: bool,
    pub edge: Edge,
    pub ink: Tint,
}

pub const fn flat(tint: u32, edge: Edge, ink: u32) -> Slab {
    Slab {
        tints: [rgb(tint); 3],
        part: 0.5,
        across: false,
        edge,
        ink: rgb(ink),
    }
}

pub const fn shine(tints: [u32; 3], part: f32, edge: Edge, ink: u32) -> Slab {
    Slab {
        tints: [rgb(tints[0]), rgb(tints[1]), rgb(tints[2])],
        part,
        across: false,
        edge,
        ink: rgb(ink),
    }
}

pub const fn sweep(tints: [u32; 3], part: f32, edge: Edge, ink: u32) -> Slab {
    Slab {
        across: true,
        ..shine(tints, part, edge, ink)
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
    Box { ground: Tint, edge: Tint },
    Arrow,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Typing {
    pub ground: Tint,
    pub ink: Tint,
    pub dim: Tint,
    pub line: Tint,
    pub changed: Tint,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Skin {
    pub window: Slab,
    pub plate: Option<Slab>,
    pub rim: Tint,
    pub frame: Edge,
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
    pub push_left: bool,
    pub head: [Slab; 2],
    pub head_grip: Grip,
    pub pane: Edge,
    pub gutter: Tint,
    pub heading: Slab,
    pub tabs_row: Slab,
    pub tabs: [Slab; 2],
    pub slant: f32,
    pub low_row: Slab,
    pub low: [Slab; 2],
    pub field: [Edge; 2],
    pub typing: Option<Typing>,
    pub drop: [Slab; 2],
    pub group: Slab,
    pub section: Slab,
    pub signs: [Sign; 2],
    pub leaf: [Slab; 2],
    pub row: [Slab; 2],
    pub popup: Slab,
    pub popup_side: Slab,
    pub popup_row: Slab,
    pub bar: Slab,
    pub thumb: [Slab; 2],
    pub bar_wide: f32,
    pub bar_ends: bool,
    pub bar_lines: bool,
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
    pub outline: Tint,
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
    outline: rgb(0x3a_3e_43),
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
    outline: rgb(0xcf_d4_d8),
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
    pub fn is_classic(&self) -> bool {
        self.theme == Theme::Classic
    }

    pub fn typing(self) -> Look {
        match self.skin.and_then(|s| s.typing) {
            Some(typing) => Look {
                field: typing.ground,
                ink: typing.ink,
                dim: typing.dim,
                off: typing.dim,
                edge: typing.ink,
                line: typing.line,
                changed: typing.changed,
                on: self.choice,
                dark: true,
                fault: rgb(0xff_a8_98),
                ..self
            },
            None => self,
        }
    }

    pub fn typed(self, tint: Tint) -> Tint {
        let inner = self.typing();
        match tint {
            _ if tint == self.ink => inner.ink,
            _ if tint == self.dim => inner.dim,
            _ if tint == self.fault => inner.fault,
            _ => tint,
        }
    }

    pub fn icon(&self, class: &str) -> (Option<Tint>, Option<Tint>) {
        let edge = Some(self.outline);
        let solid = |hex: u32| (Some(rgb(hex)), edge);
        let bare = |hex: u32| (Some(rgb(hex)), None);
        let line = |hex: u32| (None, Some(rgb(hex)));
        match class {
            "k" => (None, Some(self.edge)),
            "in" => (None, edge),
            "is" => (Some(self.outline), None),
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
            "sk" => (Some(self.edge), None),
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
        let mut faint = Vec::new();
        for look in Theme::ALL.map(|t| t.look(false)) {
            let Some(skin) = look.skin else {
                continue;
            };
            let mut reads = |what: &str, words: Tint, ground: Tint, least: f64| {
                let part = apart(words, ground);
                if part < least {
                    let name = look.theme.name();
                    faint.push(format!("{name} {what} {words:?} on {ground:?} {part:.2}"));
                }
            };
            for ground in [look.ground, look.ground2, look.changed, look.tip] {
                for words in [look.ink, look.dim, look.fault] {
                    reads("words", words, ground, 4.5);
                }
            }
            for words in [look.word, look.text, look.number] {
                reads("code", words, look.field, 4.5);
            }
            reads("off", look.off, look.ground, 3.0);
            for inner in [look, look.typing()] {
                for words in [inner.ink, inner.dim, inner.fault] {
                    reads("field", words, inner.field, 4.5);
                    reads("changed field", words, inner.changed, 4.5);
                }
                reads("off in a field", inner.off, inner.field, 3.0);
                reads("chosen letters", inner.ink, inner.on, 4.5);
            }
            let single = [
                ("window", skin.window),
                ("menu", skin.menu),
                ("menu_hot", skin.menu_hot),
                ("menu_open", skin.menu_open),
                ("band", skin.band),
                ("heading", skin.heading),
                ("group", skin.group),
                ("section", skin.section),
                ("popup", skin.popup),
                ("popup_row", skin.popup_row),
                ("status", skin.status),
                ("tip", skin.tip),
                ("note", skin.note),
            ];
            let pairs = [
                ("head", skin.head),
                ("tabs", skin.tabs),
                ("low", skin.low),
                ("leaf", skin.leaf),
                ("row", skin.row),
            ];
            let more = [("tool", skin.tool), ("push", skin.push)];
            let pairs = pairs.iter().flat_map(|(n, all)| all.map(|s| (*n, s)));
            let more = more.iter().flat_map(|(n, all)| all.map(|s| (*n, s)));
            for (name, slab) in single.into_iter().chain(pairs).chain(more) {
                let brow = usize::from(slab.part < 0.25);
                for ground in &slab.tints[brow..2] {
                    reads(name, slab.ink, *ground, 4.5);
                }
            }
        }
        assert!(faint.is_empty(), "{faint:#?}");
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
