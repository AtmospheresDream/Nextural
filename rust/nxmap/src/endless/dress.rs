use super::space::{Area, Floor, Link, Rng, Role, Room, Spot, Way};
use super::theme::{Lamp, Mark, Outside, Piece, SCALES, Theme};
use serde_json::{Map, Value, json};

const BAY: i32 = 512;
const VIOLET: [f64; 3] = [0.72, 0.5, 1.0];
const KEYS: [(&str, [f64; 3]); 3] = [
    ("doorlight0", [1.0, 0.35, 0.3]),
    ("doorlight2", [0.35, 1.0, 0.4]),
    ("doorlight1", [0.4, 0.5, 1.0]),
];
const ADVERTS: [&str; 6] = [
    "poster",
    "beachad",
    "billboard1",
    "billboard3",
    "toothpastead",
    "brainad",
];

#[derive(Clone, Copy, Debug)]
pub struct Wall {
    pub axis: usize,
    pub base: i32,
    pub inward: i32,
    pub from: i32,
    pub to: i32,
    pub floor: i32,
    pub top: i32,
    pub(super) open: bool,
}

impl Wall {
    pub fn of(area: &Area, side: usize) -> Self {
        let (across, axis) = if side < 2 { (0, 2) } else { (2, 0) };
        let low = side.is_multiple_of(2);
        Self {
            axis,
            base: if low {
                area.min[across]
            } else {
                area.max[across]
            },
            inward: if low { 1 } else { -1 },
            from: area.min[axis],
            to: area.max[axis],
            floor: area.min[1],
            top: area.max[1],
            open: false,
        }
    }

    pub fn all(room: &Room) -> Vec<Self> {
        let edge = |(i, a): (usize, &[i32; 2])| {
            let b = room.corners.get((i + 1) % room.corners.len().max(1))?;
            let axis = usize::from(a[0] == b[0]);
            let (from, to) = (a[axis].min(b[axis]), a[axis].max(b[axis]));
            if a[1 - axis] != b[1 - axis] || to - from < 192 {
                return None;
            }
            let mut wall = Self {
                axis: axis * 2,
                base: a[1 - axis],
                inward: 1,
                from,
                to,
                floor: room.area.min[1],
                top: room.area.max[1],
                open: false,
            };
            let middle = wall.middle();
            let probe = |wall: &Self| {
                let at = wall.at(middle, 32, wall.floor);
                inside(&room.corners, [at[0], at[2]])
            };
            if !probe(&wall) {
                wall.inward = -1;
            }
            probe(&wall).then_some(wall)
        };
        if room.corners.is_empty() {
            return (0..4).map(|s| Self::of(&room.area, s)).collect();
        }
        room.corners.iter().enumerate().filter_map(edge).collect()
    }

    pub fn at(&self, along: i32, out: i32, up: i32) -> Spot {
        let across = self.base + self.inward * out;
        if self.axis == 2 {
            [across, up, along]
        } else {
            [along, up, across]
        }
    }

    pub fn area(&self, along: [i32; 2], out: [i32; 2], up: [i32; 2]) -> Area {
        let (a, b) = (
            self.at(along[0], out[0], up[0]),
            self.at(along[1], out[1], up[1]),
        );
        Area {
            min: [0, 1, 2].map(|i| a[i].min(b[i])),
            max: [0, 1, 2].map(|i| a[i].max(b[i])),
        }
    }

    pub fn angle(&self) -> i32 {
        match (self.axis, self.inward) {
            (2, 1) => -90,
            (2, _) => 90,
            (_, 1) => 180,
            _ => 0,
        }
    }

    pub fn middle(&self) -> i32 {
        (self.from + self.to) / 2
    }

    pub fn long(&self) -> i32 {
        self.to - self.from
    }
}

pub(super) fn grown(area: &Area, by: i32) -> Area {
    Area {
        min: [area.min[0] - by, area.min[1], area.min[2] - by],
        max: [area.max[0] + by, area.max[1], area.max[2] + by],
    }
}

fn inside(corners: &[[i32; 2]], at: [i32; 2]) -> bool {
    let mut crossed = false;
    for (i, a) in corners.iter().enumerate() {
        let Some(b) = corners.get((i + 1) % corners.len().max(1)) else {
            continue;
        };
        if (a[1] > at[1]) != (b[1] > at[1]) {
            let run = i64::from(b[1] - a[1]);
            let hit = i64::from(b[0] - a[0]) * i64::from(at[1] - a[1]);
            let side = i64::from(at[0] - a[0]) * run;
            if (side < hit) == (run > 0) {
                crossed = !crossed;
            }
        }
    }
    crossed
}

pub(super) fn bays(from: i32, to: i32, step: i32) -> Vec<i32> {
    let count = ((to - from) / step.max(1)).max(1);
    (0..count)
        .map(|i| (from + to) / 2 + (2 * i - count + 1) * step / 2)
        .collect()
}

fn snapped(middle: i32, wide: i32) -> [i32; 2] {
    let wide = wide.max(1);
    let from = (middle - wide / 2 + 64).div_euclid(128) * 128;
    [from, from + wide]
}

pub(super) struct Dresser<'a> {
    pub(super) level: &'a mut Floor,
    pub(super) theme: &'static Theme,
    pub(super) rng: &'a mut Rng,
}

