use super::Part;
use crate::commands::Do;
use crate::desk::{Desk, Tool};
use crate::files::Files;
use crate::keys;
use crate::look::{Theme, thin, view};
use crate::paint::Area;
use crate::paint::stage::{Corner, Grid, Line, Mesh, PEN, Pen, Port, moved};
use crate::plan::{Place, class, rows};
use crate::tools;
use crate::ui::{Style, Touch, Ui};
use crate::view::scene::Scene;
use crate::view::{look_at, walk};
use crate::window::{Button, Shape as Pointer};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug)]
pub struct Shared {
    pub at: [f64; 3],
    pub yaw: f64,
    pub pitch: f64,
}

impl Default for Shared {
    fn default() -> Self {
        Shared {
            at: [-700.0, 520.0, 900.0],
            yaw: 37.0,
            pitch: -22.0,
        }
    }
}

pub const HALF_VIEW: f64 = 0.6623;
const NEAR: f64 = 4.0;
const FAR: f64 = 65536.0;

impl Shared {
    pub fn axes(&self) -> [[f64; 3]; 3] {
        let (sy, cy) = self.yaw.to_radians().sin_cos();
        let (sp, cp) = self.pitch.to_radians().sin_cos();
        [
            [cy, 0.0, sy],
            [-sy * sp, cp, cy * sp],
            [sy * cp, sp, -cy * cp],
        ]
    }

    pub fn ahead(&self) -> [f64; 3] {
        self.axes()[2]
    }

    pub fn grid(&self, area: Area) -> Grid {
        let [right, up, ahead] = self.axes();
        let f = 1.0 / HALF_VIEW;
        let wide = f * f64::from(area.h) / f64::from(area.w.max(1.0));
        let (p, q) = (
            (FAR + NEAR) / (FAR - NEAR),
            -2.0 * FAR * NEAR / (FAR - NEAR),
        );
        let off = |v: [f64; 3]| -(0..3).map(|i| v[i] * self.at[i]).sum::<f64>();
        let mut out = [0.0; 16];
        for i in 0..3 {
            out[i * 4] = (right[i] * wide) as f32;
            out[i * 4 + 1] = (up[i] * f) as f32;
            out[i * 4 + 2] = (ahead[i] * p) as f32;
            out[i * 4 + 3] = ahead[i] as f32;
        }
        out[12] = (off(right) * wide) as f32;
        out[13] = (off(up) * f) as f32;
        out[14] = (off(ahead) * p + q) as f32;
        out[15] = off(ahead) as f32;
        out
    }

    pub fn ray(&self, area: Area, spot: [f32; 2]) -> [f64; 3] {
        let [right, up, ahead] = self.axes();
        let [x, y] = area.middle();
        let half = f64::from(area.h) / 2.0;
        let a = f64::from(spot[0] - x) / half * HALF_VIEW;
        let b = f64::from(y - spot[1]) / half * HALF_VIEW;
        [0, 1, 2].map(|i| ahead[i] + right[i] * a + up[i] * b)
    }

    pub fn to_view(&self, area: Area, p: [f64; 3]) -> Option<[f32; 2]> {
        let [right, up, ahead] = self.axes();
        let by = [0, 1, 2].map(|i| p[i] - self.at[i]);
        let of = |v: [f64; 3]| (0..3).map(|i| v[i] * by[i]).sum::<f64>();
        let deep = of(ahead);
        let half = f64::from(area.h) / 2.0 / HALF_VIEW;
        let [x, y] = area.middle();
        (deep > NEAR).then(|| {
            [
                x + (of(right) / deep * half) as f32,
                y - (of(up) / deep * half) as f32,
            ]
        })
    }
}

const BIAS: f32 = 2e-5;
const BLIND: [&str; 2] = ["You are in the rock.", "Click here to go back in."];

fn steps(desk: &mut Desk, by: [f64; 3]) {
    desk.space.at = if desk.theme == Theme::Classic {
        [0, 1, 2].map(|i| desk.space.at[i] + by[i])
    } else {
        walk::goes(&desk.live.shape, desk.space.at, by)
    };
}

