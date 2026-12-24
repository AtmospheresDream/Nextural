use super::space::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    Panel,
    WallLamp,
    Pipes,
    Vent,
    Crates,
    Barrels,
    Console,
    Shelf,
    Machine,
    Tank,
    Vat,
    Desk,
    Couch,
    Vending,
    Poster,
    Plant,
    Rack,
    Slab,
    Torch,
    Statue,
    Bones,
    Rubble,
    Growth,
    Rocks,
    Palms,
}

pub struct Lamp {
    pub panel: &'static str,
    pub strip: &'static str,
    pub color: [f64; 3],
}

pub struct Theme {
    #[cfg_attr(not(test), expect(dead_code))]
    pub name: &'static str,
    pub music: &'static [&'static str],
    pub sky: &'static str,
    pub floor: &'static str,
    pub floor_alt: &'static str,
    pub wall: &'static str,
    pub wall_alt: &'static str,
    pub inset: &'static str,
    pub pipe: &'static str,
    pub ceiling: &'static str,
    pub trim: &'static str,
    pub door: &'static str,
    pub crate_skins: [&'static str; 2],
    pub lamp: Lamp,
    pub ahead: Lamp,
    pub ambient: [f64; 3],
    pub power: f64,
    pub sky_light: [f64; 3],
    pub sun: [f64; 3],
    pub outdoors: bool,
    pub pools: bool,
    pub bays: &'static [Piece],
    pub corners: &'static [Piece],
    pub islands: &'static [Piece],
    pub scales: &'static [(&'static str, i32)],
}

pub const SCALES: [(&str, i32); 41] = [
    ("danger6", 128),
    ("light5", 64),
    ("redlight", 64),
    ("lightstripe4", 64),
    ("doorlight", 64),
    ("doorlight0", 64),
    ("doorlight1", 64),
    ("doorlight2", 64),
    ("light6", 64),
    ("light12", 64),
    ("exitsign", 128),
    ("tile315", 256),
    ("tile137", 256),
    ("tile107", 256),
    ("tile326", 256),
    ("tile218", 256),
    ("tile167", 256),
    ("tile211", 128),
    ("tile215", 128),
    ("tile94", 256),
    ("tile08", 256),
    ("tile303", 256),
    ("tile351", 256),
    ("tile135", 256),
    ("tile336", 256),
    ("tile153", 256),
    ("tile512", 512),
    ("tile151", 512),
    ("tile121", 256),
    ("tile328", 512),
    ("tile327", 512),
    ("tile504", 128),
    ("tile510", 128),
    ("tile91", 256),
    ("tile354", 256),
    ("tile138", 256),
    ("tile189", 256),
    ("tile310", 256),
    ("tile187", 256),
    ("tile104", 256),
    ("slime", 256),
];

