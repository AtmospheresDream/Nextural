use super::{Hand, Space, select};
use crate::desk::{Desk, Shown, Tool};
use crate::keys;
use crate::look::{thin, view as colour};
use crate::paint::stage::{Corner, Grid, Line, Mesh, PEN, Pen, Port};
use crate::parts::browser;
use crate::parts::strip::Lay;
use crate::plan::faces::{self, Few};
use crate::plan::{Place, rows};
use crate::ui::{Touch, Ui};
use crate::view::Flat;
use crate::view::pick::{self, Struck};
use crate::window::{Button, Shape as Pointer};
use nxmap::{Lie, Sheet};
use serde_json::{Value, json};

type P = [f64; 3];
type Values = ([f64; 2], [f64; 2], f64);

const NEAR: f32 = 4e-5;
const MOST: f64 = 200.0;

struct Drag {
    from: P,
    normal: P,
    took: Option<Vec<(Place, String, Sheet)>>,
}

struct Shown3 {
    skin: String,
    corners: Vec<Corner>,
    normal: P,
}

#[derive(Default)]
pub struct Texture {
    from: Option<(Place, String)>,
    values: Values,
    seen: (u64, u64, u64),
    drag: Option<Drag>,
    lines: Vec<Line>,
    rings: Vec<Line>,
    walls: Vec<Shown3>,
    meshes: Option<[Mesh; 3]>,
    fresh: bool,
}

fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn less(a: P, b: P) -> P {
    [0, 1, 2].map(|i| a[i] - b[i])
}

fn moved(a: P, b: P, by: f64) -> P {
    [0, 1, 2].map(|i| a[i] + b[i] * by)
}

fn range(ring: &[P], way: P, at: f64) -> [f64; 2] {
    let all = ring.iter().map(|p| dot(*p, way) + at);
    all.fold([f64::INFINITY, f64::NEG_INFINITY], |[l, h], v| {
        [l.min(v), h.max(v)]
    })
}

pub fn sized(sheet: &Sheet, size: [f64; 2]) -> Lie {
    let lie = &sheet.lie;
    let [left, _] = range(&sheet.ring, lie.right, 0.0);
    let [_, foot] = range(&sheet.ring, lie.down, 0.0);
    let at = |i: usize, edge: f64| (edge + lie.at[i]) / lie.size[i] * size[i] - edge;
    Lie {
        at: [at(0, left), at(1, foot)],
        size,
        ..*lie
    }
}

pub fn rotated(sheet: &Sheet, by: f64) -> Lie {
    let lie = &sheet.lie;
    let (sin, cos) = by.to_radians().sin_cos();
    let mix = |a: f64, b: f64| [0, 1, 2].map(|i| lie.right[i] * a + lie.down[i] * b);
    let (right, down) = (mix(cos, -sin), mix(sin, cos));
    let count = sheet.ring.len().max(1) as f64;
    let sum = sheet.ring.iter().fold([0.0; 3], |s, p| moved(s, *p, 1.0));
    let middle = sum.map(|v| v / count);
    let uv = lie.uv(middle);
    Lie {
        right,
        down,
        at: [
            uv[0] * lie.size[0] - dot(middle, right),
            uv[1] * lie.size[1] - dot(middle, down),
        ],
        size: lie.size,
    }
}

pub fn aligned(sheet: &Sheet, lay: Lay) -> Lie {
    let mut lie = sheet.lie;
    let [left, right] = range(&sheet.ring, lie.right, lie.at[0]);
    let [top, foot] = range(&sheet.ring, lie.down, lie.at[1]);
    match lay {
        Lay::Left => lie.at[0] -= left,
        Lay::Right => lie.at[0] -= right,
        Lay::Top => lie.at[1] -= top,
        Lay::Bottom => lie.at[1] -= foot,
        Lay::Middle | Lay::Fit => {
            lie.at[0] += (lie.size[0] - left - right) / 2.0;
            lie.at[1] += (lie.size[1] - top - foot) / 2.0;
        }
    }
    lie
}