#[derive(Default)]
pub struct Space {
    lines: Option<Mesh>,
    marks: Option<(Mesh, Mesh)>,
    hover: Option<Mesh>,
    scene: Scene,
    about: [i32; 2],
    height: f32,
    last: Option<Instant>,
    far: f32,
    looks: bool,
    faster: i32,
    deep: f64,
    blind: Option<((u64, [f64; 6]), bool)>,
    filmed: (Vec<(Place, String)>, u64),
}

pub fn back_in(desk: &mut Desk) {
    let shape = desk.live.shape.clone();
    if let Some(room) = walk::room_near(&shape, desk.space.at) {
        look_at(desk, (room.min, room.max), true);
    }
}

fn says_blind(ui: &mut Ui, area: Area) {
    let lines = BLIND.map(|words| ui.wrap(words, area.w - 32.0));
    let count = lines.iter().map(Vec::len).sum::<usize>() as f32;
    let mut at = [
        area.x + 16.0,
        (area.y + (area.h - count * 16.0) / 2.0).round(),
    ];
    for (style, lines) in [Style::Bold, Style::Text].into_iter().zip(lines) {
        for words in lines {
            ui.write_in(style, at, &words, view::NAME);
            if style == Style::Text {
                let wide = ui.whole(&words);
                ui.paint.across(at[0], at[1] + 16.0, wide, view::NAME);
            }
            at[1] += 16.0;
        }
    }
}

pub(super) fn loading(ui: &mut Ui, area: Area) {
    if area.h < 72. || area.w < 120. {
        return;
    }
    let long = "Nearby rooms only. Gaps may close as the map loads.";
    let words = if area.w < ui.whole(long) + 20. {
        "Nearby rooms only"
    } else {
        long
    };
    let look = ui.look();
    let width = (ui.whole(words) + 12.).min(area.w - 8.);
    let rect = crate::paint::area(area.x + 4., area.y + area.h - 26., width, 22.);
    ui.paint.fill(rect, look.ground);
    ui.say_in(
        crate::paint::area(rect.x + 5., rect.y + 3., width - 10., 16.),
        words,
        look.ink,
    );
}

impl Space {
    fn is_blind(&mut self, area: Area, desk: &Desk) -> bool {
        if desk.theme == Theme::Classic {
            return false;
        }
        let eye = desk.space;
        let wide = f64::from(area.w / area.h.max(1.0));
        let now = (
            desk.live.shape.stamp(),
            [eye.at[0], eye.at[1], eye.at[2], eye.yaw, eye.pitch, wide],
        );
        if self.blind.is_none_or(|b| b.0 != now) {
            let shape = &desk.live.shape;
            let some = walk::room_near(shape, eye.at).is_some();
            self.blind = Some((now, some && walk::is_blind(shape, &eye, wide)));
        }
        self.blind.is_some_and(|b| b.1)
    }

    fn speed(&self) -> f64 {
        (900.0 * 1.25f64.powi(self.faster)).round()
    }

    fn turns(&mut self, ui: &mut Ui, by: [f32; 2], eye: &mut Shared) {
        ui.grab = true;
        eye.yaw = (eye.yaw + f64::from(by[0]) * 0.2).rem_euclid(360.0);
        eye.pitch = (eye.pitch - f64::from(by[1]) * 0.2).clamp(-89.0, 89.0);
        self.far += by[0].abs() + by[1].abs();
    }

    fn walks(&mut self, ui: &mut Ui, desk: &mut Desk) {
        let eye = desk.space;
        let mut goes = [0.0; 3];
        let now = Instant::now();
        let step = self
            .last
            .replace(now)
            .map_or(0.0, |t| (now - t).as_secs_f64().min(0.1));
        let [right, _, ahead] = eye.axes();
        let up = [0.0, 1.0, 0.0];
        let more = if keys::shift(ui.mods) { 2.7 } else { 1.0 };
        let fast = self.speed() * more;
        let mut moves = false;
        for (keys, way, by) in [
            (['w' as u32, keys::UP], ahead, 1.0),
            (['s' as u32, keys::DOWN], ahead, -1.0),
            (['d' as u32, keys::RIGHT], right, 1.0),
            (['a' as u32, keys::LEFT], right, -1.0),
            (['e' as u32, keys::SPACE], up, 1.0),
            (['q' as u32; 2], up, -1.0),
        ] {
            if !keys::ctrl(ui.mods) && keys.iter().any(|k| ui.is_down(*k)) {
                goes = [0, 1, 2].map(|i| goes[i] + way[i] * by * fast * step);
                moves = true;
            }
        }
        if moves {
            steps(desk, goes);
            self.far = f32::MAX;
            ui.wake_in(Duration::ZERO);
        }
    }

