use super::draft;
use super::grips::{
    self, Grip, fit_way, joins_with, number, other_rooms, set_spot, side_words, signed, spots,
    stops,
};
use super::handles::{self, NAMES, Sight, Sweep};
use super::magnet::{self, Snap};
use super::sides::{self, Wall};
use super::{select, stands};
use crate::desk::{Desk, Kind};
use crate::keys;
use crate::look::{thin, view as colour};
use crate::paint::{Area, area};
use crate::plan::size::{self, Frame, Limits};
use crate::plan::turn::{self, How};
use crate::plan::{Place, mend, near, rows};
use crate::ui::Ui;
use crate::view::Flat;
use nxmap::Problem;
use serde_json::{Value, json};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

const STARTS: f32 = 2.0;
const GROWS: f32 = 90.0;
const MOST: usize = 48;
const REACH: [f64; 2] = [32.0, 32_000.0];

#[derive(Clone, Copy, PartialEq, Default)]
struct Far {
    by: [f64; 3],
    turn: f64,
    grow: f64,
}

enum Track {
    Map {
        from: [f64; 3],
        only: Option<usize>,
    },
    Line {
        at: [f64; 3],
        way: [f64; 3],
        from: f64,
    },
    Rail {
        way: [f64; 3],
        from: f32,
        per: f64,
    },
    Plane {
        at: [f64; 3],
        axis: usize,
        from: [f64; 3],
    },
    Round {
        at: [f64; 3],
        axis: usize,
        last: f64,
        sum: f64,
    },
    Edge {
        from: [f32; 2],
        way: [f32; 2],
    },
    Grow {
        from: [f32; 2],
    },
}

impl Track {
    fn line(sight: Sight, mouse: [f32; 2], at: [f64; 3], way: [f64; 3]) -> Track {
        if let Sight::Space(view) = sight {
            let ahead = view.eye.ahead();
            let toward: f64 = (0..3).map(|i| way[i] * ahead[i]).sum();
            if toward.abs() > 0.85 {
                return Track::Rail {
                    way,
                    from: mouse[1],
                    per: sight.per(at).unwrap_or(1.0) * toward.signum(),
                };
            }
        }
        Track::Line {
            at,
            way,
            from: sight.line(mouse, at, way).unwrap_or(0.0),
        }
    }

    fn round(sight: Sight, mouse: [f32; 2], at: [f64; 3], axis: usize) -> Track {
        let toward = sight.toward(at);
        if toward[axis].abs() > 0.25
            && let Some(p) = sight.plane(mouse, at, axis)
        {
            return Track::Round {
                at,
                axis,
                last: handles::angle(at, axis, p),
                sum: 0.0,
            };
        }
        let per = sight.per(at).unwrap_or(1.0);
        let home = sight.spot(at).unwrap_or(mouse);
        let far = per * f64::from(handles::RING);
        let spots = (0..72).map(|i| {
            let angle = f64::from(i) * 5.0;
            let p = handles::round(at, axis, angle, far);
            let front: f64 = (0..3).map(|k| (p[k] - at[k]) * toward[k]).sum();
            (p, angle, front)
        });
        let near = spots.filter(|s| s.2 >= 0.0).filter_map(|(p, angle, _)| {
            let q = sight.spot(p)?;
            Some((angle, (q[0] - mouse[0]).hypot(q[1] - mouse[1])))
        });
        let angle = near.min_by(|a, b| a.1.total_cmp(&b.1)).map_or(0.0, |n| n.0);
        let ends = [-20.0, 20.0].map(|by| {
            sight
                .spot(handles::round(at, axis, angle + by, far))
                .unwrap_or(home)
        });
        let (dx, dy) = (ends[1][0] - ends[0][0], ends[1][1] - ends[0][1]);
        let long = dx.hypot(dy).max(1.0);
        let part = 1.0f32.to_degrees() / handles::RING;
        Track::Edge {
            from: mouse,
            way: [dx / long * part, dy / long * part],
        }
    }

