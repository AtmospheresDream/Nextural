use super::fresh::{self, Fresh};
use super::papers::{self, Papers};
use super::share::Share;
use super::survey::{Ask, Seen, Survey};
use super::{Part, flat, map_sheet, sample, work};
use crate::commands::Do;
use crate::desk::{Desk, Kind, Page};
use crate::doc::disk;
use crate::doc::manifest::{self, Episode, Manifest};
use crate::files::{self, Files};
use crate::keys;
use crate::live;
use crate::look::{Theme, Tint, rgb, view};
use crate::make;
use crate::paint::stage::{Corner, Line, Mesh, PEN, Pen, moved};
use crate::paint::{Area, area};
use crate::plan::Place;
use crate::ui::{List, Sheet, Side, Ui};
use crate::view::go;
use crate::window::{Button, Shape, Want, clock};
use nextural_publish::Site;
use nxmap::Weight;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const PAGE: usize = 0;
pub const SIDE: usize = 1;
const LOOK: Duration = Duration::from_millis(300);
const HEAD: f32 = 26.0;
const LINE: f32 = 26.0;
pub const INSIDE: Tint = rgb(0x17_19_19);
const FAR: f32 = 26.0;

#[derive(Clone, Debug)]
pub struct Trip {
    pub file: String,
    pub place: Option<Place>,
    pub at: Option<[f64; 3]>,
}

pub struct Shared {
    pub chosen: Option<String>,
    pub chosen_id: Option<String>,
    pub trip: Option<Trip>,
    pub high: f32,
    pub part: f32,
    pub site: Site,
    pub films: bool,
    pub author: String,
}

impl Shared {
    pub(super) fn selected(&self, desk: &Desk) -> Option<usize> {
        desk.doc
            .row_index(self.chosen.as_deref()?, self.chosen_id.as_deref())
    }
}

impl Default for Shared {
    fn default() -> Self {
        Shared {
            chosen: None,
            chosen_id: None,
            trip: None,
            high: 170.0,
            part: 0.667,
            site: Site::default(),
            films: false,
            author: String::new(),
        }
    }
}

struct Spot {
    file: String,
    map: usize,
    head: String,
    off: [f64; 2],
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Entry {
    Episode(usize),
    Map(usize, usize),
    Ending,
    Spare,
}

#[derive(Clone, Copy, PartialEq)]
enum Cell {
    Title,
    File,
    Music,
    Sky,
    Script,
    Enemies,
    Doors,
    Check,
}

struct Drawn {
    seen: Arc<Seen>,
    theme: Theme,
    lines: Mesh,
    fill: Mesh,
}

#[derive(Default)]
pub struct Campaign {
    survey: Survey,
    drawn: HashMap<String, Drawn>,
    last: Option<Instant>,
    place: Option<flat::Place>,
    fitted: (usize, [f32; 2]),
    order: Vec<String>,
    moved: bool,
    pick: Option<(String, String, bool)>,
    checked: String,
    says: bool,
    asked: bool,
    per: f64,
    fresh: Fresh,
    papers: Papers,
    share: Share,
    adds: bool,
    used: f32,
}

pub fn write(desk: &mut Desk, words: &str, change: impl FnOnce(&str) -> String) -> bool {
    write_on(desk, words, false, change)
}

fn write_on(
    desk: &mut Desk,
    words: &str,
    goes_on: bool,
    change: impl FnOnce(&str) -> String,
) -> bool {
    let done = desk.doc.text(disk::MANIFEST).and_then(|text| {
        let text = text.ok_or("There is no mod.txt here yet.")?;
        desk.doc.put_manifest(words, goes_on, &change(&text))
    });
    if let Err(why) = &done {
        desk.say(why);
    }
    done.is_ok()
}

fn arrange(desk: &mut Desk, words: &str, change: impl FnOnce(&mut Vec<Episode>)) -> bool {
    let mut order = desk.doc.manifest().episodes.clone();
    change(&mut order);
    order.retain(|e| !e.maps.is_empty());
    write(desk, words, |text| manifest::arrange(text, &order))
}

fn place_of(order: &[Episode], id: &str) -> Option<(usize, usize)> {
    let spot = |(i, e): (usize, &Episode)| Some((i, e.maps.iter().position(|m| m == id)?));
    order.iter().enumerate().find_map(spot)
}

pub fn shift(order: &mut [Episode], id: &str, down: bool) {
    let Some((e, i)) = place_of(order, id) else {
        if let Some(last) = order.last_mut() {
            last.maps.push(id.into());
        }
        return;
    };
    let last = order[e].maps.len() - 1;
    let to = match (down, i) {
        (false, 0) if e == 0 => return,
        (true, i) if i == last && e + 1 == order.len() => return,
        (false, 0) => (e - 1, order[e - 1].maps.len()),
        (true, i) if i == last => (e + 1, 0),
        (false, i) => (e, i - 1),
        (true, i) => (e, i + 1),
    };
    let map = order[e].maps.remove(i);
    order[to.0].maps.insert(to.1, map);
}

fn follow(order: &mut [Episode], id: &str, next: &str) {
    if id == next {
        return;
    }
    if let Some((e, i)) = place_of(order, next) {
        order[e].maps.remove(i);
    }
    if let Some((e, i)) = place_of(order, id) {
        order[e].maps.insert(i + 1, next.into());
    }
}

fn split(order: &mut Vec<Episode>, id: &str) {
    if let Some((e, i)) = place_of(order, id).filter(|p| p.1 > 0) {
        let maps = order[e].maps.split_off(i);
        let title = format!("Episode {}", order.len() + 1);
        let taken = |id: &str| order.iter().any(|e| e.id == id);
        let id = manifest::local_id(&title, &taken);
        order.insert(e + 1, Episode { id, title, maps });
    }
}

fn join(order: &mut Vec<Episode>, id: &str) {
    if let Some((e, _)) = place_of(order, id).filter(|p| p.0 > 0) {
        let maps = order.remove(e).maps;
        order[e - 1].maps.extend(maps);
    }
}

fn lines(manifest: &Manifest) -> Vec<Entry> {
    let at = |id: &String| manifest.maps.iter().position(|m| m.id == *id);
    let mut out = vec![];
    let mut number = 0;
    for (e, episode) in manifest.episodes.iter().enumerate() {
        out.push(Entry::Episode(e));
        for id in &episode.maps {
            number += 1;
            out.extend(at(id).map(|m| Entry::Map(m, number)));
        }
        out.push(Entry::Ending);
    }
    let spare: Vec<Entry> = manifest
        .maps
        .iter()
        .enumerate()
        .filter(|(_, m)| place_of(&manifest.episodes, &m.id).is_none())
        .map(|(i, _)| Entry::Map(i, 0))
        .collect();
    if !spare.is_empty() {
        out.push(Entry::Spare);
        out.extend(spare);
    }
    out
}

impl Campaign {
    fn asks(&mut self, ui: &mut Ui, desk: &mut Desk) {
        let files: Vec<String> = desk.doc.maps().map(|m| m.1.to_owned()).collect();
        if self.survey.take(&files) {
            ui.again();
            let all = self.survey.seen.values().flat_map(|s| s.kinds.clone());
            self.papers.kinds = all.collect();
            if !self.survey.is_busy() {
                self.checked = clock();
            }
        }
        if self.says && self.asked && !self.survey.is_busy() {
            (self.says, self.asked) = (false, false);
            let bad = |f: &&String| self.survey.seen.get(*f).is_some_and(|s| s.is_bad());
            let bad = files.iter().filter(bad).count();
            let warns = |f: &&String| {
                self.survey
                    .seen
                    .get(*f)
                    .is_some_and(|s| !s.problems.is_empty())
            };
            let warns = files.iter().filter(warns).count();
            desk.say(&match (files.len(), bad) {
                (1, 0) if warns == 0 => "The map can be played".into(),
                (1, 0) => "The map has a warning".into(),
                (1, _) => "The map has a fault".into(),
                (n, 0) if warns == 0 => format!("{n} maps checked, all can be played"),
                (n, 0) if warns == 1 => format!("{n} maps checked, one has a warning"),
                (n, 0) => format!("{n} maps checked, {warns} have warnings"),
                (n, 1) => format!("{n} maps checked, one has a fault"),
                (n, bad) => format!("{n} maps checked, {bad} have faults"),
            });
        }
        if desk.page == Page::Map && !self.says {
            return;
        }
        let rest = self.last.map_or(LOOK, |t| t.elapsed());
        if rest < LOOK {
            ui.wake_in(LOOK - rest);
            return;
        }
        self.last = Some(Instant::now());
        for file in files {
            let plan = desk.doc.plan_in(&file);
            let own = plan
                .as_ref()
                .map(|p| live::own_textures(desk.doc.folder(), desk.doc.gone(), &file, p));
            let ask = Ask {
                own: own.unwrap_or_default(),
                sent: desk.script.code.sent_on(&desk.doc, &file),
                file,
                plan,
            };
            self.survey.ask(ask, desk.game.as_ref());
        }
        self.asked = self.says;
        if self.says {
            ui.again();
        }
    }