    fn pans(&mut self, ui: &mut Ui, area: Area, touch: &Touch, desk: &mut Desk) {
        if touch.press.is_some() {
            let ray = desk.space.ahead();
            let hit = desk.strikes(desk.space.at, ray);
            self.deep = hit.map_or(1024.0, |h| h.far).clamp(64.0, 8192.0);
        }
        let [right, up, _] = desk.space.axes();
        let part = self.deep * HALF_VIEW * 2.0 / f64::from(area.h.max(1.0));
        let [x, y] = touch.by.map(|v| f64::from(v) * part);
        steps(desk, [0, 1, 2].map(|i| up[i] * y - right[i] * x));
        ui.cursor = Pointer::Move;
    }

    fn ground(&mut self, ui: &mut Ui, port: &Port, grid: &Grid, at: [f64; 3], y: f32) {
        let about = [0, 2].map(|i| (at[i] / 1024.0).round() as i32 * 8);
        if self.lines.is_none() || self.about != about || self.height != y {
            self.height = y;
            let line = |from: [f32; 3], to: [f32; 3], at: i32| Line {
                from,
                to,
                tint: thin([255; 4], if at == 0 { 110 } else { 40 }),
            };
            let all: Vec<Line> = (-64..=64)
                .flat_map(|i| {
                    let at = |k: usize, i: i32| (about[k] + i) as f32 * 128.0;
                    let (x, z) = (at(0, i), at(1, i));
                    [
                        line([x, y, at(1, -64)], [x, y, at(1, 64)], about[0] + i),
                        line([at(0, -64), y, z], [at(0, 64), y, z], about[1] + i),
                    ]
                })
                .collect();
            self.about = about;
            if self.lines.is_none() {
                self.lines = Mesh::lines(&ui.gl).ok();
            }
            if let Some(mesh) = &mut self.lines {
                mesh.set_lines(&all);
            }
        }
        if let Some(mesh) = &self.lines {
            ui.stage.lines(port, grid, mesh, &FREE);
        }
    }

    fn map(&mut self, ui: &mut Ui, port: &Port, grid: &Grid, desk: &mut Desk, over: Option<Area>) {
        let shown = crate::view::shown(desk);
        let shape = desk.live.shape.clone();
        let skins = desk.shown.textures.then_some(&mut desk.skins);
        let eye = desk.space.at;
        let sky = desk.sky.cube().map(|cube| (eye, cube));
        let sky = sky.filter(|_| desk.shown.textures);
        let lighting = desk.shown.lighting && desk.shown.textures;
        let light = (lighting && !shape.partial)
            .then(|| desk.light.fit(&shape))
            .flatten();
        let draw = (shape.stamp(), &shape.draw, eye, shown);
        self.scene.show(ui, grid, draw, skins, sky, light);
        if shown.textures && shown.beams && !shape.geometry.shafts.is_empty() {
            ui.wake_in(std::time::Duration::from_millis(33));
        }
        desk.live.draft(&desk.doc, &desk.models);
        let lag = desk.live.lag(&desk.doc);
        if desk.shown.textures {
            let away = moved(grid, lag);
            let doc = &desk.doc;
            let along = &doc.drift().places;
            let grid = |place: &Place| {
                if shown.clean_lights && place.list == "lights" {
                    return None;
                }
                let class = rows::row(&shape.plan, place).map(|row| class(place, row));
                class.filter(|c| shown.has(*c))?;
                let goes = doc.is_chosen(place) || along.contains(place);
                if !goes
                    && let Some(b) = shape.body(place)
                    && !shape.draw.rooms.model(&self.scene.view, grid, b.min, b.max)
                {
                    return None;
                }
                Some(if goes { away } else { *grid })
            };
            let light = &desk.light;
            let tint = |place: &Place| {
                if lighting && !doc.is_chosen(place) {
                    light.tint(place)
                } else {
                    [255; 4]
                }
            };
            desk.models.show(ui, &shape, grid, tint);
        }
        let hover = over
            .filter(|_| shown.lights && !shown.lamp_marks)
            .and_then(|area| {
                let ray = desk.space.ray(area, ui.mouse);
                let hit = desk.strikes(eye, ray)?;
                (hit.place.list == "lights" && !desk.doc.is_chosen(&hit.place))
                    .then(|| shape.body(&hit.place))
                    .flatten()
            });
        let Some(wire) = &mut desk.wire else {
            return;
        };
        wire.update(&desk.live, &desk.doc, &shown, &desk.models, eye);
        let mut near = *grid;
        for i in 0..4 {
            near[i * 4 + 2] -= BIAS * grid[i * 4 + 3];
        }
        ui.stage.depth(true);
        ui.stage.lines(port, &near, &wire.bare, &FREE);
        if let Some(body) = hover {
            if self.hover.is_none() {
                self.hover = Mesh::lines(&ui.gl).ok();
            }
            if let Some(mesh) = &mut self.hover {
                let lines: Vec<_> = body
                    .lines
                    .iter()
                    .map(|[from, to]| Line {
                        from: *from,
                        to: *to,
                        tint: view::LIGHT,
                    })
                    .collect();
                mesh.set_lines(&lines);
                ui.stage.lines(port, &near, mesh, &FREE);
            }
        }
        ui.stage.depth(false);
        let near = moved(&near, lag);
        let thin = Pen {
            tint: [255, 255, 255, 90],
            ..FREE
        };
        ui.stage.lines(port, &near, &wire.selected_3d, &thin);
        ui.stage.depth(true);
        let thick = Pen { wide: 3.0, ..FREE };
        ui.stage.lines(port, &near, &wire.selected_3d, &thick);
        ui.stage.depth(false);
        self.sides(ui, port, &near, desk);
    }