fn repeats(sheet: &Sheet) -> Vec<[P; 2]> {
    let mut out: Vec<[P; 2]> = vec![];
    let (ring, lie) = (&sheet.ring, &sheet.lie);
    for (axis, way) in [lie.right, lie.down].into_iter().enumerate() {
        let size = lie.size[axis];
        let [low, high] = range(ring, way, lie.at[axis]);
        if size < 1e-6 || (high - low) / size > MOST {
            continue;
        }
        let along = [lie.down, lie.right][axis];
        let (from, to) = ((low / size).ceil() as i64, (high / size).floor() as i64);
        for n in from..=to {
            let line = n as f64 * size;
            if line - low < 0.5 || high - line < 0.5 {
                continue;
            }
            let off = |p: P| dot(p, way) + lie.at[axis] - line;
            let mut cuts: Vec<P> = vec![];
            for (i, a) in ring.iter().enumerate() {
                let b = ring[(i + 1) % ring.len()];
                let (u, v) = (off(*a), off(b));
                if (u < 0.0) != (v < 0.0) {
                    cuts.push(moved(*a, less(b, *a), u / (u - v)));
                }
            }
            cuts.sort_by(|a, b| dot(*a, along).total_cmp(&dot(*b, along)));
            out.extend(cuts.as_chunks::<2>().0);
        }
    }
    let lift = |p: P| moved(p, sheet.normal, 0.25);
    out.into_iter().map(|line| line.map(lift)).collect()
}

fn sides_of(desk: &Desk, few: &Few) -> Vec<(Place, String)> {
    let sides = desk.doc.chosen_sides();
    if !sides.is_empty() {
        return sides.to_vec();
    }
    let all = desk.doc.chosen().iter();
    all.flat_map(|p| few.names(p).into_iter().map(|name| (*p, name)))
        .collect()
}

fn chosen(desk: &Desk) -> Vec<Place> {
    let sides = desk.doc.chosen_sides().iter().map(|s| s.0);
    let mut out: Vec<Place> = desk.doc.chosen().iter().copied().chain(sides).collect();
    out.sort();
    out.dedup();
    out
}

fn sheets(desk: &Desk, few: &Few) -> Vec<(Place, String, Sheet)> {
    let whole = |(place, side): (Place, String)| {
        let mut all = few.sheets(&place, &side).into_iter();
        let mut first = all.next()?;
        for more in all {
            first.ring.extend(more.ring);
        }
        Some((place, side, first))
    };
    sides_of(desk, few).into_iter().filter_map(whole).collect()
}

pub struct Facing {
    sides: Vec<(Place, String, Vec<Sheet>)>,
    pub direction: Option<P>,
}

impl Facing {
    pub fn new(desk: &Desk) -> Option<Self> {
        let few = Few::new(desk.doc.kept(), &chosen(desk));
        let sides: Vec<_> = sides_of(desk, &few)
            .into_iter()
            .filter_map(|(p, name)| {
                let sheets = few.sheets(&p, &name);
                (!sheets.is_empty()).then_some((p, name, sheets))
            })
            .collect();
        let direction = desk
            .doc
            .chosen_sides()
            .last()
            .and_then(|(p, name)| few.sheets(p, name).first().map(|s| s.normal));
        (!sides.is_empty()).then_some(Self { sides, direction })
    }

    fn matching(&self) -> impl Iterator<Item = &(Place, String, Vec<Sheet>)> {
        self.sides.iter().filter(|(_, _, sheets)| {
            self.direction
                .is_some_and(|n| sheets.iter().all(|s| dot(n, s.normal) >= 0.95))
        })
    }

    pub fn count(&self) -> usize {
        self.matching().count()
    }

    pub fn outlines(&self, mut line: impl FnMut(P, P)) {
        for (_, _, sheets) in self.matching() {
            for sheet in sheets {
                let ring = &sheet.ring;
                for (a, b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                    line(*a, *b);
                }
            }
        }
    }

