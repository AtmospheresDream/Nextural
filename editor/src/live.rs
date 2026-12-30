use crate::doc::{Doc, Drift};
use crate::plan::{Class, Place, class, kinds, mend, rows};
use crate::tools::stands;
use crate::view::models::Models;
use crate::view::scene::{self, Draw, turned};
use crate::window::Waker;
use nxmap::{Geometry, Problem, Stuff, Weight, letters};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const REST: Duration = Duration::from_millis(400);

#[derive(Clone, Debug)]
pub struct Stand {
    pub kind: String,
    at: [f32; 3],
    turn: [f32; 4],
    foot: [f64; 3],
    pub front: [f64; 3],
    pub hung: bool,
}

#[derive(Clone, Debug)]
pub struct Body {
    pub place: Place,
    pub class: Class,
    pub min: [f64; 3],
    pub max: [f64; 3],
    pub lines: Vec<[[f32; 3]; 2]>,
    pub fill: Vec<[[f32; 3]; 3]>,
    pub stand: Option<Stand>,
}

impl Body {
    pub fn foot(&self) -> [f64; 3] {
        let [x, _, z] = self.middle();
        let foot = self.stand.as_ref().map(|s| s.foot);
        foot.unwrap_or([x, self.min[1], z])
    }

    pub fn middle(&self) -> [f64; 3] {
        [0, 1, 2].map(|i| f64::midpoint(self.min[i], self.max[i]))
    }
}

#[derive(Default)]
pub struct Shape {
    pub version: u64,
    pub partial: bool,
    pub plan: Arc<Value>,
    pub drift: Drift,
    pub geometry: Geometry,
    pub draw: Draw,
    pub bodies: Vec<Body>,
    pub titles: HashMap<Place, String>,
}

impl Shape {
    pub fn stamp(&self) -> u64 {
        if self.partial {
            !self.version
        } else {
            self.version
        }
    }

    pub fn body(&self, place: &Place) -> Option<&Body> {
        self.bodies
            .binary_search_by_key(place, |b| b.place)
            .ok()
            .map(|i| &self.bodies[i])
    }
}

fn half_size(kind: &str) -> ([f64; 2], bool) {
    let mounted = kind.starts_with("switch_") || kind == "exitbutton" || kind == "numpad";
    let size = match kind {
        "start" => [32.0, 160.0],
        "beast_minibloop" => [48.0, 176.0],
        "beast_bloop" | "beast_frogboss" => [128.0, 320.0],
        _ if mounted => [32.0, 64.0],
        _ if kind.starts_with("beast_") => [32.0, 160.0],
        _ if kind.starts_with("vending") => [48.0, 176.0],
        _ => [24.0, 48.0],
    };
    (size, mounted)
}

const BOX: [[usize; 4]; 6] = [
    [0, 4, 6, 2],
    [1, 3, 7, 5],
    [0, 1, 5, 4],
    [2, 6, 7, 3],
    [0, 2, 3, 1],
    [4, 5, 7, 6],
];

fn box_of<T: Copy>(min: [T; 3], max: [T; 3]) -> [[T; 3]; 8] {
    [0, 1, 2, 3, 4, 5, 6, 7].map(|i: usize| {
        let of = |axis: usize| {
            if i >> axis & 1 == 0 {
                min[axis]
            } else {
                max[axis]
            }
        };
        [0, 1, 2].map(of)
    })
}

fn box_rings(corners: [[f64; 3]; 8]) -> Vec<Vec<[f64; 3]>> {
    BOX.iter()
        .map(|side| side.iter().map(|i| corners[*i]).collect())
        .collect()
}

fn diamond(at: [f32; 3], half: f32) -> Vec<[[f32; 3]; 2]> {
    let tip = |axis: usize, by: f32| {
        let mut p = at;
        p[axis] += by;
        p
    };
    let pairs = [(0, 1), (1, 2), (2, 0)];
    let ways = [(half, half), (half, -half), (-half, half), (-half, -half)];
    let lines = pairs
        .iter()
        .flat_map(|(a, b)| ways.iter().map(|(x, y)| [tip(*a, *x), tip(*b, *y)]));
    lines.collect()
}

type Seen = HashSet<(Place, [[i32; 3]; 2])>;

impl Body {
    fn new(place: Place, class: Class, min: [f64; 3], max: [f64; 3]) -> Body {
        Body {
            place,
            class,
            min,
            max,
            lines: vec![],
            fill: vec![],
            stand: None,
        }
    }

