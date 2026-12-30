use crate::textures::{self, PAGE};
use crate::tools::neat;
use crate::workspace::Workspace;
use crate::{apart, docs};
use nxmap::{AMMUNITION, Map, Mesh, Plan, Problem, Vec3, Weight, Zone};
use nxparse::{gamedata, vfs};
use nxrun::files::plain_file;
use nxrun::pilot;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

const READERS: usize = 4;
const BUILD_SECONDS: u64 = 120;
const READ_SECONDS: u64 = 60;
const THINGS_MAX: usize = 80;
const REACH: f32 = 100_000.0;
pub const PLAN: &str = "plan.txt";
const UNEXPLAINED: &str = "The guide does not explain this type, so it may do nothing or something else in a plan. Look at a stock map that has it with describe_map first, or use a type that docs/sdk/levels.md explains.";
const UNSEEN: &str = "Shows nothing in a level made from a plan, and build_map refuses it. Build it from props or blocks.";
const WRITTEN: [&str; 8] = [
    "map.mdx4",
    "map.surf",
    "map.zone",
    "lmap.png",
    "lmap_big.png",
    "moverdata.mdv4",
    "pathmover.pbin",
    "mover.script",
];

type Seen<'a> = (usize, Vec<&'a str>, BTreeSet<&'a str>);

struct Stock {
    name: String,
    from: &'static str,
    size: Vec3,
    triangles: usize,
    things: BTreeMap<(String, String), (usize, BTreeSet<String>)>,
    skins: BTreeMap<(String, &'static str), f32>,
}

impl Stock {
    fn enemies(&self) -> usize {
        self.things
            .iter()
            .filter(|((spec, kind), _)| group(spec, kind) == "enemy")
            .map(|(_, (n, _))| n)
            .sum()
    }
}

#[derive(Default)]
pub struct Maps(Mutex<Option<Arc<Vec<Stock>>>>);

fn group(spec: &str, kind: &str) -> &'static str {
    const GROUPS: [(&str, &str); 9] = [
        ("beast_", "enemy"),
        ("gun_", "weapon"),
        ("ammo_", "ammunition"),
        ("food_", "health"),
        ("candy", "health"),
        ("armor", "armour"),
        ("powerup_", "power-up"),
        ("item_", "item"),
        ("exit", "way out"),
    ];
    GROUPS
        .iter()
        .find(|(start, _)| kind.starts_with(start))
        .map_or_else(
            || match spec {
                "mover" => "mover",
                "zone" => "area",
                "light" => "light",
                "actdeco" | "sharedeco" => "scenery",
                _ => "other",
            },
            |(_, name)| name,
        )
}

fn settings(zone: &Zone) -> impl Iterator<Item = (&String, &String)> {
    const PLACED: [&str; 17] = [
        "spec", "type", "name", "cx", "cy", "cz", "qx", "qy", "qz", "qw", "x0", "y0", "z0", "x1",
        "y1", "z1", "id",
    ];
    zone.attributes.iter().filter(|(key, value)| {
        let plain = match key.as_str() {
            "skill" => "255",
            "speed" | "rc" | "gc" | "bc" => "1",
            "alpha" => "0.5",
            "open" | "hp" => "-1",
            _ => "0",
        };
        let same = |v: &str| match (v.trim().parse::<f32>(), plain.parse::<f32>()) {
            (Ok(a), Ok(b)) => (a - b).abs() < 0.001,
            _ => v.is_empty() || v == "none",
        };
        !PLACED.contains(&key.as_str()) && !same(value)
    })
}

const GLARE: f64 = 0.97;

fn with(mut value: Value, name: &str, more: Value) -> Value {
    if let Some(fields) = value.as_object_mut() {
        fields.insert(name.to_owned(), more);
    }
    value
}

fn short(name: &str) -> String {
    let name = name.to_ascii_lowercase();
    name.strip_prefix("map_").map(str::to_owned).unwrap_or(name)
}

fn round(v: Vec3) -> [i64; 3] {
    v.map(|n| n.round() as i64)
}

fn less(a: Vec3, b: Vec3) -> Vec3 {
    let ([ax, ay, az], [bx, by, bz]) = (a, b);
    [ax - bx, ay - by, az - bz]
}

fn dot(a: Vec3, b: Vec3) -> f32 {
    a.iter().zip(&b).map(|(a, b)| a * b).sum()
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    let ([ax, ay, az], [bx, by, bz]) = (a, b);
    [ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx]
}

fn length(a: Vec3) -> f32 {
    dot(a, a).sqrt()
}

fn facing(zone: &Zone) -> i64 {
    let [x, y, z, w] = zone.turn;
    let ahead = [-2.0 * (x * z + w * y), -(1.0 - 2.0 * (x * x + y * y))];
    let [ax, az] = ahead;
    match (-ax).atan2(-az).to_degrees().round() as i64 {
        -180 => 180,
        angle => angle,
    }
}

fn read_stock(path: &Path, name: &str) -> Option<Stock> {
    let map = nxmap::read_map(path).ok()?;
    let folder = path.parent()?.file_name()?.to_str()?;
    let mut things: BTreeMap<_, (usize, BTreeSet<String>)> = BTreeMap::new();
    for zone in &map.zones {
        let seen = things
            .entry((zone.spec.clone(), zone.kind.clone()))
            .or_default();
        seen.0 += 1;
        seen.1.extend(settings(zone).map(|(k, _)| k.clone()));
    }
    Some(Stock {
        name: short(name),
        from: match folder {
            "custom" => "the custom folder",
            "map" => "the campaigns",
            "oldmap" => "unused old levels",
            _ => "menus and extras",
        },
        size: less(map.mesh.max, map.mesh.min),
        triangles: map.mesh.triangles.len(),
        things,
        skins: areas(&map, None)
            .into_iter()
            .map(|((skin, side), area)| ((skin.to_ascii_lowercase(), side), area))
            .collect(),
    })
}

struct Hit<'a> {
    distance: f32,
    skin: &'a str,
    light: Option<u32>,
}

fn front(mesh: &Mesh, triangle: usize) -> Option<([Vec3; 3], [[f32; 2]; 3], Vec3)> {
    let corners = mesh
        .triangles
        .get(triangle)?
        .map(|i| mesh.vertices.get(i as usize));
    let [Some(a), Some(b), Some(c)] = corners else {
        return None;
    };
    let normal = cross(less(b.at, a.at), less(c.at, a.at));
    Some((
        [a.at, b.at, c.at],
        [a.light_uv, b.light_uv, c.light_uv],
        normal,
    ))
}