    pub fn put(&self, plan: &mut Value, texture: &str) {
        for (place, side, sheets) in self.matching() {
            faces::put(plan, place, (side, faces::part(sheets[0].normal)), texture);
        }
    }
}

fn laid(
    few: &Few,
    all: &[(Place, String, Sheet)],
    lie: impl Fn(&Sheet) -> Lie,
) -> Vec<(Place, String, Value)> {
    let one = |(place, side, sheet): &(Place, String, Sheet)| {
        let laid = few.laid(sheet, &lie(sheet))?;
        Some((*place, side.clone(), laid))
    };
    all.iter().filter_map(one).collect()
}

fn put_all(plan: &mut Value, all: Vec<(Place, String, Value)>) {
    for (place, side, laid) in all {
        faces::lay(plan, &place, &side, laid);
    }
}

fn lays(desk: &mut Desk, words: &str, lie: impl Fn(&Sheet) -> Lie) -> usize {
    let few = Few::new(desk.doc.kept(), &chosen(desk));
    let all = laid(&few, &sheets(desk, &few), lie);
    let count = all.len();
    desk.doc.change_on(words, |plan| put_all(plan, all));
    count
}

fn on(desk: &Desk, place: &Place, side: Option<&str>, part: &str) -> String {
    let title = desk.title(place);
    match (side, part) {
        (Some(side), _) => format!("{title}, {side}"),
        (None, "wall") if place.list == "rooms" => format!("the walls of {title}"),
        (None, "floor" | "ceiling") if place.list == "rooms" => format!("the {part} of {title}"),
        _ => title,
    }
}

fn key_of(place: &Place, normal: P, moves: bool) -> &'static str {
    match place.list {
        "doors" if moves => "panel",
        "windows" if moves => "glass",
        "movers" | "props" => "texture",
        "lights" => "lamp",
        _ => faces::part(normal),
    }
}

fn put_whole(desk: &mut Desk, place: &Place, key: &'static str, texture: &str) {
    let few = Few::new(desk.doc.kept(), &[*place]);
    let names = few.names(place).into_iter().filter_map(|name| {
        let sheet = few.sheets(place, &name).into_iter().next()?;
        Some((name, faces::part(sheet.normal)))
    });
    let names: Vec<(String, &str)> = names.collect();
    desk.doc.change(&format!("Put {texture} on"), |plan| {
        faces::put_whole(plan, place, key, &names, texture);
    });
}

pub fn put_on_chosen(desk: &mut Desk) {
    let texture = desk.column.texture.clone();
    let words = format!("Put {texture} on");
    let sides = desk.doc.chosen_sides().to_vec();
    let few = Few::new(desk.doc.kept(), &chosen(desk));
    if !sides.is_empty() {
        desk.doc.change(&words, |plan| {
            for (place, side) in &sides {
                if let Some(sheet) = few.sheets(place, side).first() {
                    faces::put(plan, place, (side, faces::part(sheet.normal)), &texture);
                }
            }
        });
    } else if let [one] = desk.doc.chosen() {
        let (place, key) = (*one, key_of(one, [1.0, 0.0, 0.0], true));
        if ["actors", "triggers", "start", "exit", "surfaces"].contains(&place.list) {
            desk.say("This takes no texture");
            return;
        }
        put_whole(desk, &place, key, &texture);
    } else {
        desk.say("Choose one thing or some sides first");
        return;
    }
    desk.say(&words);
}

pub fn choose_with(desk: &mut Desk, texture: &str) {
    let shape = desk.live.shape.clone();
    let level = shape.geometry.faces.iter();
    let level = level.filter(|f| f.texture == texture).map(|f| f.place);
    let moving = shape.geometry.movers.iter();
    let moving = moving
        .filter(|m| m.zone.skin == texture)
        .filter_map(|m| m.zone.place);
    let mut all: Vec<Place> = level.chain(moving).filter_map(|p| desk.now(p)).collect();
    all.sort();
    all.dedup();
    desk.doc.choose(&all);
    desk.say(&match all.len() {
        0 => format!("Nothing in this map has {texture}"),
        n => format!("{n} things have {texture}"),
    });
}

