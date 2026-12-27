use crate::desk::{Desk, Pane, Tool};
use crate::look::{Tint, rgb, view};
use crate::paint::{Area, area};
use crate::ui::{Field, List, Number, Sheet, Side, Twig, Ui};
use std::collections::HashSet;

pub struct Shared {
    name: String,
    size: [f64; 3],
    place: [f64; 3],
    skins: [usize; 3],
    angle: f64,
    level: usize,
    when: usize,
    glows: bool,
    find: String,
    kind: usize,
    chosen: usize,
    piece: usize,
    fault: usize,
    about: String,
    light: [f64; 3],
    sky: [u8; 3],
    open: HashSet<usize>,
    twig: usize,
}

impl Default for Shared {
    fn default() -> Self {
        Shared {
            name: "valves".into(),
            size: [2944.0, 1792.0, 1024.0],
            place: [-960.0, -6016.0, 384.0],
            skins: [0, 1, 2],
            angle: 90.0,
            level: 0,
            when: 0,
            glows: false,
            find: String::new(),
            kind: 0,
            chosen: 3,
            piece: 1,
            fault: 0,
            about: "The reactor in the canyon wall has lost its cooling. Go in, open the valve, get to the core.".into(),
            light: [12.0, 13.0, 16.0],
            sky: [90, 120, 200],
            open: HashSet::from([0]),
            twig: 0,
        }
    }
}

const SKINS: [&str; 6] = [
    "tile514",
    "tile356",
    "tile192",
    "tile218",
    "lightile04",
    "bigdoor8",
];
const THINGS: [(&str, &str); 24] = [
    ("Player start", "shelf.start"),
    ("Exit", "shelf.exit"),
    ("Valve wheel", ""),
    ("Gunbot", ""),
    ("Sawbot", ""),
    ("Minibloop", ""),
    ("Brute", ""),
    ("Flame brute", ""),
    ("Femmach", ""),
    ("Hollow", ""),
    ("Bloop", ""),
    ("Shotgun", ""),
    ("Launcher", ""),
    ("Grenades", ""),
    ("Soda", ""),
    ("First-aid kit", ""),
    ("Blue key", ""),
    ("Vending", ""),
    ("Trigger box", "shelf.trig"),
    ("Secret", "shelf.secret"),
    ("Sound", "shelf.sound"),
    ("Music", "shelf.music"),
    ("Explosion", "shelf.boom"),
    ("Earthquake", "shelf.quake"),
];

pub fn start(desk: &mut Desk) {
    desk.sample = true;
    desk.facts.opened = true;
    desk.facts.map = true;
    desk.facts.campaign_title = "Ember Station".into();
    desk.facts.map_title = "Heat Exchange".into();
    desk.facts.chosen = 1;
    desk.facts.undo = Some("West wall".into());
    desk.facts.unsaved = true;
    desk.facts.errors = 1;
    desk.facts.warnings = 1;
    desk.facts.hidden = 14;
    desk.status.chosen = "valves".into();
    desk.status.said = "West wall +256".into();
    desk.status.place = "-960  -5120".into();
    desk.status.zoom = "Zoom 0.16".into();
    desk.tool = Tool::Room;
    desk.checks.about = "Heat Exchange, checked 23:05".into();
    desk.log.run = "Last run, 23:04".into();
    desk.log.level = "Visitor".into();
    desk.script.file = "scripts/ember_b.luau".into();
    for (place, (at, zoom)) in desk.flat.places.iter_mut().zip([
        ([0.0; 3], 0.16),
        ([540.0, 0.0, -5190.0], 0.163),
        ([512.0, 820.0, 0.0], 0.24),
        ([0.0, 820.0, -4960.0], 0.24),
    ]) {
        *place = super::flat::Place { at, zoom };
    }
    desk.space.at = [560.0, 1001.0, -4420.0];
    desk.space.yaw = 292.2;
    desk.space.pitch = -13.0;
}

pub fn texture(ui: &mut Ui, room: Area, seed: usize) {
    let base = [
        rgb(0x3b_3a_35),
        rgb(0x4a_3a_2c),
        rgb(0x2e_34_36),
        rgb(0x55_40_2f),
        rgb(0x33_46_4a),
    ][seed % 5];
    ui.paint.fill(room, base);
    let mut dice = seed as u32 * 7919 + 77;
    for _ in 0..14 {
        dice ^= dice << 13;
        dice ^= dice >> 17;
        dice ^= dice << 5;
        let (x, y) = ((dice % 97) as f32 / 97.0, (dice / 97 % 89) as f32 / 89.0);
        let spot = area(
            room.x + x * room.w * 0.8,
            room.y + y * room.h * 0.8,
            room.w * 0.2,
            room.h * 0.12,
        );
        ui.paint.fill(spot, [0, 0, 0, 50]);
    }
}