pub const THEMES: [Theme; 7] = [
    Theme {
        name: "Pump Works",
        music: &["zortch7", "zortch65"],
        sky: "ice",
        floor: "tile157",
        floor_alt: "tile137",
        wall: "tile512",
        wall_alt: "tile233",
        inset: "tile504",
        pipe: "tile321",
        ceiling: "tile138",
        trim: "tile218",
        door: "bigdoor26",
        crate_skins: ["tile320", "tile321"],
        lamp: Lamp {
            panel: "lightile04",
            strip: "light5",
            color: [0.55, 0.88, 1.0],
        },
        ahead: Lamp {
            panel: "lightile03",
            strip: "doorlight",
            color: [1.0, 0.78, 0.45],
        },
        ambient: [0.26, 0.31, 0.33],
        power: 1.37,
        sky_light: [0.35, 0.5, 0.6],
        sun: [0.60, 0.85, 1.0],
        outdoors: false,
        pools: true,
        bays: &[
            Piece::Pipes,
            Piece::Panel,
            Piece::WallLamp,
            Piece::Machine,
            Piece::Vent,
        ],
        corners: &[Piece::Tank, Piece::Barrels],
        islands: &[Piece::Tank, Piece::Machine],
        scales: &[],
    },
    Theme {
        name: "Foundry",
        music: &["zortch59", "zortch19"],
        sky: "crater",
        floor: "tile326",
        floor_alt: "tile107",
        wall: "tile514",
        wall_alt: "tile90",
        inset: "tile311",
        pipe: "tile325",
        ceiling: "tile124",
        trim: "tile315",
        door: "bigdoor29",
        crate_skins: ["tile305", "tile306"],
        lamp: Lamp {
            panel: "lightile03",
            strip: "light6",
            color: [1.0, 0.72, 0.4],
        },
        ahead: Lamp {
            panel: "lightile04",
            strip: "light5",
            color: [0.6, 0.88, 1.0],
        },
        ambient: [0.41, 0.35, 0.31],
        power: 1.5,
        sky_light: [0.5, 0.38, 0.3],
        sun: [1.0, 0.70, 0.45],
        outdoors: false,
        pools: false,
        bays: &[
            Piece::Machine,
            Piece::Panel,
            Piece::Vent,
            Piece::Crates,
            Piece::WallLamp,
            Piece::Pipes,
        ],
        corners: &[Piece::Crates, Piece::Barrels, Piece::Crates],
        islands: &[Piece::Crates, Piece::Machine],
        scales: &[],
    },
    Theme {
        name: "Cold Laboratory",
        music: &["zortch5", "zortch8"],
        sky: "icealt",
        floor: "tile153",
        floor_alt: "meschess",
        wall: "tile151",
        wall_alt: "tile138",
        inset: "tile215",
        pipe: "tile91",
        ceiling: "tile189",
        trim: "tile91",
        door: "bigdoor24",
        crate_skins: ["tile172", "tile91"],
        lamp: Lamp {
            panel: "roundlight5",
            strip: "doorlight",
            color: [0.86, 0.95, 1.0],
        },
        ahead: Lamp {
            panel: "light18",
            strip: "doorlight2",
            color: [0.5, 1.0, 0.6],
        },
        ambient: [0.25, 0.27, 0.28],
        power: 1.44,
        sky_light: [0.5, 0.6, 0.7],
        sun: [0.80, 0.90, 1.0],
        outdoors: false,
        pools: false,
        bays: &[
            Piece::Rack,
            Piece::Console,
            Piece::Vat,
            Piece::WallLamp,
            Piece::Shelf,
        ],
        corners: &[Piece::Vat, Piece::Crates],
        islands: &[Piece::Vat, Piece::Rack],
        scales: &[("meschess", 256)],
    },
    Theme {
        name: "Red Ward",
        music: &["zortch96", "zortch81"],
        sky: "default",
        floor: "tile157",
        floor_alt: "tile351",
        wall: "tile303",
        wall_alt: "tile327",
        inset: "tile104",
        pipe: "tile332",
        ceiling: "tile94",
        trim: "tile330",
        door: "bigdoor19",
        crate_skins: ["tile313", "tile305"],
        lamp: Lamp {
            panel: "ovenlight",
            strip: "redlight",
            color: [1.0, 0.5, 0.4],
        },
        ahead: Lamp {
            panel: "lightplate1",
            strip: "doorlight",
            color: [1.0, 0.94, 0.8],
        },
        ambient: [0.42, 0.34, 0.34],
        power: 1.7,
        sky_light: [0.6, 0.35, 0.35],
        sun: [1.0, 0.55, 0.45],
        outdoors: false,
        pools: false,
        bays: &[
            Piece::Panel,
            Piece::Growth,
            Piece::WallLamp,
            Piece::Shelf,
            Piece::Bones,
            Piece::Pipes,
        ],
        corners: &[Piece::Growth, Piece::Barrels],
        islands: &[Piece::Slab, Piece::Growth],
        scales: &[("tile133", 512), ("tile132", 512)],
    },
    Theme {
        name: "Dry Canyon",
        music: &["zortch13", "zortch68"],
        sky: "canyon",
        floor: "tile17",
        floor_alt: "tile31",
        wall: "tile515",
        wall_alt: "tile502",
        inset: "tile18",
        pipe: "tile310",
        ceiling: "tile18",
        trim: "tile310",
        door: "bigdoor28",
        crate_skins: ["tile310", "tile305"],
        lamp: Lamp {
            panel: "orangelight",
            strip: "light6",
            color: [1.0, 0.7, 0.4],
        },
        ahead: Lamp {
            panel: "lightile04",
            strip: "light5",
            color: [0.55, 0.88, 1.0],
        },
        ambient: [0.24, 0.24, 0.27],
        power: 1.3,
        sky_light: [0.38, 0.36, 0.42],
        sun: [1.0, 0.80, 0.54],
        outdoors: true,
        pools: false,
        bays: &[
            Piece::Rocks,
            Piece::Plant,
            Piece::Rocks,
            Piece::Crates,
            Piece::Palms,
        ],
        corners: &[Piece::Rocks, Piece::Palms, Piece::Rocks],
        islands: &[Piece::Rocks, Piece::Crates],
        scales: &[
            ("tile17", 1024),
            ("tile31", 1024),
            ("tile515", 1024),
            ("tile502", 1024),
            ("tile18", 1024),
        ],
    },
    Theme {
        name: "Night Shift",
        music: &["zortch98", "zortch23"],
        sky: "city",
        floor: "meschess3",
        floor_alt: "tile350",
        wall: "tile328",
        wall_alt: "tile101",
        inset: "tile338",
        pipe: "tile113",
        ceiling: "tile153",
        trim: "tile113",
        door: "bigdoor27",
        crate_skins: ["tile172", "tile304"],
        lamp: Lamp {
            panel: "lightile14",
            strip: "light6",
            color: [1.0, 0.93, 0.78],
        },
        ahead: Lamp {
            panel: "light19",
            strip: "doorlight0",
            color: [1.0, 0.5, 0.65],
        },
        ambient: [0.31, 0.31, 0.37],
        power: 1.44,
        sky_light: [0.3, 0.35, 0.6],
        sun: [0.60, 0.70, 1.0],
        outdoors: false,
        pools: false,
        bays: &[
            Piece::Desk,
            Piece::Poster,
            Piece::Couch,
            Piece::Vending,
            Piece::Shelf,
            Piece::WallLamp,
        ],
        corners: &[Piece::Plant, Piece::Vending, Piece::Plant],
        islands: &[Piece::Desk, Piece::Desk],
        scales: &[("meschess3", 256), ("tile113", 256), ("tile350", 512)],
    },
    Theme {
        name: "Old Crypt",
        music: &["zortch3", "zortch35"],
        sky: "night",
        floor: "tile135",
        floor_alt: "tile187",
        wall: "tile336",
        wall_alt: "tile354",
        inset: "tile361",
        pipe: "tile187",
        ceiling: "tile05",
        trim: "tile187",
        door: "bigdoor5",
        crate_skins: ["tile304", "tile310"],
        lamp: Lamp {
            panel: "orangelight",
            strip: "light6",
            color: [1.0, 0.62, 0.3],
        },
        ahead: Lamp {
            panel: "lightile19",
            strip: "light3",
            color: [0.72, 0.55, 1.0],
        },
        ambient: [0.27, 0.24, 0.29],
        power: 1.57,
        sky_light: [0.2, 0.2, 0.4],
        sun: [0.50, 0.56, 1.0],
        outdoors: false,
        pools: false,
        bays: &[
            Piece::Torch,
            Piece::Slab,
            Piece::Torch,
            Piece::Panel,
            Piece::Bones,
        ],
        corners: &[Piece::Statue, Piece::Rubble, Piece::Torch],
        islands: &[Piece::Slab, Piece::Slab],
        scales: &[("light3", 64)],
    },
];