    fn travels(&self, desk: &mut Desk) {
        let Some(trip) = desk.campaign.trip.clone() else {
            return;
        };
        if desk.doc.map() != Some(trip.file.as_str()) {
            desk.campaign.trip = None;
        } else if desk.live.is_fresh(&desk.doc) {
            desk.campaign.trip = None;
            let place = trip.place.map(|p| Place { part: None, ..p });
            let place = place.filter(|p| *p != Place::PLAN && desk.doc.row(p).is_some());
            if let Some(place) = place {
                desk.doc.choose(&[place]);
            }
            if !place.is_some_and(|p| go(desk, &[p]))
                && let Some(at) = trip.at
            {
                crate::view::go_to(desk, at);
            }
        }
    }

    fn spots(&self, ui: &mut Ui, desk: &Desk) -> Vec<Spot> {
        let manifest = desk.doc.manifest();
        let files: Vec<&str> = desk.doc.maps().map(|m| m.1).collect();
        let size = |m: usize| {
            let seen = self.survey.seen.get(files[m]);
            seen.map_or([1024.0; 2], |s| [0, 2].map(|i| s.max[i] - s.min[i]))
        };
        let all = lines(manifest);
        let sizes: Vec<[f64; 2]> = all
            .iter()
            .filter_map(|l| match l {
                Entry::Map(m, _) => Some(size(*m)),
                _ => None,
            })
            .collect();
        let count = sizes.len().max(1) as f64;
        let wide = sizes.iter().map(|s| s[0]).sum::<f64>() / count;
        let gap = (wide * 0.3).max(512.0);
        let mut rows: Vec<Vec<(usize, usize)>> = vec![];
        for line in &all {
            match line {
                Entry::Episode(_) | Entry::Spare => rows.push(vec![]),
                Entry::Map(m, n) => {
                    if let Some(row) = rows.last_mut() {
                        row.push((*m, *n));
                    }
                }
                Entry::Ending => {}
            }
        }
        let mut out = vec![];
        let mut top = 0.0;
        for row in rows {
            let high = row.iter().map(|m| size(m.0)[1]).fold(0.0, f64::max);
            let mut x = 0.0;
            for (m, number) in row {
                let seen = self.survey.seen.get(files[m]);
                let min = seen.map_or([0.0; 3], |s| s.min);
                let [w, h] = size(m);
                let title = &manifest.maps[m].title;
                let head = if number > 0 {
                    format!("{number}  {title}")
                } else {
                    title.clone()
                };
                let words = f64::from(ui.whole(&head) + 20.0) * self.per;
                out.push(Spot {
                    file: files[m].into(),
                    map: m,
                    head,
                    off: [x - min[0], top + (high - h) / 2.0 - min[2]],
                });
                x += (w + gap).max(words);
            }
            top += high + gap;
        }
        out
    }

    fn fit(&mut self, room: Area, spots: &[Spot]) -> flat::Place {
        let mut limits: Option<([f64; 2], [f64; 2])> = None;
        for spot in spots {
            let Some(seen) = self.survey.seen.get(&spot.file) else {
                continue;
            };
            let low = [seen.min[0] + spot.off[0], seen.min[2] + spot.off[1]];
            let high = [seen.max[0] + spot.off[0], seen.max[2] + spot.off[1]];
            let (a, b) = limits.unwrap_or((low, high));
            limits = Some((
                [a[0].min(low[0]), a[1].min(low[1])],
                [b[0].max(high[0]), b[1].max(high[1])],
            ));
        }
        let (low, high) = limits.unwrap_or(([-512.0; 2], [512.0; 2]));
        let across = f64::from(room.w - 190.0).max(100.0) / (high[0] - low[0]).max(1.0);
        let down = f64::from(room.h - 90.0).max(60.0) / (high[1] - low[1]).max(1.0);
        let zoom = across.min(down).clamp(0.002, 0.5);
        let at = [0, 1].map(|i| f64::midpoint(low[i], high[i]));
        flat::Place {
            at: [at[0] + 40.0 / zoom, 0.0, at[1]],
            zoom,
        }
    }