    fn sides(&mut self, ui: &mut Ui, port: &Port, grid: &Grid, desk: &Desk) {
        let marks = tools::sides::marks(desk);
        if marks.is_empty() {
            self.filmed.0.clear();
            return;
        }
        let (mut lines, mut faces) = (vec![], vec![]);
        for sheet in marks.iter().flat_map(|m| &m.sheets) {
            let ring = &sheet.ring;
            for (from, to) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                lines.push(Line {
                    from: from.map(|v| v as f32),
                    to: to.map(|v| v as f32),
                    tint: view::CHOSEN,
                });
            }
            for part in tools::sides::parts(sheet) {
                let corner = |p: &[f64; 3]| Corner {
                    at: p.map(|v| v as f32),
                    from: [0.0; 2],
                    tint: thin(view::CHOSEN, FILM),
                };
                for i in 2..part.len() {
                    faces.extend([&part[0], &part[i - 1], &part[i]].map(corner));
                }
            }
        }
        if self.marks.is_none() {
            self.marks = Mesh::lines(&ui.gl).ok().zip(Mesh::faces(&ui.gl).ok());
        }
        let (chosen, version) = (desk.doc.chosen_sides(), desk.doc.version());
        let bare = changed(&mut self.filmed, chosen, version) || ui.is_open("values.texture");
        if let Some((edges, films)) = &mut self.marks {
            if desk.tool == Tool::Select && !bare {
                films.set_faces(&faces);
                ui.stage.depth(true);
                ui.stage.faces(grid, films, 0..faces.len(), None, [255; 4]);
                ui.stage.depth(false);
            }
            edges.set_lines(&lines);
            let pale = Pen {
                tint: [255, 255, 255, 90],
                ..FREE
            };
            ui.stage.lines(port, grid, edges, &pale);
            ui.stage.depth(true);
            let thick = Pen { wide: 3.0, ..FREE };
            ui.stage.lines(port, grid, edges, &thick);
            ui.stage.depth(false);
        }
    }
}

const FILM: u8 = 18;

fn changed(seen: &mut (Vec<(Place, String)>, u64), chosen: &[(Place, String)], now: u64) -> bool {
    if seen.0 != chosen {
        *seen = (chosen.to_vec(), now);
    }
    seen.1 != now
}
const FREE: Pen = Pen { snap: false, ..PEN };