fn rows(ui: &mut Ui, x: f32, y: &mut f32, list: &[(Tint, &str, &str)]) {
    let look = ui.look();
    *y += 3.0;
    for (tint, words, more) in list {
        let box_ = area(x + 9.0, *y + 4.0, 9.0, 9.0);
        ui.paint.fill(box_, *tint);
        ui.paint.frame(box_, look.edge);
        ui.say([x + 25.0, *y], words, look.ink);
        ui.say([x + 130.0, *y], more, look.dim);
        *y += 18.0;
    }
    *y += 3.0;
}

pub fn values(ui: &mut Ui, room: Area, page: usize, desk: &mut Desk) -> f32 {
    let look = ui.look();
    let tool = desk.tool;
    let set = &mut desk.samples;
    let mut sheet = Sheet::new(ui, "values", room);
    let whole = Number::default();
    if page == 1 {
        sheet.words("Title", "Heat Exchange", "", false);
        sheet.choice(
            "Music",
            &["zortch61", "zortch63", "bossnear"],
            Some(0),
            false,
            false,
        );
        sheet.choice("Sky", &["none", "canyon"], Some(0), false, false);
        let part = Number {
            unit: "%",
            least: 0.0,
            most: 100.0,
            ..whole
        };
        if let Some((i, v)) = sheet.numbers("Base light", &set.light, &part, false) {
            set.light[i] = v;
        }
        if let Some(tint) = sheet.colour("Fog", set.sky, false) {
            set.sky = tint;
        }
        return sheet.y - room.y;
    }
    match tool {
        Tool::Texture => {
            sheet.says("Wall", &[("south, valves", look.ink)], "", "", false);
            sheet.says("Texture", &[("tile514", look.ink)], "", "", false);
            if sheet.check("Glows", set.glows, set.glows) {
                set.glows = !set.glows;
            }
        }
        Tool::Thing | Tool::Select => {
            sheet.words(
                "Name",
                if tool == Tool::Thing {
                    "Gunbot 3"
                } else {
                    "Valve wheel"
                },
                "",
                false,
            );
            sheet.axes();
            if let Some((i, v)) = sheet.numbers("Place", &set.place, &whole, false) {
                set.place[i] = v;
            }
            if let Some(v) = sheet.angle("Angle", set.angle, true) {
                set.angle = v;
            }
            if let Some(v) = sheet.choice(
                "Difficulty",
                &super::strip::LEVELS,
                Some(set.level),
                false,
                false,
            ) {
                set.level = v;
            }
            if tool == Tool::Thing {
                sheet.section("When it dies", true);
                sheet.says(
                    "Opens",
                    &[("bars", look.ink)],
                    "ptr",
                    "Pick another one in a view",
                    true,
                );
                if let Some(v) =
                    sheet.radios("when", &["all 3 are dead", "each one dies"], set.when, true)
                {
                    set.when = v;
                }
                sheet.says(
                    "with",
                    &[("Gunbot 4", look.ink), ("Minibloop", look.ink)],
                    "ptr",
                    "Pick another one in a view",
                    true,
                );
                sheet.says(
                    "also by",
                    &[("script, line 14", look.ink)],
                    "scr",
                    "Open the lines",
                    false,
                );
            } else {
                sheet.section("When it is used", true);
                let all = [
                    "Gate to the climb",
                    "keybars",
                    "coolant",
                    "crust",
                    "Trigger box",
                    "Late light",
                    "Earthquake",
                    "Sound",
                ];
                sheet.says(
                    "Sets off",
                    &all.map(|w| (w, look.ink)),
                    "ptr",
                    "Pick another one in a view",
                    true,
                );
                sheet.says(
                    "Script",
                    &[("message", look.ink), ("2 Sawbots appear", look.ink)],
                    "scr",
                    "Open the lines",
                    true,
                );
            }
        }
        _ => {
            if let Some(words) = sheet.words("Name", &set.name.clone(), "room 22", false) {
                set.name = words;
            }
            sheet.axes();
            if let Some((i, v)) = sheet.numbers(
                "Size",
                &set.size,
                &Number {
                    least: 16.0,
                    ..whole
                },
                true,
            ) {
                set.size[i] = v;
            }
            if let Some((i, v)) = sheet.numbers("Place", &set.place, &whole, true) {
                set.place[i] = v;
            }
            for (i, words) in ["Walls", "Floor", "Ceiling"].iter().enumerate() {
                if let Some(v) =
                    sheet.choice(words, &SKINS, Some(set.skins[i]), set.skins[i] == i, false)
                {
                    set.skins[i] = v;
                }
            }
            sheet.section("Doors", false);
            let mut y = sheet.y;
            let ui = sheet.ui;
            rows(
                ui,
                room.x,
                &mut y,
                &[
                    (view::DOOR, "Gate to the climb", "foot"),
                    (view::DOOR, "Door", "cold landing"),
                    (view::DOOR, "Door 2", "hot landing"),
                    (view::ROOM, "Opening", "cage mouth"),
                ],
            );
            let mut sheet = Sheet::new(ui, "values", area(room.x, y, room.w, room.h));
            sheet.section("Things", false);
            y = sheet.y;
            let list = [
                "Sawbot 7",
                "Sawbot 8",
                "Sawbot 9",
                "Gunbot 3",
                "Gunbot 4",
                "Minibloop",
                "First-aid kit",
                "Soda 3",
                "Soda 4",
                "Shells 4",
            ];
            let list: Vec<_> = list
                .iter()
                .enumerate()
                .map(|(i, w)| (if i < 6 { view::ENEMY } else { view::ITEM }, *w, ""))
                .collect();
            rows(ui, room.x, &mut y, &list);
            return y - room.y;
        }
    }
    sheet.y - room.y
}