    fn mesh(&mut self, ui: &Ui, file: &str) -> Option<&Drawn> {
        let seen = self.survey.seen.get(file)?;
        let old = self.drawn.get(file);
        let look = ui.look();
        if old.is_none_or(|d| d.theme != look.theme || !Arc::ptr_eq(&d.seen, seen)) {
            let plan = look.plan;
            let (wall, inside) = if plan.filled {
                (plan.wall, plan.room)
            } else {
                (view::ROOM, INSIDE)
            };
            let mut lines = Mesh::lines(&ui.gl).ok()?;
            let mut fill = Mesh::faces(&ui.gl).ok()?;
            let flat = |p: [f32; 3]| [p[0], 0.0, p[2]];
            let all = seen.lines.iter().map(|[a, b]| Line {
                from: flat(*a),
                to: flat(*b),
                tint: wall,
            });
            lines.set_lines(&all.filter(|l| l.from != l.to).collect::<Vec<_>>());
            let ways = seen.ways.iter().filter(|_| plan.filled);
            let all = seen.fill.iter().chain(ways).flatten().map(|p| Corner {
                at: flat(*p),
                from: [0.0; 2],
                tint: inside,
            });
            fill.set_faces(&all.collect::<Vec<_>>());
            let seen = seen.clone();
            let theme = look.theme;
            let new = Drawn {
                seen,
                theme,
                lines,
                fill,
            };
            self.drawn.insert(file.into(), new);
        }
        self.drawn.get(file)
    }

    fn drawing(&mut self, ui: &mut Ui, room: Area, desk: &mut Desk) {
        let kind = Kind::Top;
        let touch = ui.touch("campaign.view", room);
        let mut spots = self.spots(ui, desk);
        let ready = spots
            .iter()
            .filter(|s| self.survey.seen.contains_key(&s.file));
        let ready = ready.count();
        let room_ = [room.w, room.h];
        let order: Vec<String> = desk
            .doc
            .manifest()
            .episodes
            .iter()
            .map(|e| e.maps.join(" "))
            .collect();
        let turned = (self.fitted.1 != room_ || self.order != order) && !self.moved;
        if self.place.is_none() || self.fitted.0 != ready || turned {
            self.moved = false;
            self.per = 0.0;
            for _ in 0..3 {
                spots = self.spots(ui, desk);
                let place = self.fit(room, &spots);
                self.per = 1.0 / place.zoom;
                self.place = Some(place);
            }
            self.fitted = (ready, room_);
            self.order = order;
        }
        let mut place = self.place.unwrap_or(flat::Place {
            at: [0.0; 3],
            zoom: 0.1,
        });
        if matches!(touch.held, Some(Button::Left | Button::Middle)) && touch.by != [0.0; 2] {
            place.at[0] -= f64::from(touch.by[0]) / place.zoom;
            place.at[2] -= f64::from(touch.by[1]) / place.zoom;
            self.moved = true;
            ui.cursor = Shape::Move;
        }
        let wheel = ui.wheel(room);
        if wheel != 0.0 {
            place.zoom(kind, room, ui.mouse, wheel);
            self.moved = true;
        }
        self.place = Some(place);
        let grid = place.grid(kind, room);
        let look = ui.look();
        let plan = look.plan;
        let inks = if plan.filled {
            [look.ink, plan.out_name]
        } else {
            [view::CHOSEN, rgb(0xe8_ec_ee)]
        };
        let port = ui.port(room, plan.rock);
        for spot in &spots {
            let to = moved(&grid, [spot.off[0], 0.0, spot.off[1]]);
            if let Some(drawn) = self.mesh(ui, &spot.file) {
                let count = drawn.fill.count;
                let thick = Pen { wide: 3.0, ..PEN };
                if plan.filled {
                    ui.stage.lines(&port, &to, &drawn.lines, &thick);
                }
                ui.stage.faces(&to, &drawn.fill, 0..count, None, [255; 4]);
                if !plan.filled {
                    ui.stage.lines(&port, &to, &drawn.lines, &PEN);
                }
            }
        }
        ui.paint.clip(room);
        let at = |spot: &Spot, p: [f64; 3]| {
            let p = [p[0] + spot.off[0], 0.0, p[2] + spot.off[1]];
            place.to_view(kind, room, p)
        };
        let mut hit = None;
        let selected = desk.campaign.selected(desk);
        for spot in &spots {
            let Some(seen) = self.survey.seen.get(&spot.file).cloned() else {
                continue;
            };
            let on = selected == Some(spot.map);
            let (a, b) = (at(spot, seen.min), at(spot, seen.max));
            let box_ = area(a[0], a[1], b[0] - a[0], b[1] - a[1]).shrink(-12.0);
            if box_.has(ui.mouse) || area(a[0], a[1] - FAR - 6.0, 200.0, 20.0).has(ui.mouse) {
                hit = Some((
                    spot.file.clone(),
                    desk.doc.manifest().maps[spot.map].id.clone(),
                ));
            }
            self.inside(ui, spot, &seen, &at, room);
            if on && plan.filled {
                ui.paint.ring(box_.shrink(-1.0), 3.0, plan.room);
            }
            if on {
                ui.paint.frame(box_, view::CHOSEN);
            }
            let tint = if on { inks[0] } else { inks[1] };
            ui.say([box_.x + 14.0, box_.y - 19.0], &spot.head, tint);
        }
        self.ways(ui, &spots, desk, &at);
        ui.paint.unclip();
        if touch.press == Some(Button::Left)
            && let Some((file, id)) = hit
        {
            self.pick = Some((file, id, touch.twice));
            ui.again();
        }
        if spots.is_empty() {
            ui.tag(room.middle(), "This mod has no map yet", rgb(0xdf_e3_e5));
        }
    }

    fn inside(
        &self,
        ui: &mut Ui,
        spot: &Spot,
        seen: &Seen,
        at: &dyn Fn(&Spot, [f64; 3]) -> [f32; 2],
        whole: Area,
    ) {
        let plan = ui.look().plan;
        let ink = if plan.filled {
            plan.name
        } else {
            rgb(0x8c_92_95)
        };
        let mut taken: Vec<Area> = vec![];
        for room in seen.rooms.iter().filter(|r| !r.name.is_empty()) {
            let (a, b) = (at(spot, room.min), at(spot, room.max));
            let wide = ui.whole(&room.name);
            if b[0] - a[0] < wide + 6.0 || b[1] - a[1] < 18.0 {
                continue;
            }
            let x = (f32::midpoint(a[0], b[0]) - wide / 2.0).round();
            let y = (f32::midpoint(a[1], b[1]) - 8.0).round();
            let tag = area(x - 3.0, y, wide + 6.0, 16.0);
            let free = |t: &Area| t.cross(&tag).w <= 0.0 || t.cross(&tag).h <= 0.0;
            if whole.has(tag.middle()) && taken.iter().all(free) {
                taken.push(tag);
                ui.say([x, y], &room.name, ink);
            }
        }
        for [min, max] in &seen.doors {
            let (a, b) = (at(spot, *min), at(spot, *max));
            let size = [(b[0] - a[0]).max(3.0), (b[1] - a[1]).max(3.0)];
            let box_ = area(a[0].round(), a[1].round(), size[0], size[1]);
            ui.paint.fill(box_, view::DOOR);
        }
        for enemy in &seen.enemies {
            let [x, y] = at(spot, *enemy).map(f32::round);
            ui.paint.fill(area(x - 2.0, y - 2.0, 4.0, 4.0), view::ENEMY);
        }
        if let Some(start) = seen.start {
            let [x, y] = at(spot, start).map(f32::round);
            ui.paint
                .fill(area(x - 2.0, y - 2.0, 5.0, 5.0), rgb(0xff_ff_ff));
        }
        let worst = seen.worst().filter(|p| p.weight == Weight::Error);
        if let Some(spot_) = worst.and_then(|p| p.at) {
            let [x, y] = at(spot, spot_.map(f64::from)).map(f32::round);
            ui.paint
                .ring(area(x - 9.0, y - 9.0, 19.0, 19.0), 2.0, view::FAULT);
        }
    }