fn detail(desk: &mut Desk, place: Place) {
    let shape = desk.live.shape.clone();
    let Some(room) = shape.body(&place) else {
        return;
    };
    desk.doc.choose(&[place]);
    desk.shown.uncover(room.class);
    crate::view::fit(desk, (room.min, room.max), true);
    let middle = room.middle();
    let size = [0, 1, 2].map(|k| room.max[k] - room.min[k]);
    let mut best = 160.;
    let mut choice = None;
    for [x, z] in [[-0.32, 0.32], [0.32, 0.32], [0.32, -0.32], [-0.32, -0.32]] {
        let at = [
            middle[0] + size[0] * x,
            middle[1] + size[1] * 0.24,
            middle[2] + size[2] * z,
        ];
        let yaw = (-x * size[0]).atan2(z * size[2]).to_degrees();
        let eye = Shared {
            at,
            yaw,
            pitch: -28.,
        };
        let Some(hit) = crate::view::pick::wall(&shape, at, eye.ahead()) else {
            continue;
        };
        if hit.far > best && walk::is_in_air(&shape.geometry, at) {
            choice = Some(eye);
            best = hit.far;
        }
    }
    if choice.is_none() {
        for [x, z] in [[0., 0.], [-0.25, 0.], [0.25, 0.], [0., -0.25], [0., 0.25]] {
            let at = [middle[0] + size[0] * x, middle[1], middle[2] + size[2] * z];
            if walk::is_in_air(&shape.geometry, at) {
                choice = Some(Shared {
                    at,
                    yaw: desk.space.yaw,
                    pitch: 0.,
                });
                break;
            }
        }
    }
    if let Some(eye) = choice {
        desk.space = eye;
    }
}
impl Part for Space {
    fn show(&mut self, ui: &mut Ui, area: Area, slot: usize, desk: &mut Desk) {
        if ui.over(area) && !ui.is_writing() && ui.key('z' as u32).is_some() {
            self.looks = !self.looks;
            desk.say(if self.looks {
                "The mouse looks around, W A S D walk. Z ends."
            } else {
                ""
            });
        }
        if self.looks {
            let ends = !ui.live() || !desk.facts.map || ui.key(keys::ESC).is_some();
            self.looks = !ends;
            ui.mouse = area.middle();
        }
        let map = desk.facts.map && !desk.sample && desk.live.shape.version >= desk.doc.since();
        if map
            && !ui.look().is_classic()
            && !self.looks
            && desk.live.is_fresh(&desk.doc)
            && let Some(place) = desk.live.shape.draw.rooms.busiest
            && !desk.doc.is_chosen(&place)
            && let Some(title) = desk.live.shape.titles.get(&place)
        {
            let label = format!("Most detail in {title}. Go there");
            let width = ui.whole(&label) + 16.;
            if area.w > width + 16. && area.h > 90. {
                let line = crate::paint::area(area.x + 6., area.y + area.h - 28., width, 22.);
                ui.hint(
                    "view.detail",
                    line,
                    "Show the room with the most triangles",
                    "",
                    crate::ui::Side::Above,
                );
                if ui.button("view.detail", line, &label, true) {
                    detail(desk, place);
                }
            }
        }
        let touch = ui.touch(&format!("view.{}", slot + 1), area);
        let blind = map && self.is_blind(area, desk);
        if touch.press.is_some() {
            desk.active = slot;
            self.far = 0.0;
        }
        let flies = touch.held == Some(Button::Right);
        desk.ready |= touch.over && !flies && !self.looks;
        let wheel = ui.wheel(area);
        if wheel != 0.0 && (flies || self.looks) {
            self.faster = (self.faster + wheel.signum() as i32).clamp(-10, 12);
            self.far = f32::MAX;
            desk.say(&format!("Speed {}", self.speed()));
        } else if wheel != 0.0 {
            let ray = desk.space.ray(area, ui.mouse);
            steps(desk, ray.map(|v| v * f64::from(wheel) * 96.0));
        }
        if flies || self.looks {
            let by = if flies { touch.by } else { ui.moved() };
            self.turns(ui, by, &mut desk.space);
            self.walks(ui, desk);
        } else {
            self.last = None;
            if touch.over {
                ui.cursor = Pointer::Arrow;
            }
        }
        if touch.held == Some(Button::Middle) {
            self.pans(ui, area, &touch, desk);
        }
        let mut space = tools::Space {
            area,
            eye: desk.space,
            port: None,
            right: touch.drop == Some(Button::Right) && self.far < 4.0,
        };
        if blind {
            if touch.click {
                back_in(desk);
            }
            space.right = false;
        } else if map {
            tools::space(ui, &space, &touch, desk);
            space.eye = desk.space;
        }
        let grid = desk.space.grid(area);
        let port = ui.port(area, view::GROUND);
        space.port = Some(port);
        if map {
            self.map(ui, &port, &grid, desk, touch.over.then_some(area));
        }
        if desk.grid3 || !desk.facts.map {
            ui.stage.depth(true);
            self.ground(
                ui,
                &port,
                &grid,
                desk.space.at,
                desk.doc.plane.map_or(0.0, |p| p[1] as f32),
            );
            ui.stage.depth(false);
        }
        if blind {
            says_blind(ui, area);
        } else if map {
            ui.tags.clear();
            crate::view::links::space(ui, &space, desk);
            tools::space_over(ui, &space, desk);
            super::script::marks(ui, desk, area, |p| space.eye.to_view(area, p));
        }
        if map && desk.live.shape.partial {
            loading(ui, area);
        }
        if self.looks {
            let [x, y] = area.middle();
            let tint = [255, 255, 255, 200];
            ui.paint.across(x - 6.0, y, 13.0, tint);
            ui.paint.down(x, y - 6.0, 13.0, tint);
        }
        if space.right && !(map && desk.tool == Tool::Texture) {
            if map
                && let Some(hit) = desk.strikes(space.eye.at, space.ray(ui.mouse))
                && let Some(place) = desk.now(hit.place)
            {
                tools::sides::right_click(desk, place, hit.side.as_deref());
            }
            desk.flat.spot = None;
            desk.flat.behind.clear();
            super::flat::popup(ui, desk);
        }
    }