pub(super) fn hit(desk: &Desk, from: P, ray: P) -> Option<Struck> {
    let bare = Shown {
        doors: false,
        enemies: false,
        items: false,
        triggers: false,
        lights: false,
        ..desk.shown
    };
    let mut hit = pick::space_if(&desk.live.shape, &bare, from, ray, |p| desk.can_pick(p))?;
    hit.place = desk.now(hit.place)?;
    Some(hit)
}

fn choose(desk: &mut Desk, place: Place, side: Option<&str>, more: bool) {
    if let Some(side) = side.filter(|_| desk.strip.one_wall) {
        let mut all = if more {
            desk.doc.chosen_sides().to_vec()
        } else {
            vec![]
        };
        let one = (place, side.to_owned());
        if all.contains(&one) {
            all.retain(|s| *s != one);
        } else {
            all.push(one);
        }
        desk.doc.choose_sides(&all);
    } else {
        select::choose(desk, place, more);
    }
}

impl Texture {
    fn takes(&mut self, ui: &Ui, desk: &mut Desk, hit: &Struck) {
        if !hit.texture.is_empty() {
            desk.column.texture.clone_from(&hit.texture);
        }
        self.from = hit.side.clone().map(|side| (hit.place, side));
        choose(desk, hit.place, hit.side.as_deref(), keys::ctrl(ui.mods));
        let texture = &desk.column.texture;
        let words = format!("Right click puts {texture} on. With Alt it runs on round the corner.");
        desk.say(&words);
    }

    fn puts(&mut self, desk: &mut Desk, hit: &Struck) {
        let texture = desk.column.texture.clone();
        if texture.is_empty() {
            desk.say("Take a texture first: click a wall, or one of the pictures on the right.");
            return;
        }
        let key = key_of(&hit.place, hit.normal, hit.moves);
        let row = rows::row(desk.doc.kept(), &hit.place);
        let frame = row.and_then(|r| r.get("frame"));
        let framed = frame.is_some_and(|f| rows::word(f, "texture") == hit.texture);
        let words = format!("Put {texture} on");
        let one = desk.strip.one_wall.then_some(hit.side.as_deref()).flatten();
        if framed && !hit.moves {
            desk.doc.change(&words, |plan| {
                if let Some(row) = rows::row_mut(plan, &hit.place) {
                    row["frame"]["texture"] = json!(texture);
                }
            });
        } else if let Some(side) = one {
            desk.doc.change(&words, |plan| {
                faces::put(plan, &hit.place, (side, key), &texture);
            });
        } else {
            put_whole(desk, &hit.place, key, &texture);
        }
        if let Some(side) = one {
            let one = (hit.place, side.to_owned());
            if !desk.doc.chosen_sides().contains(&one) {
                desk.doc.choose_sides(&[one]);
            }
        } else if !desk.doc.is_chosen(&hit.place) {
            select::choose(desk, hit.place, false);
        }
        let what = on(desk, &hit.place, one, key);
        desk.say(&format!("{texture} is on {what}"));
    }

    fn wraps(&mut self, desk: &mut Desk, hit: &Struck) {
        let from = desk.doc.chosen_sides().last().cloned();
        let from = from.or_else(|| self.from.clone());
        let Some((place, side)) = from else {
            desk.say("Click the wall that the picture comes from first.");
            return;
        };
        let Some(to) = hit.side.clone() else {
            desk.say("This side cannot take a picture of its own.");
            return;
        };
        if (place, &side) == (hit.place, &to) {
            return;
        }
        match nxmap::wrap(desk.doc.kept(), (place, &side), (hit.place, &to)) {
            Ok(entry) => {
                desk.doc.change("Run the texture on", |plan| {
                    faces::put_entry(plan, &hit.place, &to, entry);
                });
                self.from = Some((hit.place, to.clone()));
                if desk.strip.one_wall {
                    desk.doc.choose_sides(&[(hit.place, to)]);
                }
                desk.say("The picture runs on. Go on with Alt and right click.");
            }
            Err(why) => desk.say(&why),
        }
    }

