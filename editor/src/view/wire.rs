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

pub struct Wire {
    layers: [Layer; 3],
    pub bare: Mesh,
    pub chosen: Mesh,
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
            layers: [Layer::new(gl)?, Layer::new(gl)?, Layer::new(gl)?],
            bare: Mesh::lines(gl)?,
            chosen: Mesh::lines(gl)?,
            around: None,
            key: None,
        })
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
            shape.version,
            live.sketched(),
            doc.picks(),
            models.version,
            *shown,
            stands,
        );
        if self.key == Some(key) {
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
        let (mut picked, mut bare) = (vec![], vec![]);
        let mut layers = [(); 3].map(|()| (vec![], vec![], vec![]));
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
            if on {
                put(&mut picked, body, view::CHOSEN);
            } else if !room
                && body.class != Class::Block
                && body.place.list != "doors"
                && !(shown.textures && drawn.contains(&body.place))
            {
                put(&mut bare, body, tint);
            }
            for ((far, near, fill), kind) in layers.iter_mut().zip(&Kind::ALL[1..]) {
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
        self.bare.set_lines(&bare);
        self.chosen.set_lines(&picked);
        for (layer, (far, near, fill)) in self.layers.iter_mut().zip(&layers) {
            layer.far.set_lines(far);
            layer.near.set_lines(near);
            layer.fill.set_faces(fill);
            layer.bodies = count;
        }
    }
}