    fn stands(&mut self, corners: [[f64; 3]; 8]) {
        let ends = |f: fn(f64, f64) -> f64| {
            let two = |a: [f64; 3], b: &[f64; 3]| [0, 1, 2].map(|i| f(a[i], b[i]));
            corners.iter().fold(corners[0], two)
        };
        let (min, max) = (ends(f64::min), ends(f64::max));
        (self.min, self.max) = (min, max);
        self.lines.clear();
        self.fill.clear();
        let filled = self.class == Class::Enemy;
        self.put(&box_rings(corners), filled, &mut Seen::new());
        if let Some(stand) = &self.stand {
            let from = self.middle();
            let long = (max[0] - min[0]).max(max[2] - min[2]) / 2.0 + 36.0;
            let to = [0, 1, 2].map(|i| from[i] + stand.front[i] * long);
            self.lines.push([from, to].map(|p| p.map(|v| v as f32)));
        }
    }

    fn fit(&mut self, models: &Models) {
        let model = self.stand.as_ref().and_then(|s| models.get(&s.kind));
        if let Some((low, high)) = model.map(|m| (m.low, m.high)) {
            self.wears(low, high);
        }
    }

    fn wears(&mut self, low: [f32; 3], high: [f32; 3]) {
        let Some(stand) = &self.stand else {
            return;
        };
        let corners = box_of(low, high).map(|p| {
            let p = turned(stand.turn, p);
            [0, 1, 2].map(|i| f64::from(p[i] + stand.at[i]))
        });
        self.stands(corners);
    }

    fn put(&mut self, rings: &[Vec<[f64; 3]>], filled: bool, seen: &mut Seen) {
        let small = |p: &[f64; 3]| p.map(|v| v as f32);
        for ring in rings {
            for (i, from) in ring.iter().enumerate() {
                let line = [small(from), small(&ring[(i + 1) % ring.len()])];
                let mut key = line.map(|p| p.map(|v| (v * 16.0).round() as i32));
                key.sort_unstable();
                if key[0] != key[1] && seen.insert((self.place, key)) {
                    self.lines.push(line);
                }
            }
            if filled {
                for i in 2..ring.len() {
                    self.fill
                        .push([&ring[0], &ring[i - 1], &ring[i]].map(small));
                }
            }
        }
    }
}

pub fn bodies(plan: &Value, geometry: &Geometry) -> Vec<Body> {
    let mut all: BTreeMap<Place, Body> = BTreeMap::new();
    let whole = |place: Place| Place {
        part: None,
        ..place
    };
    let kind_of = |place: &Place| {
        let row = rows::row(plan, place).filter(|r| !kinds::is_helper(r))?;
        Some(class(place, row))
    };
    let mut seen = Seen::new();
    for solid in &geometry.solids {
        let place = whole(solid.place);
        let Some(class) = kind_of(&place) else {
            continue;
        };
        let new = || Body::new(place, class, solid.min, solid.max);
        let body = all.entry(place).or_insert_with(new);
        for i in 0..3 {
            body.min[i] = body.min[i].min(solid.min[i]);
            body.max[i] = body.max[i].max(solid.max[i]);
        }
        let filled = class == Class::Room && solid.stuff == Stuff::Air;
        body.put(&solid.faces, filled, &mut seen);
    }
    for zone in &geometry.things {
        let Some((place, row)) = zone.place.and_then(|p| Some((p, rows::row(plan, &p)?))) else {
            continue;
        };
        if kinds::is_helper(row) {
            continue;
        }
        if zone.kind == "exitmap" && zone.spec != "zone" {
            continue;
        }
        let class = class(&place, row);
        let at = zone.at.map(f64::from);
        if zone.kind.starts_with("jumpnode") {
            let mut body = Body::new(place, class, at.map(|v| v - 64.0), at.map(|v| v + 64.0));
            body.lines = diamond(zone.at, 64.0);
            all.insert(place, body);
            continue;
        }
        if place.list == "lights" {
            let (min, max) = (at.map(|v| v - 16.0), at.map(|v| v + 16.0));
            let mut body = Body::new(place, class, min, max);
            body.lines = diamond(at.map(|v| v as f32), 16.0);
            all.insert(place, body);
            continue;
        }
        if zone.spec == "zone" {
            let (min, max) = (zone.min.map(f64::from), zone.max.map(f64::from));
            let mut body = Body::new(place, class, min, max);
            body.put(&box_rings(box_of(min, max)), false, &mut seen);
            all.insert(place, body);
            continue;
        }
        let ([half, high], mounted) = half_size(&zone.kind);
        let low = if mounted {
            at[1] - high / 2.0
        } else {
            rows::numbers::<3>(row.get("at")).map_or(at[1], |a| a[1])
        };
        let min = [at[0] - half, low, at[2] - half];
        let max = [at[0] + half, low + high, at[2] + half];
        let mut body = Body::new(place, class, min, max);
        let angle = row.get("angle").and_then(Value::as_f64).unwrap_or(0.0);
        let (sin, cos) = angle.to_radians().sin_cos();
        body.stand = Some(Stand {
            kind: zone.kind.clone(),
            at: zone.at,
            turn: zone.turn,
            foot: [at[0], low, at[2]],
            front: [-sin, 0.0, -cos],
            hung: mounted,
        });
        body.stands(box_of(min, max));
        all.insert(place, body);
    }
    for (i, _) in plan["doors"].as_array().into_iter().flatten().enumerate() {
        let place = Place::row("doors", i);
        if !all.contains_key(&place)
            && let Some((min, max)) = crate::parts::checks::door_limits(plan, place)
        {
            let mut body = Body::new(place, Class::Door, min, max);
            body.stands(box_of(min, max));
            all.insert(place, body);
        }
    }
    all.into_values().collect()
}