    fn drags(&mut self, ui: &mut Ui, view: &Space, desk: &mut Desk) {
        let Some(drag) = &mut self.drag else {
            return;
        };
        let ray = view.ray(ui.mouse);
        let way = dot(ray, drag.normal);
        if way.abs() < 1e-6 {
            return;
        }
        let far = dot(less(drag.from, view.eye.at), drag.normal) / way;
        if far <= 0.0 {
            return;
        }
        let by = less(moved(view.eye.at, ray, far), drag.from);
        let few = Few::new(desk.doc.kept(), &chosen(desk));
        let took = drag.took.get_or_insert_with(|| sheets(desk, &few));
        let step = if desk.grid.snap && !keys::alt(ui.mods) {
            f64::from(desk.grid.size.min(64))
        } else {
            1.0
        };
        let of = |axis: P| (dot(by, axis) / step).round() * step;
        if let Some((_, _, sheet)) = took.first() {
            let (right, up) = (of(sheet.lie.right), -of(sheet.lie.down));
            desk.status.said = format!("Texture {right:+} right, {up:+} up");
        }
        let all = laid(&few, took, |sheet| Lie {
            at: [
                sheet.lie.at[0] - of(sheet.lie.right),
                sheet.lie.at[1] - of(sheet.lie.down),
            ],
            ..sheet.lie
        });
        let places = chosen(desk);
        desk.doc.sketch(&places, |plan| put_all(plan, all));
        ui.cursor = Pointer::Move;
    }

    fn edits(&mut self, desk: &mut Desk) {
        let now = (desk.strip.shift, desk.strip.size, desk.strip.turn);
        let old = self.values;
        if now != old || desk.strip.size_set != [false; 2] {
            self.values = now;
            if now.0 != old.0 {
                let few = Few::new(desk.doc.kept(), &chosen(desk));
                let all = sides_of(desk, &few);
                desk.doc.change_on("Shift the texture", |plan| {
                    for (place, side) in &all {
                        let entry = faces::entry(plan, place, side);
                        let mut entry = entry.cloned().unwrap_or_else(|| json!({}));
                        let had = rows::numbers::<2>(entry.get("shift")).unwrap_or_default();
                        let new = [0, 1].map(|i| {
                            if now.0[i] == old.0[i] {
                                had[i]
                            } else {
                                now.0[i]
                            }
                        });
                        entry["shift"] = json!(new.map(rows::number));
                        if let Some(fields) = entry.as_object_mut().filter(|_| new == [0.0; 2]) {
                            fields.remove("shift");
                        }
                        faces::put_entry(plan, place, side, entry);
                    }
                });
            }
            if now.1 != old.1 || desk.strip.size_set != [false; 2] {
                let set = std::mem::take(&mut desk.strip.size_set);
                lays(desk, "Size of the texture", |sheet| {
                    let size = [0, 1].map(|i| {
                        if !set[i] && now.1[i] == old.1[i] {
                            sheet.lie.size[i]
                        } else {
                            now.1[i].max(1.0)
                        }
                    });
                    sized(sheet, size)
                });
            }
            if now.2 != old.2 {
                lays(desk, "Turn the texture", |sheet| {
                    rotated(sheet, now.2 - old.2)
                });
            }
        }
        if let Some(lay) = desk.strip.lay.take() {
            let few = Few::new(desk.doc.kept(), &chosen(desk));
            let sides = sides_of(desk, &few);
            if sides.is_empty() {
                desk.say("Choose a wall first");
            } else if lay == Lay::Fit {
                desk.doc.change("Fit the texture", |plan| {
                    for (place, side) in &sides {
                        faces::lay(plan, place, side, json!({"fit": 1}));
                    }
                });
            } else {
                lays(desk, "Move the texture", |sheet| aligned(sheet, lay));
            }
        }
    }

