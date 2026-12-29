pub mod block;
pub mod connect;
pub mod cut;
pub mod door;
pub mod draft;
pub mod draw;
pub mod go;
pub mod grips;
pub mod handles;
pub mod height;
pub mod lift;
pub mod light;
pub mod magnet;
pub mod preview;
pub mod pull;
pub mod room;
pub mod select;
pub mod sides;
pub mod stands;
pub mod texture;
pub mod thing;
pub mod turning;

use crate::commands::{self, Do, Menu};
use crate::desk::{Aimed, Desk, Kind, Tool, Want};
use crate::keys;
use crate::look::Tint;
use crate::paint::{Area, stage::Port};
use crate::parts::space::Shared as Eye;
use crate::plan::size::Limits;
use crate::ui::{Touch, Ui};
use crate::view::Flat;
use crate::window::Button;

#[derive(Clone, Copy)]
pub struct Space {
    pub area: Area,
    pub eye: Eye,
    pub port: Option<Port>,
    pub right: bool,
}

impl Space {
    pub fn ray(&self, spot: [f32; 2]) -> [f64; 3] {
        self.eye.ray(self.area, spot)
    }

    pub fn to_view(&self, p: [f64; 3]) -> Option<[f32; 2]> {
        self.eye.to_view(self.area, p)
    }
}

pub fn space_line(ui: &mut Ui, view: &Space, p: [f64; 3], q: [f64; 3], tint: Tint) {
    space_stroke(ui, view, p, q, 1.5, tint);
}

fn space_stroke(ui: &mut Ui, view: &Space, p: [f64; 3], q: [f64; 3], width: f32, tint: Tint) {
    let ahead = view.eye.ahead();
    let deep = |p: [f64; 3]| {
        (0..3)
            .map(|i| (p[i] - view.eye.at[i]) * ahead[i])
            .sum::<f64>()
    };
    let (mut p, mut q) = (p, q);
    let (dp, dq) = (deep(p), deep(q));
    let least = 8.0;
    if dp < least && dq < least {
        return;
    }
    let at = |t: f64| [0, 1, 2].map(|i| p[i] + (q[i] - p[i]) * t);
    let near = at((least - dp) / (dq - dp));
    if dp < least {
        p = near;
    } else if dq < least {
        q = near;
    }
    if let (Some(p), Some(q)) = (view.to_view(p), view.to_view(q)) {
        ui.paint.line(p, q, width, tint);
    }
}

pub fn space_box(ui: &mut Ui, view: &Space, (min, max): Limits, tint: Tint) {
    ui.paint.clip(view.area);
    let at = |i: usize| [0, 1, 2].map(|k| if i >> k & 1 == 0 { min[k] } else { max[k] });
    for i in 0..8 {
        for k in 0..3 {
            if i >> k & 1 == 0 {
                space_line(ui, view, at(i), at(i | 1 << k), tint);
            }
        }
    }
    ui.paint.unclip();
}

pub trait Hand {
    fn tick(&mut self, _ui: &mut Ui, _desk: &mut Desk) {}

    fn flat(&mut self, _ui: &mut Ui, _view: &Flat, _touch: &Touch, _desk: &mut Desk) {}

    fn flat_over(&mut self, _ui: &mut Ui, _view: &Flat, _desk: &mut Desk) {}

    fn space(&mut self, _ui: &mut Ui, _view: &Space, _touch: &Touch, _desk: &mut Desk) {}

    fn space_over(&mut self, _ui: &mut Ui, _view: &Space, _desk: &mut Desk) {}

    fn order(&mut self, _id: Do, _ui: &mut Ui, _desk: &mut Desk) -> bool {
        false
    }

    fn drags(&self) -> bool {
        false
    }

    fn drop(&mut self, _desk: &mut Desk) {}
}

#[derive(Default)]
pub struct Tools {
    select: select::Select,
    room: room::Room,
    door: door::Door,
    block: block::Block,
    lift: lift::Lift,
    thing: thing::Thing,
    light: light::Light,
    connect: connect::Connect,
    texture: texture::Texture,
    cut: cut::Cut,
    grips: grips::Grips,
    last: Tool,
}

impl Tools {
    fn of(&mut self, tool: Tool) -> &mut dyn Hand {
        match tool {
            Tool::Select => &mut self.select,
            Tool::Room => &mut self.room,
            Tool::Door => &mut self.door,
            Tool::Block => &mut self.block,
            Tool::Lift => &mut self.lift,
            Tool::Thing => &mut self.thing,
            Tool::Light => &mut self.light,
            Tool::Connect => &mut self.connect,
            Tool::Texture => &mut self.texture,
            Tool::Cut => &mut self.cut,
        }
    }
}

fn with<R>(desk: &mut Desk, act: impl FnOnce(&mut Tools, &mut Desk) -> R) -> R {
    let mut tools = std::mem::take(&mut desk.tools);
    if tools.last != desk.tool {
        tools.grips.drop(desk);
        tools.of(tools.last).drop(desk);
        tools.last = desk.tool;
    }
    let out = act(&mut tools, desk);
    desk.tools = tools;
    out
}