pub fn outline(plan: &Value, places: &[Place]) -> Vec<Body> {
    let mut small = json!({});
    let mut back: HashMap<Place, Place> = HashMap::new();
    let mut wanted: Vec<Place> = places.to_vec();
    let rooms = plan.get("rooms").and_then(Value::as_array);
    for place in places {
        let Some(row) = rows::row(plan, place) else {
            continue;
        };
        for key in ["from", "to", "room"] {
            let name = rows::word(row, key);
            let at = rooms.and_then(|r| r.iter().position(|r| rows::word(r, "name") == name));
            if let Some(at) = at.filter(|_| !name.is_empty()) {
                wanted.push(Place::row("rooms", at));
            }
        }
    }
    let mut done = HashSet::new();
    for place in wanted.into_iter().filter(|p| done.insert(*p)) {
        let Some(row) = rows::row(plan, &place) else {
            continue;
        };
        match place.index {
            Some(_) => {
                if let Some(new) = rows::add(&mut small, place.list, row.clone()) {
                    back.insert(new, place);
                }
            }
            None => {
                small[place.list] = row.clone();
                back.insert(place, place);
            }
        }
    }
    let made = catch_unwind(AssertUnwindSafe(|| {
        bodies(&small, &nxmap::geometry(&small))
    }));
    let mut out = made.unwrap_or_default();
    out.retain_mut(|body| match back.get(&body.place) {
        Some(place) if places.contains(place) => {
            body.place = *place;
            true
        }
        _ => false,
    });
    out
}

#[derive(Clone)]
struct Order {
    opening: bool,
    eye: Option<[f64; 3]>,
    slot: u8,
    version: u64,
    plan: Arc<Value>,
    hidden: Vec<Place>,
    drift: Drift,
}

fn is_odd(value: &Value) -> bool {
    match value {
        Value::String(text) => !text.is_ascii(),
        Value::Array(all) => all.iter().any(is_odd),
        Value::Object(all) => all.values().any(is_odd),
        _ => false,
    }
}

fn spell(value: &mut Value) {
    match value {
        Value::String(text) => *text = letters::plain(text),
        Value::Array(all) => all.iter_mut().for_each(spell),
        Value::Object(all) => all.values_mut().for_each(spell),
        _ => {}
    }
}

pub fn nearby(plan: &Value, eye: Option<[f64; 3]>) -> Option<Value> {
    use crate::plan::size;
    let rooms = plan.get("rooms")?.as_array()?;
    if rooms.len() < 64 && rows::places(plan).len() < 1500 {
        return None;
    }
    let eye = eye
        .or_else(|| size::point(&plan["start"], "at"))
        .or_else(|| {
            rooms
                .iter()
                .find_map(|r| size::limits("rooms", r).map(size::middle))
        })?;
    let distance = |(min, max): size::Limits| {
        (0..3)
            .map(|i| (min[i] - eye[i]).max(eye[i] - max[i]).max(0.))
            .fold(0.0, f64::max)
    };
    let mut ranked: Vec<_> = rooms
        .iter()
        .enumerate()
        .filter_map(|(i, r)| Some((distance(size::limits("rooms", r)?), i)))
        .collect();
    ranked.sort_by(|a, b| a.0.total_cmp(&b.0));
    let radius = ranked.first()?.0 + 1200.;
    let mut names = HashSet::new();
    let mut keep = HashSet::new();
    for &(d, i) in ranked.iter().take(16) {
        if d > radius {
            break;
        }
        keep.insert(i);
        names.insert(rows::word(&rooms[i], "name"));
    }
    let mut near = plan.clone();
    for kind in rows::LISTS {
        let Some(all) = near.get_mut(kind).and_then(Value::as_array_mut) else {
            continue;
        };
        for (i, row) in all.iter_mut().enumerate() {
            let wanted = match kind {
                "rooms" => keep.contains(&i),
                "trims" => names.contains(rows::word(row, "room")),
                "corridors" | "doors" | "windows" => ["from", "to"]
                    .iter()
                    .all(|key| names.contains(rows::word(row, key))),
                _ => size::limits(kind, row)
                    .or_else(|| size::point(row, "at").map(|p| (p, p)))
                    .is_some_and(|bounds| distance(bounds) <= radius + 256.),
            };
            if !wanted {
                *row = Value::Null;
            }
        }
        while all.last().is_some_and(Value::is_null) {
            all.pop();
        }
    }
    Some(near)
}