    fn ways(
        &self,
        ui: &mut Ui,
        spots: &[Spot],
        desk: &Desk,
        at: &dyn Fn(&Spot, [f64; 3]) -> [f32; 2],
    ) {
        let manifest = desk.doc.manifest();
        let of = |id: &str| spots.iter().find(|s| manifest.maps[s.map].id == id);
        for episode in &manifest.episodes {
            for (i, id) in episode.maps.iter().enumerate() {
                let Some(spot) = of(id) else { continue };
                let Some(seen) = self.survey.seen.get(&spot.file) else {
                    continue;
                };
                let side = |s: &Seen, x: f64| [x, 0.0, f64::midpoint(s.min[2], s.max[2])];
                let from = at(spot, seen.exit.map_or(side(seen, seen.max[0]), |e| e.0));
                let next = episode.maps.get(i + 1).and_then(|id| of(id));
                let next = next.and_then(|s| Some((s, self.survey.seen.get(&s.file)?)));
                let to = match next {
                    Some((spot, seen)) => at(spot, seen.start.unwrap_or(side(seen, seen.min[0]))),
                    None if i + 1 < episode.maps.len() => continue,
                    None => [at(spot, seen.max)[0] + 60.0, from[1]],
                };
                let long = (to[0] - from[0]).hypot(to[1] - from[1]).max(1.0);
                let (c, s) = ((to[0] - from[0]) / long, (to[1] - from[1]) / long);
                let tip = [to[0] - c * 4.0, to[1] - s * 4.0];
                let plan = ui.look().plan;
                if plan.filled {
                    ui.paint.line(from, to, 4.0, plan.room);
                }
                ui.paint.line(from, tip, 1.0, view::LINK);
                let turn = |x: f32, y: f32| [tip[0] + x * c - y * s, tip[1] + x * s + y * c];
                if plan.filled {
                    let head = [turn(3.0, 0.0), turn(-10.0, -6.5), turn(-10.0, 6.5)];
                    ui.paint.shape(&head, plan.room);
                }
                ui.paint.shape(
                    &[turn(0.0, 0.0), turn(-8.0, -3.5), turn(-8.0, 3.5)],
                    view::LINK,
                );
                if next.is_none() {
                    let ink = if plan.filled {
                        plan.out_name
                    } else {
                        rgb(0xdf_e3_e5)
                    };
                    ui.say([to[0] + 6.0, to[1] - 8.0], "ending", ink);
                }
            }
        }
    }