    fn far(&mut self, sight: Sight, mouse: [f32; 2]) -> Option<Far> {
        let along = |way: [f64; 3], far: f64| Far {
            by: way.map(|v| v * far.clamp(-16_384.0, 16_384.0)),
            ..Far::default()
        };
        match self {
            Track::Map { from, only } => {
                let Sight::Flat(view) = sight else {
                    return None;
                };
                let to = view.to_map(mouse);
                let by = [0, 1, 2].map(|i| match only {
                    Some(only) if *only != i => 0.0,
                    _ => to[i] - from[i],
                });
                Some(Far {
                    by,
                    ..Far::default()
                })
            }
            Track::Line { at, way, from } => {
                Some(along(*way, sight.line(mouse, *at, *way)? - *from))
            }
            Track::Rail { way, from, per } => Some(along(*way, f64::from(*from - mouse[1]) * *per)),
            Track::Plane { at, axis, from } => {
                let to = sight.plane(mouse, *at, *axis)?;
                let by = [0, 1, 2].map(|i| (to[i] - from[i]).clamp(-16_384.0, 16_384.0));
                Some(Far {
                    by,
                    ..Far::default()
                })
            }
            Track::Round {
                at,
                axis,
                last,
                sum,
            } => {
                let now = handles::angle(*at, *axis, sight.plane(mouse, *at, *axis)?);
                *sum += turn::even(now - *last);
                *last = now;
                Some(Far {
                    turn: *sum,
                    ..Far::default()
                })
            }
            Track::Edge { from, way } => {
                let by = [0, 1].map(|i| (mouse[i] - from[i]) * way[i]);
                Some(Far {
                    turn: f64::from(by[0] + by[1]),
                    ..Far::default()
                })
            }
            Track::Grow { from } => {
                let by = f64::from((mouse[0] - from[0]) - (mouse[1] - from[1]));
                let part = by / f64::from(GROWS);
                Some(Far {
                    grow: if part >= 0.0 {
                        1.0 + part
                    } else {
                        1.0 / (1.0 - part)
                    },
                    ..Far::default()
                })
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Seen {
    far: Far,
    grid: (bool, bool, u32),
    keys: [bool; 2],
}

pub struct Pull {
    pub grip: Grip,
    pub kind: Kind,
    pub old: Limits,
    pub start: Option<(&'static str, Value)>,
    pub places: Vec<Place>,
    pub words: String,
    pub says: String,
    pub tag: String,
    pub sweep: Option<Sweep>,
    pub at: [f64; 3],
    pub hub: [f64; 3],
    pub copy: Option<select::Moves>,
    walls: Vec<Wall>,
    went: f64,
    anchor: [f64; 3],
    frame: Frame,
    all: Vec<Place>,
    base: Arc<Value>,
    before: f64,
    track: Track,
    from: [f32; 2],
    seen: Option<Seen>,
}

pub struct Spin {
    places: Vec<Place>,
    pub hub: [f64; 3],
    axis: usize,
    all: Vec<Place>,
    old: Limits,
    base: Arc<Value>,
    total: f64,
    after: Arc<Value>,
}

impl Spin {
    pub fn fits(&self, desk: &Desk) -> bool {
        Arc::ptr_eq(&self.after, desk.doc.kept()) && self.places == desk.doc.chosen()
    }
}

fn refused(plan: &Value, places: &[Place]) -> Option<Problem> {
    let made = catch_unwind(AssertUnwindSafe(|| nxmap::geometry(plan).problems)).ok()?;
    made.into_iter().find(|p| {
        p.code == "plan"
            && p.place.is_some_and(|at| {
                places
                    .iter()
                    .any(|q| q.list == at.list && q.index == at.index)
            })
    })
}

fn lost(plan: &Value, place: &Place) -> Option<Problem> {
    let way = rows::row(plan, place)?;
    let rooms = ["from", "to"].map(|k| rows::room(plan, rows::word(way, k)));
    let small = json!({"rooms": [rooms[0]?, rooms[1]?], place.list: [way]});
    refused(&small, &[Place::row(place.list, 0)])
}

pub fn breaks(desk: &Desk) -> String {
    let (kept, now) = (desk.doc.kept(), desk.doc.plan());
    let own = desk.doc.chosen().iter().copied();
    let mut own = own.chain(sides::places(desk));
    if Arc::ptr_eq(kept, now) || !own.any(|p| p.list == "rooms") {
        return String::new();
    }
    let room = |plan, way, key| rows::room(plan, rows::word(way, key));
    let ways = rows::places(kept).into_iter().filter(|p| {
        let way = rows::row(kept, p).filter(|_| rows::is_way(p));
        way.is_some_and(|w| {
            ["from", "to"]
                .iter()
                .any(|k| room(kept, w, k) != room(now, w, k))
        })
    });
    let ways = ways.take(MOST).filter(|p| lost(kept, p).is_none());
    let found: Vec<(Place, Problem)> = ways.filter_map(|p| Some((p, lost(now, &p)?))).collect();
    let what = match found.as_slice() {
        [] => return String::new(),
        [(place, _)] => desk.title(place),
        all => format!("{} doors or openings", all.len()),
    };
    let (one, all) = (found.len() == 1, &found);
    if all.iter().all(|f| f.1.message.contains("same floor")) {
        let word = if one { "needs" } else { "need" };
        format!(", {what} {word} the same floor on both sides")
    } else {
        let word = if one { "fits" } else { "fit" };
        format!(", {what} no longer {word}")
    }
}

impl Pull {
    pub fn new(grip: Grip, sight: Sight, mouse: [f32; 2], desk: &Desk) -> Option<Pull> {
        let walls = match &grip {
            Grip::Wall {
                place, side, out, ..
            } => sides::pushed(desk, *place, side, *out),
            _ => vec![],
        };
        let target = match walls.first() {
            Some(lead) => {
                let row = desk.doc.row(&lead.place);
                let limits = row.and_then(|r| size::limits(lead.place.list, r));
                let mut places = vec![lead.place];
                places.extend(walls.iter().map(|w| w.place));
                let mut seen = vec![];
                places.retain(|p| {
                    !seen.contains(p) && {
                        seen.push(*p);
                        true
                    }
                });
                grips::Target {
                    places,
                    limits: limits.unwrap_or_default(),
                    sized: true,
                }
            }
            None => grips::target(desk)?,
        };
        let frame = grips::frame(desk, &target).unwrap_or(Frame::of(target.limits));
        let mid = size::middle(target.limits);
        let hub = grips::hub(desk, &target);
        let at = match grip {
            Grip::Ring(_) => grips::ring_at(sight, hub, target.limits, desk),
            _ => sight.anchor(target.limits, desk),
        };
        let at = at.unwrap_or(mid);
        let spin = desk.draft.spin.as_ref();
        let spin = spin.filter(|s| grip == Grip::Ring(s.axis) && s.fits(desk));
        let flat = matches!(sight, Sight::Flat(_));
        let map = |only: Option<usize>| match sight {
            Sight::Flat(view) => Track::Map {
                from: view.to_map(mouse),
                only,
            },
            Sight::Space(_) => Track::Grow { from: mouse },
        };
        let lead = |ways: &[i8; 3]| {
            let i = (0..3).find(|i| ways[*i] != 0).unwrap_or(0);
            frame.axis(i).map(|v| v * f64::from(ways[i]))
        };
        let track = match &grip {
            Grip::Arrow(axis) if flat => map(Some(*axis)),
            Grip::Arrow(axis) => Track::line(sight, mouse, at, handles::unit(*axis)),
            Grip::Both(axis) if !flat => Track::Plane {
                at,
                axis: *axis,
                from: sight.plane(mouse, at, *axis)?,
            },
            Grip::Ring(axis) => Track::round(sight, mouse, at, *axis),
            Grip::All => Track::Grow { from: mouse },
            Grip::Side(ways) if !flat => Track::line(sight, mouse, at, lead(ways)),
            Grip::Reach(ways) => Track::line(sight, mouse, at, lead(ways)),
            Grip::Stop(i) if !flat => {
                let by = grips::one(desk, &target).and_then(|(_, r)| stops(r).get(*i).copied());
                let by = by.unwrap_or_default();
                let high = |a: &usize, b: &usize| by[*a].abs().total_cmp(&by[*b].abs());
                let axis = (0..3).max_by(high).unwrap_or(1);
                let at = [0, 1, 2].map(|k| mid[k] + by[k]);
                Track::line(sight, mouse, at, handles::unit(axis))
            }
            Grip::Wall { out, at, .. } => Track::line(sight, mouse, *at, *out),
            _ => map(None),
        };
        let start = draft::list(desk).zip(draft::row(desk).cloned());
        let whole = match grip {
            Grip::Ring(_) | Grip::All => true,
            Grip::Side(_) => target.places.len() > 1,
            _ => false,
        };
        let all = match spin {
            Some(spin) => spin.all.clone(),
            None if whole => desk.doc.with_inside(&target.places, &[]),
            None => target.places.clone(),
        };
        let anchor = match &start {
            Some(("pillars", row)) => size::point(row, "at").unwrap_or(target.limits.0),
            Some(_) => target.limits.0,
            None => select::anchor(desk),
        };
        Some(Pull {
            grip,
            kind: sight.kind(),
            old: spin.map_or(target.limits, |s| s.old),
            start,
            base: spin.map_or(desk.doc.kept(), |s| &s.base).clone(),
            before: spin.map_or(0.0, |s| s.total),
            places: target.places,
            words: String::new(),
            says: String::new(),
            tag: String::new(),
            sweep: None,
            at,
            hub,
            copy: None,
            walls,
            went: 0.0,
            anchor,
            frame,
            all,
            track,
            from: mouse,
            seen: None,
        })
    }

    pub fn has_moved(&self) -> bool {
        self.seen.is_some()
    }

    fn change(
        &self,
        desk: &mut Desk,
        places: &[Place],
        f: impl Fn(&mut Value, &[Place]),
    ) -> Result<(), String> {
        if let Some((list, row)) = &self.start {
            let mut small = json!({ *list: [row] });
            f(&mut small, &[Place::row(list, 0)]);
            if let Some(fresh) = &mut desk.column.fresh {
                fresh.1 = small[*list][0].take();
            }
            return Ok(());
        }
        let sized = matches!(
            self.grip,
            Grip::Side(_) | Grip::All | Grip::Point(_) | Grip::Wall { .. }
        );
        let guards = matches!(self.grip, Grip::Side(_) | Grip::All | Grip::Ring(_));
        if guards && let Some(why) = self.refuses(places, &f) {
            return Err(why);
        }
        let pins = if sized {
            near::pins(&self.base, &self.places)
        } else {
            vec![]
        };
        desk.doc.sketch(places, |plan| {
            if self.before != 0.0 {
                *plan = Value::clone(&self.base);
            }
            f(plan, places);
            near::pin(plan, &pins);
        });
        Ok(())
    }

    fn refuses(&self, places: &[Place], f: impl Fn(&mut Value, &[Place])) -> Option<String> {
        if places.len() > MOST || places.iter().any(|p| p.list == "rooms") {
            return None;
        }
        let kept = &self.base;
        let mut small = json!({});
        if places.iter().any(rows::is_way) {
            small["rooms"] = kept.get("rooms")?.clone();
        }
        let mut own = vec![];
        for place in places {
            let row = rows::row(kept, place)?.clone();
            match place.index {
                Some(_) => own.extend(rows::add(&mut small, place.list, row)),
                None => {
                    small[place.list] = row;
                    own.push(*place);
                }
            }
        }
        let before = refused(&small, &own);
        f(&mut small, &own);
        if before.is_some() {
            return None;
        }
        refused(&small, &own).map(|p| mend::sentence(&small, &p))
    }

    fn rooms(&self, desk: &Desk) -> Vec<near::Room> {
        other_rooms(desk, &self.places)
    }

    fn off_rock(&self, desk: &Desk, limits: Limits, ways: [i8; 3]) -> Limits {
        match magnet::rock(desk) {
            Some(rock) if self.is_room() => near::keeps(&self.rooms(desk), limits, ways, rock),
            _ => limits,
        }
    }

    fn what(&self, desk: &Desk) -> String {
        match (&self.start, self.places.as_slice()) {
            (Some((list, row)), _) => draft::noun(list, row),
            (None, [one]) => desk.title(one),
            (None, all) => format!("{} things", all.len()),
        }
    }

    fn is_room(&self) -> bool {
        match (&self.start, self.places.as_slice()) {
            (Some((list, _)), _) => *list == "rooms",
            (None, [one]) => one.list == "rooms",
            _ => false,
        }
    }

    fn joins(&self, desk: &Desk) -> String {
        let now = grips::target(desk).filter(|_| self.is_room());
        let Some(now) = now else {
            return breaks(desk);
        };
        joins_with(&self.rooms(desk), self.old, now.limits) + &breaks(desk)
    }

    fn single<'a>(&'a self, desk: &'a Desk) -> Option<(&'static str, &'a Value)> {
        match (&self.start, self.places.as_slice()) {
            (Some((list, row)), _) => Some((list, row)),
            (None, [one]) => Some((one.list, rows::row(desk.doc.kept(), one)?)),
            _ => None,
        }
    }

    pub fn go(&mut self, sight: Sight, ui: &Ui, desk: &mut Desk) {
        let Some(far) = self.track.far(sight, ui.mouse) else {
            return;
        };
        let keys = [keys::shift(ui.mods), keys::alt(ui.mods)];
        let seen = Some(Seen {
            far,
            grid: (desk.grid.snap, desk.grid.loose, desk.grid.size),
            keys,
        });
        let still = (0..2).all(|i| (ui.mouse[i] - self.from[i]).abs() <= STARTS);
        if self.seen == seen || self.seen.is_none() && still {
            return;
        }
        self.seen = seen;
        let what = self.what(desk);
        let Far { by, turn, .. } = far;
        let grip = self.grip.clone();
        match grip {
            Grip::Side(ways) => self.side(ways, by, keys, &what, desk),
            Grip::All => self.sized(far.grow, keys[1], &what, desk),
            Grip::Whole | Grip::Arrow(_) | Grip::Both(_) => self.whole(by, &what, desk),
            Grip::Point(i) => {
                let own = self
                    .single(desk)
                    .map(|(kind, row)| (kind, spots(kind, row)));
                let Some((kind, mut marks)) = own.filter(|own| i < own.1.len()) else {
                    return;
                };
                let from = marks.remove(i);
                let by = magnet::from_home(desk, from, by);
                let axes: Vec<usize> = (0..3).filter(|k| by[*k] != 0.0).collect();
                let at = [0, 1, 2].map(|k| from[k] + by[k]);
                let to = magnet::put(
                    desk,
                    kind,
                    at,
                    ([0.0; 3], [0.0; 3]),
                    &axes,
                    &marks,
                    &self.places,
                );
                let by = [0, 1, 2].map(|k| to[k] - from[k]);
                self.put(desk, |row| set_spot(row, i, by));
                self.words = format!("Corner of {what}");
                self.tag = select::says(by);
                self.says = format!("Corner {}, {}{}", i + 1, self.tag, magnet::says(desk));
            }
            Grip::Stop(i) => {
                let stop = |row: &Value| stops(row).get(i).copied().unwrap_or_default();
                let was = self.single(desk).map(|r| stop(r.1)).unwrap_or_default();
                let plus = |p: [f64; 3]| [0, 1, 2].map(|k| p[k] + was[k]);
                let old = (plus(self.old.0), plus(self.old.1));
                let base = [old.0[0], old.1[1], old.0[2]];
                let by = magnet::moved(desk, old, base, by, &self.places);
                let to = [0, 1, 2].map(|k| was[k] + by[k]);
                self.put(desk, |row| row["path"][i]["by"] = size::list(&to));
                self.words = format!("Way of {what}");
                self.tag = format!("Goes {}", select::says(to));
                self.says = format!("{}{}", self.tag, magnet::says(desk));
            }
            Grip::Reach(ways) => self.reach(ways, by, &what, desk),
            Grip::Ring(axis) => self.turn(axis, turn, &what, desk),
            Grip::Wall { out, at, .. } => self.wall(out, at, by, desk),
        }
    }

    fn put(&self, desk: &mut Desk, f: impl Fn(&mut Value)) {
        let _ = self.change(desk, &self.places, |plan, all| {
            if let Some(row) = all.first().and_then(|p| rows::row_mut(plan, p)) {
                f(row);
            }
        });
    }

    fn reach(&mut self, ways: [i8; 3], by: [f64; 3], what: &str, desk: &mut Desk) {
        let old = self
            .single(desk)
            .map_or(0.0, |r| size::value(r.1, "radius", 1200.0));
        let more: f64 = (0..3).map(|i| by[i] * f64::from(ways[i])).sum();
        self.reaches(old + more, what, desk);
    }

    fn reaches(&mut self, far: f64, what: &str, desk: &mut Desk) {
        let far = desk.snapped(far).clamp(REACH[0], REACH[1]);
        self.put(desk, |row| size::set(row, "radius", far));
        self.words = format!("Reach of {what}");
        self.says = format!("Reach {}", number(far));
        self.tag.clone_from(&self.says);
    }

    fn bounds(&self, desk: &Desk) -> Limits {
        let whole = ([1.0; 3], [64_000.0; 3]);
        let Some((kind, row)) = self.single(desk) else {
            return whole;
        };
        let mut out = size::bounds(kind, row);
        let Some((own, least)) = near::way_size(kind, row) else {
            return out;
        };
        let across = self.places.first().and_then(|p| grips::across(desk, p));
        for (i, axis) in [across.unwrap_or(0), 1].into_iter().enumerate() {
            let more = self.frame.half[axis] * 2.0 - own[i];
            (out.0[axis], out.1[axis]) = (least[i] + more, 8192.0 + more);
        }
        out
    }

    fn resize(&self, new: Frame, more: f64, desk: &mut Desk) -> Result<(), String> {
        let (old, turned) = (self.frame, self.frame.turn != 0.0);
        let (was, now) = (old.limits(), new.limits());
        let alone = self.start.is_some() || self.all.len() == 1;
        let grows = matches!(self.grip, Grip::All);
        let still = new == old && more == 1.0;
        self.change(desk, &self.all, |plan, all| {
            if still {
                return;
            }
            for place in all {
                if rows::is_way(place) {
                    if alone {
                        fit_way(plan, place, was, now);
                    }
                    continue;
                }
                let Some(row) = rows::row_mut(plan, place) else {
                    continue;
                };
                let room = place.list == "rooms" && self.places.len() == 1;
                let whole = size::limits(place.list, row).is_some() || place.list == "props";
                if alone && turned {
                    size::reshape(place.list, row, old, new);
                } else if (alone || room) && whole {
                    size::fit(place.list, row, was, now);
                } else {
                    size::stretch(place.list, row, was, now);
                }
                if grows && place.list == "lights" {
                    let reach = size::value(row, "radius", 1200.0) * more;
                    size::set(row, "radius", reach.round().clamp(REACH[0], REACH[1]));
                }
            }
            if !alone {
                near::follow(&self.base, plan, all, was, now);
            }
        })
    }

    fn side(
        &mut self,
        ways: [i8; 3],
        by: [f64; 3],
        [keeps, both]: [bool; 2],
        what: &str,
        desk: &mut Desk,
    ) {
        let old = self.frame;
        let (size, (least, most)) = (old.size(), self.bounds(desk));
        let was = old.limits();
        let mut next = size;
        let pulled = |i: usize| -> f64 { (0..3).map(|k| old.axis(i)[k] * by[k]).sum() };
        let mut lead = ways;
        if keeps {
            let far = |i: &usize| (pulled(*i) / size[*i].max(1.0)).abs();
            let most = (0..3).filter(|i| ways[*i] != 0);
            let most = most.max_by(|a, b| far(a).total_cmp(&far(b)));
            lead = [0, 1, 2].map(|i| if most == Some(i) { ways[i] } else { 0 });
        }
        let on = if old.turn == 0.0 {
            magnet::sized(desk, was, lead, by, &self.places)
        } else {
            was
        };
        for i in (0..3).filter(|i| lead[*i] != 0) {
            let far = pulled(i);
            let more = if old.turn == 0.0 {
                (on.1[i] - on.0[i]) - size[i]
            } else if far == 0.0 {
                0.0
            } else {
                desk.snapped(size[i] + far * f64::from(ways[i])) - size[i]
            };
            let more = if both { more * 2.0 } else { more };
            next[i] = (size[i] + more).clamp(least[i].min(size[i]), most[i].max(size[i]));
        }
        let still = (0..3).all(|i| lead[i] == 0 || (next[i] - size[i]).abs() < 1e-6);
        if keeps {
            let lead = (0..3).find(|i| lead[*i] != 0);
            let mut more = lead.map_or(1.0, |i| next[i] / size[i].max(1.0));
            for i in 0..3 {
                let long = size[i].max(1.0);
                more = more.clamp((least[i] / long).min(1.0), (most[i] / long).max(1.0));
            }
            next = size.map(|v| {
                if v > 0.0 {
                    (v * more).round().max(1.0)
                } else {
                    v
                }
            });
        }
        let mut new = old.grown(ways, next, both);
        if !keeps && old.turn == 0.0 {
            let mut limits = self.off_rock(desk, new.limits(), ways);
            if both {
                limits = self.off_rock(desk, limits, ways.map(|v| -v));
            }
            new = Frame::of(limits);
        }
        if keeps && old.turn == 0.0 {
            new = Frame::of(whole(new.limits()));
        }
        if still {
            new = old;
        }
        if let Err(why) = self.resize(new, 1.0, desk) {
            magnet::clear(desk);
            self.says = why;
            return;
        }
        magnet::checks(desk, new.limits());
        let now = new.size();
        let grown: Vec<f64> = (0..3)
            .filter(|i| ways[*i] != 0)
            .map(|i| now[i] - size[i])
            .collect();
        self.words = format!("Size of {what}");
        let name = match ways {
            [_, 0, _] if old.turn != 0.0 => "Side".into(),
            _ => side_words(ways, self.is_room()),
        };
        let far: Vec<String> = grown.iter().map(|v| signed(*v)).collect();
        let more = match ways {
            [0, -1, 0] => format!(", now at {}", number(new.limits().0[1])),
            [0, 1, 0] => format!(", now at {}", number(new.limits().1[1])),
            _ => String::new(),
        };
        let all = if keeps {
            format!(", {}", box_words(now))
        } else {
            String::new()
        };
        let holds = magnet::says(desk);
        self.says = format!(
            "{name} {}{more}{all}{}{holds}",
            far.join(", "),
            self.joins(desk)
        );
        self.tag = if keeps {
            box_words(now)
        } else {
            let sizes = (0..3).filter(|i| ways[*i] != 0).map(|i| number(now[i]));
            format!(
                "{}   {}",
                far.join(", "),
                sizes.collect::<Vec<_>>().join(" x ")
            )
        };
    }

    fn sized(&mut self, grow: f64, both: bool, what: &str, desk: &mut Desk) {
        let old = self.frame;
        let (size, (least, most)) = (old.size(), self.bounds(desk));
        if let Some(("lights", row)) = self.single(desk) {
            let was = size::value(row, "radius", 1200.0);
            self.reaches(was * grow, what, desk);
            return;
        }
        let way = self
            .places
            .first()
            .filter(|p| self.places.len() == 1 && rows::is_way(p));
        let can = match way.and_then(|p| grips::across(desk, p)) {
            Some(axis) => [axis == 0, true, axis == 2],
            None => [true; 3],
        };
        let long = |a: &usize, b: &usize| size[*a].total_cmp(&size[*b]);
        let lead = [2, 0].into_iter().filter(|i| can[*i]).max_by(long);
        let lead = lead.filter(|i| size[*i] > 1.0).unwrap_or(1);
        let was = size[lead].max(1.0);
        let mut step = 1.0;
        if desk.grid.snap && !desk.grid.loose {
            step = f64::from(desk.grid.size);
            while step > 1.0 && step > was / 2.0 {
                step /= 2.0;
            }
        }
        let mut more = (was * grow / step).round().max(1.0) * step / was;
        if (grow - 1.0).abs() < 0.02 {
            more = 1.0;
        }
        for i in (0..3).filter(|i| can[*i] && size[*i] > 0.0) {
            more = more.clamp((least[i] / size[i]).min(1.0), (most[i] / size[i]).max(1.0));
        }
        let next = [0, 1, 2].map(|i| {
            if can[i] && size[i] > 0.0 {
                (size[i] * more).round().max(1.0)
            } else {
                size[i]
            }
        });
        let mut new = old.grown([0; 3], next, both);
        if old.turn == 0.0 {
            let mut limits = whole(new.limits());
            if more > 1.0 {
                for ways in [[1, 1, 1], [-1, -1, -1]] {
                    limits = self.off_rock(desk, limits, ways);
                }
            }
            new = Frame::of(limits);
        }
        if more == 1.0 {
            new = old;
        }
        if let Err(why) = self.resize(new, more, desk) {
            self.says = why;
            return;
        }
        let along = select::come_along(self.all.len() - self.places.len());
        let words = box_words(new.size());
        self.words = format!("Scale {what}");
        let part = number((more * 100.0).round());
        self.says = format!("{part}%, {words}{along}{}", self.joins(desk));
        self.tag = format!("{part}%   {words}");
    }

    fn whole(&mut self, by: [f64; 3], what: &str, desk: &mut Desk) {
        if let Some(copy) = &mut self.copy {
            copy.to(by, desk);
            self.tag = select::says(copy.by);
            return;
        }
        let by = magnet::moved(desk, self.old, self.anchor, by, &self.places);
        let mut more = String::new();
        if self.start.is_some() {
            let lock = desk.lock;
            let _ = self.change(desk, &self.places, |plan, all| {
                rows::shift_all(plan, all, by, lock);
            });
        } else {
            let lifts = match self.kind {
                Kind::Top | Kind::Space => stands::lifts(desk, by),
                _ => vec![],
            };
            desk.doc.slide_and(by, |plan| stands::put(plan, &lifts));
            more = stands::says(&lifts) + &select::along(desk);
        }
        self.words = format!("Move {what}");
        let says = select::says(by);
        self.says = format!("{says}{}{}{more}", self.joins(desk), magnet::says(desk));
        self.tag = says;
    }

    fn turn(&mut self, axis: usize, turned: f64, what: &str, desk: &mut Desk) {
        let kept = &self.base;
        let free = self.start.is_none() && turn::turns_freely(kept, &self.places);
        let step = match (free, desk.grid.loose || desk.snaps() == Snap::Off) {
            (false, _) => 90.0,
            (true, true) => 1.0,
            (true, false) => desk.strip.turn_by.max(1.0),
        };
        let own = self
            .single(desk)
            .and_then(|(kind, row)| own_angle(kind, row));
        let own = own.filter(|_| free && axis == 1);
        let base = own.unwrap_or(self.before);
        let by = if turned.abs() < 1.0 {
            0.0
        } else {
            ((base + turned) / step).round() * step - base
        };
        let about = self.hub;
        let even = turn::even(self.before + by);
        let slip = if free || even.rem_euclid(180.0) == 0.0 {
            [0.0; 3]
        } else {
            grips::settle(self.old, desk)
        };
        let lock = desk.lock;
        let done = self.change(desk, &self.all, |plan, all| {
            if even == 0.0 {
                return;
            }
            if axis != 1 {
                turn::tilt(plan, all, about, axis, even);
                return;
            }
            turn::turn(plan, all, [about[0], about[2]], How::Turn(even));
            if slip != [0.0; 3] {
                rows::shift_all(plan, all, slip, lock);
            }
        });
        if let Err(why) = done {
            self.says = why;
            return;
        }
        let along = select::come_along(self.all.len().saturating_sub(self.places.len()));
        self.words = format!("Turn {what}");
        let now = own.map_or(String::new(), |own| {
            format!(", now {}\u{b0}", number(turn::even(own + by)))
        });
        let around = if axis == 1 {
            String::new()
        } else {
            format!(" around {}", NAMES[axis])
        };
        let lost = breaks(desk);
        self.says = format!("Turned by {}\u{b0}{around}{now}{along}{lost}", signed(by));
        self.tag = format!("{}\u{b0}{now}", signed(by));
        let next = (!free && by == 0.0 && turned.abs() > 1.0).then(|| 90.0 * turned.signum());
        if let Some(next) = next {
            self.says = format!("It turns by 90\u{b0}, go on to {}\u{b0}", signed(next));
            self.tag = format!("next {}\u{b0}", signed(next));
        }
        let from = match &self.track {
            Track::Round { last, sum, .. } => last - sum,
            _ => 0.0,
        };
        self.sweep = Some(Sweep {
            at: self.at,
            axis,
            from,
            by,
            next,
        });
    }

    pub fn end(self, desk: &mut Desk) {
        if let Some(copy) = self.copy {
            copy.end(desk);
        } else if self.start.is_some() {
        } else if desk.doc.plan() == desk.doc.kept() {
            desk.doc.drop_sketch();
        } else {
            desk.doc.keep(&self.words);
            if let (Grip::Ring(axis), Some(sweep)) = (self.grip, self.sweep) {
                desk.draft.spin = Some(Spin {
                    places: self.places,
                    hub: self.hub,
                    axis,
                    all: self.all,
                    old: self.old,
                    base: self.base,
                    total: turn::even(self.before + sweep.by),
                    after: desk.doc.kept().clone(),
                });
            }
        }
    }

    fn wall(&mut self, out: [f64; 3], at: [f64; 3], by: [f64; 3], desk: &mut Desk) {
        let Some(lead) = self.walls.first() else {
            return;
        };
        let far: f64 = (0..3).map(|i| out[i] * by[i]).sum();
        let way = lead.way();
        let far = match (lead.axis, lead.box_) {
            (Some(i), Some(old)) => {
                let new = magnet::sized(desk, old, way, out.map(|v| v * far), &self.places);
                if way[i] > 0 {
                    new.1[i] - old.1[i]
                } else {
                    old.0[i] - new.0[i]
                }
            }
            (Some(i), None) => (desk.snapped(at[i] + out[i] * far) - at[i]) * out[i].signum(),
            _ => desk.snapped(far),
        };
        let rooms = self.rooms(desk);
        let rock = magnet::rock(desk);
        let stops = |wall: &Wall| {
            let (new, i) = wall.pushed(far).zip(wall.axis)?;
            let rock = rock.filter(|_| wall.place.list == "rooms")?;
            let way = wall.way();
            let off = near::keeps(&rooms, new, way, rock);
            Some(if way[i] > 0 {
                far - (new.1[i] - off.1[i])
            } else {
                far - (off.0[i] - new.0[i])
            })
        };
        let went = self.walls.iter().filter_map(stops).fold(far, f64::min);
        let _ = self.change(desk, &self.places, |plan, all| {
            for wall in &self.walls {
                let place = if self.start.is_some() {
                    all[0]
                } else {
                    wall.place
                };
                wall.push(plan, place, went);
            }
        });
        let went = lead
            .gone(desk)
            .filter(|_| self.start.is_none())
            .unwrap_or(went);
        let room = Some(lead.place).filter(|p| p.list == "rooms");
        let now = room.and_then(|p| size::limits(p.list, desk.doc.row(&p)?));
        let joins = now.map_or(String::new(), |now| joins_with(&rooms, self.old, now));
        let (title, name) = if self.walls.len() > 1 {
            (sides::title(desk), sides::title(desk))
        } else {
            let words = sides::said(desk, &lead.place, &lead.side);
            (format!("{}, {words}", self.what(desk)), first_up(&words))
        };
        self.words = format!("Push {title}");
        if let Some(now) = lead.pushed(went) {
            magnet::checks(desk, now);
        }
        let holds = magnet::says(desk);
        self.went = went;
        self.says = format!("{name} {}{joins}{}{holds}", signed(went), breaks(desk));
        self.tag = signed(went);
    }
}

impl Pull {
    pub fn show_walls(&self, ui: &mut Ui, view: &Flat) {
        let tint = colour::CHOSEN;
        for wall in &self.walls {
            let to =
                |p: [f64; 3], far: f64| view.to_view([0, 1, 2].map(|i| p[i] + wall.out[i] * far));
            let mut edges = wall.edges().collect::<Vec<_>>();
            let long = |(p, q): &([f64; 3], [f64; 3])| {
                let (p, q) = (view.to_view(*p), view.to_view(*q));
                (p[0] - q[0]).hypot(p[1] - q[1])
            };
            edges.sort_by(|a, b| long(b).total_cmp(&long(a)));
            let Some((p, q)) = edges.first().copied() else {
                continue;
            };
            let ring = [to(p, 0.0), to(q, 0.0), to(q, self.went), to(p, self.went)];
            ui.paint.shape(&ring, thin(tint, 64));
            ui.paint.line(ring[0], ring[1], 1.0, thin(tint, 150));
        }
    }

    pub fn shows_tag(&self) -> bool {
        let shown = matches!(self.grip, Grip::Wall { .. });
        !shown && !self.tag.is_empty() && !self.shows_sides() && !self.shows_way()
    }

    fn shows_sides(&self) -> bool {
        matches!(self.grip, Grip::Side(_)) && self.kind != Kind::Space && self.frame.turn == 0.0
    }

    fn shows_way(&self) -> bool {
        let moves = matches!(self.grip, Grip::Whole | Grip::Arrow(_) | Grip::Both(_));
        moves && self.kind != Kind::Space
    }

    pub fn show(&self, ui: &mut Ui, view: &Flat, now: Limits) {
        if let Some(copy) = &self.copy {
            copy.show(ui, view);
            return;
        }
        if self.shows_way() || self.kind == Kind::Space && matches!(self.grip, Grip::Arrow(_)) {
            let by = [0, 1, 2].map(|i| now.0[i] - self.old.0[i]);
            grips::went(ui, view, now, by);
            return;
        }
        let sized = matches!(self.grip, Grip::Side(_) | Grip::All);
        if !sized || self.old == Limits::default() || self.frame.turn != 0.0 {
            return;
        }
        let tint = colour::CHOSEN;
        let (old, new) = (grips::shown_in(view, self.old), grips::shown_in(view, now));
        let ends = |a: Area| [a.x, a.x + a.w, a.y, a.y + a.h];
        let ([x0, x1, y0, y1], [u0, u1, v0, v1]) = (ends(old), ends(new));
        let fill = thin(tint, 64);
        for (from, to) in [(x0, u0), (x1, u1)] {
            if (from - to).abs() > 0.5 {
                let part = area(from.min(to), v0, (from - to).abs(), v1 - v0);
                ui.paint.fill(part.cross(&view.area), fill);
            }
        }
        for (from, to) in [(y0, v0), (y1, v1)] {
            if (from - to).abs() > 0.5 {
                let part = area(u0, from.min(to), u1 - u0, (from - to).abs());
                ui.paint.fill(part.cross(&view.area), fill);
            }
        }
        grips::ghost(ui, view, self.old, tint);
        if let Grip::Side(ways) = self.grip
            && self.kind == view.kind
        {
            let (a, b, down) = view.kind.axes();
            let far = |i: usize| signed((now.1[i] - now.0[i]) - (self.old.1[i] - self.old.0[i]));
            let [mx, my] = [f32::midpoint(u0, u1), f32::midpoint(v0, v1)];
            if ways[a] != 0 && far(a) != "0" {
                let x = if ways[a] < 0 { u0 - 34.0 } else { u1 + 64.0 };
                ui.tag([x, my - 18.0], &far(a), tint);
            }
            if ways[b] != 0 && far(b) != "0" {
                let low = (f64::from(ways[b]) * down) > 0.0;
                let y = if low { v1 + 18.0 } else { v0 - 38.0 };
                ui.tag([mx, y], &far(b), tint);
            }
        }
    }
}

fn first_up(words: &str) -> String {
    let mut letters = words.chars();
    letters
        .next()
        .map_or(String::new(), |c| c.to_uppercase().chain(letters).collect())
}

fn whole((min, max): Limits) -> Limits {
    let long = [0, 1, 2].map(|i| max[i] - min[i]);
    let min = min.map(f64::round);
    (min, [0, 1, 2].map(|i| min[i] + long[i]))
}

fn box_words(size: [f64; 3]) -> String {
    let [x, y, z] = size.map(number);
    format!("{x} x {z} x {y}")
}

pub fn own_angle(kind: &str, row: &Value) -> Option<f64> {
    match kind {
        "start" | "exit" | "actors" | "props" if row.get("at").is_some() => {
            Some(size::value(row, "angle", 0.0))
        }
        "blocks" if row.get("corners").is_none() => Some(size::value(row, "turn", 0.0)),
        _ => None,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_door_that_loses_its_place_is_noticed() {
        let plan = |floor: f64, east: f64| {
            json!({
                "rooms": [
                    {"name": "a", "min": [0, 0, 0], "max": [512, 384, 512]},
                    {"name": "b", "min": [640, floor, east], "max": [1152, 384, east + 512.0]}
                ],
                "doors": [{"from": "a", "to": "b"}]
            })
        };
        let door = Place::row("doors", 0);
        assert!(lost(&plan(0.0, 0.0), &door).is_none());
        let floors = lost(&plan(64.0, 0.0), &door).unwrap();
        assert!(floors.message.contains("same floor"), "{}", floors.message);
        let apart = lost(&plan(0.0, 400.0), &door).unwrap();
        assert!(!apart.message.contains("same floor"), "{}", apart.message);
    }
}