    fn order(&mut self, id: Do, _: &mut Ui, desk: &mut Desk, _: &mut Files) -> bool {
        if id == Do::Reset {
            desk.space = Shared::default();
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::area;

    #[test]
    fn the_camera_finds_space_between_four_pillars() {
        let mut pillars = vec![];
        for x in [-320, 320] {
            for z in [-320, 320] {
                pillars.push(serde_json::json!({"min":[x-64,0,z-64],"max":[x+64,384,z+64]}));
            }
        }
        let plan = serde_json::json!({"rooms":[{"name":"hall","min":[-512,0,-512],"max":[512,384,512]}],"blocks":pillars});
        let mut desk = Desk::default();
        let mut shape = crate::live::Shape::default();
        shape.geometry = nxmap::geometry(&plan);
        shape.bodies = crate::live::bodies(&plan, &shape.geometry);
        shape.draw = crate::view::scene::draw(&shape.geometry);
        desk.live.shape = shape.into();
        desk.space.at = [999.; 3];
        detail(&mut desk, Place::row("rooms", 0));
        assert!(walk::is_in_air(&desk.live.shape.geometry, desk.space.at));
    }

    #[test]
    fn a_ray_through_a_dot_hits_what_is_drawn_there() {
        let eye = Shared::default();
        let room = area(40.0, 90.0, 832.0, 483.0);
        let grid = eye.grid(room);
        for spot in [[100.0, 120.0], [456.0, 331.5], [800.0, 500.0]] {
            let ray = eye.ray(room, spot);
            let p = [0, 1, 2].map(|i| (eye.at[i] + ray[i] * 700.0) as f32);
            let c =
                |k: usize| grid[k] * p[0] + grid[4 + k] * p[1] + grid[8 + k] * p[2] + grid[12 + k];
            let x = room.x + (c(0) / c(3) * 0.5 + 0.5) * room.w;
            let y = room.y + (0.5 - c(1) / c(3) * 0.5) * room.h;
            assert!(
                (x - spot[0]).abs() < 0.2 && (y - spot[1]).abs() < 0.2,
                "{x} {y}"
            );
            let back = eye.to_view(room, p.map(f64::from));
            assert!(back.is_some_and(|b| (b[0] - x).abs() < 0.2 && (b[1] - y).abs() < 0.2));
        }
    }

    #[test]
    fn a_wall_loses_its_tint_when_it_has_another_texture() {
        let wall = |name: &str| vec![(Place::row("rooms", 0), name.to_owned())];
        let mut seen = (vec![], 0);
        assert!(!changed(&mut seen, &wall("north"), 4));
        assert!(changed(&mut seen, &wall("north"), 5));
        assert!(changed(&mut seen, &wall("north"), 6));
        assert!(!changed(&mut seen, &wall("east"), 6));
    }
}