    fn maps(&mut self, ui: &mut Ui, room: Area, desk: &mut Desk) {
        let look = ui.look();
        let mut rest = room;
        let head = rest.top(HEAD);
        ui.paint.fill(head, look.ground);
        ui.bold([head.x + 8.0, head.y + 5.0], "Maps", look.ink);
        let manifest = desk.doc.manifest().clone();
        let files: Vec<String> = desk.doc.maps().map(|m| m.1.to_owned()).collect();
        let mine = desk.campaign.selected(desk);
        let id = mine
            .and_then(|m| manifest.maps.get(m))
            .map(|m| m.id.clone());
        let id = id.filter(|i| !i.is_empty());
        let spot = id.as_ref().and_then(|i| place_of(&manifest.episodes, i));
        let ends = manifest.episodes.len();
        let up = spot.is_some_and(|s| s != (0, 0)) || spot.is_none() && id.is_some();
        let last = |s: (usize, usize)| s == (ends - 1, manifest.episodes[s.0].maps.len() - 1);
        let down = spot.is_some_and(|s| !last(s));
        let buttons = [
            ("new", "new", 52.0, "New map", true),
            ("add", "add", 76.0, "Add a map from a file", true),
            ("up", "up", 108.0, "Earlier", up),
            ("down", "dn", 132.0, "Later", down),
            ("remove", "x", 156.0, "Remove this map", id.is_some()),
        ];
        let mut ask = None;
        let from = 24.0 + ui.bold_wide("Maps");
        let line = area(head.x + from, head.y, head.w - from - 8.0, head.h);
        let words = [
            ("new", "New map", true),
            ("add", "From a file", true),
            ("up", "Earlier", up),
            ("down", "Later", down),
            ("remove", "Remove", id.is_some()),
        ];
        let plain = ui.acts_in("maps", line, &words);
        if let Some(word) = plain {
            ask = word;
        }
        for (word, icon, x, hint, live) in buttons.into_iter().filter(|_| plain.is_none()) {
            let key = format!("maps.{word}");
            let box_ = area(head.x + x, head.y + 2.0, 22.0, 22.0);
            if ui.icon_button(&key, box_, icon, false, live) {
                ask = Some(word);
            }
            ui.hint(&key, box_, hint, "", Side::Below);
        }
        if plain.is_none() {
            ui.paint.down(head.x + 102.0, head.y + 5.0, 16.0, look.line);
        }
        let check = if self.checked.is_empty() {
            "Check".into()
        } else {
            format!("Check, {}", self.checked)
        };
        let whole = [
            (Cell::Title, "Map", 130.0, 0.0),
            (Cell::File, "File", 100.0, 800.0),
            (Cell::Music, "Music", 90.0, 520.0),
            (Cell::Sky, "Sky", 70.0, 600.0),
            (Cell::Script, "Script", 110.0, 940.0),
            (Cell::Enemies, "Enemies", 70.0, 680.0),
            (Cell::Doors, "Doors", 60.0, 740.0),
            (Cell::Check, check.as_str(), 0.0, 0.0),
        ];
        let mut cells: Vec<(Cell, f32, f32)> = vec![];
        let mut heads = vec![("", 0.0)];
        let mut x = 34.0;
        for (cell, words, wide, least) in whole {
            if room.w >= least {
                let wide = if wide > 0.0 { wide } else { room.w - x - 40.0 };
                heads.push((words, x));
                cells.push((cell, x, wide));
                x += wide;
            }
        }
        ui.heads(rest.top(21.0), &heads);
        ui.paint.fill(rest, look.field);
        let all = lines(&manifest);
        let row = |l: &Entry| matches!(l, Entry::Map(m, _) if Some(*m) == mine);
        let list = List {
            high: LINE,
            count: all.len(),
            chosen: all.iter().position(row),
            lined: true,
        };
        let seen = &self.survey.seen;
        let main = crate::code::state::main_file(&desk.doc);
        let pick = ui.list("campaign.maps", rest, &list, |ui, i, line, _| {
            let y = line.y + 4.0;
            let cell = |cell: Cell| {
                let one = cells.iter().find(|c| c.0 == cell);
                let (x, wide) = one.map_or((0.0, 0.0), |c| (c.1, c.2));
                area(line.x + x + 7.0, y, (wide - 10.0).max(0.0), 16.0)
            };
            let (m, number) = match all[i] {
                Entry::Episode(e) => {
                    let words = format!("Episode {}", e + 1);
                    ui.say([line.x + 8.0, y], &words, look.ink);
                    let title = &manifest.episodes[e].title;
                    ui.say([line.x + 72.0, y], title, look.dim);
                    return;
                }
                Entry::Ending => {
                    ui.say_in(cell(Cell::Title), "ending", look.dim);
                    return;
                }
                Entry::Spare => {
                    ui.say([line.x + 8.0, y], "In no episode", look.dim);
                    return;
                }
                Entry::Map(m, number) => (m, number),
            };
            let map = &manifest.maps[m];
            if number > 0 {
                let words = number.to_string();
                let wide = ui.wide(&words);
                ui.say([line.x + 17.0 - wide / 2.0, y], &words, look.ink);
            }
            let sky = map.sky.split_whitespace().next().unwrap_or("none");
            let path = crate::code::helper::map_file(&map.id, &main);
            let script = desk
                .doc
                .has(&path)
                .then(|| path.trim_start_matches("scripts/"));
            ui.say_in(cell(Cell::Title), &map.title, look.ink);
            ui.say_in(cell(Cell::File), &map.id, look.ink);
            ui.say_in(cell(Cell::Music), &map.music, look.ink);
            ui.say_in(cell(Cell::Sky), sky, look.ink);
            ui.say_in(cell(Cell::Script), script.unwrap_or_default(), look.ink);
            let Some(seen) = seen.get(&files[m]) else {
                ui.say_in(cell(Cell::Check), "Checking", look.dim);
                return;
            };
            if seen.fault.is_none() {
                ui.say_in(
                    cell(Cell::Enemies),
                    &seen.enemies.len().to_string(),
                    look.ink,
                );
                ui.say_in(cell(Cell::Doors), &seen.doors.len().to_string(), look.ink);
            }
            let last = cell(Cell::Check);
            let words = match (&seen.fault, seen.worst()) {
                (Some(why), _) => why.clone(),
                (None, Some(_)) => seen.words.clone(),
                (None, None) if !seen.checked => {
                    ui.say_in(last, "Checking", look.dim);
                    return;
                }
                (None, None) => {
                    ui.paint.icon("tick", last.x, y, 255);
                    return;
                }
            };
            let icon = if seen.is_bad() { "err" } else { "warn" };
            ui.paint.icon(icon, last.x, y, 255);
            let room = area(last.x + 21.0, y, last.w - 21.0, 16.0);
            ui.say_in(room, &words, look.ink);
            if seen.fault.is_none() {
                let box_ = area(line.x + line.w - 28.0, line.y + 2.0, 22.0, 21.0);
                ui.paint.icon("mid", box_.x + 3.0, box_.y + 2.0, 255);
                ui.hint(&format!("maps.go.{i}"), box_, "Go there", "", Side::Below);
            }
        });
        if let Some(pick) = pick
            && let Entry::Map(m, _) = all[pick.row]
        {
            let file = files[m].clone();
            let there = pick.x.is_some_and(|x| x > rest.w - 42.0);
            let worst = self.survey.seen.get(&file).and_then(|s| s.worst());
            if let Some(problem) = worst.filter(|_| there) {
                desk.campaign.trip = Some(Trip {
                    file: file.clone(),
                    place: problem.place,
                    at: problem.at.map(|p| p.map(f64::from)),
                });
                self.pick = Some((file, manifest.maps[m].id.clone(), true));
            } else {
                self.pick = Some((file, manifest.maps[m].id.clone(), pick.twice));
            }
            ui.again();
        }
        if ui.pressed_in("campaign.maps", &[keys::DELETE]) {
            ask = Some("remove");
        }
        match (ask, id) {
            (Some("new"), _) => self.new_map(ui, desk),
            (Some("add"), _) => self.adds = true,
            (Some(word), Some(id)) => self.does(ui, word, &id, desk),
            _ => {}
        }
    }

    fn new_map(&mut self, ui: &mut Ui, desk: &Desk) {
        let chosen = desk.campaign.chosen.as_ref();
        let seen = chosen.and_then(|f| self.survey.seen.get(f)).cloned();
        self.fresh.new_map(ui, desk, seen);
    }

    pub fn welcome(&mut self, ui: &mut Ui, room: Area, desk: &mut Desk) {
        self.fresh.welcome(ui, room, desk);
    }

    fn does(&mut self, ui: &mut Ui, word: &str, id: &str, desk: &mut Desk) {
        ui.again();
        let title = title(desk, id);
        match word {
            "up" | "down" => {
                let words = format!("Move {title}");
                arrange(desk, &words, |order| shift(order, id, word == "down"));
            }
            "remove" => remove(desk, id),
            _ => {}
        }
    }

