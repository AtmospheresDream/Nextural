use super::kinds::{self, Group};
use super::rows::{self, word};
use nxmap::Place;
use serde_json::{Map, Value, json};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What {
    Words,
    Number(Range),
    Point,
    Angle,
    Flag,
    Sky,
    Sound,
    Music,
    Pick(&'static [(&'static str, &'static str)]),
    Kind,
    Colour,
    Skin,
    Levels,
    Rides,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range {
    pub least: f64,
    pub most: f64,
    pub step: f64,
    pub unit: &'static str,
    pub times: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Usual {
    Must,
    Game,
    Number(f64),
    Word(&'static str),
    Plan(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
    pub label: &'static str,
    pub key: &'static str,
    pub what: What,
    pub usual: Usual,
    pub says: &'static str,
}

const fn field(
    label: &'static str,
    key: &'static str,
    what: What,
    usual: Usual,
    says: &'static str,
) -> Field {
    Field {
        label,
        key,
        what,
        usual,
        says,
    }
}

const fn long(least: f64, most: f64) -> What {
    What::Number(Range {
        least,
        most,
        step: 8.0,
        unit: "",
        times: 1.0,
    })
}

const fn some(least: f64, most: f64, step: f64, unit: &'static str, times: f64) -> What {
    What::Number(Range {
        least,
        most,
        step,
        unit,
        times,
    })
}

const FAR: f64 = 32_000.0;
const SECONDS: &str = " s";

const DOORS: What = What::Pick(&[
    ("closedoor", "Opens by itself"),
    ("fastdoor", "Opens fast"),
    ("keepdoor", "Opens and stays"),
    ("usedoor", "With a handle"),
    ("usedoorstay", "Handle, stays"),
    ("swingdoor", "Swings"),
    ("wooddoor", "Swings, wood"),
    ("keydoor_red", "Needs red key"),
    ("keydoor_green", "Needs green key"),
    ("keydoor_blue", "Needs blue key"),
    ("destpathvator_trig", "Waits for signal"),
    ("energydoor", "Force field"),
]);
const GOES: What = What::Pick(&[
    ("vator", "When stepped on"),
    ("destpathvator_trig", "Once, by signal"),
    ("vator_backforth", "To and fro"),
    ("pathvator", "Round and round"),
]);
const STANDS: What = What::Pick(&[
    ("harddeco", "Holds"),
    ("deco", "Breaks"),
    ("decorock", "Breaks like rock"),
    ("explowall", "Breaks by a blast"),
    ("glass", "Glass, breaks"),
    ("hardglass", "Glass, holds"),
    ("maskmover", "Bars, hold"),
    ("maskdeco", "Bars, break"),
    ("fakemover", "One walks through"),
    ("addmover", "Glow"),
    ("waterplank", "Plank"),
    ("airplank", "Floating plank"),
    ("rotate", "Turns"),
    ("conveyor", "Carries along"),
    ("energydoor", "Force field"),
    ("teleport", "Teleport pad"),
    ("boxmover", "Shaft of air"),
]);
const GIVES: What = What::Pick(&[
    ("food_soda", "Soda"),
    ("food_sixpack", "Six-pack"),
    ("food_burger", "Burger"),
]);

const PLACE: Field = field("Place", "at", What::Point, Usual::Must, "");
const ANGLE: Field = field("Angle", "angle", What::Angle, Usual::Must, "");
const TURN: Field = field("Angle", "turn", What::Angle, Usual::Number(0.0), "");
const FROM: Field = field("From", "from", What::Point, Usual::Must, "");
const TO: Field = field("To", "to", What::Point, Usual::Must, "");

const fn skin(label: &'static str, key: &'static str, usual: Usual) -> Field {
    field(label, key, What::Skin, usual, "")
}

pub const FRAME: &[Field] = &[
    field(
        "Rim width",
        "frame.width",
        long(4.0, 512.0),
        Usual::Number(32.0),
        "Width around the opening",
    ),
    field(
        "Rim depth",
        "frame.depth",
        long(1.0, 512.0),
        Usual::Number(16.0),
        "How far it stands out",
    ),
    skin("Rim skin", "frame.texture", Usual::Game),
];

const SHAFT: Field = field(
    "Shaft",
    "shaft",
    What::Pick(&[("auto", "Automatic"), ("on", "On"), ("off", "Off")]),
    Usual::Word("auto"),
    "Automatic adds beams at bright openings and high lamps. Use Show, Light beams to preview them.",
);
const ROOM: &[Field] = &[
    skin("Walls", "wall", Usual::Plan("wall")),
    skin("Floor", "floor", Usual::Plan("floor")),
    skin("Ceiling", "ceiling", Usual::Plan("ceiling")),
    field(
        "Open sky",
        "sky",
        What::Sky,
        Usual::Game,
        "No ceiling, one sees the sky",
    ),
    SHAFT,
];
const WALLS_TO: Field = field(
    "Walls up to",
    "sky",
    long(0.0, FAR),
    Usual::Must,
    "Above this height the walls show the sky too",
);
const PIT: &[Field] = &[
    skin("Walls", "wall", Usual::Plan("wall")),
    skin("Floor", "floor", Usual::Plan("floor")),
];
const SOLID: &[Field] = &[skin("Texture", "texture", Usual::Plan("wall"))];
const WIDE: Field = field(
    "Width",
    "width",
    long(8.0, 8192.0),
    Usual::Number(256.0),
    "",
);
const WAY_AT: Field = field(
    "Position",
    "across",
    long(-FAR, FAR),
    Usual::Game,
    "Where in the wall the middle is",
);
const DOOR: &[Field] = &[
    field("Opens", "kind", DOORS, Usual::Word("closedoor"), ""),
    WAY_AT,
    field(
        "Width",
        "width",
        long(80.0, 8192.0),
        Usual::Number(256.0),
        "",
    ),
    field(
        "Height",
        "height",
        long(100.0, 8192.0),
        Usual::Number(256.0),
        "",
    ),
    field(
        "Moves",
        "opens",
        What::Pick(&[("up", "up"), ("down", "down"), ("side", "to the side")]),
        Usual::Word("up"),
        "",
    ),
    field(
        "Leaves",
        "leaves",
        some(1.0, 2.0, 1.0, "", 1.0),
        Usual::Number(1.0),
        "Two go with a door that swings or moves to the side",
    ),
    field(
        "Takes",
        "seconds",
        some(0.1, 30.0, 0.1, SECONDS, 1.0),
        Usual::Number(0.4),
        "How long it takes to open",
    ),
    field(
        "Thickness",
        "thickness",
        long(1.0, 512.0),
        Usual::Number(32.0),
        "",
    ),
    skin("Texture", "panel", Usual::Word(PLAIN)),
    field(
        "Brightness",
        "light",
        some(0.0, 100.0, 5.0, "%", 100.0),
        Usual::Number(1.0),
        "Lamps do not change a door. A dark one hides better in a dark wall",
    ),
    field(
        "Arch",
        "arch",
        long(0.0, 4096.0),
        Usual::Number(0.0),
        "How high the round top is",
    ),
];
const SWINGS: [&str; 3] = ["swingdoor", "wooddoor", "rotdoor"];
const HINGE: Field = field(
    "Hinge",
    "hinge",
    What::Pick(&[("left", "left"), ("right", "right")]),
    Usual::Word("left"),
    "",
);
const WINDOW: &[Field] = &[
    SHAFT,
    field(
        "Pane",
        "glass",
        What::Pick(&[("glass", "breaks"), ("none", "none")]),
        Usual::Word("glass"),
        "",
    ),
    WAY_AT,
    WIDE,
    field(
        "Height",
        "height",
        long(16.0, 8192.0),
        Usual::Number(160.0),
        "",
    ),
    field(
        "Above floor",
        "sill",
        long(0.0, 8192.0),
        Usual::Number(72.0),
        "",
    ),
];
const CORRIDOR: &[Field] = &[
    WAY_AT,
    field(
        "Width",
        "width",
        long(80.0, 8192.0),
        Usual::Number(320.0),
        "",
    ),
    field(
        "Height",
        "height",
        long(176.0, 8192.0),
        Usual::Number(320.0),
        "",
    ),
    field(
        "Ramp",
        "slope",
        What::Flag,
        Usual::Number(0.0),
        "A ramp where it climbs, no steps",
    ),
    field("Step", "step", long(4.0, 90.0), Usual::Number(32.0), ""),
    field(
        "Arch",
        "arch",
        long(0.0, 4096.0),
        Usual::Number(0.0),
        "How high the round top is",
    ),
    skin("Walls", "wall", Usual::Plan("wall")),
    skin("Floor", "floor", Usual::Plan("floor")),
    skin("Ceiling", "ceiling", Usual::Plan("ceiling")),
];
const TUNNEL: &[Field] = &[
    field(
        "Width",
        "width",
        long(80.0, 8192.0),
        Usual::Number(256.0),
        "",
    ),
    field(
        "Height",
        "height",
        long(100.0, 8192.0),
        Usual::Number(256.0),
        "",
    ),
    skin("Walls", "wall", Usual::Plan("wall")),
    skin("Floor", "floor", Usual::Plan("floor")),
    skin("Ceiling", "ceiling", Usual::Plan("ceiling")),
];
const STAIR: &[Field] = &[
    FROM,
    TO,
    WIDE,
    field("Step", "step", long(4.0, 90.0), Usual::Number(32.0), ""),
    SOLID[0],
];
const RAMP: &[Field] = &[
    FROM,
    TO,
    WIDE,
    field(
        "Thickness",
        "thickness",
        long(0.0, 4096.0),
        Usual::Number(0.0),
        "0 fills it down to the floor",
    ),
    SOLID[0],
];
const PILLAR: &[Field] = &[
    PLACE,
    field("Height", "height", long(1.0, FAR), Usual::Number(256.0), ""),
    field(
        "Radius",
        "radius",
        long(1.0, 8192.0),
        Usual::Number(64.0),
        "",
    ),
    field(
        "At the top",
        "top",
        long(0.0, 8192.0),
        Usual::Game,
        "The radius at the top, 0 makes a point",
    ),
    field(
        "Sides",
        "sides",
        some(3.0, 24.0, 1.0, "", 1.0),
        Usual::Number(8.0),
        "",
    ),
    TURN,
    SOLID[0],
];
const WALL: &[Field] = &[
    FROM,
    TO,
    field("Height", "height", long(1.0, FAR), Usual::Number(256.0), ""),
    field(
        "Thickness",
        "thickness",
        long(1.0, 4096.0),
        Usual::Number(32.0),
        "",
    ),
    SOLID[0],
];
const BLOCK: &[Field] = &[TURN, SOLID[0]];
const PROP: &[Field] = &[
    field("Kind", "kind", What::Kind, Usual::Must, ""),
    PLACE,
    ANGLE,
    skin("Texture", "texture", Usual::Game),
];
const TRIM: &[Field] = &[
    field(
        "Up",
        "at",
        long(-FAR, FAR),
        Usual::Number(0.0),
        "How high its lower edge is",
    ),
    field(
        "Height",
        "height",
        long(1.0, 4096.0),
        Usual::Number(24.0),
        "",
    ),
    field(
        "Thickness",
        "depth",
        long(1.0, 1024.0),
        Usual::Number(12.0),
        "",
    ),
    SOLID[0],
];
const GLOW: Field = field(
    "Glows",
    "glow",
    What::Pick(&[("auto", "Automatic"), ("on", "On"), ("off", "Off")]),
    Usual::Word("auto"),
    "Automatic uses known glowing surfaces and object kinds. Choose On for a custom light.",
);
const FOLLOW: Field = field(
    "Light",
    "lighting",
    What::Pick(&[
        ("auto", "Automatic"),
        ("fixed", "Baked"),
        ("moving", "Follows object"),
    ]),
    Usual::Word("auto"),
    "Keep loose and switchable lights out of the bake.",
);
const EMISSION: &[Field] = &[
    field(
        "Strength",
        "glow_power",
        some(0., 800., 10., "%", 100.),
        Usual::Number(1.),
        "How much light this object gives.",
    ),
    field(
        "Light colour",
        "glow_color",
        What::Colour,
        Usual::Game,
        "Choose the colour cast on nearby surfaces.",
    ),
    field(
        "Reach",
        "glow_radius",
        long(32., 4096.),
        Usual::Number(448.),
        "How far the light travels.",
    ),
    field(
        "Cone",
        "cone",
        some(0., 85., 5., "°", 1.),
        Usual::Number(0.),
        "Zero shines all round. A narrow beam turns with the object.",
    ),
];
const PUSH: Field = field(
    "Can be pushed",
    "pushable",
    What::Flag,
    Usual::Game,
    "Let a collision move this object.",
);
const CARRY: Field = field(
    "Can be picked up",
    "carryable",
    What::Flag,
    Usual::Game,
    "Use to carry, use again to drop or fire to throw.",
);
const LIGHT: &[Field] = &[
    PLACE,
    field("Colour", "color", What::Colour, Usual::Game, ""),
    field(
        "Brightness",
        "power",
        some(0.0, 10_000.0, 10.0, "%", 100.0),
        Usual::Number(1.0),
        "",
    ),
    field(
        "Reaches",
        "radius",
        some(32.0, FAR, 64.0, "", 1.0),
        Usual::Number(1200.0),
        "",
    ),
    field(
        "Size",
        "size",
        long(0.0, 4096.0),
        Usual::Number(48.0),
        "A larger lamp gives softer shadows in Normal, High and Quarry",
    ),
    field(
        "Glow",
        "flare",
        long(0.0, 4096.0),
        Usual::Number(0.0),
        "The size of the glow one sees in the air",
    ),
    skin("Lamp", "lamp", Usual::Word("")),
    SHAFT,
];
const MOVER: &[Field] = &[skin("Texture", "texture", Usual::Word("tile101"))];
const EXIT: &[Field] = &[
    PLACE,
    ANGLE,
    field(
        "Word on it",
        "label",
        What::Words,
        Usual::Game,
        "For example escape",
    ),
];
const LEVEL: Field = field(
    "Difficulty",
    "skill",
    What::Levels,
    Usual::Number(255.0),
    "On which difficulties it is there",
);
const RIDES: Field = field(
    "Rides on",
    "link",
    What::Rides,
    Usual::Word(""),
    "A lift or another moving piece that takes it along",
);
const LIFT: Field = field(
    "Above floor",
    "lift",
    long(-4096.0, 4096.0),
    Usual::Game,
    "",
);
const SPEED: Field = field(
    "Speed",
    "set.speed",
    some(-100.0, 100.0, 0.5, "", 1.0),
    Usual::Game,
    "",
);
const CLEAR: Field = field(
    "Shows",
    "set.alpha",
    some(0.0, 100.0, 5.0, "%", 100.0),
    Usual::Game,
    "100% hides what is behind it",
);
const FIELD_STARTS: Field = field(
    "Starts",
    "set.exarg",
    What::Pick(&[("0", "on"), ("1", "off")]),
    Usual::Word("0"),
    "",
);
const SOUND: Field = field("Sound", "set.wname", What::Sound, Usual::Must, "");

fn own(kind: &str) -> &'static [Field] {
    const TIMER: &[Field] = &[
        field(
            "Waits",
            "set.value",
            some(0.0, 3600.0, 0.5, SECONDS, 1.0 / 60.0),
            Usual::Number(0.0),
            "How long it waits before it goes off",
        ),
        field(
            "Repeats",
            "set.exarg",
            some(0.0, 100.0, 1.0, "", 1.0),
            Usual::Number(0.0),
            "100 is for ever",
        ),
    ];
    const COUNTER: &[Field] = &[field(
        "Needs",
        "set.value",
        some(0.0, 1000.0, 1.0, "", 1.0),
        Usual::Number(0.0),
        "How many have to go off, 0 is all of them",
    )];
    const MUSIC: &[Field] = &[field("Music", "set.wname", What::Music, Usual::Must, "")];
    const STEADY: &[Field] = &[
        SOUND,
        field(
            "Reaches",
            "set.rad",
            some(0.0, FAR, 100.0, "", 1.0),
            Usual::Game,
            "",
        ),
    ];
    const GIVER: &[Field] = &[
        field("Gives", "set.wname", GIVES, Usual::Must, ""),
        field(
            "How many",
            "set.value",
            some(1.0, 100.0, 1.0, "", 1.0),
            Usual::Game,
            "",
        ),
    ];
    const ENEMY: &[Field] = &[field(
        "Starts",
        "wait",
        What::Pick(&[
            ("", "stands there"),
            ("asleep", "asleep until called"),
            ("hidden", "not there until called"),
            ("dead", "dead"),
        ]),
        Usual::Word(""),
        "A sleeping enemy can also wake on sight or damage. Hide it to make it wait.",
    )];
    match kind {
        "timed_trig" => TIMER,
        "trigcounter" => COUNTER,
        "setbgm" => MUSIC,
        "ambient" => STEADY,
        "trigsound" => &STEADY[..1],
        "ambientsound" => &STEADY[..1],
        "makething" => GIVER,
        "energydoor" => &[FIELD_STARTS],
        "glass" | "hardglass" => &[CLEAR],
        "conveyor" | "rotate" => &[SPEED],
        "swingdoor" | "wooddoor" | "rotdoor" => &[HINGE],
        _ if kind.starts_with("beast_") => ENEMY,
        _ => &[],
    }
}

pub fn of(place: &Place, row: &Value) -> Vec<Field> {
    let kind = word(row, "kind");
    let (mut out, more): (Vec<Field>, &[Field]) = match place.list {
        "rooms" if row.get("sky").is_some() => ([ROOM, &[WALLS_TO]].concat(), &[]),
        "rooms" => (ROOM.to_vec(), &[]),
        "pits" => (PIT.to_vec(), &[]),
        "tunnels" => (TUNNEL.to_vec(), &[]),
        "corridors" => (CORRIDOR.to_vec(), &[]),
        "doors" => {
            let mut all = DOOR.to_vec();
            if SWINGS.contains(&kind) || matches!(kind, "energydoor" | "glass" | "explowall") {
                all.retain(|f| !matches!(f.key, "opens" | "seconds"));
            }
            if kind == "energydoor" {
                all.retain(|f| f.key != "light");
            }
            (all, own(kind))
        }
        "windows" => (WINDOW.to_vec(), &[]),
        "stairs" => (STAIR.to_vec(), &[]),
        "ramps" => (RAMP.to_vec(), &[]),
        "pillars" => (PILLAR.to_vec(), &[]),
        "walls" => (WALL.to_vec(), &[]),
        "blocks" => (BLOCK.to_vec(), &[]),
        "hulls" => (SOLID.to_vec(), &[]),
        "props" => (PROP.to_vec(), &[]),
        "trims" => (TRIM.to_vec(), &[]),
        "lights" => (LIGHT.to_vec(), &[]),
        "start" => (vec![PLACE, ANGLE], &[]),
        "exit" if row.get("min").is_some() || row.get("at").is_none() => (vec![], &[]),
        "exit" => (EXIT.to_vec(), &[]),
        "triggers" => (
            vec![field("Kind", "kind", What::Kind, Usual::Must, "")],
            own(kind),
        ),
        "actors" => {
            let mut all = vec![
                field("Kind", "kind", What::Kind, Usual::Must, ""),
                PLACE,
                ANGLE,
                LEVEL,
            ];
            let group = kinds::of("actors", kind).map(|k| k.group);
            all.extend(own(kind));
            if !matches!(group, Some(Group::Enemies | Group::Boxes)) || row.get("link").is_some() {
                all.push(RIDES);
            }
            if row.get("lift").is_some() {
                all.push(LIFT);
            }
            (all, &[])
        }
        "movers" => {
            let mut all = MOVER.to_vec();
            let goes = row.get("path").is_some();
            let label = if goes { "Runs" } else { "Kind" };
            let what = if goes { GOES } else { STANDS };
            all.insert(0, field(label, "kind", what, Usual::Must, ""));
            if row.get("angle").is_some() || matches!(kind, "conveyor") {
                all.push(ANGLE);
            }
            all.extend(own(kind));
            all.push(RIDES);
            (all, &[])
        }
        _ => (vec![], &[]),
    };
    if matches!(place.list, "actors" | "movers" | "props") {
        out.push(GLOW);
        if place.list == "actors" && nxmap::objects::native_body(kind) {
            out.extend([PUSH, CARRY]);
        }
        if place.list == "actors"
            && !nxmap::objects::native_body(kind)
            && !kind.starts_with("beast_")
        {
            out.push(FOLLOW);
        }
        if place.list != "props" && word(row, "glow") != "off" {
            out.extend(EMISSION);
        }
    }
    let after = out.len().min(1);
    for (i, field) in more.iter().enumerate() {
        out.insert(after + i, *field);
    }
    out
}

pub fn shared(plan: &Value, all: &[Place]) -> Vec<Field> {
    let mut each = all.iter().filter_map(|p| Some(of(p, rows::row(plan, p)?)));
    let mut out = each.next().unwrap_or_default();
    for fields in each {
        out.retain(|f| fields.iter().any(|g| g.key == f.key && g.what == f.what));
    }
    let lists = all.iter().any(|p| p.list != all[0].list);
    out.retain(|f| !(lists && f.what == What::Kind));
    out
}

pub fn get<'a>(row: &'a Value, key: &str) -> Option<&'a Value> {
    let found = match key.split_once('.') {
        Some((outer, inner)) => row.get(outer)?.get(inner),
        None => row.get(key),
    };
    found.filter(|v| !v.is_null())
}

pub fn put(row: &mut Value, key: &str, value: Option<Value>) {
    let Some(fields) = row.as_object_mut() else {
        return;
    };
    let Some((outer, inner)) = key.split_once('.') else {
        match value {
            Some(value) => fields.insert(key.into(), value),
            None => fields.remove(key),
        };
        return;
    };
    if value.is_none() && fields.get(outer).is_none() {
        return;
    }
    let within = fields
        .entry(outer)
        .or_insert_with(|| Value::Object(Map::new()));
    if let Some(within) = within.as_object_mut() {
        match value {
            Some(value) => within.insert(inner.into(), value),
            None => within.remove(inner),
        };
        if within.is_empty() && outer != "frame" {
            fields.remove(outer);
        }
    }
}

pub fn number(value: Option<&Value>) -> Option<f64> {
    let value = value?;
    value
        .as_f64()
        .or_else(|| value.as_str()?.trim().parse().ok())
        .or_else(|| value.as_bool().map(f64::from))
}

pub fn can_wait(row: &Value) -> Result<(), &'static str> {
    if number(get(row, "set.exarg")).map(|n| n as i64) == Some(50) {
        return Err("A prisoner disappears when called.");
    }
    if get(row, "set.value").is_some() || get(row, "set.skill").is_some() {
        return Err(
            "Take value and skill out of the row For the game first, then this enemy can wait.",
        );
    }
    Ok(())
}

impl Field {
    pub fn allows(&self, row: &Value, value: Option<&Value>) -> Result<(), &'static str> {
        if self.key != "wait" || !matches!(value.and_then(Value::as_str), Some("hidden" | "asleep"))
        {
            return Ok(());
        }
        if number(get(row, "set.value")) == Some(-9.0) {
            let mut alive = row.clone();
            put(&mut alive, "set.value", None);
            return can_wait(&alive);
        }
        can_wait(row)
    }

    pub fn is_own(&self, row: &Value) -> bool {
        let Some(value) = get(row, self.key) else {
            return false;
        };
        match self.usual {
            Usual::Must => false,
            Usual::Number(usual) => match value {
                Value::Bool(on) => *on != (usual != 0.0),
                _ => number(Some(value)) != Some(usual),
            },
            Usual::Word(usual) => {
                value.as_str() != Some(usual) && value != &json!(number_of(usual))
            }
            Usual::Game | Usual::Plan(_) => true,
        }
    }

    pub fn write(&self, row: &mut Value, value: Option<Value>) {
        let old = word(row, "kind").to_owned();
        if self.key == "wait" {
            if self.allows(row, value.as_ref()).is_err() {
                return;
            }
            let next = value.as_ref().and_then(Value::as_str).unwrap_or("");
            if matches!(next, "" | "dead") {
                put(row, "tag", None);
            }
            put(row, "set.value", (next == "dead").then(|| json!(-9)));
            put(
                row,
                "wait",
                matches!(next, "asleep" | "hidden").then(|| json!(next)),
            );
            return;
        }
        put(row, self.key, value);
        if !matches!(self.usual, Usual::Must) && !self.is_own(row) {
            put(row, self.key, None);
        }
        if self.key == "kind" {
            let new = word(row, "kind").to_owned();
            for gone in own(&old).iter().filter(|f| !own(&new).contains(f)) {
                if gone.key == "wait" {
                    if row.get("wait").is_some() {
                        put(row, "tag", None);
                    }
                    if number(get(row, "set.value")) == Some(-9.0) {
                        put(row, "set.value", None);
                    }
                }
                put(row, gone.key, None);
            }
        }
        if row.get("from").is_some() {
            settle(row, self.key);
        }
    }
}