fn cast(map: &Map, from: Vec3, along: Vec3) -> Option<Hit<'_>> {
    let mut best: Option<Hit> = None;
    for surface in map.surfaces.iter().filter(|s| !s.spec.contains("nocol")) {
        let last = surface.first.saturating_add(surface.count) as usize;
        for t in surface.first as usize..last.min(map.mesh.triangles.len()) {
            let Some(([a, b, c], uv, normal)) = front(&map.mesh, t) else {
                continue;
            };
            let slope = dot(normal, along);
            if slope >= -1e-6 {
                continue;
            }
            let distance = dot(normal, less(a, from)) / slope;
            if distance < 0.0 || best.as_ref().is_some_and(|h| h.distance <= distance) {
                continue;
            }
            let [x, y, z] = from;
            let [dx, dy, dz] = along.map(|d| d * distance);
            let at = [x + dx, y + dy, z + dz];
            let whole = dot(normal, normal);
            let part = |p: Vec3, q: Vec3| dot(normal, cross(less(q, p), less(at, p))) / whole;
            let parts = [part(b, c), part(c, a), part(a, b)];
            if parts.iter().any(|p| *p < -1e-4) {
                continue;
            }
            best = Some(Hit {
                distance,
                skin: &surface.skin,
                light: light(map, uv, parts),
            });
        }
    }
    best
}

fn light(map: &Map, uv: [[f32; 2]; 3], parts: Vec3) -> Option<u32> {
    let image = map.lightmap.as_ref()?;
    let place = |axis: usize, size: usize| {
        let at: f32 = uv
            .iter()
            .zip(&parts)
            .filter_map(|(uv, part)| Some(uv.get(axis)? * part))
            .sum();
        ((at.clamp(0.0, 1.0) * size as f32) as usize).min(size.saturating_sub(1))
    };
    let index = place(1, image.height) * image.width + place(0, image.width);
    let [r, g, b, _] = *image.pixels.get(index)?;
    Some((u32::from(r) + u32::from(g) + u32::from(b)) * 100 / 765)
}

fn areas(map: &Map, near: Option<(Vec3, f32)>) -> BTreeMap<(&str, &'static str), f32> {
    let mut areas: BTreeMap<(&str, &str), f32> = BTreeMap::new();
    for surface in &map.surfaces {
        let last = surface.first.saturating_add(surface.count) as usize;
        for t in surface.first as usize..last.min(map.mesh.triangles.len()) {
            let Some(([a, b, c], _, normal)) = front(&map.mesh, t) else {
                continue;
            };
            let size = length(normal);
            if let Some((at, radius)) = near
                && ![a, b, c].iter().any(|p| length(less(*p, at)) < radius)
            {
                continue;
            }
            let [_, up, _] = normal;
            let side = match up / size {
                u if u >= 0.63 => "floor",
                u if u <= -0.63 => "ceiling",
                _ => "wall",
            };
            *areas.entry((&surface.skin, side)).or_default() += size / 2.0;
        }
    }
    areas
}

fn textures(map: &Map, near: Option<(Vec3, f32)>, most: usize) -> Value {
    let areas = areas(map, near);
    let total: f32 = areas.values().sum();
    let mut rows: Vec<_> = areas.into_iter().collect();
    rows.sort_by(|a, b| b.1.total_cmp(&a.1));
    rows.iter()
        .take(most)
        .map(|((skin, side), area)| {
            json!({
                "texture": skin,
                "on": side,
                "percent_of_area": (f64::from(area / total) * 1000.0).round() / 10.0,
            })
        })
        .collect()
}

fn thing(zone: &Zone) -> Value {
    let mut out = json!({"type": zone.kind, "as": zone.spec, "at": round(zone.at)});
    if let Some(fields) = out.as_object_mut() {
        if zone.spec == "zone" {
            fields.insert("min".into(), json!(round(zone.min)));
            fields.insert("max".into(), json!(round(zone.max)));
        } else {
            fields.insert("angle".into(), json!(facing(zone)));
        }
        let more: BTreeMap<_, _> = settings(zone).take(20).collect();
        if !more.is_empty() {
            fields.insert("settings".into(), json!(more));
        }
    }
    out
}

fn quiet(zone: &Zone) -> bool {
    zone.spec == "light" || matches!(zone.kind.as_str(), "vis" | "jumpnode")
}

fn named(zone: &Zone, search: &str) -> bool {
    format!(
        "{} {} {}",
        group(&zone.spec, &zone.kind),
        zone.spec,
        zone.kind
    )
    .contains(search)
}

fn everywhere(map: &Map, search: &str) -> Value {
    let all: Vec<&Zone> = map.zones.iter().filter(|z| named(z, search)).collect();
    json!({
        "search": search,
        "things_found": all.len(),
        "things": all.iter().take(THINGS_MAX).map(|z| thing(z)).collect::<Vec<_>>(),
        "next": "Call describe_map again with at to look at one of them.",
    })
}

fn overview(map: &Map) -> Value {
    let mut things: BTreeMap<String, usize> = BTreeMap::new();
    for zone in &map.zones {
        *things
            .entry(format!("{}/{}", zone.spec, zone.kind))
            .or_default() += 1;
    }
    let triggers: Vec<Value> = map
        .zones
        .iter()
        .filter(|z| z.spec == "zone" && !quiet(z))
        .map(thing)
        .take(THINGS_MAX)
        .collect();
    json!({
        "min": round(map.mesh.min),
        "max": round(map.mesh.max),
        "start": map.start().map(thing),
        "ways_out": map.exits().map(thing).collect::<Vec<_>>(),
        "things": things,
        "triggers_and_areas": triggers,
        "textures": textures(map, None, 30),
        "numbers": nxmap::measure(map),
        "faults": map.faults.iter().map(|f| format!("{}: {}", f.file, f.reason)).collect::<Vec<_>>(),
        "next": "Call describe_map again with at, such as the start or a trigger, to look at one place.",
    })
}

fn place(map: &Map, at: Vec3, radius: f32, search: &str) -> Value {
    let below = cast(map, at, [0.0, -1.0, 0.0]);
    let above = cast(map, at, [0.0, 1.0, 0.0]);
    let around: Vec<Value> = (0..8)
        .filter_map(|n| {
            let angle = n as f32 * 45.0;
            let (sin, cos) = angle.to_radians().sin_cos();
            let hit = cast(map, at, [-sin, 0.0, -cos])?;
            Some(json!({
                "angle": angle as i64,
                "wall_after": hit.distance.round() as i64,
                "texture": hit.skin,
            }))
        })
        .collect();
    let mut near: Vec<(f32, &Zone)> = map
        .zones
        .iter()
        .filter(|z| !quiet(z) && named(z, search))
        .map(|z| (length(less(z.at, at)), z))
        .filter(|(d, _)| *d <= radius)
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let inside: Vec<Value> = map
        .zones
        .iter()
        .filter(|z| z.spec == "zone" && z.kind != "vis")
        .filter(|z| {
            z.min
                .iter()
                .zip(&at)
                .zip(&z.max)
                .all(|((low, n), high)| low <= n && n <= high)
        })
        .map(thing)
        .take(THINGS_MAX)
        .collect();
    let level = |hit: &Hit| json!({"after": hit.distance.round() as i64, "texture": hit.skin});
    let height = below
        .as_ref()
        .zip(above.as_ref())
        .map(|(a, b)| (a.distance + b.distance).round() as i64);
    let near_floor = || nxmap::Routes::new(map).floor_near(at).map(round);
    let nearest = if below.is_none() { near_floor() } else { None };
    json!({
        "at": round(at),
        "radius": radius as i64,
        "in_the_level": below.is_some() && above.is_some(),
        "nearest_floor": nearest,
        "floor_below": below.as_ref().map(level),
        "ceiling_above": above.as_ref().map(level),
        "room_height": height,
        "light_on_the_floor_percent": below.as_ref().and_then(|h| h.light),
        "around": around,
        "inside": inside,
        "things_found": near.len(),
        "things": near.iter().take(THINGS_MAX).map(|(d, z)| {
            with(thing(z), "distance", json!(d.round() as i64))
        }).collect::<Vec<_>>(),
        "textures": textures(map, Some((at, radius)), 16),
        "how_to_read": "Angle 0 looks along -z and 90 along -x. Doors, lifts and other movers are among the things and do not count as walls.",
    })
}

