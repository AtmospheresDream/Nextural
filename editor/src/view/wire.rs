use crate::desk::{Kind, Shown};
use crate::doc::Doc;
use crate::live::{Body, Live, Shape};
use crate::look::{Tint, thin, view};
use crate::paint::stage::{Corner, Grid, Line, Mesh};
use crate::plan::fields::key_of;
use crate::plan::{Class, Place, rows};
use crate::view::Limits;
use crate::view::models::Models;
use std::collections::HashSet;
use std::rc::Rc;

pub fn tint(class: Class) -> Tint {
    match class {
        Class::Room => view::ROOM,
        Class::Block => view::SOLID,
        Class::Door => view::DOOR,
        Class::Enemy => view::ENEMY,
        Class::Item => view::ITEM,
        Class::Trigger => view::TRIGGER,
        Class::Light => view::LIGHT,
    }
}

type Key = (u64, u64, u64, u64, Shown, Option<Place>);

pub struct Layer {
    pub far: Mesh,
    pub near: Mesh,
    pub fill: Mesh,
    pub bodies: usize,
}

impl Layer {
    pub fn sheets(&self, kind: Kind, grid: &Grid) -> Grid {
        let mut out = *grid;
        out[deep(kind) * 4 + 2] = -1.0 / (self.bodies + 1) as f32;
        out
    }
}

fn deep(kind: Kind) -> usize {
    let (a, b, _) = kind.axes();
    3 - a - b
}

impl Layer {
    fn new(gl: &Rc<crate::paint::Gl>) -> Result<Layer, String> {
        Ok(Layer {
            far: Mesh::lines(gl)?,
            near: Mesh::lines(gl)?,
            fill: Mesh::faces(gl)?,
            bodies: 0,
        })
    }
}

#[derive(Clone, Copy)]
struct Window {
    bounds: Limits,
    zoom: f64,
}

impl Window {
    fn contains(&self, kind: Kind, (low, high): Limits) -> bool {
        let (a, b, _) = kind.axes();
        [a, b]
            .iter()
            .all(|&k| low[k] >= self.bounds.0[k] && high[k] <= self.bounds.1[k])
    }

    fn shows(&self, kind: Kind, body: &Body) -> bool {
        let (a, b, _) = kind.axes();
        let extra = if body.stand.is_some() {
            (body.max[0] - body.min[0]).max(body.max[2] - body.min[2]) + 40.
        } else {
            2.
        };
        [a, b].iter().all(|&k| {
            body.max[k] + extra >= self.bounds.0[k] && body.min[k] - extra <= self.bounds.1[k]
        })
    }
}

pub struct Wire {
    windows: [Option<Window>; 3],
    dirty: [bool; 3],
    layers: [Layer; 3],
    pub bare: Mesh,
    pub chosen: Mesh,
    pub selected_3d: Mesh,
    pub around: Option<Limits>,
    key: Option<Key>,
}

fn around(shape: &Shape, on: &[&Body], stands: Option<Place>) -> Option<Limits> {
    let holds = |room: &&Body| {
        room.class == Class::Room
            && (stands == Some(room.place)
                || on.iter().any(|b| {
                    let at = b.middle();
                    (0..3).all(|i| at[i] >= room.min[i] - 1.0 && at[i] <= room.max[i] + 1.0)
                }))
    };
    let rooms = shape.bodies.iter().filter(holds);
    super::around(rooms.chain(on.iter().copied()))
}

fn put(out: &mut Vec<Line>, body: &Body, tint: Tint) {
    out.extend(body.lines.iter().map(|[from, to]| Line {
        from: *from,
        to: *to,
        tint,
    }));
}

impl Wire {
    pub fn new(gl: &Rc<crate::paint::Gl>) -> Result<Wire, String> {
        Ok(Wire {
            windows: [None; 3],
            dirty: [false; 3],
            layers: [Layer::new(gl)?, Layer::new(gl)?, Layer::new(gl)?],
            bare: Mesh::lines(gl)?,
            chosen: Mesh::lines(gl)?,
            selected_3d: Mesh::lines(gl)?,
            around: None,
            key: None,
        })
    }

    pub fn prepare(&mut self, flat: &super::Flat) {
        let kind = flat.kind;
        let (a, b, _) = kind.axes();
        let at = flat.place.at;
        let zoom = flat.place.zoom;
        let bounds = |factor: f64| {
            let mut half = [0.; 3];
            half[a] = f64::from(flat.area.w) * factor / zoom;
            half[b] = f64::from(flat.area.h) * factor / zoom;
            (
                [0, 1, 2].map(|i| at[i] - half[i]),
                [0, 1, 2].map(|i| at[i] + half[i]),
            )
        };
        let slot = &mut self.windows[kind as usize - 1];
        if slot.is_none_or(|w| {
            !w.contains(kind, bounds(0.5)) || zoom > w.zoom * 1.5 || zoom < w.zoom * 0.75
        }) {
            *slot = Some(Window {
                bounds: bounds(0.75),
                zoom,
            });
            self.dirty[kind as usize - 1] = true;
        }
    }

    pub fn layer(&self, kind: Kind) -> &Layer {
        &self.layers[(kind as usize).saturating_sub(1)]
    }

