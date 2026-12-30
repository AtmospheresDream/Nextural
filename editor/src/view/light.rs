use super::scene::From;
use crate::live::Shape;
use crate::look::Tint;
use crate::make::{self, Shelf};
use crate::paint::Image;
use crate::plan::{Place, rows, size};
use crate::window::Waker;
use nxmap::{Geometry, Lit, Mesh, OWN_LIGHT};
use serde_json::Value;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

type P = [f32; 3];

const QUICK: Duration = Duration::from_millis(120);
const DARKEST: f32 = 0.6;
const LEAST: f32 = 0.02;
const LIT: f32 = 0.08;
const ENOUGH: f32 = 0.04;
const ENOUGH_WAY: f32 = 0.35;

struct Baked {
    image: nxmap::Image,
    corners: HashMap<u64, [[f32; 2]; 3], BuildHasherDefault<Same>>,
    zones: HashMap<Place, P>,
    dark: Vec<(Place, [P; 2])>,
    bright_floor: bool,
}

struct Now {
    plan: Arc<Value>,
    image: Rc<Image>,
    baked: Baked,
}

pub struct Fitted {
    pub version: u64,
    pub image: Rc<Image>,
    pub corners: Vec<P>,
    shape: u64,
}

struct Full {
    part: Arc<AtomicU32>,
    stop: Arc<AtomicBool>,
    plan: Arc<Value>,
    back: Receiver<Result<Baked, String>>,
}

type Order = (u64, Arc<Value>, Arc<AtomicBool>);
type Answer = (u64, Duration, Option<Baked>);

#[derive(Default)]
pub struct Light {
    work: Option<(Sender<Order>, Receiver<Answer>)>,
    busy: Option<(u64, Arc<Value>, Arc<AtomicBool>)>,
    done: u64,
    took: Duration,
    quick: Option<Now>,
    full: Option<Now>,
    running: Option<Full>,
    fitted: Option<Fitted>,
    count: u64,
    fits: bool,
    seen: u64,
}

#[derive(Default)]
struct Same(u64);

impl Hasher for Same {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, all: &[u8]) {
        for part in all {
            self.0 = self.0.rotate_left(8) ^ u64::from(*part);
        }
    }

    fn write_u64(&mut self, key: u64) {
        self.0 = key;
    }
}

fn key(corners: [P; 3]) -> (u64, usize) {
    let mix = |sum: u64, part: u64| {
        let sum = (sum ^ part).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        sum ^ (sum >> 32)
    };
    let spot = |p: P| p.map(|v| (v * 8.0).round() as i32 as u32);
    let one = |p: P| spot(p).iter().fold(7, |sum, v| mix(sum, u64::from(*v)));
    let all = corners.map(one);
    let first = (0..3).min_by_key(|i| all[*i]).unwrap_or(0);
    let whole = (0..3).fold(1, |sum, i| mix(sum, all[(first + i) % 3]));
    (whole, first)
}

fn color(image: &nxmap::Image, [u, v]: [f32; 2]) -> P {
    let dot = |v: f32, n: usize| ((v * n as f32).max(0.0) as usize).min(n.max(1) - 1);
    let [r, g, b, _] = image.at(dot(u, image.width), dot(v, image.height));
    [r, g, b].map(|v| f32::from(v) / 255.0)
}

fn below(mesh: &Mesh, image: &nxmap::Image, at: P) -> Option<P> {
    let mut best: Option<(f32, P)> = None;
    for i in 0..mesh.triangles.len() {
        let t = mesh.corners(i);
        let [a, b, c] = t.map(|v| [v.at[0] - at[0], v.at[2] - at[2]]);
        let cross = |p: [f32; 2], q: [f32; 2]| p[0] * q[1] - p[1] * q[0];
        let part = [cross(b, c), cross(c, a), cross(a, b)];
        let whole: f32 = part.iter().sum();
        if whole > -1.0 || part.iter().any(|v| *v > 0.0) {
            continue;
        }
        let mix = |of: &dyn Fn(usize) -> f32| -> f32 {
            (0..3).map(|k| of(k) * part[k]).sum::<f32>() / whole
        };
        let high = mix(&|k| t[k].at[1]);
        if high <= at[1] + 1.0 && best.is_none_or(|b| high > b.0) {
            let uv = [0, 1].map(|n| mix(&|k| t[k].light_uv[n]));
            best = Some((high, color(image, uv)));
        }
    }
    best.map(|b| b.1)
}