    fn looks(&mut self, desk: &mut Desk) {
        let key = (
            desk.doc.version(),
            desk.doc.picks(),
            desk.live.shape.version,
        );
        if self.seen == key && self.fresh {
            return;
        }
        self.seen = key;
        self.fresh = true;
        (self.lines, self.rings, self.walls) = (vec![], vec![], vec![]);
        let plan = desk.doc.plan().clone();
        let few = Few::new(&plan, &chosen(desk));
        let sides = sides_of(desk, &few);
        if let Some((place, side)) = sides.first()
            && let Some(sheet) = few.sheets(place, side).first()
        {
            let entry = faces::entry(&plan, place, side);
            let of = |key: &str| entry.and_then(|e| e.get(key));
            let two = |v: f64| (v * 100.0).round() / 100.0;
            desk.strip.mixed_size = [false; 2];
            for (place, side) in &sides {
                if let Some(other) = few.sheets(place, side).first() {
                    for i in 0..2 {
                        desk.strip.mixed_size[i] |=
                            two(other.lie.size[i]) != two(sheet.lie.size[i]);
                    }
                }
            }
            self.values = (
                rows::numbers::<2>(of("shift")).unwrap_or_default(),
                sheet.lie.size.map(two),
                of("turn").and_then(Value::as_f64).unwrap_or(0.0),
            );
        } else {
            desk.strip.mixed_size = [false; 2];
            self.values = ([0.0; 2], [512.0; 2], 0.0);
        }
        (desk.strip.shift, desk.strip.size, desk.strip.turn) = self.values;
        let small = |p: P| p.map(|v| v as f32);
        let line = |from: P, to: P, tint| Line {
            from: small(from),
            to: small(to),
            tint,
        };
        let shape = desk.live.shape.clone();
        for (place, side) in desk.doc.chosen_sides() {
            let some = few.sheets(place, side);
            for sheet in &some {
                let dashes = repeats(sheet).into_iter();
                self.lines
                    .extend(dashes.map(|[a, b]| line(a, b, thin(colour::CHOSEN, 200))));
                let ring = &sheet.ring;
                let edges = ring.iter().zip(ring.iter().cycle().skip(1));
                self.rings
                    .extend(edges.map(|(a, b)| line(*a, *b, colour::CHOSEN)));
            }
            let Some(sheet) = some.first() else {
                continue;
            };
            let own = shape.geometry.faces.iter().filter(|f| {
                desk.now(f.place) == Some(*place)
                    && dot(f.normal.map(f64::from), sheet.normal) > 0.999
            });
            let mut wall = Shown3 {
                skin: sheet.texture.clone(),
                corners: vec![],
                normal: sheet.normal,
            };
            for i in own.flat_map(|f| f.first..f.first + f.count) {
                let corners = shape.geometry.mesh.corners(i as usize);
                let middle = [0, 1, 2].map(|k| corners.iter().map(|c| c.at[k]).sum::<f32>() / 3.0);
                let flank = shape.geometry.flank(i, middle);
                if flank.is_some_and(|f| f.name == *side) {
                    wall.corners.extend(corners.map(|c| Corner {
                        at: c.at,
                        from: sheet.lie.uv(c.at.map(f64::from)).map(|v| v as f32),
                        tint: [150, 150, 150, 255],
                    }));
                }
            }
            self.walls.push(wall);
        }
        if let Some([lines, rings, faces]) = &mut self.meshes {
            lines.set_lines(&self.lines);
            rings.set_lines(&self.rings);
            let all: Vec<Corner> = self.walls.iter().flat_map(|w| w.corners.clone()).collect();
            faces.set_faces(&all);
        }
    }

    fn ready(&mut self, ui: &Ui, desk: &mut Desk) -> bool {
        if self.meshes.is_none() {
            let lines = || Mesh::lines(&ui.gl).ok();
            self.meshes = lines()
                .zip(lines())
                .zip(Mesh::faces(&ui.gl).ok())
                .map(|((a, b), c)| [a, b, c]);
            self.fresh = false;
            self.looks(desk);
        }
        !self.rings.is_empty()
    }