fn shape(order: Order, cuts: &mut nxmap::Cuts) -> (Shape, Option<nxmap::Prepared>) {
    let mut seen = if order.hidden.is_empty() {
        order.plan.clone()
    } else {
        let mut seen = Value::clone(&order.plan);
        for place in &order.hidden {
            if let Some(row) = rows::row_mut(&mut seen, place) {
                *row = Value::Null;
            }
        }
        Arc::new(seen)
    };
    if is_odd(&seen) {
        spell(Arc::make_mut(&mut seen));
    }
    let (geometry, prepared) = catch_unwind(AssertUnwindSafe(|| nxmap::prepare(&seen, Some(cuts))))
        .map(|(geometry, prepared)| {
            (
                geometry,
                Arc::ptr_eq(&seen, &order.plan).then_some(prepared),
            )
        })
        .unwrap_or_default();
    (
        Shape {
            partial: false,
            version: order.version,
            bodies: bodies(&seen, &geometry),
            titles: kinds::titles(&order.plan, &rows::places(&order.plan)),
            drift: order.drift,
            draw: scene::draw(&geometry),
            geometry,
            plan: order.plan,
        },
        prepared,
    )
}

struct Look {
    prepared: Option<(Arc<Shape>, nxmap::Prepared)>,
    version: u64,
    plan: Arc<Value>,
    sent: BTreeSet<i64>,
    own: Vec<String>,
}

#[derive(Default)]
struct Answers {
    shape: Option<Shape>,
    prepared: Option<nxmap::Prepared>,
    faults: Option<(u64, Vec<Problem>)>,
}

pub fn faults(plan: &Value, sent: &BTreeSet<i64>, known: &[String]) -> Vec<Problem> {
    let geometry = nxmap::geometry(plan);
    check(plan, sent, known, &geometry, None)
}

fn check(
    plan: &Value,
    sent: &BTreeSet<i64>,
    known: &[String],
    geometry: &Geometry,
    prepared: Option<nxmap::Prepared>,
) -> Vec<Problem> {
    let mut found = nxmap::inspect_with(plan, known, sent, geometry, prepared);
    crate::parts::checks::missing_doors(plan, &mut found);
    found.extend(mend::plain_keys(plan, geometry));
    found.extend(stands::hanging(plan, geometry));
    let more = mend::alone(plan, sent, &found);
    found.extend(more);
    found
}

fn newest<T>(inbox: &Receiver<T>) -> Option<T> {
    let mut job = inbox.recv().ok()?;
    while let Ok(next) = inbox.try_recv() {
        job = next;
    }
    Some(job)
}

struct Workers {
    orders: Sender<Order>,
    looks: Sender<Look>,
    answers: Arc<Mutex<Answers>>,
}

fn thread(name: &str, run: impl FnOnce() + Send + 'static) {
    let _ = std::thread::Builder::new().name(name.into()).spawn(run);
}

#[derive(Default)]
struct Stored {
    path: PathBuf,
    data: Vec<u8>,
}

impl Stored {
    fn open(&mut self, slot: u8, cuts: &mut nxmap::Cuts) {
        use std::io::Read;
        let path = crate::settings::data()
            .join("made")
            .join(format!("faces-{slot:02x}.qtri"));
        if self.path == path {
            return;
        }
        self.path = path;
        self.data.clear();
        if std::fs::symlink_metadata(&self.path)
            .is_ok_and(|m| m.is_file() && m.len() <= nxmap::Cuts::LIMIT as u64)
            && let Ok(file) = std::fs::File::open(&self.path)
            && file
                .take(nxmap::Cuts::LIMIT as u64 + 1)
                .read_to_end(&mut self.data)
                .is_ok()
        {
            cuts.restore(&self.data);
        }
    }

