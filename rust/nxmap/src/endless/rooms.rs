use super::layout::GRID;
use super::space::{Area, Floor, Rng, Role, Room, Spot};
use serde_json::{Value, json};

struct View {
    area: Area,
    swap: bool,
    flip: [bool; 2],
}

impl View {
    fn any(area: Area, rng: &mut Rng) -> Self {
        Self {
            area,
            swap: rng.chance(50),
            flip: [rng.chance(50), rng.chance(50)],
        }
    }

    fn size(&self) -> [i32; 2] {
        let size = [0, 2].map(|a| self.area.max[a] - self.area.min[a]);
        if self.swap { [size[1], size[0]] } else { size }
    }

    fn floor(&self) -> i32 {
        self.area.min[1]
    }

    fn tall(&self) -> i32 {
        self.area.max[1] - self.area.min[1]
    }

    fn at(&self, u: i32, v: i32, up: i32) -> Spot {
        let [w, l] = self.size();
        let u = if self.flip[0] { w - u } else { u };
        let v = if self.flip[1] { l - v } else { v };
        let (x, z) = if self.swap { (v, u) } else { (u, v) };
        [
            self.area.min[0] + x,
            self.floor() + up,
            self.area.min[2] + z,
        ]
    }

    fn area(&self, u: [i32; 2], v: [i32; 2], up: [i32; 2]) -> Area {
        let (a, b) = (self.at(u[0], v[0], up[0]), self.at(u[1], v[1], up[1]));
        Area {
            min: [0, 1, 2].map(|i| a[i].min(b[i])),
            max: [0, 1, 2].map(|i| a[i].max(b[i])),
        }
    }
}

#[derive(Default)]
struct Piece {
    solid: Vec<Area>,
    keep: Vec<Area>,
    stand: Vec<Area>,
    parts: Vec<(&'static str, Value)>,
    mark: Option<Spot>,
}

impl Piece {
    fn block(&mut self, area: Area) {
        self.parts
            .push(("blocks", json!({"min": area.min, "max": area.max})));
        self.solid.push(area);
    }

    fn top(&mut self, area: Area) {
        self.stand.push(Area {
            min: [area.min[0], area.max[1], area.min[2]],
            max: area.max,
        });
    }

    fn stairs(&mut self, view: &View, u: [i32; 2], v: [i32; 2], rise: [i32; 2], ramp: bool) {
        let middle = i32::midpoint(u[0], u[1]);
        let from = view.at(middle, v[0], rise[0]);
        let to = view.at(middle, v[1], rise[1]);
        let width = (u[1] - u[0]).abs();
        let key = if ramp { "ramps" } else { "stairs" };
        self.parts
            .push((key, json!({"from": from, "to": to, "width": width})));
        self.solid.push(view.area(u, v, rise));
    }