    fn marks(&self, ui: &Ui, port: &Port, grid: &Grid, wide: f32) {
        if let Some([lines, rings, _]) = &self.meshes {
            let snap = wide == 2.0;
            let dash = Pen {
                dash: 4.0,
                snap,
                ..PEN
            };
            ui.stage.lines(port, grid, lines, &dash);
            ui.stage
                .lines(port, grid, rings, &Pen { wide, snap, ..PEN });
        }
    }

    pub(super) fn flat_hit(ui: &Ui, view: &Flat, desk: &Desk) -> Option<(Place, Option<String>)> {
        let at = view.to_map(ui.mouse);
        let reach = select::REACH / view.place.zoom;
        let shape = &desk.live.shape;
        let hits = pick::flat(shape, &desk.shown, view.kind, at, reach);
        let sided =
            |p: &Place| desk.can_pick(*p) && shape.geometry.flanks.iter().any(|f| f.place == *p);
        let place = hits.iter().map(|h| h.place).find(sided)?;
        let (a, b, _) = view.kind.axes();
        let deep = 3 - a - b;
        let spot = [at[a], at[b]];
        let far = |f: &nxmap::Flank| {
            let edges = f.ring.iter().zip(f.ring.iter().cycle().skip(1));
            let of = |(p, q): (&P, &P)| {
                let (u, v) = ([p[a], p[b]], [q[a], q[b]]);
                let way = [v[0] - u[0], v[1] - u[1]];
                let long = way[0] * way[0] + way[1] * way[1];
                let part = (spot[0] - u[0]) * way[0] + (spot[1] - u[1]) * way[1];
                let part = if long > 0.0 {
                    (part / long).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                (spot[0] - u[0] - way[0] * part).hypot(spot[1] - u[1] - way[1] * part)
            };
            edges.map(of).fold(f64::INFINITY, f64::min)
        };
        let own = shape.geometry.flanks.iter();
        let own = own.filter(|f| f.place == place && f.normal[deep].abs() < 0.5);
        let side = own.min_by(|f, g| far(f).total_cmp(&far(g)));
        let side = side.map(|f| f.name.clone());
        Some((desk.now(place)?, side))
    }
}

impl Hand for Texture {
    fn tick(&mut self, ui: &mut Ui, desk: &mut Desk) {
        if !browser::waits(desk) && ui.key(keys::ESC).is_some() {
            if desk.doc.is_sketch() {
                desk.doc.drop_sketch();
                self.drag = None;
            } else if chosen(desk).is_empty() {
                desk.tool = Tool::Select;
            } else {
                desk.doc.choose(&[]);
            }
        }
        if self.fresh && !desk.doc.is_sketch() {
            self.edits(desk);
        }
        self.looks(desk);
    }

    fn space(&mut self, ui: &mut Ui, view: &Space, touch: &Touch, desk: &mut Desk) {
        if touch.press == Some(Button::Left) {
            let ray = view.ray(ui.mouse);
            let Some(hit) = hit(desk, view.eye.at, ray) else {
                desk.doc.choose(&[]);
                return;
            };
            let more = keys::ctrl(ui.mods);
            let mine = |s: &(Place, String)| s.0 == hit.place && Some(&s.1) == hit.side.as_ref();
            if !more && desk.doc.chosen_sides().iter().any(mine) {
                self.drag = Some(Drag {
                    from: hit.at,
                    normal: hit.normal,
                    took: None,
                });
            }
            if self.drag.is_none() {
                self.takes(ui, desk, &hit);
            }
            ui.again();
        }
        let pulls = touch.held == Some(Button::Left) && self.drag.is_some();
        let far = (ui.mouse[0] - touch.from[0]).hypot(ui.mouse[1] - touch.from[1]);
        if pulls && (far > 3.0 || desk.doc.is_sketch()) {
            self.drags(ui, view, desk);
        }
        if touch.drop == Some(Button::Left) && self.drag.take().is_some() {
            if desk.doc.is_sketch() {
                desk.doc.keep("Move the texture");
            } else if let Some(hit) = hit(desk, view.eye.at, view.ray(ui.mouse)) {
                desk.doc.choose_sides(&[]);
                self.takes(ui, desk, &hit);
            }
            ui.again();
        }
        if view.right
            && let Some(hit) = hit(desk, view.eye.at, view.ray(ui.mouse))
        {
            if keys::alt(ui.mods) {
                self.wraps(desk, &hit);
            } else {
                self.puts(desk, &hit);
            }
            ui.again();
        }
    }