pub fn shelf(ui: &mut Ui, mut room: Area, desk: &mut Desk) {
    let look = ui.look();
    let things = desk.tool == Tool::Thing;
    if desk.pane == Some(Pane::Script) && desk.tool == Tool::Select {
        room.top(6.0);
        ui.tabs("pieces", room.top(23.0), &["Pieces"], 0, false);
        room.top(6.0);
        let all = [
            "When it",
            "is used",
            "someone comes near",
            "Do",
            "show a message",
            "open something",
            "let an enemy appear",
            "give something",
            "start a sound",
        ];
        for (i, words) in all.iter().enumerate() {
            let head = i == 0 || i == 3;
            if i == 3 {
                room.top(4.0);
            }
            let row = room.top(17.0);
            if !head && ui.touch(&format!("pieces.{i}"), row).click {
                desk.samples.piece = i;
            }
            if desk.samples.piece == i {
                ui.paint.fill(row, look.on);
            }
            ui.say(
                [row.x + if head { 8.0 } else { 20.0 }, row.y],
                words,
                if head { look.dim } else { look.ink },
            );
        }
        return;
    }
    if !things && desk.tool != Tool::Texture {
        return;
    }
    let set = &mut desk.samples;
    let kinds: &[&str] = if things {
        &["Everything", "Enemies", "Pick-ups", "Switches"]
    } else {
        &["This campaign", "The game", "My own"]
    };
    let top = room.top(32.0);
    if let Some(v) = ui.drop_list(
        "shelf.kind",
        area(top.x + 8.0, top.y + 7.0, 102.0, 18.0),
        kinds,
        Some(set.kind.min(kinds.len() - 1)),
        &Field::default(),
    ) {
        set.kind = v;
    }
    let style = Field {
        hint: "find",
        icon: "look",
        live: true,
        ..Field::default()
    };
    if let Some(words) = ui.field(
        "shelf.find",
        area(top.x + 114.0, top.y + 7.0, top.w - 121.0, 18.0),
        &set.find.clone(),
        &style,
    ) {
        set.find = words;
    }
    let find = set.find.to_lowercase();
    let names: Vec<(String, &str, usize)> = if things {
        THINGS
            .iter()
            .enumerate()
            .map(|(i, t)| (t.0.to_string(), t.1, i))
            .collect()
    } else {
        (0..400)
            .map(|i| (format!("tile{}", 100 + i), "", i))
            .collect()
    };
    let names: Vec<_> = names
        .into_iter()
        .filter(|n| n.0.to_lowercase().contains(&find))
        .collect();
    let chosen = names.iter().position(|n| n.2 == set.chosen);
    let mut inner = room;
    inner.left(5.0);
    inner.right(1.0);
    let pick = ui.tiles(
        "shelf.list",
        inner,
        [64.0, 77.0],
        names.len(),
        chosen,
        |ui, i, box_, on| {
            let (words, icon, seed) = &names[i];
            let picture = area(box_.x, box_.y, 62.0, 62.0);
            ui.paint.fill(picture, rgb(0));
            if icon.is_empty() {
                texture(ui, picture.shrink(1.0), *seed);
            } else {
                ui.paint
                    .icon_in(icon, area(box_.x + 7.0, box_.y + 7.0, 48.0, 48.0), 255);
            }
            if on {
                ui.paint.frame(picture.shrink(-1.0), look.on_line);
            }
            ui.say_in(
                area(box_.x, box_.y + 61.0, 62.0, 16.0),
                words,
                if on { look.ink } else { look.dim },
            );
        },
    );
    if let Some(pick) = pick {
        set.chosen = names[pick.row].2;
    }
}