    fn side(&mut self, ui: &mut Ui, room: Area, desk: &mut Desk) {
        let mut rest = room;
        rest.top(if ui.look().is_classic() { 2.0 } else { 12.0 });
        ui.tabs("campaign", rest.top(23.0), &["Campaign"], 0, false);
        if !desk.doc.is_open() {
            let look = ui.look();
            ui.say([rest.x + 8.0, rest.y + 6.0], "No mod is open.", look.dim);
            return;
        }
        let manifest = desk.doc.manifest().clone();
        let mut sheet = Sheet::new(ui, "campaign", rest);
        if let Some(words) = sheet.words("Title", &manifest.title, "", false) {
            retitle(desk, &manifest, words.trim());
        }
        for (label, key, old, hint) in [
            ("Author", "author", &manifest.author, "your name"),
            ("Version", "version", &manifest.version, "1.0.0"),
        ] {
            if let Some(words) = sheet.words(label, old, hint, false) {
                write(desk, label, |text| manifest::set(text, "", key, &words));
                if key == "author" {
                    desk.campaign.author = words.trim().into();
                }
            }
        }
        if let Some(words) = sheet.long_words("About", &manifest.about, 5) {
            write_on(desk, "About", true, |text| {
                manifest::set(text, "", "description", &words)
            });
        }
        let y = sheet.y + 8.0;
        self.used = y - room.y;
        let row = desk
            .campaign
            .selected(desk)
            .and_then(|i| desk.doc.maps().nth(i));
        let Some((map, file)) = row.map(|(m, f)| (m.clone(), f.to_owned())) else {
            return;
        };
        let head = area(room.x, y, room.w, 23.0);
        ui.tabs("campaign.map", head, &["Map"], 0, false);
        let mut rest = area(room.x, y + 23.0, room.w, room.h);
        if let Some(seen) = self.survey.seen.get(&file).cloned() {
            rest.y = self.map(ui, rest, &map, &file, &seen, desk);
        }
        if let Some((e, i)) = place_of(&manifest.episodes, &map.id) {
            let head = area(rest.x, rest.y + 8.0, rest.w, 23.0);
            ui.tabs("campaign.episode", head, &["Episode"], 0, false);
            let below = area(rest.x, head.y + 23.0, rest.w, 200.0);
            rest.y = episode(ui, below, &manifest, (e, i), &map.id, desk);
        }
        self.used = rest.y + 8.0 - room.y;
    }

    fn map(
        &mut self,
        ui: &mut Ui,
        rest: Area,
        map: &manifest::MapRow,
        file: &str,
        seen: &Seen,
        desk: &mut Desk,
    ) -> f32 {
        let look = ui.look();
        let name = format!("campaign.map.{}", map.id);
        let mut sheet = Sheet::new(ui, &name, rest);
        map_sheet::names(&mut sheet, &name, map, desk);
        if !map.id.is_empty() {
            papers::story_row(&mut sheet, desk, &map.id, &map.title);
        }
        let start = seen.start.map(|at| (at, Place::whole("start")));
        for (label, spot, none) in [
            ("Start", start, "none yet"),
            ("Exit", seen.exit, "none yet"),
        ] {
            let words = spot.map_or(none, |s| seen.room_at(s.0)).to_owned();
            let words = if words.is_empty() {
                "outside of the rooms".into()
            } else {
                words
            };
            let icon = if spot.is_some() { "mid" } else { "" };
            if sheet.says(label, &[(&words, look.ink)], icon, "Go there", false)
                && let Some((at, place)) = spot
            {
                desk.campaign.trip = Some(Trip {
                    file: file.into(),
                    place: Some(place),
                    at: Some(at),
                });
                self.pick = Some((file.into(), map.id.clone(), true));
            }
        }
        sheet.y
    }
}

fn title(desk: &Desk, id: &str) -> String {
    let map = desk.doc.manifest().maps.iter().find(|m| m.id == id);
    map.map_or(id.to_owned(), |m| m.title.clone())
}

fn retitle(desk: &mut Desk, old: &Manifest, title: &str) {
    write(desk, "Title", |text| {
        let mut out = manifest::set(text, "", "title", title);
        for campaign in old.campaigns.iter().filter(|c| c.title == old.title) {
            let section = format!("campaign {}", campaign.id);
            out = manifest::set(&out, &section, "title", title);
        }
        for episode in old.episodes.iter().filter(|e| e.title == old.title) {
            out = manifest::set(&out, &format!("episode {}", episode.id), "title", title);
        }
        out
    });
}

fn rows_dir(desk: &Desk, id: &str) -> String {
    let map = desk.doc.manifest().maps.iter().find(|m| m.id == id);
    map.map(|m| m.dir.clone()).unwrap_or_default()
}

fn remove(desk: &mut Desk, id: &str) {
    let manifest = desk.doc.manifest().clone();
    let all: usize = manifest.episodes.iter().map(|e| e.maps.len()).sum();
    if all < 2 && place_of(&manifest.episodes, id).is_some() {
        desk.say("This is the only map of the mod. Make another one first.");
        return;
    }
    let rows: Vec<(String, String)> = desk
        .doc
        .maps()
        .map(|m| (m.0.id.clone(), m.1.to_owned()))
        .collect();
    let Some(at) = rows.iter().position(|r| r.0 == id) else {
        return;
    };
    let title = title(desk, id);
    let file = rows[at].1.clone();
    let next = rows
        .get(at + 1)
        .or(at.checked_sub(1).and_then(|i| rows.get(i)));
    let next = next.map(|r| r.1.clone());
    let mut order = manifest.episodes;
    for episode in &mut order {
        episode.maps.retain(|m| m != id);
    }
    order.retain(|e| !e.maps.is_empty());
    let mut take = vec![];
    let dir = rows_dir(desk, id);
    let mut shared = desk.doc.maps().any(|(row, plan)| {
        row.id != id
            && (plan == file
                || Path::new(&row.dir).starts_with(&dir)
                || Path::new(&dir).starts_with(&row.dir)
                || Path::new(plan).starts_with(&dir))
    });
    if !shared && let Some(folder) = desk.doc.folder() {
        let _ = make::walk(&folder.join(&dir), &format!("{dir}/"), 0, &mut take);
    }
    take.retain(|f| *f != file);
    if let Some(folder) = desk.doc.folder() {
        let used: Vec<_> = rows
            .iter()
            .filter(|r| r.0 != id)
            .filter_map(|r| folder.join(&r.1).canonicalize().ok())
            .collect();
        let needed = |f: &str| {
            folder
                .join(f)
                .canonicalize()
                .is_ok_and(|p| used.contains(&p))
        };
        shared |= needed(&file);
        take.retain(|f| !needed(f));
    }
    let done = desk.doc.text(disk::MANIFEST).and_then(|text| {
        let text = manifest::arrange(&text.unwrap_or_default(), &order);
        let text = manifest::drop_section(&text, &format!("map {id}"));
        let removed = |name: &str| (!shared && file == name) || take.iter().any(|f| f == name);
        desk.doc.check_plans(&text, removed)?;
        let words = format!("Remove {title}");
        let mut files = vec![(disk::MANIFEST, Some(text.as_str()))];
        if !shared {
            files.push((&file, None));
        }
        desk.doc.bring(&words, &files, &[], &take)
    });
    match done {
        Ok(()) => {
            if desk.doc.map().is_none()
                && let Some(next) = &next
            {
                let _ = desk.doc.open_map(next);
            }
            desk.campaign.chosen = next;
            desk.campaign.chosen_id = None;
            desk.say(&format!("{title} is removed. Undo brings it back."));
        }
        Err(why) => desk.fails(&why),
    }
}

fn episode(
    ui: &mut Ui,
    room: Area,
    manifest: &Manifest,
    (e, i): (usize, usize),
    id: &str,
    desk: &mut Desk,
) -> f32 {
    let mine = &manifest.episodes[e];
    let name = format!("campaign.episode.{}", mine.id);
    let mut sheet = Sheet::new(ui, &name, room);
    if let Some(words) = sheet.words("Title", &mine.title, "", false) {
        let section = format!("episode {}", mine.id);
        write(desk, "Title of the episode", |text| {
            manifest::set(text, &section, "title", &words)
        });
    }
    let next = mine.maps.get(i + 1);
    let maps: Vec<&manifest::MapRow> = manifest.maps.iter().filter(|m| m.id != id).collect();
    let mut names: Vec<&str> = maps.iter().map(|m| m.title.as_str()).collect();
    names.push(manifest::ENDING);
    let now = next.and_then(|n| maps.iter().position(|m| m.id == *n));
    let now = now.unwrap_or(maps.len());
    if let Some(to) = sheet.choice("Next map", &names, Some(now), false, false)
        && to != now
    {
        let words = format!("Way out of {}", title(desk, id));
        match maps.get(to) {
            Some(next) => arrange(desk, &words, |order| follow(order, id, &next.id)),
            None => arrange(desk, &words, |order| {
                if let Some(next) = next.cloned() {
                    split(order, &next);
                }
            }),
        };
    }
    let y = sheet.y + 8.0;
    let edge = if ui.look().is_classic() { 8.0 } else { 16.0 };
    let split_ = area(room.x + edge, y, room.w - 2.0 * edge, 22.0);
    if ui.act("episode.split", split_, "Begin a new episode here", i > 0) {
        arrange(desk, "New episode", |order| split(order, id));
    }
    let join_ = area(room.x + edge, y + 27.0, room.w - 2.0 * edge, 22.0);
    if ui.act("episode.join", join_, "Join with the one before", e > 0) {
        arrange(desk, "Join episodes", |order| join(order, id));
    }
    y + 49.0
}

impl Part for Campaign {
    fn tick(&mut self, ui: &mut Ui, desk: &mut Desk, files: &mut Files) {
        self.fresh.tick(files);
        if desk.sample {
            return;
        }
        self.share.tick(ui, desk, files);
        if std::mem::take(&mut self.adds) {
            files.ask(files::Ask {
                name: "add.map",
                title: "Add a map",
                want: Want::Open,
                kinds: &[("Maps", "txt;json"), ("All files", "*")],
                ending: "",
                folder: desk.doc.folder().map(Path::to_path_buf).unwrap_or_default(),
                file: String::new(),
            });
        }
        if let Some(Some(path)) = files.take("add.map")
            && let Err(why) = fresh::add_map(desk, &path)
        {
            desk.say(&why);
        }
        if !desk.doc.is_open() {
            if self.last.is_some() {
                *self = Campaign::default();
                desk.campaign.chosen = None;
                desk.campaign.chosen_id = None;
            }
            return;
        }
        if let Some((file, id, open)) = self.pick.take() {
            desk.campaign.chosen = Some(file.clone());
            desk.campaign.chosen_id = Some(id);
            if open && work::open_map(&file, desk) {
                desk.doc.select_row(desk.campaign.chosen_id.clone());
            }
            ui.again();
        }
        self.papers.tick(ui, desk, files);
        self.travels(desk);
        self.asks(ui, desk);
        let known = |f: &String| desk.doc.maps().any(|m| m.1 == f);
        if desk.page == Page::Map || !desk.campaign.chosen.as_ref().is_some_and(known) {
            desk.campaign.chosen = desk.doc.map().map(str::to_owned);
            desk.campaign.chosen_id = desk.doc.map_row().map(|m| m.id.clone());
        }
    }