    pub fn update(
        &mut self,
        live: &Live,
        doc: &Doc,
        shown: &Shown,
        models: &Models,
        eye: [f64; 3],
    ) {
        let shape = &live.shape;
        let sides = doc.chosen_sides();
        let free = doc.chosen().is_empty() && sides.is_empty() && !doc.is_sketch();
        let stands = free.then(|| super::room_at(shape, eye)).flatten();
        let stands = stands.map(|b| b.place);
        let key = (
            shape.stamp(),
            live.sketched(),
            doc.picks(),
            models.version,
            *shown,
            stands,
        );
        let all = self.key != Some(key);
        if !all && !self.dirty.contains(&true) {
            return;
        }
        self.key = Some(key);
        let chosen = doc.chosen().iter().chain(sides.iter().map(|s| &s.0));
        let held: HashSet<&Place> = chosen.collect();
        let chosen: HashSet<&Place> = doc.chosen().iter().collect();
        let sketch = &live.sketch;
        let new: Vec<Place> = if doc.is_sketch() {
            let own = doc.touched().iter().enumerate();
            let own = own.filter(|(i, p)| *i == 0 || !rows::is_way(p) && p.list != "trims");
            own.map(|(_, p)| *p).collect()
        } else {
            vec![]
        };
        let still = |b: &&Body| !sketch.iter().any(|s| s.place == b.place);
        let mut bodies: Vec<&Body> = shape
            .bodies
            .iter()
            .filter(still)
            .chain(sketch)
            .filter(|b| shown.has(b.class))
            .collect();
        bodies.sort_by_key(|b| b.class);
        let drawn = models.has(shape);
        let on = |b: &&Body| held.contains(&b.place) || new.contains(&b.place);
        let on: Vec<&Body> = bodies.iter().copied().filter(on).collect();
        self.around = around(shape, &on, stands);
        let mut selected_3d = vec![];
        let (mut picked, mut bare) = (vec![], vec![]);
        let mut layers = [(); 3].map(|()| (vec![], vec![], vec![]));
        if shown.has(Class::Light) {
            for mover in shape
                .geometry
                .movers
                .iter()
                .filter(|m| m.zone.place.is_none() && m.zone.skin.starts_with("nxshaft"))
            {
                for quad in mover.mesh.vertices.as_chunks::<4>().0 {
                    let point = |i: usize| [0, 1, 2].map(|a| mover.zone.at[a] + quad[i].at[a]);
                    for (a, b) in [(0, 1), (1, 2), (2, 3)] {
                        let line = Line {
                            from: point(a),
                            to: point(b),
                            tint: [116, 158, 206, 152],
                        };
                        for (_, near, _) in &mut layers {
                            near.push(line);
                        }
                    }
                }
            }
        }
        let count = bodies.len();
        for (order, body) in bodies.into_iter().enumerate() {
            let tint = match key_of(&shape.plan, &body.place) {
                Some(key) => view::KEYS[key],
                None if body.class == Class::Light => doc
                    .row(&body.place)
                    .and_then(|row| rows::numbers::<3>(row.get("color")))
                    .map(|rgb| {
                        let [r, g, b] = rgb.map(|v| (v * 255.0).round() as u8);
                        [r, g, b, 255]
                    })
                    .unwrap_or(view::LIGHT),
                None => tint(body.class),
            };
            let room = body.class == Class::Room;
            let part = sides.iter().any(|s| s.0 == body.place);
            let on = chosen.contains(&body.place) || new.contains(&body.place) && !part;
            let hidden = shown.clean_lights
                && (body.place.list == "movers"
                    && doc
                        .row(&body.place)
                        .is_some_and(|r| super::scene::light_helper(rows::word(r, "texture")))
                    || matches!(body.place.list, "windows" | "rooms")
                        && shape.geometry.shafts.contains(&body.place));
            if all && on {
                put(&mut picked, body, view::CHOSEN);
                if !hidden {
                    put(&mut selected_3d, body, view::CHOSEN);
                }
            } else if all
                && !hidden
                && (body.class != Class::Light || shown.lamp_marks)
                && !room
                && body.class != Class::Block
                && body.place.list != "doors"
                && !(shown.textures
                    && drawn.contains(&body.place)
                    && !(shown.clean_lights && body.class == Class::Light))
            {
                put(&mut bare, body, tint);
            }
            for ((far, near, fill), kind) in layers.iter_mut().zip(&Kind::ALL[1..]) {
                if !all && !self.dirty[*kind as usize - 1] {
                    continue;
                }
                if !on
                    && let Some(window) = self.windows[*kind as usize - 1]
                    && !window.shows(*kind, body)
                {
                    continue;
                }
                let is_near = super::is_near(self.around, *kind, body);
                if !on {
                    put(if is_near { near } else { far }, body, tint);
                }
                if is_near && (!on || room) {
                    let part = if room { 24 } else { 88 };
                    fill.extend(body.fill.iter().flatten().map(|at| {
                        let mut at = *at;
                        at[deep(*kind)] = order as f32;
                        Corner {
                            at,
                            from: [0.0; 2],
                            tint: thin(tint, part),
                        }
                    }));
                }
            }
        }
        if all {
            self.bare.set_lines(&bare);
            self.chosen.set_lines(&picked);
            self.selected_3d.set_lines(&selected_3d);
        }
        for (i, (layer, (far, near, fill))) in self.layers.iter_mut().zip(&layers).enumerate() {
            if !all && !self.dirty[i] {
                continue;
            }
            self.dirty[i] = false;
            layer.far.set_lines(far);
            layer.near.set_lines(near);
            layer.fill.set_faces(fill);
            layer.bodies = count;
        }
    }
}