fn number_of(words: &str) -> Option<i64> {
    words.parse().ok()
}

const PLAIN: &str = "bigdoor8";
const KEYS: [(&str, &str); 3] = [
    ("keydoor_red", "keydoor3"),
    ("keydoor_green", "keydoor5"),
    ("keydoor_blue", "keydoor1"),
];

pub fn key_panel(kind: &str) -> Option<&'static str> {
    KEYS.iter().find(|k| k.0 == kind).map(|k| k.1)
}

pub fn key_of(plan: &Value, place: &Place) -> Option<usize> {
    let row = (place.list == "doors").then(|| rows::row(plan, place))??;
    KEYS.iter().position(|k| k.0 == word(row, "kind"))
}

pub fn hides_its_key(row: &Value) -> bool {
    let (own, now) = (key_panel(word(row, "kind")), word(row, "panel"));
    own.is_some_and(|own| own != now) && is_usual(now)
}

fn is_usual(panel: &str) -> bool {
    ["", PLAIN].contains(&panel) || KEYS.iter().any(|k| k.1 == panel)
}

fn settle(row: &mut Value, key: &str) {
    let kind = word(row, "kind").to_owned();
    if key == "kind" && is_usual(word(row, "panel")) {
        put(row, "panel", key_panel(&kind).map(|panel| json!(panel)));
    }
    if key == "glass" && word(row, "glass") == "none" {
        put(row, "sends", None);
    }
    if kind == "keepdoor" {
        put(row, "tag", None);
    }
    let swings = SWINGS.contains(&kind.as_str());
    let side = word(row, "opens") == "side";
    if number(row.get("leaves")) == Some(2.0) && !swings && !side {
        if key == "leaves" {
            put(row, "opens", Some(json!("side")));
        } else {
            put(row, "leaves", None);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn returning_the_last_frame_field_to_its_default_keeps_the_frame() {
        let mut door = json!({"from":"hall","to":"dock","frame":{"width":42}});
        FRAME[0].write(&mut door, Some(json!(32)));
        assert_eq!(door["frame"], json!({}));
        FRAME[2].write(&mut door, Some(json!("tile200")));
        assert_eq!(door["frame"], json!({"texture":"tile200"}));
    }

    #[test]
    fn a_usual_value_is_not_written_down() {
        let mut row = json!({"from": "a", "to": "b", "width": 300, "leaves": 2, "opens": "side"});
        let fields = of(&Place::row("doors", 0), &row);
        let at = |key: &str| *fields.iter().find(|f| f.key == key).unwrap();
        assert!(at("width").is_own(&row));
        at("width").write(&mut row, Some(json!(256)));
        assert!(row.get("width").is_none());
        at("kind").write(&mut row, Some(json!("energydoor")));
        let field = of(&Place::row("doors", 0), &row)
            .into_iter()
            .find(|f| f.key == "set.exarg")
            .unwrap();
        field.write(&mut row, Some(json!(1)));
        assert_eq!(row["set"], json!({"exarg": 1}));
        assert!(field.is_own(&row));
        field.write(&mut row, Some(json!(0)));
        assert!(row.get("set").is_none());
        at("opens").write(&mut row, None);
        assert!(row.get("leaves").is_none());
        at("leaves").write(&mut row, Some(json!(2)));
        assert_eq!(row["opens"], "side");
    }

    #[test]
    fn a_door_with_a_key_shows_its_key() {
        let mut plan = json!({"doors": [{"from": "a", "to": "b"}]});
        let place = Place::row("doors", 0);
        let kind = of(&place, &plan["doors"][0])[0];
        let mut set = |kind_: &str| {
            kind.write(&mut plan["doors"][0], Some(json!(kind_)));
            (
                word(&plan["doors"][0], "panel").to_owned(),
                key_of(&plan, &place),
            )
        };
        assert_eq!(set("keydoor_red"), ("keydoor3".into(), Some(0)));
        assert_eq!(set("keydoor_blue"), ("keydoor1".into(), Some(2)));
        assert_eq!(set("fastdoor"), (String::new(), None));
        plan["doors"][0]["panel"] = json!("energy");
        kind.write(&mut plan["doors"][0], Some(json!("keydoor_green")));
        assert_eq!(plan["doors"][0]["panel"], "energy");
        assert!(!hides_its_key(&plan["doors"][0]));
        plan["doors"][0]["panel"] = json!("bigdoor8");
        assert!(hides_its_key(&plan["doors"][0]));
    }

    #[test]
    fn starts_preserves_the_death_signal_and_the_old_corpse_setting() {
        let mut row =
            json!({"kind": "beast_brute", "at": [0,0,0], "sends": 12, "set":{"value":-9}});
        let old = row.clone();
        let starts = of(&Place::row("actors", 0), &row)
            .into_iter()
            .find(|f| f.key == "wait")
            .unwrap();
        starts.write(&mut row, Some(json!("hidden")));
        assert!(row.get("set").is_none());
        assert_eq!(row["wait"], "hidden");
        row["tag"] = json!(9);
        starts.write(&mut row, Some(json!("asleep")));
        assert_eq!(row["tag"], 9);
        starts.write(&mut row, Some(json!("dead")));
        assert_eq!(row, old);
        starts.write(&mut row, None);
        assert_eq!(row, json!({"kind":"beast_brute","at":[0,0,0],"sends":12}));
    }

    #[test]
    fn several_things_show_what_they_share() {
        let plan = json!({"actors": [
            {"kind": "beast_brute", "at": [0, 0, 0]},
            {"kind": "beast_sawbot", "at": [9, 0, 0], "skill": 8},
            {"kind": "timed_trig", "at": [0, 0, 0]}
        ], "lights": [{"at": [0, 0, 0]}]});
        let keys = |all: &[Place]| -> Vec<_> { shared(&plan, all).iter().map(|f| f.key).collect() };
        let actor = |i| Place::row("actors", i);
        assert_eq!(
            keys(&[actor(0), actor(1)]),
            [
                "kind",
                "at",
                "angle",
                "skill",
                "wait",
                "glow",
                "glow_power",
                "glow_color",
                "glow_radius",
                "cone"
            ]
        );
        assert_eq!(
            keys(&[actor(0), actor(2)]),
            [
                "kind",
                "at",
                "angle",
                "skill",
                "glow",
                "glow_power",
                "glow_color",
                "glow_radius",
                "cone"
            ]
        );
        assert_eq!(keys(&[actor(0), Place::row("lights", 0)]), ["at"]);
    }
}