const RUNS: [u32; 7] = [2, 3, 2, 3, 3, 2, 3];
const ROUND: u32 = 18;
const TURNS: u32 = 0x7468_656d;

fn turn(seed: u32, round: u32) -> [usize; THEMES.len()] {
    let mut order = [0, 1, 2, 3, 4, 5, 6];
    Rng::new(seed, round, TURNS).shuffle(&mut order);
    order
}

fn place(seed: u32, floor: u32) -> (usize, u32) {
    let floor = floor.saturating_sub(1);
    let round = floor / ROUND;
    let mut order = turn(seed, round);
    if round > 0 && turn(seed, round - 1).last() == order.first() {
        order.swap(0, 1);
    }
    let mut left = floor % ROUND;
    for (at, run) in order.into_iter().zip(RUNS) {
        if left < run {
            return (at, left);
        }
        left -= run;
    }
    (0, 0)
}

pub fn of(seed: u32, floor: u32) -> &'static Theme {
    THEMES.get(place(seed, floor).0).unwrap_or(&THEMES[0])
}

pub fn mood(seed: u32, floor: u32) -> (&'static str, &'static str) {
    let theme = of(seed, floor);
    let turn = place(seed, floor).1 as usize;
    let music = theme.music.get(turn % theme.music.len().max(1));
    (music.copied().unwrap_or("zortch19"), theme.sky)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_theme_lasts_two_or_three_floors_and_never_follows_itself() {
        for seed in 0..500 {
            let mut runs = vec![(of(seed, 1).name, 0)];
            for floor in 1..200 {
                let name = of(seed, floor).name;
                match runs.last_mut() {
                    Some((last, count)) if *last == name => *count += 1,
                    _ => runs.push((name, 1)),
                }
            }
            runs.pop();
            assert!(
                runs.iter().all(|r| (2..=3).contains(&r.1)),
                "{seed}: {runs:?}"
            );
        }
        assert!(of(1, u32::MAX).music.len() == 2);
    }
}