    fn pillar(&mut self, at: Spot, radius: i32, height: i32, sides: i32) {
        self.parts.push((
            "pillars",
            json!({"at": at, "height": height, "radius": radius, "sides": sides}),
        ));
        self.solid.push(Area {
            min: [at[0] - radius, at[1], at[2] - radius],
            max: [at[0] + radius, at[1] + height, at[2] + radius],
        });
    }
}

fn wider(area: &Area, by: i32) -> Area {
    Area {
        min: [area.min[0] - by, area.min[1], area.min[2] - by],
        max: [area.max[0] + by, area.max[1], area.max[2] + by],
    }
}

fn fits(room: &Room, piece: &Piece, apart: i32) -> bool {
    let within = |a: &Area| {
        [0, 2]
            .iter()
            .all(|&i| room.area.min[i] <= a.min[i] && a.max[i] <= room.area.max[i])
            && a.max[1] <= room.area.max[1]
    };
    piece.solid.iter().all(|s| {
        within(s) && !room.keep.iter().any(|k| k.meets(s)) && {
            let near = wider(s, apart);
            !room.solid.iter().any(|o| o.meets(&near))
        }
    }) && piece
        .keep
        .iter()
        .all(|k| within(k) && !room.solid.iter().any(|o| o.meets(k)))
}

fn add(level: &mut Floor, index: usize, piece: Piece, apart: i32) -> bool {
    let Some(room) = level.rooms.get_mut(index) else {
        return false;
    };
    if !fits(room, &piece, apart) {
        return false;
    }
    room.solid.extend(piece.solid);
    room.keep.extend(piece.keep);
    room.stands.extend(piece.stand);
    for (key, part) in piece.parts {
        level.add(key, part);
    }
    level.marks.extend(piece.mark.map(|at| (index, at)));
    true
}

type Recipe = fn(&View, &mut Rng) -> Option<Piece>;

fn gallery(view: &View, rng: &mut Rng) -> Option<Piece> {
    let [w, l] = view.size();
    let deep = 64 * rng.range(4, 5);
    let high = 32 * rng.range(6, 8);
    let run = high * 2;
    let foot = 192;
    let long = l - run - foot;
    if w < 832 || long < 384 || view.tall() < high + 256 {
        return None;
    }
    let mut piece = Piece::default();
    let hollow = high == 256 && rng.chance(60);
    let block = view.area(
        [0, deep],
        [0, long],
        [if hollow { high - 32 } else { 0 }, high],
    );
    piece.block(block);
    piece.top(block);
    if hollow {
        let count = (long / 448).max(1);
        for i in 0..count {
            let v = long * (2 * i + 1) / (2 * count) / 32 * 32;
            piece.block(view.area([deep - 48, deep], [v - 24, v + 24], [0, high - 32]));
        }
    }
    piece.stairs(view, [0, deep], [l - foot, long], [0, high], rng.chance(30));
    piece
        .keep
        .push(view.area([0, deep], [l - foot, l], [0, 256]));
    piece
        .keep
        .push(view.area([0, deep], [long - 96, long], [high, high + 192]));
    Some(piece)
}

fn walkway(view: &View, rng: &mut Rng) -> Option<Piece> {
    let [w, l] = view.size();
    let (deep, high, foot) = (256, 256, 192);
    let long = l - high * 2 - foot;
    if w < 1280 || long < 640 || view.tall() < high + 320 {
        return None;
    }
    let mut piece = Piece::default();
    for (near, far) in [(0, deep), (w - deep, w)] {
        let block = view.area([near, far], [0, long], [0, high]);
        piece.block(block);
        piece.top(block);
        piece.stairs(view, [near, far], [l - foot, long], [0, high], false);
        piece
            .keep
            .push(view.area([near, far], [l - foot, l], [0, 256]));
        piece
            .keep
            .push(view.area([near, far], [long - 96, long], [high, high + 192]));
    }
    let from = 64 * rng.range(1, ((long - 320) / 64).max(1));
    let bridge = view.area([deep, w - deep], [from, from + 256], [high - 32, high]);
    piece.block(bridge);
    piece.keep.push(view.area(
        [deep - 64, w - deep + 64],
        [from, from + 256],
        [high, high + 192],
    ));
    Some(piece)
}

fn pits(view: &View, rng: &mut Rng) -> Option<Piece> {
    let [w, l] = view.size();
    let (edge, bridge) = (320, 256);
    let deep = if rng.chance(60) { 96 } else { 256 };
    let wide = ((w - 2 * edge - bridge) / 2) / GRID * GRID;
    let long = (l - 2 * edge) / GRID * GRID;
    if wide < 192 || long < if deep == 96 { 384 } else { 832 } {
        return None;
    }
    let mut piece = Piece::default();
    for near in [edge, w - edge - wide] {
        let pit = view.area([near, near + wide], [edge, edge + long], [-deep, 0]);
        let slime = deep == 96;
        let mut part = json!({"min": pit.min, "max": pit.max});
        if slime {
            part["floor"] = json!("slime");
            let top = [pit.max[0], pit.max[1] - 32, pit.max[2]];
            piece.parts.push((
                "triggers",
                json!({"kind": "nuke", "min": pit.min, "max": top}),
            ));
        } else {
            let run = [edge + 512, edge];
            piece.stairs(view, [near, near + wide.min(256)], run, [-deep, 0], false);
        }
        piece.parts.push(("pits", part));
        piece
            .solid
            .push(view.area([near, near + wide], [edge, edge + long], [-16, 16]));
    }
    let middle = w / 2;
    piece
        .keep
        .push(view.area([middle - 96, middle + 96], [edge, edge + long], [0, 256]));
    Some(piece)
}

fn pool(view: &View, _rng: &mut Rng) -> Option<Piece> {
    let [w, l] = view.size();
    let half = [w, l].map(|s| ((s / 2 - 320) / GRID * GRID).min(384));
    if half.iter().any(|h| *h < 192) {
        return None;
    }
    let (u, v) = (w / 2 / GRID * GRID, l / 2 / GRID * GRID);
    let (us, vs) = ([u - half[0], u + half[0]], [v - half[1], v + half[1]]);
    let pit = view.area(us, vs, [-96, 0]);
    let mut piece = Piece::default();
    piece.parts.push((
        "pits",
        json!({"min": pit.min, "max": pit.max, "floor": "slime"}),
    ));
    let top = [pit.max[0], pit.max[1] - 32, pit.max[2]];
    piece.parts.push((
        "triggers",
        json!({"kind": "nuke", "min": pit.min, "max": top}),
    ));
    piece.solid.push(view.area(us, vs, [-16, 16]));
    let island = view.area([u - 96, u + 96], [v - 96, v + 96], [-96, 32]);
    piece
        .parts
        .push(("blocks", json!({"min": island.min, "max": island.max})));
    piece
        .stand
        .push(view.area([u - 96, u + 96], [v - 96, v + 96], [32, 32]));
    Some(piece)
}

fn platform(view: &View, rng: &mut Rng) -> Option<Piece> {
    let [w, l] = view.size();
    let high = 32 * rng.range(4, 6);
    let run = high * 2;
    let half = [
        64 * rng.range(3, 5),
        (l / 2 - run - 320).min(64 * rng.range(3, 6)) / GRID * GRID,
    ];
    if half[1] < 192 || w / 2 - half[0] < 288 {
        return None;
    }
    let (u, v) = (w / 2 / GRID * GRID, l / 2 / GRID * GRID);
    let mut piece = Piece::default();
    let block = view.area(
        [u - half[0], u + half[0]],
        [v - half[1], v + half[1]],
        [0, high],
    );
    piece.block(block);
    piece.top(block);
    let ramp = rng.chance(50);
    for sign in [-1, 1] {
        let (from, to) = (v + sign * (half[1] + run), v + sign * half[1]);
        piece.stairs(view, [u - 128, u + 128], [from, to], [0, high], ramp);
        piece
            .keep
            .push(view.area([u - 128, u + 128], [from, from + sign * 128], [0, 256]));
    }
    Some(piece)
}

fn split(view: &View, rng: &mut Rng) -> Option<Piece> {
    let [w, l] = view.size();
    let high = 32 * rng.range(4, 6);
    let deep = l * 2 / 5 / GRID * GRID;
    let run = high * 2;
    if w < 896 || deep < 384 || l - deep - run < 384 || view.tall() < high + 320 {
        return None;
    }
    let mut piece = Piece::default();
    let block = view.area([0, w], [0, deep], [0, high]);
    piece.block(block);
    piece.top(block);
    let half = 64 * rng.range(2, 4);
    let u = (w / 2 + 64 * rng.range(-3, 3)) / GRID * GRID;
    piece.stairs(
        view,
        [u - half, u + half],
        [deep + run, deep],
        [0, high],
        rng.chance(30),
    );
    piece.keep.push(view.area(
        [u - half, u + half],
        [deep + run, deep + run + 160],
        [0, 256],
    ));
    piece
        .keep
        .push(view.area([u - half, u + half], [deep - 96, deep], [high, high + 192]));
    Some(piece)
}

fn corner(view: &View, rng: &mut Rng) -> Option<Piece> {
    let [w, l] = view.size();
    if w < 896 || l < 896 || view.tall() < 512 {
        return None;
    }
    let side = 64 * rng.range(4, 5);
    let mut piece = Piece::default();
    let high = view.area([0, side], [0, side], [0, 256]);
    let low = view.area([0, side], [side, side + 256], [0, 128]);
    for block in [high, low] {
        piece.block(block);
        piece.top(block);
    }
    piece
        .keep
        .push(view.area([0, side], [side + 256, side + 448], [0, 256]));
    Some(piece)
}

fn drum(view: &View, rng: &mut Rng) -> Option<Piece> {
    let [w, l] = view.size();
    if w.min(l) < 1408 {
        return None;
    }
    let (u, v) = (w / 2 / GRID * GRID, l / 2 / GRID * GRID);
    let (radius, high) = (288, 32 * rng.range(4, 5));
    let mut piece = Piece::default();
    piece.pillar(view.at(u, v, 0), radius, high, 12);
    piece.pillar(view.at(u, v, high), 112, view.tall() - high, 12);
    let stand = view.area([u - 192, u + 192], [v - 192, v + 192], [0, high]);
    piece.top(stand);
    let run = high * 2;
    let (from, to) = (v + radius + run - 32, v + radius - 32);
    piece.stairs(view, [u - 80, u + 80], [from, to], [0, high], true);
    piece
        .keep
        .push(view.area([u - 80, u + 80], [from, from + 96], [0, 256]));
    Some(piece)
}

fn island(view: &View, rng: &mut Rng) -> Option<Piece> {
    let [w, l] = view.size();
    let long = 64 * rng.range(2, 4);
    if w < 704 || l < 768 {
        return None;
    }
    let (u, v) = (
        64 * rng.range(4, (w / 64 - 4).max(4)),
        64 * rng.range(4, (l / 64 - 4).max(4)),
    );
    let mut piece = Piece::default();
    let high = *rng.pick(&[96, 96, 112, 192])?;
    piece.block(view.area([u - 32, u + 32], [v - long / 2, v + long / 2], [0, high]));
    if rng.chance(40) {
        piece.block(view.area(
            [u + 32, u + 160],
            [v - long / 2, v - long / 2 + 64],
            [0, high],
        ));
    }
    Some(piece)
}

fn ziggurat(view: &View, rng: &mut Rng) -> Option<Piece> {
    let [w, l] = view.size();
    let (u, v) = (w / 2 / GRID * GRID, l / 2 / GRID * GRID);
    let tiers = rng.range(2, 4);
    let step = 64 * rng.range(2, 3);
    let top = [64 * rng.range(2, 3), 64 * rng.range(2, 4)];
    let foot = [0, 1].map(|a| top[a] + step * (tiers - 1));
    if u - foot[0] < 288 || v - foot[1] < 288 || view.tall() < 96 * tiers + 288 {
        return None;
    }
    let mut piece = Piece::default();
    for i in 0..tiers {
        let half = [0, 1].map(|a| foot[a] - step * i);
        let block = view.area(
            [u - half[0], u + half[0]],
            [v - half[1], v + half[1]],
            [96 * i, 96 * (i + 1)],
        );
        piece.block(block);
        piece.top(block);
    }
    Some(piece)
}

fn nave(view: &View, rng: &mut Rng) -> Option<Piece> {
    let [w, l] = view.size();
    let aisle = (w / 4 / 32 * 32).clamp(256, 448);
    let high = view.tall().min(32 * rng.range(13, 16));
    if w < 1088 || l < 1152 || view.tall() < 448 {
        return None;
    }
    let mut piece = Piece::default();
    let count = (l - 64) / 384;
    let first = (l - count * 384) / 2 / 32 * 32;
    for u in [aisle, w - aisle] {
        let openings: Vec<Value> = (0..count)
            .map(|i| json!({"at": first + 384 * i + 192, "width": 256, "height": high - 96, "arch": 112}))
            .collect();
        piece.parts.push((
            "walls",
            json!({"from": view.at(u, 0, 0), "to": view.at(u, l, 0), "height": high, "thickness": 56, "openings": openings}),
        ));
        for i in 0..=count {
            let v = first + 384 * i;
            let ends = [(v - 64).max(0), (v + 64).min(l)];
            piece
                .solid
                .push(view.area([u - 28, u + 28], ends, [0, high]));
        }
    }
    if rng.chance(70) {
        let block = view.area([aisle + 96, w - aisle - 96], [0, 256], [0, 96]);
        piece.block(block);
        piece.top(block);
    }
    Some(piece)
}

fn stacks(view: &View, rng: &mut Rng) -> Option<Piece> {
    let [w, l] = view.size();
    if w < 1216 || l < 1216 {
        return None;
    }
    let mut piece = Piece::default();
    let (long, wide) = (448, 224);
    let rows = (w - 512) / 480;
    let lines = (l - 384) / 704;
    let edge = [
        (w - rows * wide - (rows - 1) * 256) / 2 / 32 * 32,
        (l - lines * long - (lines - 1) * 256) / 2 / 32 * 32,
    ];
    for i in 0..rows {
        for k in 0..lines {
            if rng.chance(22) {
                continue;
            }
            let (u, v) = (edge[0] + i * (wide + 256), edge[1] + k * (long + 256));
            let high = if rng.chance(30) && view.tall() > 700 {
                416
            } else {
                208
            };
            let block = view.area([u, u + wide], [v, v + long], [0, high]);
            piece.block(block);
            if high == 208 {
                piece.top(block);
                if rng.chance(60) {
                    piece.block(view.area([u + 48, u + 176], [v + long, v + long + 128], [0, 104]));
                }
            }
        }
    }
    (piece.solid.len() >= 3).then_some(piece)
}

fn spiral(view: &View, rng: &mut Rng) -> Option<Piece> {
    let [w, l] = view.size();
    let steps = ((view.tall() - 320) / 96).min(7);
    if w < 1216 || l < 1216 || steps < 4 {
        return None;
    }
    let side = 176;
    let reach = side * 3 / 2;
    let (u, v) = (
        64 * rng.range((reach + 288) / 64, (w - reach - 288) / 64),
        64 * rng.range((reach + 288) / 64, (l - reach - 288) / 64),
    );
    let mut piece = Piece::default();
    let ring = [
        [-1, -1],
        [0, -1],
        [1, -1],
        [1, 0],
        [1, 1],
        [0, 1],
        [-1, 1],
        [-1, 0],
    ];
    let half = side / 2;
    let at = |c: [i32; 2], up: i32| {
        let (a, b) = (u + c[0] * side, v + c[1] * side);
        view.area([a - half, a + half], [b - half, b + half], [0, up])
    };
    for (i, c) in ring.into_iter().enumerate().take(steps as usize) {
        piece.block(at(c, 96 * (i as i32 + 1)));
    }
    let core = at([0, 0], 96 * (steps + 1));
    piece.block(core);
    piece.top(core);
    let first = at(ring[0], 0);
    piece.keep.push(Area {
        min: [first.min[0] - 96, view.floor(), first.min[2] - 96],
        max: [first.min[0], view.floor() + 256, first.min[2]],
    });
    Some(piece)
}

fn chasm(view: &View, rng: &mut Rng) -> Option<Piece> {
    let [w, l] = view.size();
    let (deep, wide) = (256, 512);
    if w < 1024 || l < wide + 832 {
        return None;
    }
    let v = 64 * rng.range(6, (l - wide) / 64 - 6);
    let across = 64 * rng.range(7, w / 64 - 5);
    let pit = view.area([0, w], [v, v + wide], [-deep, 0]);
    let mut piece = Piece::default();
    piece
        .parts
        .push(("pits", json!({"min": pit.min, "max": pit.max})));
    let up = if rng.chance(50) {
        [v, v + wide]
    } else {
        [v + wide, v]
    };
    piece.stairs(view, [32, 256], up, [-deep, 0], false);
    let bridge = view.area(
        [across - 112, across + 112],
        [v - 16, v + wide + 16],
        [-32, 0],
    );
    piece
        .parts
        .push(("blocks", json!({"min": bridge.min, "max": bridge.max})));
    let rail = |u: i32| view.area([u - 8, u + 8], [v, v + wide], [0, 72]);
    if rng.chance(50) {
        for u in [across - 104, across + 104] {
            piece.block(rail(u));
        }
    }
    piece
        .solid
        .push(view.area([0, w], [v, v + wide], [-16, 16]));
    for (a, b) in [(v - 160, v), (v + wide, v + wide + 160)] {
        piece
            .keep
            .push(view.area([across - 112, across + 112], [a, b], [0, 256]));
        piece.keep.push(view.area([32, 256], [a, b], [0, 256]));
    }
    Some(piece)
}

fn perch(view: &View, rng: &mut Rng) -> Option<Piece> {
    let [w, l] = view.size();
    let high = 32 * rng.range(11, 14);
    if w < 1024 || l < 1024 || view.tall() < high + 288 {
        return None;
    }
    let mut piece = Piece::default();
    let block = view.area([0, 320], [0, 320], [0, high]);
    piece.block(block);
    piece.top(block);
    let shaft = view.area([48, 240], [336, 528], [0, high + 160]);
    piece.parts.push((
        "movers",
        json!({"kind": "boxmover", "min": shaft.min, "max": shaft.max, "set": {"exarg": 1}}),
    ));
    let pad = view.area([64, 224], [352, 512], [0, 8]);
    piece.parts.push((
        "blocks",
        json!({"min": pad.min, "max": pad.max, "texture": "teleport_light"}),
    ));
    piece.solid.push(shaft);
    piece.keep.push(view.area([32, 256], [544, 704], [0, 256]));
    Some(piece)
}

fn mark(view: &View, _rng: &mut Rng) -> Option<Piece> {
    let [w, l] = view.size();
    let (u, v) = (w / 2 / GRID * GRID, l / 2 / GRID * GRID);
    if u < 640 || v < 640 {
        return None;
    }
    let mut piece = Piece::default();
    piece
        .solid
        .push(view.area([u - 208, u + 208], [v - 208, v + 208], [0, view.tall()]));
    piece.mark = Some(view.at(u, v, 0));
    Some(piece)
}

fn columns(level: &mut Floor, index: usize, rng: &mut Rng) -> bool {
    let Some(room) = level.rooms.get(index) else {
        return false;
    };
    let view = View::any(room.area, rng);
    let [w, l] = view.size();
    if w < 640 || l < 640 {
        return false;
    }
    let ruin = room.open_sky && rng.chance(70);
    let square = rng.chance(40);
    let radius = if w.min(l) > 2000 {
        128
    } else {
        *rng.pick(&[48, 64, 80]).unwrap_or(&64)
    };
    let aside = ((w / 4) / 32 * 32).max(192);
    let rows = (l / if radius == 128 { 832 } else { 512 }).max(1);
    let mut placed = 0;
    for i in 0..rows {
        let v = l * (2 * i + 1) / (2 * rows) / 32 * 32;
        for u in [aside, w - aside] {
            let mut piece = Piece::default();
            let high = if ruin {
                64 * rng.range(2, 7)
            } else {
                view.tall()
            };
            if square {
                let ends = |c: i32| [c - radius, c + radius];
                piece.block(view.area(ends(u), ends(v), [0, high]));
            } else {
                piece.pillar(view.at(u, v, 0), radius, high, 8);
            }
            placed += i32::from(add(level, index, piece, 96));
        }
    }
    placed >= 2
}

fn attempt(level: &mut Floor, index: usize, recipe: Recipe, rng: &mut Rng) -> bool {
    for _ in 0..10 {
        let Some(area) = level.rooms.get(index).map(|r| r.area) else {
            return false;
        };
        let view = View::any(area, rng);
        if let Some(piece) = recipe(&view, rng)
            && add(level, index, piece, 96)
        {
            return true;
        }
    }
    false
}

pub fn furnish(level: &mut Floor, index: usize, rng: &mut Rng) {
    let Some(role) = level.rooms.get(index).map(|r| r.role) else {
        return;
    };
    let round = level
        .rooms
        .get(index)
        .is_some_and(|r| r.corners.len() == 12);
    let mut large: Vec<(&'static str, Recipe)> = match role {
        Role::Fight | Role::Arena if round => vec![("shaft", drum), ("mark", mark)],
        Role::Fight => vec![
            ("gallery", gallery),
            ("walkway", walkway),
            ("pits", pits),
            ("platform", platform),
            ("split", split),
            ("ziggurat", ziggurat),
            ("nave", nave),
            ("stacks", stacks),
            ("spiral", spiral),
            ("chasm", chasm),
        ],
        Role::Arena => vec![
            ("walkway", walkway),
            ("ziggurat", ziggurat),
            ("mark", mark),
            ("stacks", stacks),
            ("pits", pits),
            ("nave", nave),
        ],
        Role::Boss => vec![
            ("walkway", walkway),
            ("mark", mark),
            ("ziggurat", ziggurat),
            ("nave", nave),
        ],
        Role::Key => vec![("gallery", gallery), ("split", split), ("corner", corner)],
        Role::Quiet => vec![("pool", pool), ("split", split), ("corner", corner)],
        _ => return,
    };
    rng.shuffle(&mut large);
    large.sort_by_key(|(name, _)| level.rooms.iter().filter(|r| r.kind == *name).count());
    if matches!(role, Role::Arena | Role::Boss) {
        for _ in 0..rng.range(1, 2) {
            attempt(level, index, perch, rng);
        }
    }
    let most = match role {
        Role::Arena | Role::Boss => 1 + rng.range(0, 1),
        Role::Fight => 1 + rng.range(0, 1),
        _ => 1,
    };
    let mut made = 0;
    let mut kind = "";
    for (name, recipe) in large {
        if made < most && attempt(level, index, recipe, rng) {
            made += 1;
            if kind.is_empty() {
                kind = name;
            }
        }
    }
    let pillared = rng.chance(match role {
        Role::Boss => 100,
        Role::Arena => 60,
        _ if made == 0 => 90,
        Role::Fight => 35,
        _ => 20,
    }) && columns(level, index, rng);
    if pillared && kind.is_empty() {
        kind = "pillars";
    }
    let islands = match role {
        Role::Fight | Role::Arena => rng.range(1, 3),
        Role::Boss => 4,
        _ => 0,
    };
    for _ in 0..islands {
        attempt(level, index, island, rng);
    }
    if let Some(room) = level.rooms.get_mut(index) {
        room.kind = kind;
    }
}