    fn save(&mut self, cuts: &nxmap::Cuts) {
        use std::io::Write;
        let data = cuts.bytes();
        if data.len() <= 40 || data == self.data {
            return;
        }
        let Some(dir) = self.path.parent() else {
            return;
        };
        if std::fs::create_dir_all(dir).is_err() {
            return;
        }
        let path = self
            .path
            .with_extension(format!("{}.tmp", std::process::id()));
        let Ok(mut file) = std::fs::File::create_new(&path) else {
            return;
        };
        let wrote = file.write_all(&data).is_ok();
        drop(file);
        if wrote && std::fs::rename(&path, &self.path).is_ok() {
            self.data = data;
        } else {
            let _ = std::fs::remove_file(path);
        }
    }
}
impl Workers {
    fn new(game: Option<PathBuf>) -> Workers {
        let answers = Arc::new(Mutex::new(Answers::default()));
        let (orders, inbox) = channel::<Order>();
        let to = answers.clone();
        thread("build", move || {
            let mut cuts = nxmap::Cuts::default();
            let mut stored = Stored::default();
            while let Some(order) = newest(&inbox) {
                if order.opening
                    && let Some(near) = nearby(&order.plan, order.eye)
                {
                    let mut part = order.clone();
                    part.plan = Arc::new(near);
                    let (mut first, _) = shape(part, &mut nxmap::Cuts::default());
                    first.partial = true;
                    first.plan = order.plan.clone();
                    if let Ok(mut to) = to.lock() {
                        to.shape = Some(first);
                        to.prepared = None;
                    }
                    Waker.wake();
                }
                stored.open(order.slot, &mut cuts);
                let (made, prepared) = shape(order, &mut cuts);
                if let Ok(mut to) = to.lock() {
                    to.shape = Some(made);
                    to.prepared = prepared;
                }
                Waker.wake();
                stored.save(&cuts);
            }
        });
        let (looks, inbox) = channel::<Look>();
        let to = answers.clone();
        thread("check", move || {
            let stock = game.and_then(|g| nxmap::stock_textures(&g).ok());
            let stock = stock.unwrap_or_default();
            while let Some(look) = newest(&inbox) {
                let mut known = stock.clone();
                if !known.is_empty() {
                    known.extend(look.own.iter().cloned());
                }
                let inspect = || match look.prepared {
                    Some((shape, prepared)) => check(
                        &look.plan,
                        &look.sent,
                        &known,
                        &shape.geometry,
                        Some(prepared),
                    ),
                    None => faults(&look.plan, &look.sent, &known),
                };
                let found = catch_unwind(AssertUnwindSafe(inspect)).unwrap_or_default();
                if let Ok(mut to) = to.lock() {
                    to.faults = Some((look.version, found));
                }
                Waker.wake();
            }
        });
        Workers {
            orders,
            looks,
            answers,
        }
    }
}

#[derive(Default)]
struct PendingNames {
    plan: std::sync::Weak<Value>,
    names: HashMap<Place, String>,
}

#[derive(Default)]
pub struct Live {
    pending_names: std::cell::RefCell<PendingNames>,
    prepared: Option<nxmap::Prepared>,
    pub opening_eye: Option<[f64; 3]>,
    workers: Option<Workers>,
    asked: u64,
    looked: u64,
    extra_textures: Vec<String>,
    sent: BTreeSet<i64>,
    since: Option<Instant>,
    sketched: u64,
    pub sketch: Vec<Body>,
    pub shape: Arc<Shape>,
    pub faults: Vec<Problem>,
    checked: u64,
    fitted: (u64, u64),
}

impl Live {
    pub fn title(&self, doc: &Doc, place: &Place) -> String {
        let whole = Place {
            part: None,
            ..*place
        };
        let plan = doc.plan();
        let name = if self.is_fresh(doc) {
            self.shape.titles.get(&whole).cloned()
        } else {
            let mut pending = self.pending_names.borrow_mut();
            if pending.plan.as_ptr() != Arc::as_ptr(plan) {
                pending.names = kinds::titles(plan, &rows::places(plan));
                pending.plan = Arc::downgrade(plan);
            }
            pending.names.get(&whole).cloned()
        };
        name.unwrap_or_else(|| kinds::other_title(plan, &whole))
    }