impl Dresser<'_> {
    pub(super) fn block(&mut self, area: &Area, skin: &str) {
        self.level.add(
            "blocks",
            json!({"min": area.min, "max": area.max, "texture": skin}),
        );
    }

    pub(super) fn patch(&mut self, area: &Area, side: &str, skin: &str) {
        let (min, max) = (area.min.map(|v| v - 2), area.max.map(|v| v + 2));
        self.level.add(
            "surfaces",
            json!({"min": min, "max": max, "side": side, "texture": skin}),
        );
    }

    pub(super) fn glow(&mut self, area: &Area, skin: &str) {
        self.block(area, skin);
        let (min, max) = (area.min.map(|v| v - 2), area.max.map(|v| v + 2));
        self.level.add(
            "surfaces",
            json!({"min": min, "max": max, "texture": skin, "spec": "unlit"}),
        );
    }

    fn picture(&mut self, area: &Area, axis: usize, sign: i32, skin: &str, glows: bool) {
        let front = match (axis, sign > 0) {
            (0, true) => "east",
            (0, false) => "west",
            (_, true) => "south",
            (_, false) => "north",
        };
        self.level.add(
            "blocks",
            json!({"min": area.min, "max": area.max, "texture": "black",
                "faces": {(front): {"texture": skin, "fit": 1, "glows": glows}}}),
        );
    }

    pub(super) fn prop(
        &mut self,
        kind: &str,
        at: Spot,
        angle: i32,
        size: Spot,
        skin: &str,
        edge: &str,
    ) {
        let angle = (angle + 180).rem_euclid(360) - 180;
        let mut part = json!({"kind": kind, "at": at, "angle": angle, "size": size});
        if let Some(part) = part.as_object_mut() {
            for (key, skin) in [("texture", skin), ("edge", edge)] {
                if !skin.is_empty() {
                    part.insert(key.to_owned(), json!(skin));
                }
            }
        }
        self.level.add("props", part);
    }

    pub(super) fn pillar(
        &mut self,
        at: Spot,
        radii: [i32; 2],
        height: i32,
        sides: i32,
        skin: &str,
    ) {
        self.level.add(
            "pillars",
            json!({"at": at, "radius": radii[0], "top": radii[1], "height": height, "sides": sides, "texture": skin}),
        );
    }

    pub(super) fn brazier(&mut self, at: Spot, angle: i32) {
        let theme = self.theme;
        let up = |by: i32| [at[0], at[1] + by, at[2]];
        self.pillar(at, [34, 26], 20, 8, theme.trim);
        self.pillar(up(20), [12; 2], 88, 6, theme.pipe);
        self.pillar(up(108), [16, 34], 24, 8, theme.trim);
        self.actor("torchfire", at, angle, Some(136));
    }

    fn posts(&mut self, room: usize, own: &Room) {
        let theme = self.theme;
        let [w, l] = [0, 2].map(|a| own.area.max[a] - own.area.min[a]);
        for (sx, sz) in [(3, 3), (-3, -3), (3, -3), (-3, 3)] {
            let place = |low: i32, size: i32, by: i32| {
                (low + size / 2 + size * by / 10).div_euclid(64) * 64 + 32
            };
            let at = [
                place(own.area.min[0], w, sx),
                own.area.min[1],
                place(own.area.min[2], l, sz),
            ];
            if !inside(&own.corners, [at[0], at[2]]) {
                continue;
            }
            let up = |by: i32| [at[0], at[1] + by, at[2]];
            let torch = theme.bays.contains(&Piece::Torch);
            if !self.claim(room, Area::around(at, 112, 288)) {
                self.light(up(420), theme.lamp.color, 900, 2.0);
                continue;
            }
            if torch {
                self.brazier(at, 0);
            } else {
                self.pillar(at, [30, 22], 16, 8, theme.trim);
                self.pillar(up(16), [9; 2], 176, 8, theme.pipe);
                self.glow(&Area::around(up(192), 64, 64), theme.lamp.strip);
                self.block(&Area::around(up(256), 80, 12), theme.trim);
            }
            self.light(
                up(if torch { 250 } else { 380 }),
                theme.lamp.color,
                900,
                1.1,
            );
        }
    }

    pub(super) fn riser(&mut self, wall: &Wall, along: i32, out: i32, radius: i32, from: i32) {
        let end = if wall.open { wall.top - 64 } else { wall.top };
        if end - from < 24 {
            return;
        }
        let skin = self.theme.pipe;
        self.pillar(wall.at(along, out, from), [radius; 2], end - from, 8, skin);
        if wall.open {
            let half = radius + 10;
            let head = wall.area(
                [along - half, along + half],
                [0, out + half],
                [end, end + 32],
            );
            self.block(&head, self.theme.trim);
        }
    }

    fn brim(&self, room: &Room) -> Option<i32> {
        if room.yard {
            return Some(room.area.max[1]);
        }
        let mut parts = self.level.plan.get("rooms")?.as_array()?.iter();
        let own = parts.find(|r| r["name"] == room.name.as_str())?;
        let sky = own.get("sky")?.as_i64()?.clamp(0, 8192) as i32;
        Some((room.area.min[1] + sky).min(room.area.max[1]))
    }

    pub(super) fn actor(&mut self, kind: &str, at: Spot, angle: i32, lift: Option<i32>) {
        let mut part = json!({"kind": kind, "at": at, "angle": angle});
        if let (Some(lift), Some(part)) = (lift, part.as_object_mut()) {
            part.insert("lift".to_owned(), json!(lift));
        }
        self.level.add("actors", part);
    }

    pub(super) fn light(&mut self, at: Spot, color: [f64; 3], radius: i32, power: f64) {
        self.level.add(
            "lights",
            json!({"at": at, "color": color, "radius": radius, "power": power}),
        );
    }

    pub(super) fn lamp(&mut self, at: Spot, lamp: &Lamp, radius: i32, power: f64, size: i32) {
        self.level.add(
            "lights",
            json!({"at": at, "color": lamp.color, "radius": radius, "power": power, "size": size, "lamp": lamp.panel}),
        );
    }

    fn free(&self, room: usize, area: &Area) -> bool {
        self.level
            .rooms
            .get(room)
            .is_some_and(|r| r.free(area) && !self.holes(room).iter().any(|h| h.meets(area)))
    }

    fn claim(&mut self, room: usize, area: Area) -> bool {
        let free = self.free(room, &area);
        if let Some(room) = self.level.rooms.get_mut(room).filter(|_| free) {
            room.take(area);
        }
        free
    }

    fn holes(&self, room: usize) -> Vec<Area> {
        let keep = self
            .level
            .rooms
            .get(room)
            .map(|r| r.keep.as_slice())
            .unwrap_or_default();
        let raised = keep.iter().map(|k| {
            let mut hole = *k;
            hole.max[1] = hole.max[1].max(hole.min[1] + 368);
            hole
        });
        raised
            .chain(self.level.windows.iter().map(|w| grown(w, 48)))
            .collect()
    }

    fn opening(&self, room: usize, link: &Link, mouth: Spot) -> [i32; 2] {
        let usual = [link.width, link.height];
        let Some(own) = self.level.rooms.get(room) else {
            return usual;
        };
        let lists =
            ["doors", "corridors"].map(|k| self.level.plan.get(k).and_then(Value::as_array));
        let parts = lists.into_iter().flatten().flatten();
        let ours = parts.filter(|p| ["from", "to"].iter().any(|k| p[*k] == own.name.as_str()));
        ours.filter(|p| {
            p["across"]
                .as_i64()
                .is_some_and(|v| mouth.iter().any(|m| i64::from(*m) == v))
        })
        .filter_map(|p| {
            let of = |key: &str| Some(p[key].as_i64()?.clamp(0, 2048) as i32);
            Some([of("width")?, of("height")?])
        })
        .max_by_key(|s| s[1])
        .unwrap_or(usual)
    }

    fn hull(&mut self, at: Spot, size: Spot, skin: &str) {
        let mut points = Vec::new();
        for (up, narrow) in [(-8, 100), (size[1] * 55 / 100, 86), (size[1], 46)] {
            for (x, z) in [
                (-2, -1),
                (-1, -2),
                (1, -2),
                (2, -1),
                (2, 1),
                (1, 2),
                (-1, 2),
                (-2, 1),
            ] {
                if self.rng.chance(20) {
                    continue;
                }
                let mut reach =
                    |v: i32, half: i32| v * half * narrow * self.rng.range(75, 105) / 40_000;
                let (dx, dz) = (reach(x, size[0]), reach(z, size[2]));
                points.push([at[0] + dx, at[1] + up, at[2] + dz]);
            }
        }
        if points.len() >= 12 {
            self.level
                .add("hulls", json!({"points": points, "texture": skin}));
        }
    }

    fn stand(&mut self, room: usize, wall: &Wall, along: i32, size: Spot) -> bool {
        let half = size[0] / 2;
        let top = (wall.floor + size[1]).min(wall.top);
        if along - half < wall.from || along + half > wall.to {
            return false;
        }
        let place = wall.area(
            [along - half, along + half],
            [0, size[2]],
            [wall.floor, top],
        );
        !self.squeezes(room, &place) && self.claim(room, place)
    }

    fn squeezes(&self, room: usize, place: &Area) -> bool {
        let Some(room) = self.level.rooms.get(room) else {
            return false;
        };
        let near = grown(place, SLIM);
        let open = |s: &&Area| {
            let inside =
                |a: usize| room.area.min[a] + SLIM < s.min[a] && s.max[a] < room.area.max[a] - SLIM;
            inside(0) && inside(2)
        };
        let mut lone = room.solid.iter().filter(open);
        lone.any(|s| s.meets(&near))
    }

    pub(super) fn frame(&mut self, wall: &Wall, along: [i32; 2], up: [i32; 2], skin: &str) {
        for (a, u) in [
            ([along[0] - 16, along[0]], [up[0] - 16, up[1] + 16]),
            ([along[1], along[1] + 16], [up[0] - 16, up[1] + 16]),
            (along, [up[0] - 16, up[0]]),
            (along, [up[1], up[1] + 16]),
        ] {
            self.block(&wall.area(a, [0, 14], u), skin);
        }
    }

    pub(super) fn piece(&mut self, room: usize, wall: &Wall, along: i32, piece: Piece) -> bool {
        let theme = self.theme;
        let (floor, top, angle) = (wall.floor, wall.top, wall.angle());
        let tall = top - floor;
        match piece {
            Piece::Panel => {
                let (a, up) = (snapped(along, 256), [floor + 64, floor + 320]);
                let around = wall.area([a[0] - 16, a[1] + 16], [0, 14], [up[0] - 16, up[1] + 16]);
                if !self.claim(room, around) {
                    return false;
                }
                self.patch(&wall.area(a, [0, 0], up), "wall", theme.inset);
                self.frame(wall, a, up, theme.trim);
            }
            Piece::WallLamp => {
                let low = floor + 160;
                if low + 192 > top
                    || !self.claim(
                        room,
                        wall.area([along - 48, along + 48], [0, 24], [low, low + 192]),
                    )
                {
                    return false;
                }
                let a = (along + 32).div_euclid(64) * 64;
                self.block(
                    &wall.area([a - 48, a + 48], [0, 12], [low, low + 192]),
                    theme.trim,
                );
                self.glow(
                    &wall.area([a - 32, a + 32], [12, 24], [low + 32, low + 160]),
                    theme.lamp.strip,
                );
                self.light(wall.at(a, 72, low + 96), theme.lamp.color, 600, 1.9);
            }
            Piece::Pipes => {
                if !self.stand(room, wall, along, [240, tall, 72]) {
                    return false;
                }
                for (off, radius) in [(-72, 28), (0, 18), (64, 28)] {
                    self.riser(wall, along + off, 36, radius, floor);
                    for up in [72, 296].into_iter().filter(|u| u + 20 < tall) {
                        self.pillar(
                            wall.at(along + off, 36, floor + up),
                            [radius + 7; 2],
                            20,
                            8,
                            theme.trim,
                        );
                    }
                }
                self.block(
                    &wall.area(
                        [along - 112, along + 112],
                        [0, 24],
                        [floor + 180, floor + 204],
                    ),
                    theme.trim,
                );
            }
            Piece::Vent => {
                let (a, up) = (snapped(along, 128), [floor + 192, floor + 320]);
                if !self.claim(
                    room,
                    wall.area([a[0] - 16, a[1] + 16], [0, 16], [up[0] - 16, up[1] + 16]),
                ) {
                    return false;
                }
                self.block(&wall.area(a, [0, 6], up), "tile211");
                self.frame(wall, a, up, theme.trim);
            }
            Piece::Crates => {
                if !self.stand(room, wall, along, [304, 240, 152]) {
                    return false;
                }
                let [one, two] = theme.crate_skins;
                let flip = if self.rng.chance(50) { 1 } else { -1 };
                let turn = self.rng.range(-8, 8);
                self.prop(
                    "crate",
                    wall.at(along - 72 * flip, 72, floor),
                    angle + turn / 2,
                    [128; 3],
                    one,
                    "",
                );
                self.prop(
                    "crate",
                    wall.at(along + 72 * flip, 68, floor),
                    angle - turn,
                    [112; 3],
                    two,
                    "",
                );
                if self.rng.chance(65) {
                    self.prop(
                        "crate",
                        wall.at(along - 60 * flip, 66, floor + 128),
                        angle + turn * 2,
                        [96; 3],
                        two,
                        "",
                    );
                }
            }
            Piece::Barrels => {
                if !self.stand(room, wall, along, [216, 104, 160]) {
                    return false;
                }
                let first = self.rng.range(0, 60);
                for (off, out) in [(-68, 44), (4, 40), (-30, 112), (70, 52)] {
                    if off != 70 || first > 20 {
                        self.prop(
                            "barrel",
                            wall.at(along + off, out, floor),
                            first * 3 + off,
                            [64, 96, 64],
                            theme.crate_skins[0],
                            "",
                        );
                    }
                }
            }
            Piece::Console => {
                if !self.stand(room, wall, along, [256, 304, 72]) {
                    return false;
                }
                for off in [-64, 64] {
                    self.prop(
                        "console",
                        wall.at(along + off, 30, floor),
                        angle,
                        [124, 112, 56],
                        "",
                        "",
                    );
                }
                let a = snapped(along, 128);
                self.block(
                    &wall.area(a, [0, 14], [floor + 160, floor + 288]),
                    "tile222",
                );
                self.light(wall.at(along, 96, floor + 170), [0.4, 1.0, 0.9], 460, 1.4);
            }
            Piece::Shelf => {
                if !self.stand(room, wall, along, [208, 224, 60]) {
                    return false;
                }
                self.prop(
                    "shelf",
                    wall.at(along, 26, floor),
                    angle,
                    [200, 208, 48],
                    "",
                    theme.trim,
                );
                for (off, up) in [
                    (-64, 6),
                    (40, 6),
                    (-20, 57),
                    (62, 57),
                    (-60, 107),
                    (10, 107),
                ] {
                    if self.rng.chance(65) {
                        let size = [self.rng.range(24, 44), self.rng.range(20, 36), 30];
                        let skin = theme.crate_skins[self.rng.below(2) as usize % 2];
                        self.prop(
                            "crate",
                            wall.at(along + off, 28, floor + up),
                            angle,
                            size,
                            skin,
                            "",
                        );
                    }
                }
            }
            Piece::Machine => {
                if !self.stand(room, wall, along, [256, tall, 128]) {
                    return false;
                }
                let a = snapped(along, 256);
                let up = (along - (a[0] + a[1]) / 2).abs();
                if up > 64 {
                    return true;
                }
                self.block(
                    &wall.area([along - 124, along + 124], [0, 120], [floor, floor + 24]),
                    theme.trim,
                );
                self.block(
                    &wall.area(
                        [along - 112, along + 112],
                        [0, 104],
                        [floor + 24, floor + 184],
                    ),
                    "tile210",
                );
                self.block(
                    &wall.area(
                        [along - 120, along + 120],
                        [0, 112],
                        [floor + 184, floor + 204],
                    ),
                    theme.trim,
                );
                for off in [-64, 64] {
                    self.riser(wall, along + off, 52, 24, floor + 204);
                }
                self.glow(
                    &wall.area(
                        [along - 32, along + 32],
                        [104, 110],
                        [floor + 150, floor + 166],
                    ),
                    theme.lamp.strip,
                );
                self.light(wall.at(along, 150, floor + 150), theme.lamp.color, 420, 1.2);
            }
            Piece::Tank => {
                if !self.stand(room, wall, along, [208, tall, 208]) {
                    return false;
                }
                let at = |up: i32| wall.at(along, 104, floor + up);
                self.pillar(at(0), [88; 2], 256, 12, theme.pipe);
                for up in [0, 116, 240] {
                    self.pillar(at(up), [98; 2], 16, 12, theme.trim);
                }
                self.pillar(at(256), [70, 30], 24, 12, theme.trim);
                self.riser(wall, along, 104, 24, floor + 280);
            }
            Piece::Vat => {
                if tall < 288 || !self.stand(room, wall, along, [176, tall, 176]) {
                    return false;
                }
                let at = |up: i32| wall.at(along, 88, floor + up);
                self.pillar(at(0), [80, 72], 40, 12, theme.trim);
                self.pillar(at(40), [56; 2], 176, 12, "slime");
                self.pillar(at(216), [72, 80], 36, 12, theme.trim);
                self.riser(wall, along, 88, 22, floor + 252);
                let inner = Area::around(at(44), 116, 168);
                self.level.add(
                    "surfaces",
                    json!({"min": inner.min, "max": inner.max, "side": "wall", "texture": "slime", "scale": 128, "spec": "unlit"}),
                );
                self.light(wall.at(along, 200, floor + 130), [0.35, 1.0, 0.4], 520, 1.6);
            }
            Piece::Rack => {
                let a = snapped(along, 256);
                if !self.claim(room, wall.area(a, [0, 72], [floor, floor + 288])) {
                    return false;
                }
                self.block(&wall.area(a, [0, 64], [floor, floor + 16]), theme.trim);
                self.block(&wall.area(a, [0, 56], [floor + 16, floor + 272]), "tile215");
                self.block(
                    &wall.area(a, [0, 64], [floor + 272, floor + 288]),
                    theme.trim,
                );
            }
            Piece::Desk => {
                if !self.stand(room, wall, along, [192, 128, 192]) {
                    return false;
                }
                self.prop(
                    "table",
                    wall.at(along, 48, floor),
                    angle,
                    [184, 76, 84],
                    theme.crate_skins[1],
                    theme.trim,
                );
                self.prop(
                    "crate",
                    wall.at(along - 36, 36, floor + 76),
                    angle + 8,
                    [60, 48, 36],
                    "monitor",
                    "",
                );
                self.prop(
                    "crate",
                    wall.at(along + 48, 48, floor + 76),
                    angle - 10,
                    [36, 8, 48],
                    "tile218",
                    "",
                );
                self.actor("officechair", wall.at(along, 136, floor), angle + 180, None);
            }
            Piece::Couch => {
                if !self.stand(room, wall, along, [240, 112, 104]) {
                    return false;
                }
                self.prop(
                    "couch",
                    wall.at(along, 50, floor),
                    angle,
                    [216, 92, 88],
                    "",
                    "",
                );
                self.advert(room, wall, along);
            }
            Piece::Vending => {
                if !self.stand(room, wall, along, [272, 224, 112]) {
                    return false;
                }
                let kinds = ["vending", "vending2", "vending3"];
                for off in [-68, 68] {
                    if let Some(kind) = self.rng.pick(&kinds) {
                        self.actor(kind, wall.at(along + off, 48, floor), angle, None);
                    }
                }
                self.light(wall.at(along, 160, floor + 150), [0.7, 0.85, 1.0], 480, 1.3);
            }
            Piece::Poster => return self.advert(room, wall, along),
            Piece::Plant => {
                if !self.stand(room, wall, along, [112, 256, 112]) {
                    return false;
                }
                if theme.outdoors {
                    for (off, out) in [(-30, 40), (28, 56), (4, 90)] {
                        let turn = self.rng_angle();
                        self.actor("plant", wall.at(along + off, out, floor), turn, None);
                    }
                } else {
                    self.pillar(wall.at(along, 52, floor), [30, 42], 44, 8, theme.trim);
                    self.actor("smallpalm", wall.at(along, 52, floor), angle, Some(44));
                }
            }
            Piece::Palms => {
                if !self.stand(room, wall, along, [224, tall, 144]) {
                    return false;
                }
                let turn = self.rng_angle();
                self.actor("tallpalm", wall.at(along - 40, 60, floor), turn, None);
                let turn = self.rng_angle();
                self.actor("smallpalm", wall.at(along + 60, 80, floor), turn, None);
                let turn = self.rng_angle();
                self.actor("plant", wall.at(along + 10, 100, floor), turn, None);
            }
            Piece::Slab => {
                if !self.stand(room, wall, along, [144, 120, 256]) {
                    return false;
                }
                self.block(
                    &wall.area([along - 64, along + 64], [16, 240], [floor, floor + 16]),
                    theme.trim,
                );
                self.block(
                    &wall.area(
                        [along - 48, along + 48],
                        [28, 228],
                        [floor + 16, floor + 72],
                    ),
                    theme.wall_alt,
                );
                self.block(
                    &wall.area(
                        [along - 58, along + 58],
                        [18, 238],
                        [floor + 72, floor + 88],
                    ),
                    theme.trim,
                );
                if self.rng.chance(45) {
                    self.actor("cadaver", wall.at(along, 128, floor), angle, Some(92));
                }
            }
            Piece::Torch => {
                if !self.stand(room, wall, along, [96, 256, 96]) {
                    return false;
                }
                self.brazier(wall.at(along, 48, floor), angle);
                self.light(wall.at(along, 80, floor + 210), theme.lamp.color, 800, 1.9);
            }
            Piece::Statue => {
                if !self.stand(room, wall, along, [176, 320, 176]) {
                    return false;
                }
                self.block(
                    &wall.area([along - 84, along + 84], [4, 172], [floor, floor + 24]),
                    theme.trim,
                );
                self.block(
                    &wall.area(
                        [along - 72, along + 72],
                        [16, 160],
                        [floor + 24, floor + 64],
                    ),
                    theme.wall_alt,
                );
                self.actor("statue", wall.at(along, 88, floor + 64), angle, None);
            }
            Piece::Bones => {
                let turn = self.rng_angle();
                self.actor("cadaver", wall.at(along, 88, floor), turn, None);
            }
            Piece::Rubble => {
                if !self.stand(room, wall, along, [240, 120, 144]) {
                    return false;
                }
                for (off, out, side) in [(-70, 40, 110), (30, 50, 90), (84, 34, 64), (-20, 104, 56)]
                {
                    let high = side * self.rng.range(50, 90) / 100;
                    self.hull(
                        wall.at(along + off, out, floor),
                        [side, high, side],
                        theme.wall,
                    );
                }
            }
            Piece::Growth => {
                if !self.stand(room, wall, along, [240, 256, 128]) {
                    return false;
                }
                for (off, out, side, high) in
                    [(-60, 24, 150, 220), (50, 30, 130, 140), (10, 80, 80, 60)]
                {
                    self.hull(
                        wall.at(along + off, out, floor),
                        [side, high, side.min(out * 2 + 60)],
                        "tile133",
                    );
                }
                self.light(
                    wall.at(along, 150, floor + 140),
                    [1.0, 0.25, 0.35],
                    360,
                    0.6,
                );
            }
            Piece::Fire => {
                if !self.stand(room, wall, along, [160, 256, 144]) {
                    return false;
                }
                self.actor("firebarrel", wall.at(along, 72, floor), angle, None);
                self.light(wall.at(along, 96, floor + 200), [1.0, 0.45, 0.12], 760, 1.2);
            }
            Piece::Cage => {
                let (a, up) = (snapped(along, 256), [floor, floor + 256]);
                let around = wall.area([a[0] - 24, a[1] + 24], [0, 32], [up[0], up[1] + 24]);
                if a[0] < wall.from || a[1] > wall.to || !self.claim(room, around) {
                    return false;
                }
                self.block(&wall.area(a, [0, 8], up), "wallmask");
                for part in [
                    wall.area([a[0] - 24, a[0]], [0, 28], [up[0], up[1] + 24]),
                    wall.area([a[1], a[1] + 24], [0, 28], [up[0], up[1] + 24]),
                    wall.area(a, [0, 28], [up[1], up[1] + 24]),
                ] {
                    self.block(&part, theme.trim);
                }
            }
            Piece::Fan => {
                let middle = floor + 288;
                if middle + 200 > top
                    || !self.claim(
                        room,
                        wall.area(
                            [along - 176, along + 176],
                            [0, 64],
                            [middle - 176, middle + 176],
                        ),
                    )
                {
                    return false;
                }
                let sides = ([along - 144, along + 144], [middle - 144, middle + 144]);
                self.block(&wall.area(sides.0, [0, 4], sides.1), "black");
                self.frame(wall, sides.0, sides.1, theme.trim);
                let blade = |a: [i32; 2], u: [i32; 2]| {
                    let part = wall.area(
                        [along + a[0], along + a[1]],
                        [16, 28],
                        [middle + u[0], middle + u[1]],
                    );
                    json!({"min": part.min, "max": part.max})
                };
                let axis = if wall.axis == 0 { [0, 0, 1] } else { [1, 0, 0] };
                self.level.add(
                    "movers",
                    json!({"kind": "rotate", "axis": axis, "pivot": wall.at(along, 22, middle), "texture": theme.pipe, "set": {"speed": 3},
                        "parts": {"blocks": [blade([-128, 128], [-22, 22]), blade([-22, 22], [22, 128]), blade([-22, 22], [-128, -22])]}}),
                );
                self.light(wall.at(along, 120, middle), theme.counter.color, 560, 1.7);
            }
            Piece::Rocks => {
                if !self.stand(room, wall, along, [320, 280, 176]) {
                    return false;
                }
                let skin = theme.wall_alt;
                for (off, out, side, low, high) in [
                    (-84, 40, 200, 140, 250),
                    (70, 36, 170, 90, 190),
                    (10, 104, 110, 50, 90),
                ] {
                    let high = self.rng.range(low, high);
                    self.hull(
                        wall.at(along + off, out, floor),
                        [side, high, side.min(140)],
                        skin,
                    );
                }
            }
        }
        true
    }

    fn rng_angle(&mut self) -> i32 {
        self.rng.range(-11, 12) * 15
    }

    fn advert(&mut self, room: usize, wall: &Wall, along: i32) -> bool {
        let (a, up) = (snapped(along, 128), [wall.floor + 144, wall.floor + 272]);
        if !self.claim(
            room,
            wall.area([a[0] - 16, a[1] + 16], [0, 14], [up[0] - 16, up[1] + 16]),
        ) {
            return false;
        }
        let skin = self.rng.pick(&ADVERTS).copied().unwrap_or("poster");
        let area = wall.area(a, [0, 6], up);
        self.picture(&area, 2 - wall.axis, wall.inward, skin, false);
        self.frame(wall, a, up, self.theme.trim);
        true
    }

    fn walls(&mut self, room: usize) {
        let Some(own) = self.level.rooms.get(room).cloned() else {
            return;
        };
        let Room {
            area,
            role,
            open_sky,
            ..
        } = own;
        let theme = self.theme;
        let built = !theme.outdoors;
        let mut bays_of = theme.bays.to_vec();
        let lamp = if bays_of.contains(&Piece::Torch) {
            Piece::Torch
        } else {
            Piece::WallLamp
        };
        if built {
            bays_of.retain(|p| *p != lamp);
        }
        self.rng.shuffle(&mut bays_of);
        let mut corners = theme.corners.to_vec();
        self.rng.shuffle(&mut corners);
        let brim = self.brim(&own);
        for mut wall in Wall::all(&own) {
            if let Some(brim) = brim {
                (wall.top, wall.open) = (brim, true);
            }
            let side = usize::from(wall.axis == 0) * 2 + usize::from(wall.inward < 0);
            if built {
                let count = (wall.long() / BAY).max(1);
                for i in 1..count {
                    let along = wall.middle() + (2 * i - count) * BAY / 2;
                    let rib = wall.area([along - 24, along + 24], [0, 24], [wall.floor, wall.top]);
                    if self.claim(room, rib) {
                        self.block(&rib, theme.trim);
                    }
                }
            }
            let ends = [wall.from, wall.to].into_iter().enumerate();
            for (n, along) in ends.filter(|_| wall.long() >= 640) {
                let chance = if role == Role::Start { 40 } else { 60 };
                if let Some(piece) = corners.get((side + n) % corners.len().max(1)).copied()
                    && self.rng.chance(chance)
                {
                    let off = 176;
                    self.piece(room, &wall, along + if n == 0 { off } else { -off }, piece);
                }
            }
            let places = bays(wall.from, wall.to, BAY);
            let round = own.corners.len() > 6 && wall.long() >= 256;
            let lit = built && (wall.long() >= 576 || round);
            let first = places.len() / 2;
            let ends = [wall.from + 80, wall.to - 80];
            for along in places[first..].iter().chain(&places[..first]).chain(&ends) {
                if !lit || self.piece(room, &wall, *along, lamp) {
                    break;
                }
            }
            for (n, along) in places.iter().enumerate() {
                let mirrored = n.min(places.len() - 1 - n);
                for retry in 0..3 {
                    let pick = (side / 2 * 2 + mirrored + retry) % bays_of.len().max(1);
                    if bays_of
                        .get(pick)
                        .copied()
                        .is_some_and(|p| self.piece(room, &wall, *along, p))
                    {
                        break;
                    }
                }
            }
        }
        if built && !open_sky {
            self.beams(room, &area);
        }
        let _ = role;
    }

    fn beams(&mut self, room: usize, area: &Area) {
        let long = if area.max[0] - area.min[0] > area.max[2] - area.min[2] {
            0
        } else {
            2
        };
        let wall = Wall::of(area, if long == 0 { 2 } else { 0 });
        let width = area.max[2 - long] - area.min[2 - long];
        if wall.top - wall.floor < 384 {
            return;
        }
        let count = (wall.long() / BAY).max(1);
        for i in 1..count {
            let along = wall.middle() + (2 * i - count) * BAY / 2;
            let beam = wall.area(
                [along - 24, along + 24],
                [24, width - 24],
                [wall.top - 48, wall.top],
            );
            let own = self.level.rooms.get(room);
            let hit = own.is_some_and(|r| {
                let whole = |s: &&Area| s.min[1] <= area.min[1] && s.max[1] >= area.max[1];
                r.solid
                    .iter()
                    .filter(|s| r.corners.len() <= 4 || !whole(s))
                    .any(|s| s.meets(&beam))
            });
            if !hit {
                self.block(&beam, self.theme.trim);
            }
        }
    }

    fn islands(&mut self, room: usize) {
        let Some(own) = self.level.rooms.get(room).cloned() else {
            return;
        };
        let (area, role, open) = (own.area, own.role, self.brim(&own).is_some());
        let size = [area.max[0] - area.min[0], area.max[2] - area.min[2]];
        if size.iter().any(|s| *s < 1024) || matches!(role, Role::Start | Role::Exit | Role::Boss) {
            return;
        }
        let middle = [0, 2].map(|a| (area.min[a] + area.max[a]) / 2);
        if self.theme.pools
            && size.iter().all(|s| *s >= 1152)
            && self.pool(room, &area, middle, size)
        {
            return;
        }
        let Some(piece) = self.rng.pick(self.theme.islands).copied() else {
            return;
        };
        let spread = size.map(|s| (s / 4).clamp(224, 448));
        for (sx, sz) in [(-1, -1), (1, 1), (1, -1), (-1, 1)] {
            let at = [middle[0] + sx * spread[0], middle[1] + sz * spread[1]];
            let tile = Area {
                min: [at[0] - 160, area.min[1], at[1] - 160],
                max: [at[0] + 160, area.max[1], at[1] + 160],
            };
            if self.free(room, &grown(&tile, 112)) {
                let deep = match piece {
                    Piece::Rocks => 176,
                    Piece::Tank => 208,
                    Piece::Slab => 256,
                    Piece::Desk => 192,
                    _ => 128,
                };
                let mut wall = Wall::of(&tile, if sx < 0 { 0 } else { 1 });
                wall.base += wall.inward * (160 - deep / 2);
                wall.top = area.max[1];
                if open {
                    (wall.top, wall.open) = (area.max[1].min(area.min[1] + 330), true);
                }
                self.piece(room, &wall, at[1], piece);
            }
        }
    }

    fn pool(&mut self, room: usize, area: &Area, middle: [i32; 2], size: [i32; 2]) -> bool {
        let half = size.map(|s| ((s / 2 - 352) / 128 * 128).min(512));
        let middle = middle.map(|m| (m + 64).div_euclid(128) * 128);
        let floor = area.min[1];
        let over = Area {
            min: [middle[0] - half[0], floor, middle[1] - half[1]],
            max: [middle[0] + half[0], floor + 160, middle[1] + half[1]],
        };
        let mut pit = over;
        (pit.min[1], pit.max[1]) = (floor - 88, floor);
        let mut under = grown(&pit, 64);
        under.min[1] -= 64;
        let blocked = self.level.rooms.iter().any(|r| r.area.meets(&under));
        if half.iter().any(|h| *h < 192) || blocked || !self.free(room, &grown(&over, 64)) {
            return false;
        }
        self.claim(room, over);
        let theme = self.theme;
        self.level.add(
            "pits",
            json!({"min": pit.min, "max": pit.max, "floor": theme.floor, "wall": theme.trim}),
        );
        let water = [pit.max[0], floor - 20, pit.max[2]];
        self.level.add(
            "triggers",
            json!({"kind": "topwater", "min": pit.min, "max": water}),
        );
        let mut rim = grown(&pit, 64);
        (rim.min[1], rim.max[1]) = (floor, floor);
        self.patch(&rim, "floor", theme.floor_alt);
        self.light(
            [middle[0], floor + 40, middle[1]],
            theme.lamp.color,
            700,
            0.5,
        );
        true
    }

    fn skins(&mut self) {
        let theme = self.theme;
        for (key, skin) in [
            ("floor", theme.floor),
            ("wall", theme.wall),
            ("ceiling", theme.ceiling),
        ] {
            self.level.plan.insert(key.to_owned(), json!(skin));
        }
        let scales: Map<String, Value> = SCALES
            .iter()
            .chain(theme.scales)
            .map(|(name, scale)| ((*name).to_owned(), json!(scale)))
            .collect();
        self.level
            .plan
            .insert("scales".to_owned(), Value::Object(scales));
        self.level
            .plan
            .insert("ambient".to_owned(), json!(theme.ambient));
        let side = self.rng.range(0, 7) * 45 + 20;
        self.level.plan.insert(
            "sky".to_owned(),
            json!({"light": theme.sky_light, "sun": theme.sun, "angle": side - 180, "height": self.rng.range(42, 62)}),
        );
        let rooms = self.level.rooms.clone();
        for part in rows(&mut self.level.plan, "rooms") {
            let name = part.get("name").and_then(Value::as_str).unwrap_or_default();
            if name.starts_with("roof") || name.starts_with("walk") {
                let (floor, wall) = if theme.outdoors {
                    (theme.floor, theme.wall_alt)
                } else {
                    (theme.ceiling, theme.trim)
                };
                part.insert("floor".to_owned(), json!(floor));
                part.insert("wall".to_owned(), json!(wall));
            }
            let name = part.get("name").and_then(Value::as_str).unwrap_or_default();
            let Some(room) = rooms.iter().find(|r| r.name == name) else {
                continue;
            };
            let other = alternate(room);
            let tall = room.area.max[1] - room.area.min[1];
            part.entry("wall")
                .or_insert(json!(if other { theme.wall_alt } else { theme.wall }));
            if room.role == Role::Secret {
                part.entry("floor").or_insert(json!(theme.floor_alt));
            }
            if room.open_sky && !room.yard {
                part.entry("sky")
                    .or_insert(json!((tall * 4 / 5).max(448.min(tall - 32))));
            }
        }
        let hidden: Vec<String> = (0..self.level.links.len())
            .filter(|n| {
                self.level
                    .links
                    .get(*n)
                    .is_some_and(|l| l.way == Way::Hidden)
            })
            .map(|n| format!("h{n}_"))
            .collect();
        let names = |l: &Link| [l.from, l.to].map(|i| format!("r{i}"));
        let direct: Vec<[String; 2]> = self
            .level
            .links
            .iter()
            .filter(|l| l.way == Way::Hidden && l.halls.is_empty())
            .map(names)
            .collect();
        let mut slanted = Vec::new();
        for (n, link) in self.level.links.iter().enumerate() {
            for (end, mouth) in [link.from, link.to].into_iter().zip(link.mouths) {
                let Some(room) = rooms.get(end) else {
                    continue;
                };
                let half = link.width / 2;
                let square = Wall::all(room).iter().any(|w| {
                    (mouth[2 - w.axis] - w.base).abs() <= 24
                        && w.from + half <= mouth[w.axis]
                        && mouth[w.axis] + half <= w.to
                });
                if !square {
                    let other = rooms.get(link.from + link.to - end);
                    let other = other.map(|r| r.name.clone()).unwrap_or_default();
                    slanted.push((room.name.clone(), format!("h{n}_"), other));
                }
            }
        }
        for key in ["doors", "corridors"] {
            for part in rows(&mut self.level.plan, key) {
                let ends = ["from", "to"].map(|k| {
                    part.get(k)
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned()
                });
                if direct.contains(&ends)
                    || ends
                        .iter()
                        .any(|e| hidden.iter().any(|h| e.starts_with(h.as_str())))
                {
                    continue;
                }
                let leans = slanted.iter().any(|(room, hall, other)| {
                    let across = |e: &String| e.starts_with(hall.as_str()) || e == other;
                    ends.contains(room) && ends.iter().any(across)
                });
                if leans {
                    part.remove("frame");
                } else {
                    part.insert(
                        "frame".to_owned(),
                        json!({"width": 32, "depth": 20, "texture": theme.trim}),
                    );
                }
                if key == "corridors" {
                    part.entry("wall").or_insert(json!(theme.trim));
                    part.entry("floor").or_insert(json!(theme.floor_alt));
                    continue;
                }
                let panel = match part.get("kind").and_then(Value::as_str) {
                    Some("keydoor_red") => "keydoor3",
                    Some("keydoor_green") => "keydoor5",
                    Some("keydoor_blue") => "keydoor1",
                    _ => theme.door,
                };
                part.entry("panel").or_insert(json!(panel));
            }
        }
        self.covers(&rooms);
        for part in rows(&mut self.level.plan, "hulls") {
            let skin = if theme.outdoors {
                theme.wall_alt
            } else {
                theme.trim
            };
            part.entry("texture").or_insert(json!(skin));
        }
        for key in ["blocks", "stairs", "ramps", "walls", "pillars"] {
            for part in rows(&mut self.level.plan, key) {
                if !part.contains_key("texture") {
                    part.entry("wall").or_insert(json!(theme.trim));
                    if key != "blocks" {
                        part.entry("floor").or_insert(json!(theme.floor_alt));
                    }
                }
            }
        }
    }

    fn covers(&mut self, rooms: &[Room]) {
        let theme = self.theme;
        let brims: Vec<Option<i32>> = rooms.iter().map(|r| self.brim(r)).collect();
        let home = |at: Spot| {
            let own = |r: &Room| (0..3).all(|a| r.area.min[a] <= at[a] && at[a] <= r.area.max[a]);
            rooms.iter().position(own)
        };
        for part in rows(&mut self.level.plan, "pillars") {
            let high = part.get("height").and_then(Value::as_i64).unwrap_or(0) as i32;
            let brim = spot(part.get("at"))
                .and_then(|at| Some((at[1], home(at)?)))
                .and_then(|(low, room)| Some(brims.get(room).copied()?? - low));
            if let Some(brim) = brim.filter(|b| *b < high) {
                part.insert("height".to_owned(), json!(brim));
            }
        }
        let (mut belts, mut stripes) = (Vec::new(), Vec::new());
        for part in rows(&mut self.level.plan, "blocks") {
            let (Some(min), Some(mut max)) = (spot(part.get("min")), spot(part.get("max"))) else {
                continue;
            };
            let Some(room) = home(min) else {
                continue;
            };
            if let Some(brim) = brims.get(room).copied().flatten().filter(|b| *b < max[1]) {
                max[1] = brim;
                part.insert("max".to_owned(), json!(max));
            }
            let size = [0, 1, 2].map(|a| max[a] - min[a]);
            let small = size[1] < 96 || size[0].min(size[2]) < 48;
            if part.contains_key("texture") || theme.outdoors || small {
                continue;
            }
            let other = rooms.get(room).is_some_and(alternate);
            part.insert(
                "wall".to_owned(),
                json!(if other { theme.wall } else { theme.wall_alt }),
            );
            part.insert("floor".to_owned(), json!(theme.floor_alt));
            let ring = |by: i32, up: [i32; 2]| Area {
                min: [min[0] - by, up[0], min[2] - by],
                max: [max[0] + by, up[1], max[2] + by],
            };
            belts.push(ring(6, [min[1], min[1] + 16]));
            let top = [max[1] - 28, max[1] - 8];
            if size[1] > HIGHEST {
                belts.push(ring(6, top));
            } else {
                stripes.push(ring(2, top));
            }
        }
        for stripe in stripes {
            self.level.add(
                "surfaces",
                json!({"min": stripe.min, "max": stripe.max, "side": "wall", "texture": theme.trim, "scale": 128}),
            );
        }
        for belt in belts {
            self.block(&belt, theme.trim);
        }
    }

    pub(super) fn rock(&mut self, at: Spot, size: Spot, skin: &str) {
        let turn = self.rng.range(0, 1);
        let mut points = Vec::new();
        for (up, narrow) in [(1, 100), (size[1] * 3 / 5, 84), (size[1], 50)] {
            for i in 0..6 {
                let mut way = [
                    [100, 0],
                    [50, 87],
                    [-50, 87],
                    [-100, 0],
                    [-50, -87],
                    [50, -87],
                ][i];
                if turn == 1 {
                    way.reverse();
                }
                let reach = narrow * self.rng.range(78, 108);
                let [dx, dz] = [0, 1].map(|a| way[a] * size[a * 2] / 2 * reach / 1_000_000);
                let lift = if up == size[1] {
                    self.rng.range(-size[1] / 7, 0)
                } else {
                    0
                };
                points.push([at[0] + dx, at[1] + up + lift, at[2] + dz]);
            }
        }
        self.level
            .add("hulls", json!({"points": points, "texture": skin}));
    }

    pub(super) fn tower(&mut self, at: Spot, size: Spot, out: &Wall) {
        let theme = self.theme;
        let area = Area {
            min: [at[0] - size[0] / 2, at[1], at[2] - size[2] / 2],
            max: [at[0] + size[0] / 2, at[1] + size[1], at[2] + size[2] / 2],
        };
        self.block(&area, theme.wall_alt);
        let mut cap = grown(&area, 12);
        (cap.min[1], cap.max[1]) = (area.max[1], area.max[1] + 36);
        self.block(&cap, theme.trim);
        let half = if out.axis == 0 { size[0] } else { size[2] } / 2;
        let face = Wall {
            base: if out.axis == 0 { at[2] } else { at[0] }
                + out.inward * if out.axis == 0 { size[2] } else { size[0] } / 2,
            ..*out
        };
        let middle = at[out.axis];
        let mut up = area.min[1] + 160;
        while up + 96 < area.max[1] {
            let mut along = middle - half + 64;
            while along + 128 <= middle + half - 32 {
                if self.rng.chance(50) {
                    let pane = face.area([along, along + 96], [0, 6], [up, up + 64]);
                    let skin = if self.rng.chance(75) {
                        theme.lamp.strip
                    } else {
                        theme.counter.strip
                    };
                    self.glow(&pane, skin);
                }
                along += 192;
            }
            up += 208;
        }
    }

    pub(super) fn stack(&mut self, at: Spot, radius: i32, height: i32) {
        let theme = self.theme;
        let up = |by: i32| [at[0], at[1] + by, at[2]];
        self.pillar(at, [radius, radius * 3 / 4], height, 10, theme.pipe);
        for part in [0, 45, 92] {
            let wide = radius - radius * part / 400 + 10;
            self.pillar(up(height * part / 100), [wide; 2], 28, 10, theme.trim);
        }
        self.actor("smokegen", up(height - 40), 0, Some(height + 24));
    }

    pub(super) fn ruin(&mut self, at: Spot, radius: i32, height: i32) {
        let theme = self.theme;
        let up = |by: i32| [at[0], at[1] + by, at[2]];
        self.pillar(at, [radius + 14, radius], height, 8, theme.wall_alt);
        self.pillar(up(height), [radius + 26; 2], 40, 8, theme.trim);
        for (x, z) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            if self.rng.chance(80) {
                let tooth = [at[0] + x * radius, at[1] + height + 40, at[2] + z * radius];
                self.block(&Area::around(tooth, 48, 72), theme.trim);
            }
        }
        if self.rng.chance(60) {
            let high = height + 40;
            self.actor("torchfirebig", up(high), 0, Some(high + 40));
        }
    }

    fn roofs(&mut self) {
        let theme = self.theme;
        let rocky = theme.outside == Outside::Rocks;
        let climbs = self.level.climbs.clone();
        let nooks = self.level.nooks.clone();
        let roofs = self.level.roofs.clone();
        let walks: Vec<Area> = roofs
            .iter()
            .filter(|r| r.room.is_none())
            .map(|r| grown(&r.area, 64))
            .collect();
        for roof in &roofs {
            let Some(yard) = roof.room.and_then(|i| self.level.rooms.get(i)).cloned() else {
                continue;
            };
            let high = roof.area.min[1];
            let busy = |area: &Area| {
                climbs.iter().any(|c| {
                    let mut lip = grown(c, 176);
                    lip.max[1] = high + 400;
                    lip.meets(area)
                }) || walks.iter().any(|w| w.meets(area))
                    || nooks
                        .iter()
                        .any(|n| Area::around(n.at, 288, 300).meets(area))
                    || roofs.iter().any(|r| {
                        let other = r.room.and_then(|i| self.level.rooms.get(i));
                        r.area.min[1] == high
                            && other.is_some_and(|o| {
                                o.name != yard.name && {
                                    let mut pit = o.area;
                                    pit.max[1] = high + 400;
                                    pit.meets(area)
                                }
                            })
                    })
            };
            let mut plan = Vec::new();
            for side in 0..4 {
                let edge = Wall::of(&roof.area, side);
                let deep = (Wall::of(&yard.area, side).base - edge.base).abs();
                if deep < 64 {
                    continue;
                }
                let mut along = edge.from + 160;
                while deep >= 256 && along < edge.to - 160 {
                    let wide = self.rng.range(5, 10) * 64;
                    let thick = (deep - 160).min(self.rng.range(3, 5) * 64);
                    let middle = along + wide / 2;
                    let area = edge.area(
                        [middle - wide / 2, middle + wide / 2],
                        [0, thick],
                        [high, high + 256],
                    );
                    if middle + wide / 2 <= edge.to && !busy(&area) && self.rng.chance(62) {
                        plan.push((edge, middle, wide, thick, true));
                    }
                    along += wide + 64 * self.rng.range(1, 5);
                }
                let mut along = edge.from + 128;
                while along < edge.to {
                    let wide = self.rng.range(180, 340);
                    let thick = deep.min(self.rng.range(120, 200));
                    let area = edge.area(
                        [along - wide / 2, along + wide / 2],
                        [deep - thick, deep],
                        [high, high + 128],
                    );
                    if !busy(&area) && self.rng.chance(if rocky { 78 } else { 40 }) {
                        plan.push((edge, along, wide, thick, false));
                    }
                    along += wide + self.rng.range(0, 160);
                }
            }
            for (edge, along, wide, thick, back) in plan {
                let deep = (Wall::of(
                    &yard.area,
                    usize::from(edge.axis == 0) * 2 + usize::from(edge.inward < 0),
                )
                .base
                    - edge.base)
                    .abs();
                if !back {
                    let at = edge.at(along, deep - thick / 2 + 24, high);
                    let tall = self.rng.range(70, if rocky { 260 } else { 120 });
                    let size = if edge.axis == 0 {
                        [wide, tall, thick]
                    } else {
                        [thick, tall, wide]
                    };
                    match theme.outside {
                        Outside::Rocks => self.rock(at, size, theme.wall_alt),
                        Outside::Ruins => self.rock(at, size, theme.wall),
                        Outside::Works | Outside::Towers => {
                            let area = edge.area(
                                [along - wide / 2, along + wide / 2],
                                [deep - 40, deep - 8],
                                [high, high + 56],
                            );
                            self.block(&area, theme.trim);
                        }
                    }
                    continue;
                }
                let at = edge.at(along, thick / 2 + 8, high);
                let tall = self.rng.range(7, 18) * 64;
                let size = if edge.axis == 0 {
                    [wide, tall, thick]
                } else {
                    [thick, tall, wide]
                };
                match theme.outside {
                    Outside::Rocks => self.rock(at, size, theme.wall),
                    Outside::Towers => self.tower(at, size, &edge),
                    Outside::Works if self.rng.chance(60) => {
                        self.stack(at, (thick / 2).min(96), tall + 128);
                    }
                    Outside::Works => self.tower(at, size, &edge),
                    Outside::Ruins => self.ruin(at, (thick / 2).min(120), tall * 3 / 4),
                }
            }
            if theme.rain {
                let mut min = yard.area.min;
                min[1] += 8;
                self.level.add(
                    "triggers",
                    json!({"kind": "rain", "min": min, "max": [yard.area.max[0], high + 600, yard.area.max[2]]}),
                );
            }
        }
    }

    fn band(&mut self, at: Spot, radius: i32, height: i32, sides: i32, skin: &str) {
        self.pillar(at, [radius; 2], height, sides, skin);
        let inner = Area::around([at[0], at[1] + 2, at[2]], radius * 2 + 8, height - 4);
        self.level.add(
            "surfaces",
            json!({"min": inner.min, "max": inner.max, "side": "wall", "texture": skin, "scale": 128, "spec": "unlit"}),
        );
    }

    fn marks(&mut self) {
        let theme = self.theme;
        for (index, at) in self.level.marks.clone() {
            let Some(room) = self.level.rooms.get(index).cloned() else {
                continue;
            };
            let open = self.brim(&room).is_some();
            let tall = room.area.max[1] - room.area.min[1];
            let up = |by: i32| [at[0], at[1] + by, at[2]];
            let (warm, cold) = (theme.lamp.color, theme.counter.color);
            let mut around = Vec::new();
            match theme.mark {
                Mark::Pump => {
                    let high = (tall - 224).clamp(256, 512);
                    self.pillar(at, [196, 180], 32, 12, theme.trim);
                    self.pillar(up(32), [148; 2], high - 32, 12, theme.pipe);
                    for part in [96, high - 64] {
                        self.pillar(up(part), [164; 2], 28, 12, theme.trim);
                    }
                    self.band(up(high / 2), 156, 48, 12, theme.counter.strip);
                    self.pillar(up(high), [156, 72], 72, 12, theme.trim);
                    if !open {
                        self.pillar(up(high + 72), [48; 2], tall - high - 72, 8, theme.pipe);
                    }
                    around = vec![(cold, 1.6)];
                }
                Mark::Furnace => {
                    self.pillar(at, [196, 176], 176, 8, theme.wall_alt);
                    self.pillar(up(176), [188; 2], 24, 8, theme.trim);
                    let pool = Area {
                        min: [at[0] - 104, at[1] + 200, at[2] - 104],
                        max: [at[0] + 104, at[1] + 206, at[2] + 104],
                    };
                    self.glow(&pool, "lava");
                    if open {
                        self.actor("torchfirebig", up(204), 0, Some(208));
                    } else {
                        let low = (tall - 176).max(400);
                        self.pillar(up(low), [180, 80], tall - low, 8, theme.trim);
                    }
                    self.light(up(300), [1.0, 0.42, 0.1], 1500, 2.4);
                }
                Mark::Reactor => {
                    self.pillar(at, [180, 160], 40, 12, theme.trim);
                    self.band(up(40), 132, 24, 12, theme.counter.strip);
                    self.pillar(up(64), [140; 2], 16, 12, theme.trim);
                    self.actor("coil", up(80), 0, None);
                    for (x, z) in [(1, 1), (-1, 1), (1, -1), (-1, -1)] {
                        let foot = [at[0] + x * 136, at[1], at[2] + z * 136];
                        let high = if open { 420 } else { tall };
                        self.pillar(foot, [22; 2], high, 8, theme.pipe);
                        self.band(
                            [foot[0], at[1] + 176, foot[2]],
                            28,
                            40,
                            8,
                            theme.counter.strip,
                        );
                    }
                    around = vec![(cold, 2.0)];
                }
                Mark::Heart => {
                    for (x, z, side, high) in
                        [(0, 0, 330, 300), (90, 60, 190, 170), (-80, -90, 210, 210)]
                    {
                        self.rock([at[0] + x, at[1], at[2] + z], [side, high, side], "tile133");
                    }
                    if !open {
                        for (x, z) in [(40, -20), (-50, 40)] {
                            let from = [at[0] + x, at[1] + 180, at[2] + z];
                            self.pillar(from, [26, 40], tall - 180, 7, "tile132");
                        }
                    }
                    around = vec![([1.0, 0.12, 0.2], 1.9)];
                }
                Mark::Arch => {
                    for x in [-1, 1] {
                        let foot = [at[0] + x * 130, at[1], at[2] + x * 24];
                        self.rock(foot, [170, 430, 200], theme.wall_alt);
                    }
                    let mut points = Vec::new();
                    for (x, low, high) in [
                        (-196, 330, 400),
                        (-70, 300, 500),
                        (80, 310, 470),
                        (196, 340, 410),
                    ] {
                        for z in [-70, 76] {
                            points.push([at[0] + x, at[1] + low, at[2] + z]);
                            points.push([at[0] + x * 9 / 10, at[1] + high, at[2] + z * 7 / 10]);
                        }
                    }
                    self.level.add(
                        "hulls",
                        json!({"points": points, "texture": theme.wall_alt}),
                    );
                    self.light(up(150), theme.ahead.color, 900, 1.2);
                }
                Mark::Mast => {
                    let high = if open { tall + 420 } else { tall };
                    self.pillar(at, [150, 130], 40, 8, theme.trim);
                    self.pillar(up(40), [40, 28], high - 40, 8, theme.pipe);
                    let side = Area::around(up(224), 256, 256);
                    self.block(&side, "black");
                    for (axis, sign, skin) in [
                        (0, 1, "billboard1"),
                        (0, -1, "billboard3"),
                        (2, 1, "beachad"),
                        (2, -1, "toothpastead"),
                    ] {
                        let mut face = side;
                        if sign > 0 {
                            (face.min[axis], face.max[axis]) = (side.max[axis], side.max[axis] + 6);
                        } else {
                            (face.min[axis], face.max[axis]) = (side.min[axis] - 6, side.min[axis]);
                        }
                        self.picture(&face, axis, sign, skin, true);
                    }
                    for lift in [208, 480] {
                        self.block(&Area::around(up(lift), 280, 16), theme.trim);
                    }
                    if open {
                        self.glow(&Area::around(up(high), 48, 48), "redlight");
                    }
                    around = vec![(cold, 1.3), (warm, 1.0)];
                }
                Mark::Idol => {
                    self.pillar(at, [200, 188], 32, 8, theme.trim);
                    self.pillar(up(32), [160, 144], 128, 8, theme.wall_alt);
                    self.pillar(up(160), [168; 2], 24, 8, theme.trim);
                    let turn = self.rng.range(0, 3) * 90 - 90;
                    self.actor("statue", up(184), turn, Some(184));
                    around = vec![(theme.ahead.color, 1.6), (cold, 1.4)];
                }
            }
            for (n, (color, power)) in around.into_iter().enumerate() {
                let by = if n == 0 { 236 } else { -236 };
                self.light([at[0] + by, at[1] + 220, at[2] + by], color, 1100, power);
                self.light(
                    [at[0] - by, at[1] + 220, at[2] + by],
                    color,
                    1100,
                    power * 0.7,
                );
            }
        }
    }

    fn trims(&mut self, room: usize) {
        let Some(Room {
            name,
            area,
            open_sky,
            ..
        }) = self.level.rooms.get(room).cloned()
        else {
            return;
        };
        if self.theme.outdoors {
            return;
        }
        let tall = area.max[1] - area.min[1];
        let skin = self.theme.trim;
        self.level.add(
            "trims",
            json!({"room": name, "at": 0, "height": 28, "depth": 10, "texture": skin}),
        );
        if !open_sky {
            self.level.add(
                "trims",
                json!({"room": name, "at": -40, "height": 40, "depth": 16, "texture": skin}),
            );
        }
        if tall >= 640 {
            self.level.add(
                "trims",
                json!({"room": name, "at": 368, "height": 24, "depth": 16, "texture": skin}),
            );
        }
    }

    fn carpet(&mut self, room: usize) {
        let Some(own) = self.level.rooms.get(room).cloned() else {
            return;
        };
        let (mut area, sides) = (own.area, own.corners.len());
        if self.theme.outdoors || own.role == Role::Secret || (5..8).contains(&sides) {
            return;
        }
        if sides >= 8 {
            for a in [0, 2] {
                let quarter = (area.max[a] - area.min[a]) / 4;
                (area.min[a], area.max[a]) = (area.min[a] + quarter, area.max[a] - quarter);
            }
        }
        let snap = |v: i32, by: i32| (v + by).div_euclid(128) * 128;
        let inner = Area {
            min: [snap(area.min[0], 255), area.min[1], snap(area.min[2], 255)],
            max: [
                snap(area.max[0], -128),
                area.min[1],
                snap(area.max[2], -128),
            ],
        };
        if [0, 2].iter().all(|&a| inner.max[a] - inner.min[a] >= 384) {
            self.patch(&inner, "floor", self.theme.floor_alt);
        }
    }

    fn lintels(&mut self, link: &Link) {
        for (end, hall) in [(0, link.halls.first()), (1, link.halls.last())] {
            let index = [link.from, link.to][end];
            let mouth = link.mouths[end];
            let Some(room) = self.level.rooms.get(index).cloned() else {
                continue;
            };
            let [width, height] = self.opening(index, link, mouth);
            let mut sides = Vec::new();
            let near = |w: &Wall, far: i32| {
                (mouth[2 - w.axis] - w.base).abs() <= far
                    && w.from < mouth[w.axis]
                    && mouth[w.axis] < w.to
            };
            if let Some(wall) = Wall::all(&room).into_iter().find(|w| near(w, 24)) {
                sides.push((wall, self.brim(&room).unwrap_or(wall.top)));
            }
            if let Some(hall) = hall {
                let mut walls: Vec<Wall> = (0..4).map(|s| Wall::of(hall, s)).collect();
                walls.retain(|w| near(w, 640));
                walls.sort_by_key(|w| (mouth[2 - w.axis] - w.base).abs());
                sides.extend(walls.first().map(|w| (*w, w.top)));
            }
            for (wall, top) in sides {
                let low = wall.floor + height + 32;
                if low < top && top - low <= HEAD {
                    let (along, half) = (mouth[wall.axis], width / 2 + 32);
                    let ends = [(along - half).max(wall.from), (along + half).min(wall.to)];
                    self.block(&wall.area(ends, [0, 20], [low, top]), self.theme.trim);
                }
            }
        }
    }

    fn doorways(&mut self) {
        let links = self.level.links.clone();
        for link in links.iter().filter(|l| l.way != Way::Hidden) {
            self.lintels(link);
        }
        for link in links {
            let step = |r: usize| self.level.rooms.get(r).map_or(0, |r| r.step);
            if link.way == Way::Hidden || step(link.to) < step(link.from) {
                continue;
            }
            let theme = self.theme;
            let here = link.mouths[0];
            let Some(room) = self.level.rooms.get(link.from).cloned() else {
                continue;
            };
            let Some(wall) = Wall::all(&room).into_iter().find(|w| {
                let across = 2 - w.axis;
                (here[across] - w.base).abs() <= 24 && w.from < here[w.axis] && here[w.axis] < w.to
            }) else {
                continue;
            };
            let brim = self.brim(&room);
            let gap = if brim.is_some() { 32 } else { 48 };
            let (along, low) = (
                here[wall.axis],
                here[1] + self.opening(link.from, &link, here)[1] + gap,
            );
            let half = (link.width / 2 / 64 * 64).clamp(64, 128);
            let strip = wall.area([along - half, along + half], [0, 26], [low, low + 64]);
            let (skin, color) = match link.way {
                Way::Key(color) => KEYS.get(usize::from(color)).copied().unwrap_or(KEYS[0]),
                _ => (theme.ahead.strip, theme.ahead.color),
            };
            if room.free(&strip) && brim.is_none_or(|b| strip.max[1] <= b) {
                self.glow(&strip, skin);
                if let Some(room) = self.level.rooms.get_mut(link.from) {
                    room.take(wall.area([along - half, along + half], [0, 72], [low, low + 64]));
                }
            }
            self.light(wall.at(along, 112, low - 24), color, 700, 1.7);
        }
    }

    fn glows(&mut self, index: usize, room: &Room) {
        let theme = self.theme;
        let mut places = Vec::new();
        for wall in Wall::all(room) {
            for along in [wall.from + 112, wall.to - 112, wall.middle()] {
                places.push((wall, along));
            }
        }
        self.rng.shuffle(&mut places);
        let wide = (room.area.max[0] - room.area.min[0]).max(room.area.max[2] - room.area.min[2]);
        let mut left = 1 + wide / 900;
        for (wall, along) in places {
            let a = (along + 32).div_euclid(64) * 64;
            let strip = wall.area(
                [a - 32, a + 32],
                [0, 14],
                [wall.floor + 24, wall.floor + 152],
            );
            if left == 0 || a - 48 < wall.from || a + 48 > wall.to || !self.claim(index, strip) {
                continue;
            }
            if !theme.outdoors {
                self.block(
                    &wall.area(
                        [a - 44, a + 44],
                        [0, 10],
                        [wall.floor + 12, wall.floor + 164],
                    ),
                    theme.trim,
                );
                self.glow(
                    &wall.area(
                        [a - 32, a + 32],
                        [10, 16],
                        [wall.floor + 24, wall.floor + 152],
                    ),
                    theme.counter.strip,
                );
            }
            self.light(
                wall.at(a, 88, wall.floor + 96),
                theme.counter.color,
                820,
                2.3,
            );
            left -= 1;
        }
    }

    fn shaft(&mut self, index: usize, room: &Room) -> bool {
        let area = room.area;
        let sides = [0, 2].map(|a| area.max[a] - area.min[a]);
        if sides.iter().any(|s| *s < 768) {
            return false;
        }
        let long = usize::from(sides[1] >= sides[0]);
        let half = [128, 128 + 64 * self.rng.range(0, 3)];
        for _ in 0..8 {
            let at = [0, 2].map(|a| {
                let by = (area.max[a] - area.min[a]) / 5;
                (i32::midpoint(area.min[a], area.max[a]) + self.rng.range(-by, by)).div_euclid(64)
                    * 64
            });
            let reach = if long == 1 {
                [half[0], half[1]]
            } else {
                [half[1], half[0]]
            };
            let hole = Area {
                min: [at[0] - reach[0], area.max[1], at[1] - reach[1]],
                max: [at[0] + reach[0], area.max[1] + 192, at[1] + reach[1]],
            };
            let mut below = grown(&hole, 48);
            (below.min[1], below.max[1]) = (area.max[1] - 64, area.max[1]);
            let mut around = grown(&hole, 64);
            (around.min[1], around.max[1]) = (area.max[1] + 1, area.max[1] + 256);
            let busy = self.spaces().iter().any(|s| s.meets(&around));
            let inner = [
                [below.min[0], below.min[2]],
                [below.max[0], below.min[2]],
                [below.max[0], below.max[2]],
                [below.min[0], below.max[2]],
            ];
            let within = room.corners.is_empty() || inner.iter().all(|c| inside(&room.corners, *c));
            if busy || !within || !self.free(index, &below) {
                continue;
            }
            let name = format!("shaft{index}");
            self.level.add(
                "rooms",
                json!({"name": name, "min": hole.min, "max": hole.max, "sky": 96, "wall": self.theme.trim}),
            );
            for (a, b) in [(0, 2), (2, 0)] {
                for side in [hole.min[a], hole.max[a]] {
                    let mut bar = Area {
                        min: [0, area.max[1] - 24, 0],
                        max: [0, area.max[1], 0],
                    };
                    (bar.min[a], bar.max[a]) = if side == hole.min[a] {
                        (side - 24, side)
                    } else {
                        (side, side + 24)
                    };
                    (bar.min[b], bar.max[b]) = (hole.min[b] - 24, hole.max[b] + 24);
                    if a == 2 {
                        (bar.min[b], bar.max[b]) = (hole.min[b], hole.max[b]);
                    }
                    self.block(&bar, self.theme.trim);
                }
            }
            if let Some(room) = self.level.rooms.get_mut(index) {
                room.take(below);
            }
            return true;
        }
        false
    }

    fn spaces(&mut self) -> Vec<Area> {
        let mut out: Vec<Area> = self.level.rooms.iter().map(|r| r.area).collect();
        out.extend(self.level.roofs.iter().map(|r| r.area));
        for link in &self.level.links {
            out.extend(link.halls.iter().copied());
        }
        for part in rows(&mut self.level.plan, "rooms") {
            if let (Some(min), Some(max)) = (spot(part.get("min")), spot(part.get("max"))) {
                out.push(Area { min, max });
            }
        }
        out
    }

    fn lamps(&mut self, index: usize) {
        let Some(room) = self.level.rooms.get(index).cloned() else {
            return;
        };
        let theme = self.theme;
        let area = room.area;
        let middle = [0, 2].map(|a| (area.min[a] + area.max[a]) / 2);
        let tall = area.max[1] - area.min[1];
        let fights = matches!(
            room.role,
            Role::Fight | Role::Arena | Role::Boss | Role::Key
        );
        if fights || room.role == Role::Quiet {
            self.glows(index, &room);
        }
        if matches!(room.role, Role::Arena | Role::Boss) {
            let reach = |a: usize| (area.max[a] - area.min[a]) / 4;
            let high = area.min[1] + (tall - 96).min(440);
            for (x, z, color) in [
                (-1, -1, theme.lamp.color),
                (1, 1, theme.lamp.color),
                (1, -1, theme.counter.color),
                (-1, 1, theme.counter.color),
            ] {
                let at = [middle[0] + x * reach(0), high, middle[1] + z * reach(2)];
                let radius = reach(0).max(reach(2)) * 2 + 400;
                self.light(at, color, radius, 1.4);
            }
        }
        if room.open_sky {
            if !theme.outdoors || theme.bays.contains(&Piece::Torch) {
                self.posts(index, &room);
            }
            return;
        }
        let share = match room.role {
            Role::Quiet | Role::Key => 0.8,
            Role::Fight if room.step % 2 == 0 => 0.9,
            _ => 1.0,
        };
        let secret = Lamp {
            panel: "lightile19",
            strip: "",
            color: VIOLET,
        };
        let lamp = if room.role == Role::Secret {
            &secret
        } else {
            &theme.lamp
        };
        let shaft = fights && self.rng.chance(50) && self.shaft(index, &room);
        let radius = (tall + 420).min(2000);
        let sides = [area.max[0] - area.min[0], area.max[2] - area.min[2]];
        let long = usize::from(sides[1] >= sides[0]);
        let rows = if sides[1 - long] >= 1152 { 2 } else { 1 };
        let along = [0, 2].map(|a| (area.min[a], area.max[a]))[long];
        let scheme = self.rng.below(3);
        let one = self.rng.range(0, 1);
        for (n, at) in bays(along.0, along.1, BAY).into_iter().enumerate() {
            for row in 0..rows {
                let dark = match scheme {
                    0 if rows == 2 => (n as i32 + row) % 2 == one,
                    1 if rows == 2 => row == one,
                    _ => false,
                } || shaft && rows == 1 && n % 2 == 1;
                if dark {
                    continue;
                }
                let across = middle[1 - long] + (2 * row - rows + 1) * sides[1 - long] / 4;
                let spot = if long == 1 {
                    [across, area.max[1] - 40, at + 3]
                } else {
                    [at + 3, area.max[1] - 40, across]
                };
                let size = if tall > 640 { 128 } else { 96 };
                let power = share * theme.power * 1.6;
                let room = self.level.rooms.get(index);
                let place = [[0, 0], [112, 0], [-112, 0], [0, 112], [0, -112]]
                    .map(|by| [spot[0] + by[0], spot[1], spot[2] + by[1]])
                    .into_iter()
                    .find(|at| {
                        room.is_some_and(|r| {
                            r.free(&Area::around([at[0], at[1] - 24, at[2]], size, 60))
                        })
                    });
                match place {
                    Some(at) => self.lamp(at, lamp, radius, power, size),
                    None if room.is_some_and(|r| {
                        r.corners.is_empty() || inside(&r.corners, [spot[0], spot[2]])
                    }) && !shaft =>
                    {
                        self.light([spot[0], spot[1] - 40, spot[2]], lamp.color, radius, power);
                    }
                    _ => {}
                }
            }
        }
    }

    fn acid(&mut self) {
        let mut pools = Vec::new();
        for pit in rows(&mut self.level.plan, "pits") {
            if pit.get("floor").and_then(Value::as_str) == Some("slime")
                && let (Some(min), Some(max)) = (spot(pit.get("min")), spot(pit.get("max")))
            {
                let middle = [0, 2].map(|a| i32::midpoint(min[a], max[a]));
                let wide = (max[0] - min[0]).max(max[2] - min[2]);
                pools.push(([middle[0], max[1] + 56, middle[1]], wide / 2 + 288));
            }
        }
        for (at, radius) in pools {
            self.light(at, [0.3, 1.0, 0.35], radius.min(900), 0.6);
        }
    }

    fn things(&mut self) {
        let actors = self
            .level
            .plan
            .get("actors")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for actor in actors {
            let color = match actor.get("kind").and_then(Value::as_str) {
                Some("item_redkey") => [1.0, 0.25, 0.2],
                Some("item_greenkey") => [0.3, 1.0, 0.35],
                Some("item_bluekey") => [0.35, 0.45, 1.0],
                _ => continue,
            };
            let at: Vec<i32> = actor
                .get("at")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_f64().map(|v| v as i32))
                .collect();
            if let [x, y, z] = at[..] {
                self.light([x, y + 150, z], color, 560, 1.3);
            }
        }
    }

    fn way_out(&mut self) {
        let (at, angle) = self.level.exit;
        let room = self
            .level
            .rooms
            .iter()
            .position(|r| r.area.holds(&Area { min: at, max: at }));
        let Some(room) = room else {
            return;
        };
        let Some(own) = self.level.rooms.get(room).cloned() else {
            return;
        };
        let wall = Wall::all(&own)
            .into_iter()
            .find(|w| (w.angle() - angle).rem_euclid(360) == 0);
        let Some(wall) = wall else {
            return;
        };
        let along = at[wall.axis];
        let pair = [along - 64, along + 63];
        for middle in pair {
            let a = snapped(middle, 128);
            let sign = wall.area(a, [0, 8], [at[1] + 192, at[1] + 320]);
            let twice = middle != pair[0] && a == snapped(pair[0], 128);
            if a[0] >= wall.from && a[1] <= wall.to && own.area.holds(&sign) && !twice {
                self.glow(&sign, "exitsign");
                let foot = wall.area(a, [0, 14], [at[1] + 188, at[1] + 256]);
                self.block(&foot, self.theme.trim);
            }
        }
        self.light(
            wall.at(along, 140, at[1] + 260),
            self.theme.ahead.color,
            900,
            1.2,
        );
    }
}