fn is_room(place: &Place) -> bool {
    place.list == "rooms" || rows::is_way(place)
}

fn brightest(light: P) -> f32 {
    light.into_iter().fold(0.0, f32::max)
}

fn dark_rooms(plan: &Value, lit: &Lit, geometry: &Geometry) -> Vec<(Place, [P; 2])> {
    let around = plan["ambient"].as_array().into_iter().flatten();
    let around = around.filter_map(Value::as_f64).reduce(f64::max);
    let least = around.unwrap_or(0.12) as f32 + LIT;
    let mut rooms: HashMap<Place, ([P; 2], [f32; 2])> = HashMap::new();
    for face in geometry.faces.iter().filter(|f| is_room(&f.place)) {
        let none = ([[f32::MAX; 3], [f32::MIN; 3]], [0.0; 2]);
        let (box_, sums) = rooms.entry(face.place).or_insert(none);
        for i in face.first..face.first + face.count {
            let t = lit.mesh.corners(i as usize);
            for c in t {
                box_[0] = [0, 1, 2].map(|i| box_[0][i].min(c.at[i]));
                box_[1] = [0, 1, 2].map(|i| box_[1][i].max(c.at[i]));
            }
            let [a, b] = [1, 2].map(|k| [0, 1, 2].map(|i| t[k].at[i] - t[0].at[i]));
            let cross = |i: usize, j: usize| a[i] * b[j] - a[j] * b[i];
            let size = [cross(0, 1), cross(1, 2), cross(2, 0)];
            let size = size.iter().map(|v| v * v).sum::<f32>().sqrt() / 7.0;
            for mix in [
                [1.0, 1.0, 1.0],
                [4.0, 1.0, 1.0],
                [1.0, 4.0, 1.0],
                [1.0, 1.0, 4.0],
                [1.0, 1.0, 0.1],
                [1.0, 0.1, 1.0],
                [0.1, 1.0, 1.0],
            ] {
                let whole: f32 = mix.iter().sum();
                let uv = |n: usize| (0..3).map(|k| t[k].light_uv[n] * mix[k]).sum::<f32>() / whole;
                sums[0] += size;
                if brightest(color(&lit.image, [uv(0), uv(1)])) > least {
                    sums[1] += size;
                }
            }
        }
    }
    let few = |place: &Place, [all, lit]: [f32; 2]| {
        let way = rows::is_way(place);
        lit < all * if way { ENOUGH_WAY } else { ENOUGH }
    };
    let dark = rooms.into_iter().filter(|(p, (_, s))| few(p, *s));
    dark.map(|(place, (box_, _))| (place, box_)).collect()
}

fn is_inside(rooms: &[(Place, [P; 2])], at: P) -> bool {
    let holds = |(_, [low, high]): &(Place, [P; 2])| {
        (0..3).all(|i| low[i] - 1.0 < at[i] && at[i] < high[i] + 1.0)
    };
    rooms.iter().any(holds)
}

pub fn check_floor(plan: &Value) -> bool {
    plan["rooms"].as_array().is_some_and(|r| r.len() > 5)
        && rows::note(plan, "hide_bright_floor").and_then(Value::as_bool) != Some(true)
}

fn baked(plan: &Value, lit: Lit, geometry: &Geometry) -> Baked {
    let bright_floor =
        check_floor(plan) && lit.dark_floor(geometry).is_some_and(|part| part < 0.01);
    let Lit { image, mesh, .. } = lit;
    let mut corners = HashMap::default();
    corners.reserve(mesh.triangles.len());
    for i in 0..mesh.triangles.len() {
        let t = mesh.corners(i);
        let (key, first) = key(t.map(|c| c.at));
        corners.insert(key, [0, 1, 2].map(|k| t[(first + k) % 3].light_uv));
    }
    let mut zones = HashMap::new();
    for zone in &geometry.things {
        if let Some(place) = zone.place
            && let Some(light) = below(&mesh, &image, zone.at)
        {
            zones.insert(place, light);
        }
    }
    Baked {
        image,
        corners,
        zones,
        dark: vec![],
        bright_floor,
    }
}