    fn space_over(&mut self, ui: &mut Ui, view: &Space, desk: &mut Desk) {
        if !self.ready(ui, desk) {
            return;
        }
        let Some(port) = view.port else {
            return;
        };
        let mut grid = view.eye.grid(view.area);
        for i in 0..4 {
            grid[i * 4 + 2] -= NEAR * grid[i * 4 + 3];
        }
        ui.stage.depth(true);
        self.marks(ui, &port, &grid, 3.0);
        ui.stage.depth(false);
    }

    fn flat(&mut self, ui: &mut Ui, view: &Flat, touch: &Touch, desk: &mut Desk) {
        if touch.press != Some(Button::Left) {
            return;
        }
        match Self::flat_hit(ui, view, desk) {
            Some((place, side)) => {
                let side = side.as_deref();
                choose(desk, place, side, keys::ctrl(ui.mods));
                let few = Few::new(desk.doc.kept(), &[place]);
                let sheet = side.and_then(|s| few.sheets(&place, s).into_iter().next());
                if let Some(sheet) = sheet {
                    desk.column.texture = sheet.texture;
                    self.from = Some((place, sheet.name));
                }
            }
            None => desk.doc.choose(&[]),
        }
        ui.again();
    }

    fn flat_over(&mut self, ui: &mut Ui, view: &Flat, desk: &mut Desk) {
        if !self.ready(ui, desk) {
            return;
        }
        let Some(port) = view.port else {
            return;
        };
        let (a, b, _) = view.kind.axes();
        let deep = 3 - a - b;
        let grid = view.place.grid(view.kind, view.area);
        let mut first = 0;
        for wall in &self.walls {
            let range = first..first + wall.corners.len();
            first = range.end;
            if wall.normal[deep].abs() > 0.5
                && desk.shown.textures
                && let Some(image) = desk.skins.get(&wall.skin)
                && let Some([_, _, faces]) = &self.meshes
            {
                ui.stage.faces(&grid, faces, range, Some(image), [255; 4]);
            }
        }
        self.marks(ui, &port, &grid, 2.0);
    }

    fn drop(&mut self, desk: &mut Desk) {
        if self.drag.take().is_some() {
            desk.doc.drop_sketch();
        }
        self.fresh = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_matching_editable_faces_get_the_new_texture() {
        let mut plan = json!({
            "rooms":[
                {"name":"hall","min":[0,0,0],"max":[512,512,512]},
                {"name":"annex","min":[640,0,0],"max":[1152,512,512]}
            ],
            "blocks":[{"min":[32,0,32],"max":[96,96,96]}]
        });
        let all = rows::places(&plan);
        let few = Few::new(&plan, &all);
        let mut sides = vec![];
        for p in &all {
            for name in few.names(p) {
                let sheets = few.sheets(p, &name);
                assert!(!sheets.is_empty());
                sides.push((*p, name, sheets));
            }
        }
        let mut paint = Facing {
            sides,
            direction: Some([0.96, 0.28, 0.0]),
        };
        assert_eq!(paint.count(), 3);
        paint.direction = Some([0.94, 0.341174, 0.0]);
        assert_eq!(paint.count(), 0);
        paint.direction = Some([1.0, 0.0, 0.0]);
        paint.put(&mut plan, "tile124");
        for (p, name, sheets) in paint.sides {
            let entry = faces::entry(&plan, &p, &name);
            if sheets[0].normal[0] > 0.95 {
                assert_eq!(
                    entry.and_then(|e| e.get("texture")),
                    Some(&json!("tile124"))
                );
            } else {
                assert!(entry.is_none());
            }
        }
    }
}