pub(super) fn rows<'a>(
    plan: &'a mut Map<String, Value>,
    key: &str,
) -> impl Iterator<Item = &'a mut Map<String, Value>> {
    plan.get_mut(key)
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object_mut)
}

fn alternate(room: &Room) -> bool {
    room.step % 3 == 2 || room.role == Role::Quiet
}

pub fn furnish(level: &mut Floor, theme: &'static Theme, rng: &mut Rng) {
    let count = level.rooms.len();
    let mut dresser = Dresser { level, theme, rng };
    dresser.level.plan.insert("lightmap".to_owned(), json!(512));
    dresser.level.plan.insert("draft".to_owned(), json!(true));
    dresser
        .level
        .plan
        .insert("sectors".to_owned(), json!(false));
    dresser.skins();
    dresser.roofs();
    dresser.marks();
    dresser.way_out();
    dresser.doorways();
    for room in 0..count {
        dresser.carpet(room);
        dresser.islands(room);
        dresser.walls(room);
        dresser.trims(room);
        dresser.lamps(room);
    }
}

pub fn light(level: &mut Floor, theme: &'static Theme, rng: &mut Rng) {
    let mut dresser = Dresser { level, theme, rng };
    dresser.things();
    dresser.acid();
    for part in rows(&mut dresser.level.plan, "doors") {
        let cell = part
            .get("to")
            .and_then(Value::as_str)
            .is_some_and(|t| t.contains(" cell "));
        if cell {
            part.insert("panel".to_owned(), json!(theme.door));
            part.insert("texture".to_owned(), json!(theme.trim));
        }
    }
    clear(&mut dresser.level.plan);
}