fn quick(plan: &Value, stop: &AtomicBool) -> Option<Baked> {
    let go_on = |_| !stop.load(Ordering::Relaxed);
    let work = || {
        let lit = nxmap::lit(plan, true, &go_on).ok()?;
        let geometry = go_on(0.0).then(|| nxmap::geometry(plan))?;
        if size::fades_evenly(plan) {
            return Some(baked(plan, lit, &geometry));
        }
        let dark = dark_rooms(plan, &lit, &geometry);
        let mut baked = baked(plan, lit, &geometry);
        for zone in &geometry.things {
            if let Some(place) = zone.place.filter(|_| is_inside(&dark, zone.at)) {
                baked.zones.insert(place, [1.0; 3]);
            }
        }
        baked.dark = dark;
        Some(baked)
    };
    catch_unwind(AssertUnwindSafe(work)).ok()?
}

fn whole(plan: &Value, part: &AtomicU32, stop: &AtomicBool) -> Result<Baked, String> {
    let watch = |now: f32| {
        let now = (now.clamp(0.0, 1.0) * 100.0) as u32;
        if part.fetch_max(now, Ordering::Relaxed) < now {
            Waker.wake();
        }
        !stop.load(Ordering::Relaxed)
    };
    let work = || {
        let folder = Shelf::default().map(plan, make::Light::Full, &watch)?;
        let map = nxmap::read_map(&folder)?;
        let image = map.lightmap.ok_or("The light of the map cannot be read")?;
        let mesh = map.mesh;
        Ok(baked(
            plan,
            Lit {
                image,
                mesh,
                reflections: Vec::new(),
            },
            &nxmap::geometry(plan),
        ))
    };
    let failed = |_| {
        Err("The light cannot be worked out since the last change. Undo takes it back.".to_owned())
    };
    catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(failed)
}

fn put(gl: &Rc<crate::paint::Gl>, plan: Arc<Value>, baked: Baked) -> Option<Now> {
    let size = [baked.image.width as u32, baked.image.height as u32];
    let image = Rc::new(Image::light(gl, size, &baked.image.pixels)?);
    Some(Now { plan, image, baked })
}

impl Light {
    pub fn bright_floor(&self, version: u64) -> bool {
        (self.fits || self.done == version) && self.now().is_some_and(|n| n.baked.bright_floor)
    }

    fn now(&self) -> Option<&Now> {
        let full = self.full.as_ref().filter(|_| self.fits);
        full.or(self.quick.as_ref())
    }

    pub fn tick(
        &mut self,
        gl: &Rc<crate::paint::Gl>,
        (version, plan): (u64, &Arc<Value>),
        wanted: bool,
        moving: bool,
    ) -> Option<Result<bool, String>> {
        let mut news = None;
        if let Some(full) = &self.running
            && let Ok(made) = full.back.try_recv()
        {
            let plan = full.plan.clone();
            self.running = None;
            news = Some(made.map(|baked| {
                self.full = put(gl, plan, baked);
                self.seen = u64::MAX;
            }));
        }
        if self.seen != version {
            self.seen = version;
            let same = |n: &Now| Arc::ptr_eq(&n.plan, plan) || n.plan == *plan;
            let fits = self.full.as_ref().is_some_and(same);
            if fits || self.fits {
                self.fitted = None;
            }
            self.fits = fits;
        }
        let news = news.map(|n| n.map(|()| self.fits));
        let answer = self.work.as_ref().and_then(|w| w.1.try_recv().ok());
        if let Some((version, took, baked)) = answer
            && let Some((_, plan, stop)) = self.busy.take()
            && (baked.is_some() || !stop.load(Ordering::Relaxed))
        {
            self.quick = baked.and_then(|b| put(gl, plan, b));
            self.fitted = None;
            self.took = took;
            self.done = version;
        }
        if !wanted {
            return news;
        }
        if let Some((asked, _, stop)) = &self.busy {
            if *asked != version && !moving {
                stop.store(true, Ordering::Relaxed);
            }
        } else if self.done != version && (!moving || self.took < QUICK) {
            let stop = Arc::new(AtomicBool::new(false));
            self.busy = Some((version, plan.clone(), stop.clone()));
            let (send, _) = self.work.get_or_insert_with(worker);
            let _ = send.send((version, plan.clone(), stop));
        }
        news
    }

    pub fn is_busy(&self) -> bool {
        self.busy.is_some()
    }