    fn over(&mut self, ui: &mut Ui, desk: &mut Desk) {
        self.fresh.show(ui, desk);
    }

    fn show(&mut self, ui: &mut Ui, area_: Area, slot: usize, desk: &mut Desk) {
        if desk.page == Page::Publish && desk.facts.opened && !desk.sample {
            if slot == SIDE {
                self.share.side(ui, area_, desk);
                return;
            }
            let mut room = area_;
            if self.share.is_plain() {
                let left = room.left((area_.w * 0.35).clamp(260.0, 380.0));
                self.share.page(ui, left, desk);
                ui.paint.clip(room);
                self.drawing(ui, room, desk);
                ui.paint.unclip();
            } else {
                self.share.page(ui, room, desk);
            }
            return;
        }
        if slot == SIDE {
            if desk.sample {
                sample::campaign(ui, area_, desk);
            } else {
                let used = self.used;
                ui.scroll("campaign.side", area_, used, |ui, room, off| {
                    let whole = area(room.x, room.y - off, room.w, used.max(room.h));
                    self.side(ui, whole, desk);
                });
                if self.used != used {
                    ui.again();
                }
            }
            return;
        }
        if !desk.facts.opened || desk.sample {
            ui.paint.fill(area_, view::GROUND);
            ui.tag(area_.middle(), "No mod is open", rgb(0xdf_e3_e5));
            return;
        }
        let look = ui.look();
        let most = area_.h - 120.0;
        desk.campaign.high = desk.campaign.high.clamp(90.0, most.max(90.0));
        let mut room = area_;
        let low = room.bottom(desk.campaign.high);
        ui.paint.clip(room);
        self.drawing(ui, room, desk);
        ui.paint.unclip();
        ui.paint.across(low.x, low.y, low.w, look.line2);
        let pull = area(low.x, low.y - 3.0, low.w, 6.0);
        desk.campaign.high -= ui.split("campaign.high", pull, false);
        let mut below = low;
        below.top(1.0);
        let left = below.left((low.w * desk.campaign.part).round());
        ui.paint.clip(left);
        self.maps(ui, left, desk);
        ui.paint.unclip();
        ui.paint.down(below.x, below.y, below.h, look.line2);
        let pull = area(below.x - 3.0, below.y, 6.0, below.h);
        let by = ui.split("campaign.part", pull, true) / low.w.max(1.0);
        desk.campaign.part = (desk.campaign.part + by).clamp(0.35, 0.8);
        below.left(1.0);
        ui.paint.clip(below);
        self.papers.show(ui, below, desk);
        ui.paint.unclip();
        let count = self.survey.seen.values().map(|s| s.enemies.len());
        let count: usize = count.sum();
        let maps = desk.doc.maps().count();
        let plural = |n: usize, one: &str, more: &str| match n {
            1 => format!("one {one}"),
            n => format!("{n} {more}"),
        };
        desk.status.chosen = desk
            .campaign
            .selected(desk)
            .and_then(|i| desk.doc.maps().nth(i))
            .map(|m| m.0.title.clone())
            .unwrap_or_default();
        desk.status.place = format!(
            "{}, {}",
            plural(maps, "map", "maps"),
            plural(count, "enemy", "enemies")
        );
        desk.status.zoom = String::new();
    }