    pub fn take(&mut self, doc: &Doc) {
        if doc.map().is_none() {
            if self.asked != 0 {
                let workers = self.workers.take();
                *self = Live {
                    workers,
                    ..Live::default()
                };
            }
            return;
        }
        let Some(Ok(mut new)) = self.workers.as_ref().map(|w| w.answers.lock()) else {
            return;
        };
        let since = doc.since();
        if let Some(shape) = new.shape.take().filter(|s| s.version >= since) {
            if !shape.partial && shape.version == doc.version() {
                self.pending_names.take();
            }
            self.prepared = new.prepared.take();
            self.shape = Arc::new(shape);
        }
        if let Some((version, faults)) = new.faults.take().filter(|f| f.0 >= since) {
            self.faults = faults;
            self.checked = version;
        }
    }

    pub fn assets(&mut self, names: Vec<String>) {
        if self.extra_textures != names {
            self.looked = 0;
            self.extra_textures = names;
        }
    }

    pub fn send(
        &mut self,
        doc: &Doc,
        sent: &BTreeSet<i64>,
        game: Option<&PathBuf>,
    ) -> Option<Duration> {
        doc.map()?;
        let workers = self
            .workers
            .get_or_insert_with(|| Workers::new(game.cloned()));
        let version = doc.version();
        if self.asked != version {
            let _ = workers.orders.send(Order {
                opening: self.asked < doc.since() || self.asked == 0,
                eye: self.opening_eye,
                slot: (crate::ui::id(doc.map()?) % 16) as u8,
                version,
                plan: doc.plan().clone(),
                hidden: doc.hidden().iter().copied().collect(),
                drift: doc.drift().clone(),
            });
            self.asked = version;
            self.since = Some(Instant::now());
        }
        if doc.is_sketch() || self.looked == version && self.sent == *sent {
            return None;
        }
        let rests = self.since.map_or(REST, |s| s.elapsed());
        if rests < REST {
            return Some(REST - rests);
        }
        if doc.hidden().is_empty() && (self.shape.version != version || self.shape.partial) {
            return None;
        }
        self.looked = version;
        self.sent.clone_from(sent);
        let _ = workers.looks.send(Look {
            prepared: self
                .prepared
                .take()
                .filter(|_| Arc::ptr_eq(&self.shape.plan, doc.kept()))
                .map(|p| (self.shape.clone(), p)),
            version,
            plan: doc.kept().clone(),
            sent: sent.clone(),
            own: doc
                .kept()
                .get("pictures")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|p| rows::word(p, "name").to_owned())
                .chain(self.extra_textures.iter().cloned())
                .collect(),
        });
        None
    }

    pub fn is_fresh(&self, doc: &Doc) -> bool {
        doc.map().is_none() || !self.shape.partial && self.shape.version == doc.version()
    }

    pub fn is_checked(&self, doc: &Doc) -> bool {
        self.checked == doc.version()
    }

    pub fn sketched(&self) -> u64 {
        self.sketched
    }

    pub fn fit(&mut self, models: &Models) {
        let key = (self.shape.stamp(), models.version);
        if self.fitted != key
            && let Some(shape) = Arc::get_mut(&mut self.shape)
        {
            shape.bodies.iter_mut().for_each(|body| body.fit(models));
            self.fitted = key;
        }
    }

    pub fn draft(&mut self, doc: &Doc, models: &Models) {
        if self.is_fresh(doc) || doc.touched().is_empty() {
            self.sketch.clear();
            self.sketched = 0;
        } else if self.sketched != doc.version() {
            self.sketched = doc.version();
            self.sketch = outline(doc.plan(), doc.touched());
            self.sketch.iter_mut().for_each(|body| body.fit(models));
        }
    }

    pub fn checked(&self) -> u64 {
        self.checked
    }

    pub fn count(&self, weight: Weight) -> usize {
        self.faults.iter().filter(|p| p.weight == weight).count()
    }

    pub fn lag(&self, doc: &Doc) -> [f64; 3] {
        let (drift, had) = (doc.drift(), &self.shape.drift);
        if drift.from != doc.chosen() {
            return [0.0; 3];
        }
        if Arc::ptr_eq(&drift.places, &had.places) {
            [0, 1, 2].map(|i| drift.by[i] - had.by[i])
        } else {
            drift.by
        }
    }
}