    pub fn starts(&mut self, plan: &Arc<Value>) {
        if self.running.is_some() {
            return;
        }
        let (part, stop) = (
            Arc::new(AtomicU32::new(0)),
            Arc::new(AtomicBool::new(false)),
        );
        let (send, back) = channel();
        let order = (plan.clone(), part.clone(), stop.clone());
        let _ = std::thread::Builder::new()
            .name("full light".into())
            .spawn(move || {
                let (plan, part, stop) = order;
                let _ = send.send(whole(&plan, &part, &stop));
                Waker.wake();
            });
        self.running = Some(Full {
            part,
            stop,
            plan: plan.clone(),
            back,
        });
    }

    pub fn part(&self) -> Option<f32> {
        let full = self.running.as_ref()?;
        Some(full.part.load(Ordering::Relaxed) as f32 / 100.0)
    }

    pub fn stops(&mut self) {
        if let Some(full) = &self.running {
            full.stop.store(true, Ordering::Relaxed);
        }
    }

    pub fn tint(&self, place: &Place) -> Tint {
        let light = self.now().and_then(|n| n.baked.zones.get(place));
        let [r, g, b] = light.map_or([255; 3], |c| {
            c.map(|v| (v.max(DARKEST) * 255.0).min(255.0) as u8)
        });
        [r, g, b, 255]
    }

    pub fn fit(&mut self, shape: &Shape) -> Option<&Fitted> {
        if self
            .fitted
            .as_ref()
            .is_none_or(|f| f.shape != shape.version)
        {
            let now = self.now()?;
            let corners = fitted(&now.baked, shape);
            let image = now.image.clone();
            self.count += 1;
            self.fitted = Some(Fitted {
                version: self.count,
                image,
                corners,
                shape: shape.version,
            });
        }
        self.fitted.as_ref()
    }
}

fn worker() -> (Sender<Order>, Receiver<Answer>) {
    let (send, orders) = channel::<Order>();
    let (answer, back) = channel();
    let _ = std::thread::Builder::new()
        .name("light".into())
        .spawn(move || {
            while let Ok((version, plan, stop)) = orders.recv() {
                let since = Instant::now();
                let made = quick(&plan, &stop);
                if answer.send((version, since.elapsed(), made)).is_err() {
                    return;
                }
                Waker.wake();
            }
        });
    (send, back)
}