    fn order(&mut self, id: Do, ui: &mut Ui, desk: &mut Desk, files: &mut Files) -> bool {
        if id == Do::New {
            self.fresh.new_mod(ui, desk);
            return true;
        }
        if desk.sample {
            return false;
        }
        match id {
            Do::NewMap => self.new_map(ui, desk),
            Do::MakeZip => self.share.ask_zip(desk, files),
            Do::Publish => self.share.publish(desk),
            Do::CheckAll => {
                desk.page = Page::Campaign;
                self.says = true;
                self.last = None;
                desk.say("Checking all maps");
            }
            Do::Reset => {
                self.place = None;
                (desk.campaign.high, desk.campaign.part) =
                    (Shared::default().high, Shared::default().part);
                return false;
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(clippy::unwrap_used)]
    fn removing_a_map_leaves_shared_files_alone() {
        use std::fs;
        for dir in ["maps/map_b", "maps"] {
            let root = std::env::temp_dir().join(format!("quarry-shared-{}", std::process::id()));
            let folder = root.join("shared");
            let other = folder.join("maps/map_b/plan.txt");
            fs::create_dir_all(other.parent().unwrap()).unwrap();
            fs::write(&other, "{}").unwrap();
            let text = format!("[episode one]\nmaps = a b ending\n[map a]\ndir = {dir}\n[map b]\n");
            fs::write(folder.join("mod.txt"), text).unwrap();
            let mut desk = Desk {
                doc: crate::doc::Doc::at(root.join("home")),
                ..Desk::default()
            };
            desk.doc.open(&folder).unwrap();
            remove(&mut desk, "a");
            desk.doc.save().unwrap();
            assert_eq!(fs::read_to_string(other).unwrap(), "{}");
            assert_eq!(desk.doc.manifest().maps[0].id, "b");
            desk.doc.end();
            fs::remove_dir_all(root).unwrap();
        }
    }

    #[cfg(unix)]
    #[test]
    #[allow(clippy::unwrap_used)]
    fn removing_a_map_keeps_the_other_maps_link_target() {
        use std::fs;
        let root = std::env::temp_dir().join(format!("quarry-target-{}", std::process::id()));
        for target in ["plan.txt", "other.json"] {
            let folder = root.join(target);
            let b = folder.join("maps/map_b/plan.txt");
            fs::create_dir_all(folder.join("maps/map_a")).unwrap();
            fs::create_dir_all(folder.join("maps/map_b")).unwrap();
            fs::write(folder.join("maps/map_a/plan.txt"), "{}").unwrap();
            fs::write(
                folder.join("maps/map_a").join(target),
                r#"{"wall":"tile514"}"#,
            )
            .unwrap();
            std::os::unix::fs::symlink(format!("../map_a/{target}"), &b).unwrap();
            fs::write(
                folder.join("mod.txt"),
                "[episode one]\nmaps = a b ending\n[map a]\n[map b]\n",
            )
            .unwrap();
            let mut desk = Desk {
                doc: crate::doc::Doc::at(root.join("home")),
                ..Desk::default()
            };
            desk.doc.open(&folder).unwrap();
            remove(&mut desk, "a");
            desk.doc.save().unwrap();
            desk.doc.open(&folder).unwrap();
            assert!(b.is_symlink() && b.is_file());
            assert_eq!(desk.doc.map_row().unwrap().id, "b");
            assert_eq!(desk.doc.kept()["wall"], "tile514");
            desk.doc.end();
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    #[allow(clippy::unwrap_used)]
    fn removal_cannot_change_the_plan_on_reopening() {
        use std::fs;
        let root = std::env::temp_dir().join(format!("quarry-bound-{}", std::process::id()));
        let folder = root.join("mod");
        fs::create_dir_all(folder.join("maps/map_b")).unwrap();
        fs::write(folder.join("maps/map_b/plan.txt"), r#"{"wall":"tile514"}"#).unwrap();
        fs::write(folder.join("b.json"), r#"{"wall":"tile315"}"#).unwrap();
        let text = "[episode one]\nmaps = a b ending\n[map a]\ndir = maps/map_b\n[map b]\n";
        fs::write(folder.join("mod.txt"), text).unwrap();
        let mut desk = Desk {
            doc: crate::doc::Doc::at(root.join("home")),
            ..Desk::default()
        };
        desk.doc.open(&folder).unwrap();
        desk.doc.open_map("b.json").unwrap();
        desk.doc.change("Wall", |p| p["wall"] = "tile202".into());
        remove(&mut desk, "a");
        desk.doc.save().unwrap();
        desk.doc.open(&folder).unwrap();
        let b = desk
            .doc
            .maps()
            .find(|m| m.0.id == "b")
            .unwrap()
            .1
            .to_owned();
        assert_eq!(desk.doc.plan_in(&b).unwrap()["wall"], "tile202");
        assert_eq!(fs::read_to_string(folder.join("mod.txt")).unwrap(), text);
        desk.doc.end();
        fs::remove_dir_all(root).unwrap();
    }

    fn order(words: &str) -> Vec<Episode> {
        let episode = |(i, maps): (usize, &str)| Episode {
            id: format!("e{i}"),
            title: format!("E{i}"),
            maps: maps.split(' ').map(str::to_owned).collect(),
        };
        words.split('/').enumerate().map(episode).collect()
    }

    fn shown(order: &[Episode]) -> String {
        let all: Vec<String> = order.iter().map(|e| e.maps.join(" ")).collect();
        all.join("/")
    }

    #[test]
    fn maps_change_their_place_in_the_order() {
        let go = |words: &str, change: &dyn Fn(&mut Vec<Episode>)| {
            let mut all = order(words);
            change(&mut all);
            shown(&all)
        };
        assert_eq!(go("a b/c", &|o| shift(o, "b", false)), "b a/c");
        assert_eq!(go("a b/c", &|o| shift(o, "b", true)), "a/b c");
        assert_eq!(go("a b/c", &|o| shift(o, "c", false)), "a b c/");
        assert_eq!(go("a b/c", &|o| shift(o, "c", true)), "a b/c");
        assert_eq!(go("a b/c", &|o| shift(o, "a", false)), "a b/c");
        assert_eq!(go("a b/c", &|o| shift(o, "new", false)), "a b/c new");
        assert_eq!(go("a b/c d", &|o| follow(o, "a", "d")), "a d b/c");
        assert_eq!(go("a b c", &|o| follow(o, "c", "a")), "b c a");
        assert_eq!(go("a b c", &|o| split(o, "b")), "a/b c");
        assert_eq!(go("a b c", &|o| split(o, "a")), "a b c");
        assert_eq!(go("a/b c", &|o| join(o, "c")), "a b c");
    }
}