fn spot(value: Option<&Value>) -> Option<Spot> {
    let list = value.and_then(Value::as_array)?;
    let number = |i: usize| list.get(i).and_then(Value::as_f64).map(|v| v as i32);
    Some([number(0)?, number(1)?, number(2)?])
}

fn clear(plan: &mut Map<String, Value>) {
    let mut solid: Vec<Area> = Vec::new();
    for part in rows(plan, "blocks") {
        if let (Some(min), Some(max)) = (spot(part.get("min")), spot(part.get("max"))) {
            solid.push(Area { min, max });
        }
    }
    for part in rows(plan, "pillars") {
        let number = |key: &str| part.get(key).and_then(Value::as_i64).unwrap_or(0) as i32;
        if let Some(at) = spot(part.get("at")) {
            solid.push(Area::around(
                at,
                number("radius").max(number("top")) * 9 / 4,
                number("height"),
            ));
        }
    }
    for part in rows(plan, "props") {
        if let (Some(at), Some(size)) = (spot(part.get("at")), spot(part.get("size"))) {
            let side = size[0].max(size[2]) * 3 / 2;
            solid.push(Area::around(at, side, size[1]));
        }
    }
    for part in rows(plan, "hulls") {
        let points = part.get("points").and_then(Value::as_array);
        let points = points.into_iter().flatten().filter_map(|p| spot(Some(p)));
        let around = |a: Option<Area>, p: Spot| {
            Some(a.map_or(Area { min: p, max: p }, |a| Area {
                min: [0, 1, 2].map(|i| a.min[i].min(p[i])),
                max: [0, 1, 2].map(|i| a.max[i].max(p[i])),
            }))
        };
        solid.extend(points.fold(None, around));
    }
    for part in rows(plan, "walls") {
        let number = |key: &str| part.get(key).and_then(Value::as_i64).unwrap_or(0) as i32;
        if let (Some(from), Some(to)) = (spot(part.get("from")), spot(part.get("to"))) {
            let half = number("thickness") / 2;
            solid.push(Area {
                min: [0, 1, 2].map(|i| from[i].min(to[i]) - if i == 1 { 0 } else { half }),
                max: [
                    from[0].max(to[0]) + half,
                    from[1] + number("height"),
                    from[2].max(to[2]) + half,
                ],
            });
        }
    }
    let bent: Vec<(Vec<[i32; 2]>, i32, i32)> =
        rows(plan, "rooms").filter_map(|r| bent(r)).collect();
    let straight: Vec<Area> = rows(plan, "rooms")
        .filter_map(|r| {
            Some(Area {
                min: spot(r.get("min"))?,
                max: spot(r.get("max"))?,
            })
        })
        .collect();
    let free = |at: Spot, moved: bool| {
        let around = Area {
            min: at.map(|v| v - 4),
            max: at.map(|v| v + 4),
        };
        let mut lies = bent.iter().filter_map(|room| within(room, at));
        let inside = straight.iter().any(|r| r.holds(&around));
        !solid.iter().any(|s| s.meets(&around))
            && (inside || lies.next().unwrap_or(!moved) || lies.any(|l| l))
    };
    if let Some(lights) = plan.get_mut("lights").and_then(Value::as_array_mut) {
        lights.retain_mut(|light| {
            let Some(at) = spot(light.get("at")) else {
                return false;
            };
            let near = BESIDE.map(|by| [0, 1, 2].map(|i| at[i] + by[i]));
            let Some(found) = near.into_iter().find(|&to| free(to, to != at)) else {
                return false;
            };
            light["at"] = json!(found);
            true
        });
    }
}