pub fn own_textures(
    folder: Option<&Path>,
    gone: &BTreeSet<String>,
    map: &str,
    plan: &Value,
) -> Vec<String> {
    let Some(folder) = folder else {
        return vec![];
    };
    let beside = map.rsplit_once('/').map_or("", |m| m.0);
    let mut out = vec![];
    for dir in ["mapskin", beside] {
        let all = std::fs::read_dir(folder.join(dir));
        for entry in all.into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let file = if dir.is_empty() {
                name.clone()
            } else {
                format!("{dir}/{name}")
            };
            if gone.contains(&file) {
                continue;
            }
            out.extend(name.strip_suffix(".png").map(str::to_owned));
        }
    }
    let painted = plan.get("pictures").and_then(Value::as_array);
    let painted = painted.into_iter().flatten();
    out.extend(painted.map(|p| rows::word(p, "name").to_owned()));
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn pending_names_follow_changes_and_undo_before_geometry_arrives() {
        let mut doc = Doc::shown("Names", r#"{"blocks":[{},{}]}"#);
        let live = Live::default();
        let second = Place::row("blocks", 1);
        assert_eq!(live.title(&doc, &second), "Block 2");
        let old = live.pending_names.borrow().plan.clone();
        assert_eq!(live.title(&doc, &Place::row("blocks", 0)), "Block");
        assert!(old.ptr_eq(&live.pending_names.borrow().plan));
        doc.change("Rename", |plan| {
            plan["blocks"][0]["editor"]["name"] = json!("Bench")
        });
        assert_eq!(live.title(&doc, &second), "Block");
        doc.undo();
        assert_eq!(live.title(&doc, &second), "Block 2");
    }

    #[test]
    fn nearby_keeps_room_ids_and_follows_the_last_view() {
        let rooms: Vec<_> = (0..80)
            .map(|i| {
                json!({
                    "name":format!("r{i}"),
                    "min":[i*320,0,0],"max":[i*320+320,256,320]
                })
            })
            .collect();
        let plan = json!({"rooms":rooms,"start":{"at":[40,0,40]},
            "doors":[{"from":"r0","to":"r1"},{"from":"r78","to":"r79"}]});
        let start = nearby(&plan, None).unwrap();
        assert_eq!(start["rooms"][0], plan["rooms"][0]);
        assert!(start["rooms"][79].is_null());
        let last = nearby(&plan, Some([25400., 80., 50.])).unwrap();
        assert!(last["rooms"][0].is_null());
        assert_eq!(last["rooms"][79], plan["rooms"][79]);
        assert!(last["doors"][0].is_null());
        assert_eq!(last["doors"][1], plan["doors"][1]);
        let g = nxmap::geometry(&last);
        assert!(g.faces.iter().any(|f| f.air == Place::row("rooms", 79)));
        assert!(g.faces.iter().all(|f| f.air != Place::row("rooms", 0)));
    }

    #[test]
    fn prepared_checks_follow_the_exact_plan() {
        let plan = Arc::new(json!({"rooms":[{"name":"one","min":[0,0,0],"max":[512,256,512]}]}));
        let (geometry, prepared) = nxmap::prepare(&plan, None);
        let plain = faults(&plan, &BTreeSet::new(), &[]);
        assert_eq!(
            check(&plan, &BTreeSet::new(), &[], &geometry, Some(prepared)),
            plain
        );
        let (_, stale) = nxmap::prepare(&Arc::new(json!({})), None);
        assert_eq!(
            check(&plan, &BTreeSet::new(), &[], &geometry, Some(stale)),
            plain
        );
    }

    #[test]
    fn a_room_with_an_umlaut_in_its_name_is_still_seen() {
        let plan = json!({"rooms": [
            {"name": "Große Halle", "min": [0, 0, 0], "max": [512, 256, 512]}
        ]});
        let (made, _) = shape(
            Order {
                opening: false,
                eye: None,
                slot: 0,
                version: 1,
                plan: Arc::new(plan),
                hidden: vec![],
                drift: Drift::default(),
            },
            &mut nxmap::Cuts::default(),
        );
        assert!(made.body(&Place::row("rooms", 0)).is_some());
        assert_eq!(made.titles[&Place::row("rooms", 0)], "Große Halle");
        let faults = faults(&made.plan, &BTreeSet::new(), &[]);
        assert!(faults.iter().any(|p| p.message.contains("no ß. Write ss")));
    }

    #[test]
    fn a_draft_shows_the_changed_things_without_the_rest_of_the_map() {
        let plan = json!({
            "rooms": [
                {"name": "a", "min": [-512, 0, -512], "max": [512, 384, 512]},
                {"name": "b", "min": [640, 0, -512], "max": [1664, 384, 512]},
                {"name": "c", "min": [4000, 0, 0], "max": [5000, 384, 512]}
            ],
            "doors": [{"from": "c", "to": "c"}, {"from": "a", "to": "b"}],
            "blocks": [{"min": [0, 0, 0], "max": [64, 64, 64]}]
        });
        let whole = bodies(&plan, &nxmap::geometry(&plan));
        let want = [Place::row("rooms", 1), Place::row("doors", 1)];
        let some = outline(&plan, &want);
        assert_eq!(some.len(), 2);
        for body in &some {
            let same = whole.iter().find(|b| b.place == body.place).unwrap();
            assert_eq!((body.min, body.max), (same.min, same.max), "{}", body.place);
            assert_eq!(body.lines.len(), same.lines.len());
        }
    }

    #[test]
    fn a_script_call_does_not_put_a_trigger_on_the_start() {
        let plan = json!({
            "rooms":[{"name":"yard","min":[-512,0,-512],"max":[512,384,512]}],
            "start":{"at":[0,0,0]},
            "exit":{"at":[0,0,-450],"angle":180},
            "actors":[{"kind":"beast_hollow","at":[128,0,0],"wait":"hidden","tag":7}]
        });
        let sent = BTreeSet::from([7]);
        let found = faults(&plan, &sent, &[]);
        assert!(
            !found.iter().any(|p| p.code.starts_with("enemy-")),
            "{found:?}"
        );
        assert!(
            faults(&plan, &BTreeSet::new(), &[])
                .iter()
                .any(|p| p.code == "enemy-uncalled")
        );
    }

    #[test]
    fn a_door_that_a_script_opens_does_not_lock_the_map() {
        let file = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../examples/two_rooms/plan.json"
        );
        let mut plan: Value =
            serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
        plan["doors"][0]["kind"] = json!("destpathvator_trig");
        plan["doors"][0]["tag"] = json!(7);
        let locks = |sent: &[i64]| {
            let found = faults(&plan, &sent.iter().copied().collect(), &[]);
            found.iter().any(|p| p.code == "exit-behind-lock")
        };
        assert!(locks(&[]) && locks(&[6]) && !locks(&[7]));
    }

    #[test]
    fn what_waits_for_nothing_is_a_problem_like_in_the_column() {
        let file = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../examples/ember_station/ember_b.json"
        );
        let mut plan: Value =
            serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
        let waits = |plan: &Value, sent: &[i64]| {
            let mut found = faults(plan, &sent.iter().copied().collect(), &[]);
            found.retain(|p| p.message.starts_with("Nothing "));
            found
        };
        assert!(waits(&plan, &[]).is_empty(), "{:?}", waits(&plan, &[]));
        let actors = plan["actors"].as_array().unwrap();
        let wheel = actors.iter().position(|a| a["kind"] == "switch_6");
        let wheel = Place::row("actors", wheel.unwrap());
        let number = plan["actors"][wheel.index.unwrap()]["sends"].as_i64();
        rows::remove(&mut plan, &[wheel]);
        let found = waits(&plan, &[]);
        let door = found
            .iter()
            .find(|p| p.place.is_some_and(|p| p.list == "doors"));
        let door = door.unwrap();
        assert_eq!(mend::words(door), "Nothing opens it, so it stays shut.");
        let mut all: Vec<_> = found.iter().map(|p| p.place).collect();
        all.dedup();
        assert_eq!(all.len(), found.len(), "each thing once");
        assert!(waits(&plan, &[number.unwrap()]).is_empty());
    }

    #[test]
    fn a_thing_of_the_game_stands_on_the_floor_and_looks_its_way() {
        let plan = json!({"actors": [{"kind": "beast_gunbot", "at": [100, 64, 0], "angle": 90}]});
        let body = bodies(&plan, &nxmap::geometry(&plan)).remove(0);
        assert_eq!((body.min[1], body.max[1]), (64.0, 224.0));
        let [from, to] = body.lines.last().copied().unwrap();
        assert!(to[0] < from[0] - 10.0 && (to[2] - from[2]).abs() < 0.01);
    }

    #[test]
    fn the_frame_of_a_thing_turns_with_its_model() {
        let plan = json!({"actors": [{"kind": "beast_gunbot", "at": [100, 64, 0], "angle": 90}]});
        let mut body = bodies(&plan, &nxmap::geometry(&plan)).remove(0);
        body.wears([-50.0, 0.0, -20.0], [50.0, 150.0, 20.0]);
        let size = [0, 1, 2].map(|i| (body.max[i] - body.min[i]).round());
        assert_eq!(size, [40.0, 150.0, 100.0]);
        assert_eq!(body.foot(), [100.0, 64.0, 0.0]);
    }
}