fn fitted(baked: &Baked, shape: &Shape) -> Vec<P> {
    let geometry = &shape.geometry;
    let mesh = &geometry.mesh;
    let known: Vec<Option<[P; 3]>> = (0..mesh.triangles.len())
        .map(|i| {
            let (key, first) = key(mesh.corners(i).map(|c| c.at));
            let found = baked.corners.get(&key)?;
            Some([0, 1, 2].map(|k| {
                let [u, v] = found[(3 - first + k) % 3];
                [u, v, -1.0]
            }))
        })
        .collect();
    let mut sums: HashMap<Place, (P, f32)> = HashMap::new();
    if known.iter().any(Option::is_none) {
        for face in &geometry.faces {
            let own = &known[face.first as usize..(face.first + face.count) as usize];
            for [a, b, c] in own.iter().flatten() {
                let middle = [0, 1].map(|n| (a[n] + b[n] + c[n]) / 3.0);
                let light = color(&baked.image, middle);
                let sum = sums.entry(face.place).or_default();
                sum.0 = [0, 1, 2].map(|n| sum.0[n] + light[n]);
                sum.1 += 1.0;
            }
        }
    }
    let all = sums.values().fold(([0.0; 3], 0.0), |sum, one| {
        ([0, 1, 2].map(|n| sum.0[n] + one.0[n]), sum.1 + one.1)
    });
    let mean = |place: Option<&Place>| {
        let of = place.and_then(|p| sums.get(p)).unwrap_or(&all);
        of.0.map(|v| if of.1 > 0.0 { v / of.1 } else { 1.0 })
    };
    let mover = |n: usize| {
        let zone = &geometry.movers[n].zone;
        if zone.text("extra").contains("vertlight") {
            ["rc", "gc", "bc"].map(|key| (zone.number(key) as f32 * OWN_LIGHT).clamp(LEAST, 1.0))
        } else {
            [1.0; 3]
        }
    };
    let out = shape.draw.from.iter().enumerate();
    let out = out.flat_map(|(n, from)| {
        let own = &shape.draw.corners[n * 3..n * 3 + 3];
        let in_dark = || {
            let middle = [0, 1, 2].map(|i| own.iter().map(|c| c.at[i]).sum::<f32>() / 3.0);
            is_inside(&baked.dark, middle)
        };
        let plain = || {
            [0, 1, 2].map(|k| {
                let [r, g, b, a] = own[k].tint.map(|v| f32::from(v) / 255.0);
                [r * a, g * a, b * a]
            })
        };
        let i = match *from {
            From::Mover(n) => return [mover(n); 3],
            From::Level(i) => i,
        };
        let place = geometry.face(i as u32).map(|f| f.place);
        let known = known[i];
        let dark = match place.as_ref().filter(|p| is_room(p)) {
            Some(room) if known.is_none() && !sums.contains_key(room) => true,
            Some(room) => baked.dark.iter().any(|d| d.0 == *room),
            None => in_dark(),
        };
        match known {
            _ if dark => plain(),
            Some(light) => light,
            None => [mean(place.as_ref()); 3],
        }
    });
    out.collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::view::scene;
    use serde_json::json;

    fn shape(plan: &Value) -> Shape {
        let geometry = nxmap::geometry(plan);
        Shape {
            draw: scene::draw(&geometry),
            geometry,
            ..Shape::default()
        }
    }

    #[test]
    fn the_game_preview_keeps_unlit_rooms_dark() {
        for lighting in ["game", "zlightmap"] {
            let plan = json!({
                "lighting": lighting,
                "rooms": [{"name":"a","min":[-256,0,-256],"max":[256,384,256]}],
            });
            let made = quick(&plan, &AtomicBool::new(false)).unwrap();
            assert!(made.dark.is_empty());
            assert!(fitted(&made, &shape(&plan)).iter().all(|uv| uv[2] < 0.0));
            assert_eq!(
                made.image,
                nxmap::lit(&plan, false, &|_| true).unwrap().image
            );
        }
    }

    #[test]
    fn the_floor_hint_needs_a_large_bright_map_and_can_be_dismissed() {
        let rooms: Vec<_> = (0..6)
            .map(|n| {
                let x = n * 640;
                json!({"name":format!("room {n}"), "min":[x,0,0],"max":[x+512,384,512]})
            })
            .collect();
        let mut plan = json!({"lighting":"game", "rooms":rooms, "ambient":[0.26,0.26,0.26]});
        let hint = |plan: &Value| quick(plan, &AtomicBool::new(false)).unwrap().bright_floor;
        for mode in ["quarry", "game", "zlightmap"] {
            plan["lighting"] = json!(mode);
            assert!(hint(&plan), "{mode}");
            rows::set_note(&mut plan, "hide_bright_floor", Some(true.into()));
            assert!(!hint(&plan), "{mode}");
            rows::set_note(&mut plan, "hide_bright_floor", None);
        }
        plan["ambient"] = json!([1, 0, 0]);
        assert!(!hint(&plan));
        plan["ambient"] = json!([1, 1, 1]);
        plan["rooms"].as_array_mut().unwrap().pop();
        assert!(!hint(&plan));
    }

    #[test]
    fn a_new_room_is_lit_into_its_corners() {
        for (wide, high, deep) in [
            (512, 384, 512),
            (1024, 384, 1024),
            (1280, 384, 768),
            (2048, 512, 2048),
        ] {
            let [x, z] = [wide / 2, deep / 2];
            let room = json!({"name":"a", "min":[-x,0,-z],"max":[x,high,z]});
            let bounds = crate::plan::size::limits("rooms", &room).unwrap();
            let (at, radius) = crate::plan::size::room_light(bounds);
            let power = size::ROOM_POWER;
            let lamp =
                json!({"at":[0,at,0], "color":[1,0.94,0.82], "radius":radius, "power":power});
            for lighting in ["game", "zlightmap"] {
                let plan = json!({"lighting":lighting,"rooms":[room],"lights":[lamp]});
                let lit = nxmap::lit(&plan, true, &|_| true).unwrap();
                let part = |n: i32, of: i32| (f64::from(2 * n + 1) / 20.0 - 1.0) as f32 * of as f32;
                let mut floor: Vec<f32> = (0..400)
                    .map(|n| [part(n % 20, x), 0.0, part(n / 20, z)])
                    .map(|at| below(&lit.mesh, &lit.image, at).unwrap()[1])
                    .collect();
                floor.sort_by(f32::total_cmp);
                let told = [floor[40], floor[200], floor[360]];
                assert!((0.4..0.6).contains(&told[0]), "{wide} {deep}: {told:?}");
                assert!((0.7..0.85).contains(&told[1]), "{wide} {deep}: {told:?}");
                assert!((0.95..=1.0).contains(&told[2]), "{wide} {deep}: {told:?}");
            }
        }
    }

    #[test]
    fn a_room_without_a_lamp_is_shown_plainly() {
        let plan = json!({
            "start": {"at": [0, 0, 200]},
            "rooms": [
                {"name": "a", "min": [-512, 0, -512], "max": [512, 384, 512]},
                {"name": "b", "min": [1024, 0, -512], "max": [2048, 384, 512]}
            ],
            "blocks": [{"min": [1500, 0, 0], "max": [1600, 100, 100]}],
            "actors": [{"kind": "beast_brute", "at": [1200, 0, 0]}],
            "lights": [{"at": [0, 300, 0], "radius": 900}]
        });
        let baked = quick(&plan, &AtomicBool::new(false)).unwrap();
        assert_eq!(baked.dark.len(), 1);
        assert_eq!(baked.dark[0].0, Place::row("rooms", 1));
        assert_eq!(baked.zones[&Place::row("actors", 0)], [1.0; 3]);
        let shape = shape(&plan);
        let all = fitted(&baked, &shape);
        for (corner, light) in shape.draw.corners.iter().zip(&all) {
            assert_eq!(corner.at[0] > 1000.0, light[2] > 0.5, "{:?}", corner.at);
        }
    }

    #[test]
    fn a_door_is_as_bright_as_in_the_game() {
        let mut plan = json!({
            "start": {"at": [0, 0, 200]},
            "rooms": [
                {"name": "a", "min": [-512, 0, 0], "max": [512, 384, 512]},
                {"name": "b", "min": [-512, 0, -512], "max": [512, 384, -64]}
            ],
            "doors": [{"from": "a", "to": "b"}],
            "lights": [{"at": [0, 300, 256], "radius": 600, "power": 0.2}]
        });
        for (light, want) in [(None, 1.0), (Some(0.1), 0.1), (Some(0.0), 0.02)] {
            if let Some(light) = light {
                plan["doors"][0]["light"] = json!(light);
            }
            let baked = quick(&plan, &AtomicBool::new(false)).unwrap();
            let shape = shape(&plan);
            let all = fitted(&baked, &shape);
            let from = shape.draw.from.iter().zip(all.chunks(3));
            let doors: Vec<&[P]> = from
                .filter(|(from, _)| matches!(from, From::Mover(_)))
                .map(|(_, light)| light)
                .collect();
            let near = |light: &P| light.iter().all(|v| (v - want).abs() < 0.002);
            assert!(!doors.is_empty() && doors.iter().all(|d| d.iter().all(near)));
        }
    }

    #[test]
    fn light_stays_on_the_walls_that_did_not_change() {
        let mut plan = json!({
            "start": {"at": [0, 0, 200]},
            "rooms": [{"name": "a", "min": [-512, 0, -512], "max": [512, 384, 512]}],
            "blocks": [{"min": [100, 0, 0], "max": [200, 100, 100]}],
            "actors": [{"kind": "beast_brute", "at": [-200, 0, -200]}],
            "lights": [{"at": [0, 300, 0], "radius": 900, "color": [1, 0.2, 0.2]}]
        });
        let baked = quick(&plan, &AtomicBool::new(false)).unwrap();
        let before = fitted(&baked, &shape(&plan));
        assert!(before.iter().all(|l| l[2] < 0.0));
        let thing = baked.zones[&Place::row("actors", 0)];
        assert!(thing[0] > thing[1] * 1.5, "{thing:?}");
        plan["blocks"][0]["max"][1] = json!(180);
        let after = fitted(&baked, &shape(&plan));
        let sampled = after.iter().filter(|l| l[2] < 0.0).count();
        assert!(sampled > 0 && sampled < after.len());
        let guessed: Vec<&P> = after.iter().filter(|l| l[2] >= 0.0).collect();
        assert!(guessed.iter().all(|l| l[0] > l[1]), "{guessed:?}");
    }
}