pub(super) const HEAD: i32 = 224;
const HIGHEST: i32 = 608;
const SLIM: i32 = 80;

const BESIDE: [Spot; 6] = [
    [0, 0, 0],
    [96, 0, 0],
    [-96, 0, 0],
    [0, 0, 96],
    [0, 0, -96],
    [0, -96, 0],
];

fn bent(room: &Map<String, Value>) -> Option<(Vec<[i32; 2]>, i32, i32)> {
    let number = |v: Option<&Value>| v.and_then(Value::as_i64).map(|v| v as i32);
    let corners = room.get("corners")?.as_array()?;
    let corners = corners
        .iter()
        .filter_map(|c| Some([number(c.get(0))?, number(c.get(1))?]))
        .collect();
    Some((
        corners,
        number(room.get("bottom"))?,
        number(room.get("top"))?,
    ))
}

fn within((corners, bottom, top): &(Vec<[i32; 2]>, i32, i32), at: Spot) -> Option<bool> {
    let of = |i: usize| corners.iter().map(move |c| c[i]);
    let limits = |i: usize| (of(i).min().unwrap_or(0), of(i).max().unwrap_or(0));
    let ((west, east), (south, north)) = (limits(0), limits(1));
    let around = west < at[0] && at[0] < east && south < at[2] && at[2] < north;
    if !around || at[1] <= *bottom || *top <= at[1] {
        return None;
    }
    let inside = |x: i64, z: i64| {
        let next = corners.iter().cycle().skip(1);
        let crossed = corners.iter().zip(next).filter(|(a, b)| {
            let (a, b) = (a.map(i64::from), b.map(i64::from));
            let side = (b[0] - a[0]) * (z - a[1]) - (x - a[0]) * (b[1] - a[1]);
            (a[1] <= z) != (b[1] <= z) && (side > 0) == (b[1] > a[1])
        });
        crossed.count() % 2 == 1
    };
    let (x, z) = (i64::from(at[0]), i64::from(at[2]));
    let sides = [[-8, -8], [-8, 8], [8, -8], [8, 8]];
    Some(sides.iter().all(|by| inside(x + by[0], z + by[1])))
}