impl Maps {
    fn all(&self, w: &Workspace) -> Result<Arc<Vec<Stock>>, String> {
        let game = w.game()?;
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(all) = &*kept {
            return Ok(Arc::clone(all));
        }
        let list = nxmap::stock_maps(game)?;
        let next = AtomicUsize::new(0);
        let mut found: Vec<Stock> = std::thread::scope(|s| {
            let readers: Vec<_> = (0..READERS)
                .map(|_| {
                    s.spawn(|| {
                        std::iter::from_fn(|| list.get(next.fetch_add(1, Ordering::Relaxed)))
                            .filter_map(|m| read_stock(&m.path, &m.name))
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            readers
                .into_iter()
                .filter_map(|r| r.join().ok())
                .flatten()
                .collect()
        });
        if found.is_empty() {
            return Err("No stock maps were found in the game folder.".into());
        }
        found.sort_by(|a, b| (a.from, &a.name).cmp(&(b.from, &b.name)));
        let found = Arc::new(found);
        *kept = Some(Arc::clone(&found));
        Ok(found)
    }

    pub fn textures(
        &self,
        w: &Workspace,
        id: &str,
        ask: &Value,
        cancel: &AtomicBool,
    ) -> Result<Value, String> {
        let words = |name: &str| ask.get(name).and_then(Value::as_str).unwrap_or_default();
        let (on, search) = (words("on"), words("search").to_lowercase());
        let own = own_textures(w, id)?;
        let mut skies = Vec::new();
        let mut known: BTreeMap<String, f32> = BTreeMap::new();
        nxmap::stock_files(w.game()?, |path, _| {
            let mut parts = path.rsplit('/');
            match (parts.next(), parts.next(), parts.next()) {
                (Some("sky_ft.png"), Some(name), Some("sky")) => skies.push(name.to_owned()),
                (Some(file), Some("mapskin"), _) => {
                    let name = file.strip_suffix(".png").map(str::to_owned);
                    known.extend(name.map(|n| (n, 0.0)));
                }
                _ => {}
            }
        })?;
        let mut sides: BTreeMap<String, (BTreeMap<&str, f32>, BTreeSet<&str>)> = BTreeMap::new();
        let all = self.all(w)?;
        for map in all.iter().filter(|m| m.from == "the campaigns") {
            for ((skin, side), area) in &map.skins {
                let used = sides.entry(skin.clone()).or_default();
                *used.0.entry(side).or_default() += area;
                used.1.insert(&map.name);
                if let Some(to) = known.get_mut(skin).filter(|_| on.is_empty() || on == *side) {
                    *to += area;
                }
            }
        }
        known.extend(own.keys().map(|n| (n.clone(), f32::INFINITY)));
        let asked: Vec<String> = ask
            .get("names")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|n| Some(n.as_str()?.to_ascii_lowercase()))
            .collect();
        let missing: Vec<&String> = asked
            .iter()
            .filter(|n| !known.contains_key(*n) && !skies.contains(n))
            .collect();
        let mut names: Vec<String> = if !asked.is_empty() {
            asked.clone()
        } else if on == "sky" {
            skies
        } else {
            let mut rows: Vec<_> = known
                .into_iter()
                .filter(|(_, area)| on.is_empty() || *area > 0.0)
                .collect();
            rows.sort_by(|a, b| b.1.total_cmp(&a.1));
            rows.into_iter().map(|r| r.0).collect()
        };
        names.retain(|n| n.contains(&search));
        let total = names.len();
        let page = ask.get("page").and_then(Value::as_u64).unwrap_or(1).max(1) as usize;
        let names: Vec<String> = names
            .into_iter()
            .skip((page - 1).saturating_mul(PAGE))
            .take(PAGE)
            .collect();
        let job = json!({
            "do": "textures",
            "game": w.game,
            "names": names,
            "files": names.iter().filter_map(|n| own.get(n)).collect::<Vec<_>>(),
        });
        let mut out = apart::run(&job, READ_SECONDS, cancel)?;
        let rows = out.get_mut("textures").and_then(Value::as_array_mut);
        for row in rows.into_iter().flatten().filter_map(Value::as_object_mut) {
            let name = row
                .get("texture")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if let Some((areas, maps)) = sides.get(name) {
                let most = areas.iter().max_by(|a, b| a.1.total_cmp(b.1));
                let (on, maps) = (json!(most.map(|m| m.0)), json!(maps.len()));
                row.insert("mostly_on".into(), on);
                row.insert("stock_maps".into(), maps);
            }
        }
        let out = with(out, "found", json!(total));
        let out = with(out, "page", json!(page));
        let out = with(out, "pages", json!(total.div_ceil(PAGE)));
        Ok(if missing.is_empty() {
            out
        } else {
            with(out, "unknown", json!(missing))
        })
    }

    pub fn list(&self, w: &Workspace) -> Result<Value, String> {
        let all = self.all(w)?;
        let moods = moods(w.game()?)?;
        let maps: Vec<Value> = all
            .iter()
            .map(|m| {
                let set = |key: &str| moods.get(&(key.to_owned(), m.name.clone()));
                json!({
                    "map": m.name,
                    "music": set("SETMAPBGM"),
                    "sky": set("SETMAPSKY"),
                    "from": m.from,
                    "size": round(m.size),
                    "triangles": m.triangles,
                    "enemies": m.enemies(),
                    "things": m.things.values().map(|v| v.0).sum::<usize>(),
                })
            })
            .collect();
        Ok(json!({
            "maps": maps,
            "note": "Read from the player's own copy of the game. Study and measure these maps, but do not copy their geometry or files into a mod.",
        }))
    }

    pub fn entities(&self, w: &Workspace, search: &str) -> Result<Value, String> {
        let search = search.to_lowercase();
        let all = self.all(w)?;
        let mut kinds: BTreeMap<(&str, &str), Seen> = BTreeMap::new();
        for map in all.iter() {
            for ((spec, kind), (count, keys)) in &map.things {
                let seen = kinds.entry((spec, kind)).or_default();
                seen.0 += count;
                seen.1.push(&map.name);
                seen.2.extend(keys.iter().map(String::as_str));
            }
        }
        if search.is_empty() {
            let mut groups: BTreeMap<&str, Vec<String>> = BTreeMap::new();
            for ((spec, kind), (count, ..)) in &kinds {
                let name = format!("{kind} {count}");
                groups.entry(group(spec, kind)).or_default().push(name);
            }
            let groups: BTreeMap<_, _> = groups.iter().map(|(g, n)| (g, n.join(", "))).collect();
            return Ok(json!({
                "types": groups,
                "note": "Each type with the number of times the stock maps place it. Give search, such as enemy or gun_shotgun, for health, settings and example maps.",
            }));
        }
        let health = |kind: &str| {
            gamedata::keys()
                .find(|k| k.section == kind && k.key == "health")
                .map(|k| k.vanilla)
        };
        let rows: Vec<Value> = kinds
            .iter()
            .filter(|((spec, kind), _)| {
                format!("{} {spec} {kind}", group(spec, kind)).contains(&search)
            })
            .map(|((spec, kind), (count, maps, keys))| {
                let row = json!({
                    "type": kind,
                    "as": spec,
                    "group": group(spec, kind),
                    "placed": count,
                    "maps": maps.len(),
                    "for_example": maps.iter().take(3).collect::<Vec<_>>(),
                    "settings": keys,
                });
                let row = match health(kind) {
                    Some(health) => with(row, "health", json!(health)),
                    None => row,
                };
                let row = match AMMUNITION.iter().find(|a| a.0 == *kind) {
                    Some((_, fires, rounds, each)) => with(
                        row,
                        "gives",
                        json!({"ammunition": fires, "rounds": rounds, "damage_of_each": each}),
                    ),
                    None => row,
                };
                let row = match nxmap::given(kind) {
                    Some((what, much)) => with(row, "gives", json!({what: much})),
                    None => row,
                };
                let plain = !matches!(group(spec, kind), "mover" | "area" | "other");
                if nxmap::UNSEEN.contains(kind) {
                    with(row, "note", json!(UNSEEN))
                } else if let Some(does) = docs::about(kind) {
                    with(row, "does", json!(does))
                } else if plain || docs::mentions(kind) {
                    row
                } else {
                    with(row, "note", json!(UNEXPLAINED))
                }
            })
            .collect();
        Ok(json!({
            "types": rows,
            "note": "Counted in the player's own stock maps, so a type the game knows but never places is missing. A plan names a type as kind. The settings are the attributes that stock maps change on it.",
        }))
    }

    pub fn describe(
        &self,
        w: &Workspace,
        id: &str,
        name: &str,
        ask: &Value,
        cancel: &AtomicBool,
    ) -> Result<Value, String> {
        let at = ask.get("at").and_then(Value::as_array).map(|n| {
            let mut at = [0.0; 3];
            for (to, from) in at.iter_mut().zip(n) {
                *to = from.as_f64().unwrap_or_default() as f32;
            }
            at
        });
        let search = ask
            .get("search")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let (path, folder) = if id.is_empty() {
            (stock(w, name)?, short(name))
        } else {
            let summary = w.summary(id)?;
            let folder = summary
                .maps
                .iter()
                .find(|(m, _)| *m == name)
                .map_or_else(|| format!("maps/map_{name}"), |(_, dir)| dir.clone());
            (own(w, id, &folder)?, folder)
        };
        if at.is_some_and(|at| at.iter().any(|n| n.is_nan() || n.abs() >= REACH)) {
            return Err("at is far outside every level.".into());
        }
        let job = json!({"do": "describe", "map": path, "folder": folder, "at": at, "radius": ask.get("radius"), "search": search.to_lowercase(), "game": w.game});
        let out = apart::run(&job, READ_SECONDS, cancel)?;
        Ok(with(out, "map", json!(short(name))))
    }
}

fn own(w: &Workspace, id: &str, folder: &str) -> Result<PathBuf, String> {
    let wanted = format!("{folder}/map.mdx4");
    if !w
        .files(id)?
        .iter()
        .any(|(f, _)| f.eq_ignore_ascii_case(&wanted))
    {
        return Err(format!("{wanted} is not there. Make it with build_map."));
    }
    Ok(w.dir(id)?.join(folder))
}

fn stock(w: &Workspace, name: &str) -> Result<PathBuf, String> {
    let wanted = short(name);
    let mut all = nxmap::stock_maps(w.game()?)?.into_iter();
    let found = all.find(|m| short(&m.name) == wanted);
    found.map(|m| m.path).ok_or_else(|| {
        format!("There is no map called {name:.40}. Call list_stock_maps for the game's own maps. For a map of a mod, give the id of the mod.")
    })
}

pub fn installed(w: &Workspace, id: &str, name: &str) -> Result<PathBuf, String> {
    let summary = w.installed(id)?;
    let Some((_, folder)) = summary.maps.iter().find(|(m, _)| m == name) else {
        return stock(w, name);
    };
    let path = w.mods()?.join(id).join(folder);
    let whole = plain_file(&path.join("map.mdx4")).is_some();
    let missing = || {
        format!(
            "The installed copy of {id} has no map {name}. Make it with build_map, then call install_mod."
        )
    };
    whole.then_some(path).ok_or_else(missing)
}

fn own_textures(w: &Workspace, id: &str) -> Result<BTreeMap<String, PathBuf>, String> {
    if id.is_empty() {
        return Ok(BTreeMap::new());
    }
    let dir = w.dir(id)?;
    let mut out = BTreeMap::new();
    for (path, _) in w.files(id).unwrap_or_default() {
        let mut parts = path.rsplit('/');
        let name = parts.next().and_then(|f| f.strip_suffix(".png"));
        let folder = parts.next().unwrap_or_default();
        if let Some(name) = name.filter(|n| !n.starts_with("lmap"))
            && (folder == "mapskin" || folder.starts_with("map_"))
        {
            out.insert(name.to_ascii_lowercase(), dir.join(&path));
        }
    }
    Ok(out)
}

pub fn sounds(w: &Workspace, search: &str) -> Result<Value, String> {
    let search = search.to_lowercase();
    let mut found: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    nxmap::stock_files(w.game()?, |path, _| {
        let mut parts = path.rsplit('/');
        let file = parts.next().unwrap_or_default();
        let name = file.rsplit_once('.').map_or(file, |f| f.0);
        let (kind, name) = match (parts.next(), parts.next()) {
            (Some("sound" | "sound_glob" | "sound_dyn"), _) => ("sounds", name),
            (Some("bgm"), _) => ("music", name),
            (Some(sky), Some("sky")) => ("skies", sky),
            _ => return,
        };
        if name.contains(&search) {
            found.entry(kind).or_default().insert(name.to_owned());
        }
    })?;
    let lists: BTreeMap<&str, String> = found
        .iter()
        .map(|(kind, names)| {
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            (*kind, names.join(", "))
        })
        .collect();
    Ok(json!({
        "found": lists,
        "how_to_use": {
            "sounds": "In a plan: {\"kind\": \"trigsound\", \"at\": [x, y, z], \"tag\": 5, \"set\": {\"wname\": \"door5\"}} plays the sound there when something sends 5. A sound of your own is a .wav file in the folder assets/data3/sound_dyn of the mod, under a new name.",
            "music": "In mod.txt, in the section [map <name>]: bgm = <name>, or bgm = @music/<name> for your own music/<name>.ogg.",
            "skies": "In mod.txt, in the section [map <name>]: sky = <name>. show_textures with on sky shows them. Your own: sky = @sky/<name>, with six square pictures sky_up, sky_dn, sky_rt, sky_lt, sky_bk and sky_ft.png in sky/<name>/.",
        },
    }))
}

fn told(w: &Workspace, id: &str, folder: &str) -> BTreeSet<i64> {
    let named = w.summary(id).ok();
    let named = named.and_then(|s| s.maps.into_iter().find(|(_, dir)| dir == folder));
    let map = named.map_or_else(|| folder.replacen("maps/map_", "", 1), |(map, _)| map);
    let files = w.files(id).unwrap_or_default().into_iter();
    let read = |file: String| Some((String::from_utf8(w.read(id, &file).ok()?).ok()?, file));
    let scripts = files.map(|f| f.0).filter(|f| f.ends_with(".luau"));
    let scripts: Vec<(String, String)> = scripts.filter_map(read).collect();
    let scripts = scripts
        .iter()
        .map(|(text, file)| (file.as_str(), text.as_str()));
    nxmap::told_in(&scripts.collect::<Vec<_>>(), &map)
}

pub fn check(w: &Workspace, id: &str, folder: &str, cancel: &AtomicBool) -> Result<Value, String> {
    let job = json!({
        "do": "check",
        "map": own(w, id, folder)?,
        "folder": folder,
        "game": w.game,
        "sounds": own_sounds(w, id),
        "told": told(w, id, folder),
    });
    let mut out = apart::run(&job, READ_SECONDS, cancel)?;
    if let Some(problems) = out.get_mut("problems").and_then(Value::as_array_mut) {
        find_textures(problems, folder, &own_textures(w, id)?);
    }
    Ok(out)
}

fn find_textures(problems: &mut Vec<Value>, folder: &str, own: &BTreeMap<String, PathBuf>) {
    problems.retain_mut(|line| {
        let told = line.as_str().unwrap_or_default();
        let name = told
            .split_once("no texture called ")
            .and_then(|t| t.1.split(':').next())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let Some(file) = own.get(&name) else {
            return true;
        };
        if file.parent().is_some_and(|p| p.ends_with("mapskin")) {
            return false;
        }
        *line = json!(format!(
            "{folder}: {name}.png lies in the folder of another map, where the game does not look. Write it to mapskin/ or to {folder}."
        ));
        true
    });
}

fn sound(path: &str) -> Option<&str> {
    let (folder, file) = path.rsplit_once('/')?;
    let folder = folder.rsplit('/').next()?;
    matches!(folder, "sound" | "sound_glob" | "sound_dyn")
        .then(|| file.rsplit_once('.').map_or(file, |f| f.0))
}

fn own_sounds(w: &Workspace, id: &str) -> Vec<String> {
    let files = w.files(id).unwrap_or_default();
    let names = files.iter().filter_map(|(path, _)| sound(path));
    names.map(str::to_owned).collect()
}

fn unheard(job: &Value, map: &Map) -> Vec<String> {
    let mut left: BTreeMap<String, Vec3> = map
        .zones
        .iter()
        .filter(|z| z.kind == "trigsound")
        .map(|z| (z.text("wname").to_ascii_lowercase(), z.at))
        .collect();
    let game = job.get("game").and_then(Value::as_str);
    let Some(game) = game.filter(|_| !left.is_empty()) else {
        return Vec::new();
    };
    let own = job.get("sounds").and_then(Value::as_array);
    for name in own.into_iter().flatten().filter_map(Value::as_str) {
        left.remove(&name.to_ascii_lowercase());
    }
    let mut any = false;
    let listed = nxmap::stock_files(Path::new(game), |path, _| {
        if let Some(name) = sound(path) {
            any = true;
            left.remove(&name.to_ascii_lowercase());
        }
    });
    if listed.is_err() || !any {
        return Vec::new();
    }
    left.iter()
        .map(|(name, at)| {
            let at = round(*at);
            format!("no sound is called {name}, so the trigsound at {at:?} plays nothing. list_sounds has the names")
        })
        .collect()
}

fn read(job: &Value) -> Result<Map, String> {
    let words = |name: &str| job.get(name).and_then(Value::as_str).unwrap_or_default();
    let (path, folder) = (words("map"), words("folder"));
    nxmap::read_map(Path::new(path)).map_err(|e| format!("{folder}: {}", e.replace(path, folder)))
}

fn found(job: &Value, map: &Map, buried: Vec<Problem>) -> Value {
    let folder = job
        .get("folder")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let told = job.get("told").and_then(Value::as_array);
    let told = told.into_iter().flatten().filter_map(Value::as_i64);
    let mut all = nxmap::check_told(map, &told.collect());
    all.extend(buried);
    let game = job.get("game").and_then(Value::as_str);
    if let Some(Ok(textures)) = game.map(|g| nxmap::stock_textures(Path::new(g)))
        && !textures.is_empty()
    {
        all.extend(nxmap::check_textures(map, &textures));
    }
    let lines = |weight: Weight| -> Vec<String> {
        all.iter()
            .filter(|p| p.weight == weight)
            .map(|p| {
                let place =
                    p.at.map_or(String::new(), |at| format!(" at {:?}", round(at)));
                format!("{folder}: {}{place}", p.message)
            })
            .take(200)
            .collect()
    };
    let mut warnings = lines(Weight::Warning);
    let silent = unheard(job, map).into_iter();
    warnings.extend(silent.map(|line| format!("{folder}: {line}")));
    json!({"problems": lines(Weight::Error), "warnings": warnings})
}

fn moods(game: &Path) -> Result<BTreeMap<(String, String), String>, String> {
    let mut out = BTreeMap::new();
    nxmap::stock_files(game, |path, data| {
        if let Some(Ok(text)) = path.ends_with(".script").then(data) {
            let text = String::from_utf8_lossy(&text);
            out.extend(text.lines().filter_map(setting));
        }
    })?;
    Ok(out)
}

fn setting(line: &str) -> Option<((String, String), String)> {
    let mut words = line.split_ascii_whitespace();
    let key = words.next()?.to_ascii_uppercase();
    let map = words.next()?.to_ascii_lowercase();
    let value = words.next()?.trim_matches('"');
    matches!(key.as_str(), "SETMAPBGM" | "SETMAPSKY").then(|| ((key, map), value.to_owned()))
}

fn glaring(numbers: &Value) -> impl Iterator<Item = String> {
    let rooms = numbers.get("named_rooms").and_then(Value::as_array);
    rooms.into_iter().flatten().filter_map(|row| {
        let light = row.get("floor_light")?.as_f64().filter(|l| *l >= GLARE)?;
        let room = row.get("room")?.as_str()?;
        Some(format!(
            "the floor of room {room} is as bright as it can be: floor_light {light} of 1. More light, coloured light and shadows do not show there. Take power out of its lights, the sky or ambient. The usual value is near 0.64"
        ))
    })
}

fn shaded(job: &Value, map: Map) -> Map {
    let skins: BTreeSet<String> = map
        .surfaces
        .iter()
        .map(|s| s.skin.to_ascii_lowercase())
        .collect();
    let game = job.get("game").and_then(Value::as_str);
    let shades =
        game.and_then(|g| nxmap::stock_shades(Path::new(g), |name| skins.contains(name)).ok());
    map.shaded(&shades.unwrap_or_default())
}

fn brought(job: &Value, out: &Path) -> Result<Vec<String>, String> {
    let map = read(job)?;
    let own = job.get("own").and_then(Value::as_object);
    let skins = map.surfaces.iter().map(|s| &s.skin);
    let skins = skins.chain(map.zones_of("mover").map(|z| &z.skin));
    let skins: BTreeSet<String> = skins.map(|s| s.to_ascii_lowercase()).collect();
    let mut copied = Vec::new();
    for (name, from) in own.into_iter().flatten() {
        let plain = ["_add", "_env"].iter().find_map(|e| name.strip_suffix(e));
        if !skins.contains(name) && !plain.is_some_and(|p| skins.contains(p)) {
            continue;
        }
        let file = format!("{name}.png");
        std::fs::copy(from.as_str().unwrap_or_default(), out.join(&file))
            .map_err(|e| format!("{file}: {e}"))?;
        copied.push(file);
    }
    Ok(copied)
}

pub fn job(job: &Value) -> Result<Value, String> {
    match job.get("do").and_then(Value::as_str) {
        Some("describe") => {
            let map = read(job)?;
            let radius = job.get("radius").and_then(Value::as_u64).unwrap_or(1024);
            let at: Option<Vec<f32>> = job
                .get("at")
                .and_then(Value::as_array)
                .map(|at| at.iter().filter_map(|n| Some(n.as_f64()? as f32)).collect());
            let search = job
                .get("search")
                .and_then(Value::as_str)
                .unwrap_or_default();
            Ok(match at.as_deref() {
                Some([x, y, z]) => place(&map, [*x, *y, *z], radius as f32, search),
                _ if !search.is_empty() => everywhere(&map, search),
                _ => overview(&shaded(job, map)),
            })
        }
        Some("check") => Ok(found(job, &read(job)?, Vec::new())),
        Some("build") => {
            let value = job.get("plan").unwrap_or(&Value::Null);
            let plan = Plan::from_json(value)?;
            let out = job.get("map").and_then(Value::as_str).unwrap_or_default();
            let mut files = nxmap::write_map(&plan, Path::new(out))?;
            files.extend(brought(job, Path::new(out))?);
            let before = job.get("before").and_then(Value::as_str);
            let kept = before
                .and_then(|text| nxmap::rewrite(text, value).ok())
                .unwrap_or_else(|| neat(value, 0));
            std::fs::write(Path::new(out).join(PLAN), kept).map_err(|e| format!("{PLAN}: {e}"))?;
            files.push(PLAN.to_owned());
            let map = nxmap::named(read(job)?, &plan);
            let mut buried = nxmap::geometry(value).problems;
            buried.retain(|p| p.code == "solid-outside");
            let checked = with(found(job, &map, buried), "files", json!(files));
            let numbers = nxmap::measure_rooms(&shaded(job, map), &plan.rooms);
            let mut checked = checked;
            if let Some(Value::Array(warnings)) = checked.get_mut("warnings") {
                warnings.extend(glaring(&numbers).map(Value::String));
            }
            Ok(with(checked, "numbers", numbers))
        }
        Some("textures") => textures::sheet(job),
        Some("pilot") => {
            pilot::WALKING.store(true, Ordering::Relaxed);
            pilot::job(job, &read(job)?)
        }
        _ => Err("There is no such map job.".into()),
    }
}

fn planned(w: &Workspace, id: &str, folder: &str, ask: &Value) -> Result<Value, String> {
    let (plan, change) = (ask.get("plan"), ask.get("change"));
    let change = match (plan, change.and_then(Value::as_object)) {
        (Some(plan), None) => return Ok(plan.clone()),
        (None, Some(change)) => change,
        _ => {
            return Err(
                "Give plan for a new map, or change for a map that was built before.".into(),
            );
        }
    };
    let kept = w
        .read(id, &format!("{folder}/{PLAN}"))
        .map_err(|_| format!("There is no {folder}/{PLAN} to change. Give the whole plan."))?;
    let mut plan: Value =
        serde_json::from_slice(&kept).map_err(|e| format!("{folder}/{PLAN}: {e}"))?;
    let fields = plan
        .as_object_mut()
        .ok_or_else(|| format!("{folder}/{PLAN} is not a plan."))?;
    for (key, value) in change {
        if value.is_null() {
            fields.remove(key);
        } else {
            fields.insert(key.clone(), value.clone());
        }
    }
    Ok(plan)
}

pub fn build(w: &Workspace, id: &str, ask: &Value, cancel: &AtomicBool) -> Result<Value, String> {
    let name = ask.get("map").and_then(Value::as_str).unwrap_or_default();
    if !vfs::map_id_ok(name) {
        return Err("A map name has up to 24 lower case letters, digits and single underscores, and starts with a letter.".into());
    }
    w.dir(id)?;
    let folder = format!("maps/map_{name}");
    let plan = planned(w, id, &folder, ask)?;
    let before = w.read(id, &format!("{folder}/{PLAN}")).ok();
    let before = before.and_then(|text| String::from_utf8(text).ok());
    let bench = w.scratch()?;
    let made = bench.0.join(format!("map_{name}"));
    let job = json!({
        "do": "build",
        "plan": plan,
        "before": before,
        "map": made,
        "folder": folder,
        "game": w.game,
        "own": own_textures(w, id)?,
        "sounds": own_sounds(w, id),
        "told": told(w, id, &folder),
    });
    let done = apart::run(&job, BUILD_SECONDS, cancel)?;
    let part = |name: &str| done.get(name).cloned().unwrap_or_default();
    if part("problems").as_array().is_none_or(|p| !p.is_empty()) {
        return Err(format!(
            "Not written, the map has problems:\n{:#}",
            json!({"problems": part("problems"), "warnings": part("warnings")})
        ));
    }
    let files: Vec<String> = part("files")
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| Some(f.as_str()?.to_owned()))
        .collect();
    w.adopt(id, &folder, &made, &files, &WRITTEN)?;
    let listed = w
        .summary(id)
        .is_ok_and(|s| s.maps.iter().any(|(m, _)| m == name));
    Ok(json!({
        "map": name,
        "files": files.iter().map(|f| format!("{folder}/{f}")).collect::<Vec<_>>(),
        "warnings": part("warnings"),
        "numbers": part("numbers"),
        "next": if listed {
            "Call install_mod, then walk_through with this map. It shows each room and tells whether the exit can be reached.".to_owned()
        } else {
            format!("No campaign of this mod plays {name} yet. Add it to a maps line in mod.txt.")
        },
    }))
}

pub fn plan_fields() -> Value {
    let list = |most: u32, about: &str| json!({"type": "array", "maxItems": most, "items": {"type": "object"}, "description": about});
    let word = |about: &str| json!({"type": "string", "maxLength": 64, "description": about});
    json!({
        "type": "object",
        "required": ["start", "exit", "rooms"],
        "description": "The map. docs/sdk/levels.md explains every key, with its default. Whole plans: examples/two_rooms/plan.json, examples/shapes/plan.json with each shape, examples/shapes/works.json with each mechanism. Positions are [x, y, z] with y up, and angle 0 looks along -z, 90 along -x. The player is 160 high and 64 wide. A shape is min and max, two corners of a box, or corners, a list of [x, z] around it, with bottom and top. Every part can take texture, or floor, wall and ceiling. Rooms, pits and solid parts can also take faces, one entry for a single side by its name, such as {\"north\": {\"texture\": \"tile12\", \"shift\": [right, up], \"scale\": 128, \"turn\": 15, \"fit\": 1, \"glows\": true}}. Set emission from 0 to 400, reflection and roughness from 0 to 100 on a face. A tag is a number that something listens to, and sends is the tag it sets off. Texture names are those describe_map shows.",
        "properties": {
            "texture": word("The texture for every face without one of its own."),
            "floor": word("The texture for floors."),
            "wall": word("The texture for walls."),
            "ceiling": word("The texture for ceilings."),
            "scale": {"type": "number", "description": "Units that one repeat of a texture covers. Default 512."},
            "scales": {"type": "object", "description": "The scale of single textures, such as {\"tile17\": 1024}."},
            "pictures": list(16, "Pictures of the map's own, painted into its folder: name, kind fall (falling water) or spot (a soft pool of light), dark and bright colors from 0 to 1. For addmover pieces."),
            "ambient": {"type": "array", "minItems": 3, "maxItems": 3, "items": {"type": "number"}, "description": "Light that is everywhere, red, green and blue from 0 to 1. Default 0.12 each."},
            "lighting": {"type": "string", "enum": ["off", "old", "normal", "high", "zlightmap", "game", "quarry"], "description": "Choose off for full brightness, old for hard shadows, normal for soft light and reflections or high for finer detail. New Quarry maps use normal. Older maps keep zlightmap, game or quarry. Omit for quarry."},
            "reflections": {"type": "integer", "minimum": 0, "maximum": 100, "default": 25, "description": "Percentage of reflections to keep on dry floors, walls and ceilings with normal or high lighting. Water and glass stay the same."},
            "lightmap": {"type": "integer", "enum": [128, 256, 512, 1024, 2048, 4096], "description": "Size of the picture that holds the baked light. Default 2048 for normal and zlightmap, 4096 for high, 1024 otherwise."},
            "draft": {"type": "boolean", "description": "true bakes a quick, coarser light, for trying things out. Leave it out of the map you hand out."},
            "sky": {"type": "object", "description": "Light from outdoors: light and sun, two colors from 0 to 1, angle of the side where the sun stands, so shadows fall the other way, height of the sun in degrees, soft. Rooms with sky show it."},
            "stream": {"type": "boolean", "description": "Load visible surfaces on the graphics card as you move. New Quarry maps use this."},
            "sectors": {"type": "boolean", "description": "false draws the level in one piece. Leave it out."},
            "compact": {"type": "boolean", "description": "Group nearby surfaces for drawing. New Quarry maps use true. Omit to keep the original grouping."},
            "start": {"type": "object", "description": "Where the player starts: at on the floor, angle."},
            "exit": {"type": "object", "description": "The way out. kind button: at, angle, label, and tag if it stays locked until something sends that tag; it goes on the wall behind at and faces along angle. kind zone: min, max. kind tag: tag, and the level ends when something sends it."},
            "rooms": list(400, "Spaces of air: name, a shape, and sky, the height above the floor from which walls and ceiling show the sky. Leave a gap between rooms and join them with corridors or doors."),
            "pits": list(400, "Holes in a floor: a shape whose top overlaps the room."),
            "tunnels": list(200, "Bent passages: points along the floor, width, height."),
            "corridors": list(400, "Open passages between two rooms: from and to are room names, width, height, across to move it sideways to an x or z, step, slope for a ramp, arch, frame. Different floor heights become stairs."),
            "doors": list(400, "Passages with a door: the keys of a corridor, and kind such as closedoor, usedoor, swingdoor, keydoor_red or energydoor, opens as up, down or side, leaves 1 or 2, hinge, panel for the door's texture, thickness, seconds, tag, and light from 0 to 1, because lamps do not change a door. A tag locks an energydoor or a destpathvator_trig, no other door."),
            "windows": list(400, "Openings with a pane that breaks: the keys of a corridor, sill for the height above the floor, glass for its texture, or none."),
            "stairs": list(400, "Steps inside a room: from the foot, to the top edge, width, step."),
            "ramps": list(400, "Slopes inside a room: from the foot, to the top edge, width, thickness."),
            "blocks": list(2000, "Solid pieces inside a room, such as ledges and cover: a shape, turn in degrees."),
            "walls": list(1000, "Walls inside a room at any angle: from, to, height, thickness, openings as a list of at, width, height, sill, arch."),
            "pillars": list(1000, "Round pillars and cones: at, height, radius, top for the radius at the top, sides, turn."),
            "hulls": list(1000, "Straight-sided solids such as rocks: points, 4 to 64 corners, and flat, true when the points are no whole numbers."),
            "props": list(1000, "Furniture that stands in the way: kind as crate, barrel, table, bench, shelf, couch, console, rail, pipe, beam or lamp, at, angle, size, texture, edge."),
            "trims": list(1000, "Raised strips along the walls of a room: room, at for the height, height, depth."),
            "surfaces": list(2000, "Another texture for the faces inside a box: min, max, side any, floor, wall or ceiling, texture, spec, which is \"unlit\" for a glowing face or \"nocol\" for a passable one, scale. The player climbs walls with the texture ladderwall."),
            "lights": list(1000, "Lights: at, color with red, green and blue from 0 to 1, radius, size for soft shadows, power, lamp for a glowing panel above it, facing true for less light on faces turned away from it, only with lighting zlightmap. Use shaft to show the beam."),
            "actors": list(3000, "Enemies, weapons, items, switches and scenery: kind from list_entities, at on the floor, angle, lift above the floor, tag, sends, skill, link to the name of a mover, set for other settings."),
            "movers": list(500, "Parts that move, break or block: kind from list_entities, a shape, or parts with blocks, ramps, walls, pillars, hulls, props or stairs, texture, path as a list of by, turn, seconds and wait, pivot, angle, axis, name, link, tag, sends, set."),
            "editor": {"type": "object", "description": "Notes of a level editor, such as groups and cameras, up to 256 KiB. The build ignores them. A row of a list can hold an editor of its own, up to 4 KiB. Leave them as they are."},
            "triggers": list(1000, "Areas that do something: kind such as trig, secret, topwater, lava or telezone, min, max, tag, sends, set."),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use nxmap::{Surface, Vertex};

    fn room() -> Map {
        let mut map = Map::default();
        let faces: [([usize; 3], f32, &str); 6] = [
            ([0, 2, 1], 0.0, "ground"),
            ([0, 1, 2], 300.0, "roof"),
            ([1, 0, 2], 0.0, "north"),
            ([0, 1, 2], 400.0, "south"),
            ([2, 1, 0], 0.0, "west"),
            ([1, 2, 0], 200.0, "east"),
        ];
        let fixed = [1, 1, 2, 2, 0, 0];
        for (([a, b, _], level, skin), axis) in faces.into_iter().zip(fixed) {
            let first = map.mesh.triangles.len() as u32;
            let base = map.mesh.vertices.len() as u32;
            let (u, v) = if axis == a { (b, 2) } else { (a, b) };
            let (u, v) = if u == axis || v == axis {
                (0, if axis == 2 { 1 } else { 2 })
            } else {
                (u, v)
            };
            for (s, t) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                let size = [200.0, 300.0, 400.0];
                let mut at = [0.0; 3];
                for (n, part) in [(u, s), (v, t)] {
                    if let (Some(to), Some(size)) = (at.get_mut(n), size.get(n)) {
                        *to = part * size;
                    }
                }
                if let Some(to) = at.get_mut(axis) {
                    *to = level;
                }
                map.mesh.vertices.push(Vertex {
                    at,
                    uv: [0.0; 2],
                    light_uv: [0.5; 2],
                    color: [255; 4],
                });
            }
            let middle = [100.0, 150.0, 200.0];
            for corners in [[0, 1, 2], [0, 2, 3]] {
                let corners = corners.map(|n| base + n);
                map.mesh.triangles.push(corners);
                let last = map.mesh.triangles.len() - 1;
                let inwards = front(&map.mesh, last)
                    .is_some_and(|([a, ..], _, normal)| dot(normal, less(middle, a)) > 0.0);
                if let (false, Some(t)) = (inwards, map.mesh.triangles.last_mut()) {
                    t.swap(1, 2);
                }
            }
            map.surfaces.push(Surface {
                skin: skin.into(),
                spec: "none".into(),
                first,
                count: 2,
                ..Surface::default()
            });
        }
        map
    }

    #[test]
    fn describes_a_place_in_a_plain_room() {
        let told = place(&room(), [50.0, 100.0, 300.0], 500.0, "");
        let is =
            |path: &str, wanted: Value| assert_eq!(told.pointer(path), Some(&wanted), "{path}");
        is("/in_the_level", json!(true));
        is("/room_height", json!(300));
        is("/floor_below", json!({"after": 100, "texture": "ground"}));
        is("/ceiling_above", json!({"after": 200, "texture": "roof"}));
        for (n, wall, after) in [
            (0, "north", 300),
            (2, "west", 50),
            (4, "south", 100),
            (6, "east", 150),
        ] {
            is(&format!("/around/{n}/texture"), json!(wall));
            is(&format!("/around/{n}/wall_after"), json!(after));
        }
        let outside = place(&room(), [500.0, 100.0, 300.0], 500.0, "");
        assert_eq!(outside.get("in_the_level"), Some(&json!(false)));
    }

    #[test]
    fn reads_the_music_and_the_sky_of_a_map() {
        let read = |line| setting(line).map(|((key, map), value)| [key, map, value]);
        let music = read("SETMAPBGM  E1M2  \"slow\" rem the first").unwrap_or_default();
        assert_eq!(music, ["SETMAPBGM", "e1m2", "slow"]);
        assert!(read("rem SETMAPBGM e1m2 \"loud\"").is_none());
        assert!(read("ADDMAP e1m2 e1m3").is_none());
    }

    #[test]
    fn warns_of_a_room_without_shades() {
        let numbers = json!({"named_rooms": [
            {"room": "yard", "floor_light": 0.99},
            {"room": "hall", "floor_light": 0.64},
            {"room": "gap", "floor_light": null},
        ]});
        let told: Vec<String> = glaring(&numbers).collect();
        assert!(
            matches!(told.as_slice(), [one] if one.contains("yard")),
            "{told:?}"
        );
    }

    #[test]
    fn a_texture_in_mapskin_is_found_by_every_map() {
        let own = [
            ("glass", "demo/mapskin/glass.png"),
            ("rust", "demo/maps/map_b/rust.png"),
        ];
        let own = own.map(|(name, file)| (name.to_owned(), PathBuf::from(file)));
        let line = |name: &str| json!(format!("maps/map_a: no texture called {name}: not here"));
        let mut told = vec![line("Glass"), line("rust"), line("gone"), json!("a hole")];
        find_textures(&mut told, "maps/map_a", &own.into());
        assert_eq!(told.len(), 3, "{told:?}");
        assert!(
            told.iter()
                .any(|l| l.to_string().contains("Write it to mapskin/"))
        );
        assert!(told.contains(&line("gone")) && told.contains(&json!("a hole")));
    }

    #[test]
    fn the_plan_fields_are_the_keys_that_a_plan_takes() {
        let plan = json!({
            "start": {"at": [0, 0, 0]},
            "exit": {"kind": "tag", "tag": 1},
            "rooms": [],
            "no_such_key": 1
        });
        let told = Plan::from_json(&plan).err().unwrap_or_default();
        let keys = told.split_once("it takes ").map_or("", |t| t.1);
        let taken: BTreeSet<&str> = keys.split(", ").collect();
        let fields = plan_fields();
        let shown = fields.get("properties").and_then(Value::as_object);
        let shown = shown.into_iter().flatten().map(|(k, _)| k.as_str());
        assert_eq!(shown.collect::<BTreeSet<_>>(), taken);
    }

    #[test]
    fn a_facing_is_an_angle_from_minus_z() {
        let turned = |half: f32| Zone {
            turn: [0.0, half.to_radians().sin(), 0.0, half.to_radians().cos()],
            ..Zone::default()
        };
        assert_eq!(
            [0.0, 45.0, 90.0, -45.0].map(|h| facing(&turned(h))),
            [0, 90, 180, -90]
        );
    }
}