pub fn script(ui: &mut Ui, room: Area, desk: &mut Desk) {
    let look = ui.look();
    let mut left = room;
    let side = left.left(34.0);
    ui.paint.fill(side, look.ground);
    let words = [
        "local map = require(\"map\")(\"ember_b\")",
        "",
        "local wheel = map.thing(\"Valve wheel\")",
        "wheel:when(\"used\", function()",
        "    ui.message(\"The water is back.\")",
        "end)",
    ];
    for (i, row) in words.iter().enumerate() {
        let y = room.y + 3.0 + i as f32 * 16.0;
        ui.code([room.x + 14.0, y], &format!("{}", i + 1), look.dim);
        ui.code([room.x + 40.0, y], row, look.ink);
        ui.paint
            .fill(area(side.x + 34.0, y, 3.0, 16.0), rgb(0xe8_b8_00));
    }
    if room.w < 500.0 {
        return;
    }
    let base = if desk.samples.open.contains(&0) { 4 } else { 1 };
    let twigs: Vec<Twig> = ["ember_b.luau", "gate", "wheel", "boss", "main.luau"]
        .iter()
        .enumerate()
        .filter(|(i, _)| base == 4 || *i == 0 || *i == 4)
        .map(|(i, words)| Twig {
            depth: usize::from((1..4).contains(&i)),
            words: (*words).into(),
            icon: if i == 0 || i == 4 { "scr" } else { "" },
            open: (i == 0).then_some(base == 4),
            dim: i == 4,
        })
        .collect();
    let box_ = area(room.x + room.w - 170.0, room.y + 1.0, 168.0, 110.0);
    ui.paint.frame(box_.shrink(-1.0), look.line);
    let (pick, turned) = ui.tree("script.tree", box_, &twigs, Some(desk.samples.twig));
    if let Some(pick) = pick {
        desk.samples.twig = pick.row;
    }
    if turned.is_some() && !desk.samples.open.remove(&0) {
        desk.samples.open.insert(0);
    }
}

pub fn checks(ui: &mut Ui, room: Area, page: usize, desk: &mut Desk) {
    let look = ui.look();
    if page == 1 {
        for (i, words) in [
            "test run: playing ember_station__ember_b",
            "[0.00] info: ember_b: Minibloop is not on the map now",
            "test run: done",
        ]
        .iter()
        .enumerate()
        {
            ui.code(
                [room.x + 8.0, room.y + 1.0 + i as f32 * 15.0],
                words,
                if i == 1 { look.ink } else { look.dim },
            );
        }
        return;
    }
    let all = [
        (
            "err",
            "heatlock",
            "Door to last lock",
            "Never opens, nothing sets it off. The map cannot be finished.",
        ),
        (
            "warn",
            "ember_b.luau",
            "line 13",
            "Minibloop is not there on Visitor and Pushover. These lines do nothing then.",
        ),
    ];
    let list = List {
        high: 24.0,
        count: all.len(),
        chosen: Some(desk.samples.fault),
        lined: true,
    };
    let mut go = false;
    let pick = ui.list("problems", room, &list, |ui, i, row, on| {
        let (icon, place, what, words) = all[i];
        ui.paint.icon(icon, row.x + 10.0, row.y + 4.0, 255);
        ui.say([row.x + 36.0, row.y + 4.0], place, look.ink);
        ui.say([row.x + 140.0, row.y + 4.0], what, look.ink);
        ui.say_in(
            area(row.x + 270.0, row.y + 4.0, row.w - 370.0, 16.0),
            words,
            look.ink,
        );
        if on {
            let box_ = area(row.x + row.w - 86.0, row.y + 2.0, 76.0, 20.0);
            go = ui.button("problems.go", box_, "Go there", true);
            ui.hint(
                "problems.go",
                box_,
                "Shows the place in all views",
                "",
                Side::Below,
            );
        }
    });
    if let Some(pick) = pick {
        desk.samples.fault = pick.row;
    }
    if go {
        desk.say("Door to last lock");
    }
}

pub fn campaign(ui: &mut Ui, room: Area, desk: &mut Desk) {
    let mut rest = room;
    rest.top(2.0);
    ui.tabs("campaign", rest.top(23.0), &["Campaign"], 0, false);
    let set = &mut desk.samples;
    let mut sheet = Sheet::new(ui, "campaign", rest);
    sheet.words("Title", "Ember Station", "", false);
    sheet.words("Author", "Atmosphere Studios", "", false);
    sheet.words("Version", "1.0.1", "", false);
    if let Some(words) = sheet.long_words("About", &set.about.clone(), 5) {
        set.about = words;
    }
    let y = sheet.y + 8.0;
    ui.tabs(
        "campaign.map",
        area(room.x, y, room.w, 23.0),
        &["Map"],
        0,
        false,
    );
    let mut sheet = Sheet::new(ui, "campaign.map", area(room.x, y + 23.0, room.w, 300.0));
    sheet.words("Title", "Heat Exchange", "", false);
    sheet.choice("Music", &["zortch61", "zortch63"], Some(0), false, false);
}