pub fn tick(ui: &mut Ui, desk: &mut Desk) {
    desk.grid.loose = ui.holds() && keys::ctrl(ui.mods);
    height::tick(ui, desk);
    if preview::tick(ui, desk) {
        return;
    }
    if desk.aims().is_some() && ui.key(keys::ESC).is_some() {
        desk.aim = Default::default();
        desk.say("");
    }
    sides::tick(ui, desk);
    with(desk, |tools, desk| {
        tools.grips.tick(ui, desk);
        tools.of(desk.tool).tick(ui, desk);
        if desk.tool != Tool::Select && grips::works(desk.tool) && !tools.grips.is_on() {
            select::arrows(ui, desk);
        }
        if draft::is_on(desk) && !tools.grips.is_on() {
            if ui.key(keys::ESC).is_some() {
                draft::drop(desk);
            } else if ui.key(keys::ENTER).is_some() || ui.key(keys::PAD_ENTER).is_some() {
                draft::keep(desk);
            }
        }
        draft::show(desk);
    });
}

pub fn flat(ui: &mut Ui, view: &Flat, touch: &Touch, desk: &mut Desk) {
    magnet::enter(desk, touch, view.kind, magnet::Look::Flat(*view));
    if height::flat(ui, desk, view, touch) || preview::flat(ui, desk, view, touch) {
        return;
    }
    if let Some(want) = desk.aims() {
        if touch.press == Some(Button::Left) {
            let at = view.to_map(ui.mouse);
            let hit = match want {
                Want::Spot => {
                    let (a, b, _) = view.kind.axes();
                    let mut at = at;
                    (at[a], at[b]) = (desk.snapped(at[a]), desk.snapped(at[b]));
                    Some(Aimed::Spot(at.map(f64::round)))
                }
                Want::Thing => {
                    let hits = select::hits(ui, view, desk);
                    hits.first().map(|h| Aimed::Thing(h.place))
                }
            };
            if let Some(hit) = hit {
                desk.aim_hit(hit);
                ui.again();
            }
        }
        return;
    }
    with(desk, |tools, desk| {
        if !grips::works(desk.tool) || !tools.grips.flat(ui, view, touch, desk) {
            tools.of(desk.tool).flat(ui, view, touch, desk);
        }
    });
    magnet::leave(desk, touch);
}

pub fn flat_over(ui: &mut Ui, view: &Flat, desk: &mut Desk) {
    height::flat_over(ui, desk, view);
    if preview::flat_over(ui, desk, view) {
        return;
    }
    with(desk, |tools, desk| {
        tools.of(desk.tool).flat_over(ui, view, desk);
        if grips::works(desk.tool) {
            tools.grips.flat_over(ui, view, desk);
        }
    });
    magnet::flat_over(ui, view, desk);
}

pub fn space(ui: &mut Ui, view: &Space, touch: &Touch, desk: &mut Desk) {
    magnet::enter(desk, touch, Kind::Space, magnet::Look::Space(*view));
    if height::space(ui, desk, view, touch) || preview::space(ui, desk, view, touch) {
        return;
    }
    if let Some(want) = desk.aims() {
        if touch.press == Some(Button::Left) {
            let ray = view.ray(ui.mouse);
            let hit = desk.strikes(view.eye.at, ray);
            let hit = hit.and_then(|h| match want {
                Want::Spot => Some(Aimed::Spot(h.at.map(f64::round))),
                Want::Thing => desk.now(h.place).map(Aimed::Thing),
            });
            if let Some(hit) = hit {
                desk.aim_hit(hit);
                ui.again();
            }
        }
        return;
    }
    with(desk, |tools, desk| {
        if !grips::works(desk.tool) || !tools.grips.space(ui, view, touch, desk) {
            tools.of(desk.tool).space(ui, view, touch, desk);
        }
    });
    magnet::leave(desk, touch);
}

pub fn space_over(ui: &mut Ui, view: &Space, desk: &mut Desk) {
    height::space_over(ui, desk, view);
    if preview::space_over(ui, desk, view) {
        return;
    }
    with(desk, |tools, desk| {
        tools.of(desk.tool).space_over(ui, view, desk);
        if grips::works(desk.tool) {
            tools.grips.space_over(ui, view, desk);
        }
    });
    magnet::space_over(ui, view, desk);
}

pub fn order(id: Do, ui: &mut Ui, desk: &mut Desk) -> bool {
    if height::order(id, desk) || preview::order(id, desk) || door::order(id, desk) {
        return true;
    }
    with(desk, |tools, desk| {
        if tools.grips.is_on() && id == Do::Undo {
            tools.grips.drop(desk);
            return true;
        }
        if (tools.grips.is_on() || tools.of(desk.tool).drags()) && id != Do::Undo {
            let menu = commands::of(id).menu.map(|m| m.0);
            return !matches!(menu, Some(Menu::File | Menu::View | Menu::Help));
        }
        if tools.of(desk.tool).order(id, ui, desk) {
            return true;
        }
        if sides::order_of(id, desk) || handles::order(id, desk) || turning::order(id, desk) {
            return true;
        }
        draft::is_on(desk) && draft::takes(id, desk)
    })
}

pub fn drop(desk: &mut Desk) {
    with(desk, |tools, desk| {
        tools.grips.drop(desk);
        tools.of(desk.tool).drop(desk);
    });
}
