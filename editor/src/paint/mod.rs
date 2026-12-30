mod icons;
mod letters;
mod raster;
pub mod stage;

use crate::look::{Edge, LIGHT, Look, Slab, Theme, Tint, thin};
use glow::HasContext;
use icons::Icon;
pub use letters::Face;
use letters::Letters;
use std::collections::HashMap;
use std::rc::Rc;

const SHEET: usize = 2048;
pub const LAYERS: usize = 5;
const PARTS: f32 = 4.0;

pub struct Gl {
    raw: glow::Context,
    old: bool,
    mipmaps: bool,
    powers: std::cell::Cell<bool>,
    limit: usize,
}

impl std::ops::Deref for Gl {
    type Target = glow::Context;
    fn deref(&self) -> &Self::Target {
        &self.raw
    }
}

impl Gl {
    pub fn new(raw: glow::Context, old: bool) -> Result<Rc<Gl>, String> {
        unsafe {
            let version = (raw.version().major, raw.version().minor);
            if old && version >= (3, 0) {
                let core = if version >= (3, 2) {
                    raw.get_parameter_i32(glow::CONTEXT_PROFILE_MASK) as u32
                        & glow::CONTEXT_CORE_PROFILE_BIT
                        != 0
                } else {
                    raw.get_parameter_i32(glow::CONTEXT_FLAGS) as u32
                        & glow::CONTEXT_FLAG_FORWARD_COMPATIBLE_BIT
                        != 0
                        || version == (3, 1)
                            && !raw.supported_extensions().contains("GL_ARB_compatibility")
                };
                if core {
                    crate::window::require("glGenVertexArrays glBindVertexArray")?;
                    raw.bind_vertex_array(Some(raw.create_vertex_array()?));
                }
            }
            let mipmaps =
                !old || version < (3, 0) || crate::window::require("glGenerateMipmap").is_ok();
            let limit = raw.get_parameter_i32(glow::MAX_TEXTURE_SIZE).max(1) as usize;
            Ok(Rc::new(Gl {
                raw,
                old,
                mipmaps,
                powers: std::cell::Cell::new(false),
                limit,
            }))
        }
    }

    fn array(&self) -> Result<Option<glow::VertexArray>, String> {
        if self.old {
            Ok(None)
        } else {
            unsafe { self.create_vertex_array().map(Some) }
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub const fn area(x: f32, y: f32, w: f32, h: f32) -> Area {
    Area { x, y, w, h }
}

impl Area {
    pub fn has(&self, p: [f32; 2]) -> bool {
        p[0] >= self.x && p[1] >= self.y && p[0] < self.x + self.w && p[1] < self.y + self.h
    }
    pub fn middle(&self) -> [f32; 2] {
        [self.x + self.w / 2.0, self.y + self.h / 2.0]
    }
    pub fn shrink(&self, n: f32) -> Area {
        area(
            self.x + n,
            self.y + n,
            (self.w - 2.0 * n).max(0.0),
            (self.h - 2.0 * n).max(0.0),
        )
    }
    pub fn wider(&self, by: f32) -> Area {
        area(self.x - by, self.y, self.w + 2.0 * by, self.h)
    }
    pub fn times(&self, by: f32) -> Area {
        area(self.x * by, self.y * by, self.w * by, self.h * by)
    }
    pub fn cross(&self, other: &Area) -> Area {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        let right = (self.x + self.w).min(other.x + other.w);
        let low = (self.y + self.h).min(other.y + other.h);
        area(x, y, (right - x).max(0.0), (low - y).max(0.0))
    }
    pub fn kept_in(&self, room: &Area) -> Area {
        let x = self.x.min(room.x + room.w - self.w).max(room.x);
        let y = self.y.min(room.y + room.h - self.h).max(room.y);
        area(x, y, self.w, self.h)
    }
    pub fn top(&mut self, h: f32) -> Area {
        let r = area(self.x, self.y, self.w, h.min(self.h));
        self.y += r.h;
        self.h -= r.h;
        r
    }
    pub fn bottom(&mut self, h: f32) -> Area {
        let h = h.min(self.h);
        self.h -= h;
        area(self.x, self.y + self.h, self.w, h)
    }
    pub fn left(&mut self, w: f32) -> Area {
        let r = area(self.x, self.y, w.min(self.w), self.h);
        self.x += r.w;
        self.w -= r.w;
        r
    }
    pub fn right(&mut self, w: f32) -> Area {
        let w = w.min(self.w);
        self.w -= w;
        area(self.x + self.w, self.y, w, self.h)
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Dot {
    at: [f32; 2],
    from: [f32; 2],
    tint: Tint,
    kind: f32,
}

#[derive(Clone, Copy, PartialEq)]
struct Kind {
    image: Option<glow::Texture>,
    clip: [i32; 4],
    separate: bool,
}

#[derive(Default)]
struct Layer {
    dots: Vec<Dot>,
    runs: Vec<(Kind, usize)>,
}

#[derive(Clone, Copy)]
struct Shot {
    at: [f32; 2],
    size: [f32; 2],
    from: [f32; 2],
    step: f32,
}

pub struct Outside {
    clips: Vec<Area>,
    origin: [f32; 2],
    scale: [f32; 2],
}

pub struct Image {
    raw: glow::Texture,
    pub size: [u32; 2],
    gl: Rc<Gl>,
}

impl Image {
    pub fn new(gl: &Rc<Gl>, size: [u32; 2], dots: &[[u8; 4]]) -> Option<Image> {
        if dots.len() != size[0] as usize * size[1] as usize || dots.is_empty() {
            return None;
        }
        let part = |v: u8, a: u8| (u16::from(v) * u16::from(a) / 255) as u8;
        let ready: Vec<_> = dots
            .iter()
            .map(|[r, g, b, a]| [part(*r, *a), part(*g, *a), part(*b, *a), *a])
            .collect();
        let raw = unsafe {
            let raw = gl.create_texture().ok()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(raw));
            let min = if gl.mipmaps {
                glow::LINEAR_MIPMAP_LINEAR
            } else {
                glow::LINEAR
            };
            for (name, value) in [
                (glow::TEXTURE_MIN_FILTER, min),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::REPEAT),
                (glow::TEXTURE_WRAP_T, glow::REPEAT),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
            }
            if gl.version().major < 3 {
                const GENERATE_MIPMAP: u32 = 0x8191;
                gl.tex_parameter_i32(glow::TEXTURE_2D, GENERATE_MIPMAP, 1);
            }
            if !upload(gl, glow::TEXTURE_2D, size.map(|v| v as usize), &ready) {
                gl.delete_texture(raw);
                return None;
            }
            if gl.mipmaps && gl.version().major >= 3 {
                gl.generate_mipmap(glow::TEXTURE_2D);
                if gl.get_error() != glow::NO_ERROR {
                    gl.tex_parameter_i32(
                        glow::TEXTURE_2D,
                        glow::TEXTURE_MIN_FILTER,
                        glow::LINEAR as i32,
                    );
                    if gl.get_error() != glow::NO_ERROR {
                        gl.delete_texture(raw);
                        return None;
                    }
                }
            }
            raw
        };
        Some(Image {
            raw,
            size,
            gl: gl.clone(),
        })
    }

    pub fn light(gl: &Rc<Gl>, size: [u32; 2], dots: &[[u8; 4]], sharp: bool) -> Option<Image> {
        if dots.len() != size[0] as usize * size[1] as usize || dots.is_empty() {
            return None;
        }
        let filter = if sharp { glow::NEAREST } else { glow::LINEAR };
        let raw = unsafe {
            let raw = gl.create_texture().ok()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(raw));
            for (name, value) in [
                (glow::TEXTURE_MIN_FILTER, filter),
                (glow::TEXTURE_MAG_FILTER, filter),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
            }
            if !upload(gl, glow::TEXTURE_2D, size.map(|v| v as usize), dots) {
                gl.delete_texture(raw);
                return None;
            }
            raw
        };
        Some(Image {
            raw,
            size,
            gl: gl.clone(),
        })
    }

    pub fn raw(&self) -> glow::Texture {
        self.raw
    }
}

impl Drop for Image {
    fn drop(&mut self) {
        unsafe { self.gl.delete_texture(self.raw) };
    }
}

fn upload(gl: &Gl, target: u32, [w, h]: [usize; 2], dots: &[[u8; 4]]) -> bool {
    let limit = if target == glow::TEXTURE_2D {
        gl.limit
    } else {
        unsafe { gl.get_parameter_i32(glow::MAX_CUBE_MAP_TEXTURE_SIZE).max(1) as usize }
    };
    let size = [w, h].map(|v| v.min(limit));
    let powers = size.map(|v| 1 << v.ilog2());
    let send = |[width, height]: [usize; 2]| {
        let reduced;
        let pixels = if [width, height] == [w, h] {
            dots
        } else {
            reduced = (0..height)
                .flat_map(|y| (0..width).map(move |x| dots[y * h / height * w + x * w / width]))
                .collect::<Vec<_>>();
            &reduced
        };
        unsafe {
            gl.tex_image_2d(
                target,
                0,
                glow::RGBA8 as i32,
                width as i32,
                height as i32,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(pixels.as_flattened())),
            );
            gl.get_error() == glow::NO_ERROR
        }
    };
    unsafe {
        while gl.get_error() != glow::NO_ERROR {}
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
    }
    if size == powers || gl.powers.get() {
        return send(powers);
    }
    if send(size) {
        return true;
    }
    let ok = send(powers);
    gl.powers.set(ok);
    ok
}

pub fn bytes<T: Copy>(all: &[T]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(all.as_ptr().cast(), size_of_val(all)) }
}

const POINTS: &str = "ATTR(0) vec2 at; ATTR(1) vec2 from; ATTR(2) vec4 tint; ATTR(3) float kind;
uniform vec2 per; SEND vec2 f; SEND vec4 t; FLAT SEND float k;
void main(){ f=from; t=tint; k=kind; gl_Position=vec4(at.x*per.x-1.0,1.0-at.y*per.y,0.0,1.0); }";
const DOTS: &str = "TAKE vec2 f; TAKE vec4 t; FLAT TAKE float k; uniform sampler2D sheet;
#if __VERSION__ == 120
uniform vec3 channel; vec4 cover;
#else
layout(location=0,index=0) out vec4 shown; layout(location=0,index=1) out vec4 cover;
#endif
void main(){ vec4 s=SAMPLE(sheet,f);
if(k<0.5){ cover=vec4(s.rgb*t.a,1.0); shown=vec4(t.rgb*cover.rgb,1.0); }
else { cover=vec4(vec3(s.a*t.a),1.0); shown=vec4(s.rgb*t.rgb*t.a,1.0); }
#if __VERSION__ == 120
shown.a=dot(cover.rgb,channel);
#endif
}";

pub struct Painter {
    pub gl: Rc<Gl>,
    pub look: Look,
    pub fringe: bool,
    pub seen: Option<Vec<(Area, String)>>,
    origin: [f32; 2],
    scale: f32,
    zoom: f32,
    hair: f32,
    size: [f32; 2],
    letters: Letters,
    icons: HashMap<&'static str, Icon>,
    shots: HashMap<(Face, u16, char, u8), Shot>,
    drawn: HashMap<(&'static str, u16), Shot>,
    sheet: Vec<[u8; 4]>,
    side: usize,
    pen: [usize; 3],
    fresh: bool,
    full: bool,
    clips: Vec<Area>,
    layer: usize,
    layers: [Layer; LAYERS],
    program: glow::Program,
    array: Option<glow::VertexArray>,
    buffer: glow::Buffer,
    texture: glow::Texture,
}

impl Painter {
    pub fn new(gl: &Rc<Gl>) -> Result<Painter, String> {
        let letters = Letters::new().ok_or("the letters cannot be read")?;
        let program = stage::program(gl, POINTS, DOTS, &["at", "from", "tint", "kind"])?;
        unsafe {
            let array = gl.array()?;
            let buffer = gl.create_buffer()?;
            let texture = gl.create_texture()?;
            if array.is_some() {
                gl.bind_vertex_array(array);
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
                Self::attributes(gl);
                gl.bind_vertex_array(None);
            }
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            for name in [glow::TEXTURE_MIN_FILTER, glow::TEXTURE_MAG_FILTER] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, name, glow::NEAREST as i32);
            }
            let side = gl.limit.min(SHEET);
            Ok(Painter {
                gl: gl.clone(),
                look: LIGHT,
                fringe: true,
                seen: None,
                origin: [0.0; 2],
                scale: 0.0,
                zoom: 1.0,
                hair: 1.0,
                size: [0.0; 2],
                letters,
                icons: icons::all(),
                shots: HashMap::new(),
                drawn: HashMap::new(),
                sheet: vec![[0; 4]; side * side],
                side,
                pen: [0; 3],
                fresh: true,
                full: true,
                clips: vec![],
                layer: 0,
                layers: Default::default(),
                program,
                array,
                buffer,
                texture,
            })
        }
    }

    fn attributes(gl: &Gl) {
        unsafe {
            let wide = size_of::<Dot>() as i32;
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, wide, 0);
            gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, wide, 8);
            gl.vertex_attrib_pointer_f32(2, 4, glow::UNSIGNED_BYTE, true, wide, 16);
            gl.vertex_attrib_pointer_f32(3, 1, glow::FLOAT, false, wide, 20);
            for i in 0..4 {
                gl.enable_vertex_attrib_array(i);
            }
        }
    }

    pub fn picture(&self, name: &str, scale: f32) -> Vec<[u8; 4]> {
        self.icons
            .get(name)
            .map_or(vec![], |i| i.draw(&self.look, scale).1)
    }

    pub fn begin(&mut self, size: [i32; 2], scale: f32, look: Look) {
        self.size = size.map(|v| v as f32);
        let same = (look.theme, look.dark) == (self.look.theme, self.look.dark);
        if scale != self.scale || !same || self.full {
            self.scale = scale;
            self.hair = scale.floor().max(1.0);
            self.look = look;
            self.shots.clear();
            self.drawn.clear();
            self.sheet.fill([0; 4]);
            self.sheet[0] = [255; 4];
            self.pen = [2, 0, 0];
            self.fresh = true;
            self.full = false;
        }
        self.layer = 0;
        self.origin = [0.0; 2];
        self.clips.clear();
        if let Some(seen) = &mut self.seen {
            seen.clear();
        }
        for layer in &mut self.layers {
            layer.dots.clear();
            layer.runs.clear();
        }
    }

    pub fn is_full(&self) -> bool {
        self.full
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    pub fn hair(&self) -> f32 {
        self.hair / self.scale
    }

    pub fn layer(&mut self, layer: usize) -> usize {
        std::mem::replace(&mut self.layer, layer.min(LAYERS - 1))
    }

    pub fn dots(&self, area: Area) -> [i32; 4] {
        let edge = |v: f32| (v * self.scale).round() as i32;
        let [left, top] = self.at([area.x, area.y]);
        let (x, y) = (edge(left), edge(top));
        [x, y, edge(left + area.w) - x, edge(top + area.h) - y]
    }

    fn at(&self, p: [f32; 2]) -> [f32; 2] {
        [p[0] + self.origin[0], p[1] + self.origin[1]]
    }

    pub fn enter(&mut self, to: Area) -> Outside {
        let whole = area(0.0, 0.0, to.w, to.h);
        let before = self.clips.last().map(|c| c.cross(&to));
        let seen = before.map_or(whole, |c| area(c.x - to.x, c.y - to.y, c.w, c.h));
        let origin = self.at([to.x, to.y]);
        Outside {
            clips: std::mem::replace(&mut self.clips, vec![seen]),
            origin: std::mem::replace(&mut self.origin, origin),
            scale: [self.scale, self.zoom],
        }
    }

    pub fn zoom(&mut self, by: f32) -> Outside {
        let clips = self.clips.iter().map(|c| c.times(1.0 / by)).collect();
        let outside = Outside {
            clips: std::mem::replace(&mut self.clips, clips),
            origin: self.origin,
            scale: [self.scale, self.zoom],
        };
        self.origin = self.origin.map(|v| v / by);
        self.scale *= by;
        self.zoom *= by;
        outside
    }

    pub fn come_out(&mut self, outside: Outside) {
        self.clips = outside.clips;
        self.origin = outside.origin;
        [self.scale, self.zoom] = outside.scale;
    }

    pub fn clip(&mut self, area: Area) {
        let area = self.clips.last().map_or(area, |last| last.cross(&area));
        self.clips.push(area);
    }

    pub fn clip_anew(&mut self) {
        self.clips.push(area(
            0.0,
            0.0,
            self.size[0] / self.scale,
            self.size[1] / self.scale,
        ));
    }

    pub fn unclip(&mut self) {
        self.clips.pop();
    }

    pub fn clipped(&self) -> Option<Area> {
        self.clips.last().copied()
    }

    fn put(&mut self, image: Option<glow::Texture>, dots: &[Dot], letters: bool) {
        let clip = match self.clips.last() {
            Some(area) => self.dots(*area),
            None => [0, 0, self.size[0] as i32, self.size[1] as i32],
        };
        let separate = letters && self.fringe && self.gl.old;
        let kind = Kind {
            image,
            clip,
            separate,
        };
        let layer = &mut self.layers[self.layer];
        if layer.runs.last().is_none_or(|run| run.0 != kind) {
            layer.runs.push((kind, layer.dots.len()));
        }
        layer.dots.extend_from_slice(dots);
    }

    fn quad(
        &mut self,
        image: Option<glow::Texture>,
        at: [f32; 4],
        from: [f32; 4],
        tint: Tint,
        kind: f32,
    ) {
        let dot = |x: f32, y: f32, u: f32, v: f32| Dot {
            at: [x, y],
            from: [u, v],
            tint,
            kind,
        };
        let ([a, b, c, d], [s, t, u, v]) = (at, from);
        let all = [
            dot(a, b, s, t),
            dot(c, b, u, t),
            dot(c, d, u, v),
            dot(a, d, s, v),
        ];
        let letters = kind == 0.0 && s != u;
        self.put(
            image,
            &[all[0], all[1], all[2], all[0], all[2], all[3]],
            letters,
        );
    }

    pub fn fill(&mut self, area: Area, tint: Tint) {
        let [x, y, w, h] = self.dots(area).map(|v| v as f32);
        self.flat([x, y, x + w, y + h], tint);
    }

    fn flat(&mut self, at: [f32; 4], tint: Tint) {
        self.quad(None, at, [0.5 / self.side as f32; 4], tint, 0.0);
    }

    fn shade(&mut self, [a, b, c, d]: [f32; 4], [top, low]: [Tint; 2], across: bool) {
        if top == low {
            self.flat([a, b, c, d], top);
            return;
        }
        let [beside, below] = if across { [low, top] } else { [top, low] };
        let dot = |x: f32, y: f32, tint: Tint| Dot {
            at: [x, y],
            from: [0.5 / self.side as f32; 2],
            tint,
            kind: 0.0,
        };
        let all = [
            dot(a, b, top),
            dot(c, b, beside),
            dot(c, d, low),
            dot(a, b, top),
            dot(c, d, low),
            dot(a, d, below),
        ];
        self.put(None, &all, false);
    }

    pub fn slab(&mut self, area: Area, slab: &Slab) {
        let [x, y, w, h] = self.dots(area).map(|v| v as f32);
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let n = self.hair;
        let (right, end) = (x + w, y + h);
        let [top, middle, low] = slab.tints;
        let side = if matches!(slab.edge, Edge::Soft(_)) {
            n
        } else {
            0.0
        };
        if middle == low && top == middle {
            self.flat([x + side, y, right - side, end], top);
        } else if slab.across {
            let turn = x + (w * slab.part).round();
            self.shade([x, y, turn, end], [top, middle], true);
            self.shade([turn, y, right, end], [middle, low], true);
        } else {
            let turn = y + (h * slab.part).round();
            self.shade([x + side, y, right - side, turn], [top, middle], false);
            self.shade([x + side, turn, right - side, end], [middle, low], false);
        }
        self.edge(area, slab.edge);
    }

    pub fn edge(&mut self, area: Area, edge: Edge) {
        let [x, y, w, h] = self.dots(area).map(|v| v as f32);
        let n = self.hair;
        let (right, end) = (x + w, y + h);
        let (a, b, skip) = match edge {
            Edge::None => return,
            Edge::Deep([light, dark, light2, dark2]) => {
                self.edge(area, Edge::Raised(light, dark));
                let inner = area.shrink(n / self.scale);
                self.edge(inner, Edge::Raised(light2, dark2));
                return;
            }
            Edge::Line(tint) => (tint, tint, 0.0),
            Edge::Soft(tint) => (tint, tint, n),
            Edge::Raised(top, low) | Edge::Sunk(top, low) => (top, low, 0.0),
        };
        self.flat([x + skip, y, right - skip, y + n], a);
        self.flat([x, y + n, x + n, end - n], a);
        self.flat([x + skip, end - n, right - skip, end], b);
        self.flat([right - n, y + n, right, end - n], b);
    }

    pub fn across(&mut self, x: f32, y: f32, w: f32, tint: Tint) {
        let [a, b, c, _] = self.dots(area(x, y, w, 0.0)).map(|v| v as f32);
        self.flat([a, b, a + c, b + self.hair], tint);
    }

    pub fn down(&mut self, x: f32, y: f32, h: f32, tint: Tint) {
        let [a, b, _, d] = self.dots(area(x, y, 0.0, h)).map(|v| v as f32);
        self.flat([a, b, a + self.hair, b + d], tint);
    }

    pub fn frame(&mut self, area: Area, tint: Tint) {
        self.ring(area, 1.0, tint);
    }

    pub fn ring(&mut self, area: Area, wide: f32, tint: Tint) {
        let [x, y, w, h] = self.dots(area).map(|v| v as f32);
        let n = (wide * self.scale).round().max(self.hair);
        let n = if wide == 1.0 { self.hair } else { n };
        self.flat([x, y, x + w, y + n], tint);
        self.flat([x, y + h - n, x + w, y + h], tint);
        self.flat([x, y + n, x + n, y + h - n], tint);
        self.flat([x + w - n, y + n, x + w, y + h - n], tint);
    }

    pub fn line(&mut self, a: [f32; 2], b: [f32; 2], wide: f32, tint: Tint) {
        let long = (b[0] - a[0]).hypot(b[1] - a[1]);
        if long > 0.0 {
            let half = wide / 2.0;
            let n = [(a[1] - b[1]) / long * half, (b[0] - a[0]) / long * half];
            self.shape(
                &[
                    [a[0] - n[0], a[1] - n[1]],
                    [b[0] - n[0], b[1] - n[1]],
                    [b[0] + n[0], b[1] + n[1]],
                    [a[0] + n[0], a[1] + n[1]],
                ],
                tint,
            );
        }
    }

    pub fn shape(&mut self, ring: &[[f32; 2]], tint: Tint) {
        let dot = |p: &[f32; 2]| Dot {
            at: self.at(*p).map(|v| v * self.scale),
            from: [0.5 / self.side as f32; 2],
            tint,
            kind: 0.0,
        };
        let mut all = Vec::with_capacity(ring.len() * 3);
        for i in 2..ring.len() {
            all.extend([dot(&ring[0]), dot(&ring[i - 1]), dot(&ring[i])]);
        }
        self.put(None, &all, false);
    }

    pub fn stroke(&mut self, path: &[([f32; 2], Tint)], shut: bool, wide: f32) {
        let n = path.len();
        let soft = 0.5 / self.scale;
        let way = |i: usize, j: usize| {
            let (p, q) = (path[i].0, path[j].0);
            let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
            let long = dx.hypot(dy);
            if long > 0.0 {
                [-dy / long, dx / long]
            } else {
                [0.0; 2]
            }
        };
        let last = n.saturating_sub(1);
        let rails: Vec<[Dot; 4]> = (0..n)
            .map(|i| {
                let before = if i > 0 { i - 1 } else { last };
                let after = if i < last { i + 1 } else { 0 };
                let a = if shut || i > 0 {
                    way(before, i)
                } else {
                    [0.0; 2]
                };
                let b = if shut || i < last {
                    way(i, after)
                } else {
                    [0.0; 2]
                };
                let sum = [a[0] + b[0], a[1] + b[1]];
                let long = sum[0].hypot(sum[1]).max(1e-6);
                let (at, tint) = path[i];
                let half = wide / 2.0;
                [
                    (-half - soft, 0),
                    (soft - half, tint[3]),
                    (half - soft, tint[3]),
                    (half + soft, 0),
                ]
                .map(|(far, part)| Dot {
                    at: [0, 1].map(|k| (at[k] + sum[k] / long * far) * self.scale),
                    from: [0.5 / self.side as f32; 2],
                    tint: thin(tint, part),
                    kind: 0.0,
                })
            })
            .collect();
        let mut all = vec![];
        for i in 0..if shut { n } else { last } {
            let (p, q) = (&rails[i], &rails[(i + 1) % n]);
            for k in 0..3 {
                all.extend([p[k], q[k], q[k + 1], p[k], q[k + 1], p[k + 1]]);
            }
        }
        self.put(None, &all, false);
    }

    pub fn soft(&mut self, ring: &[[f32; 2]], tint: Tint) {
        self.shape(ring, tint);
        let mut path: Vec<([f32; 2], Tint)> = ring.iter().map(|p| (*p, tint)).collect();
        path.dedup_by_key(|p| p.0);
        if tint[3] == 255 {
            self.stroke(&path, true, 0.5);
        }
    }

    pub fn image(&mut self, image: &Image, area: Area, from: [f32; 4]) {
        let [x, y, w, h] = self.dots(area).map(|v| v as f32);
        let at = [x, y, x + w, y + h];
        self.quad(Some(image.raw), at, from, [255; 4], 1.0);
    }

    fn keep(&mut self, size: [usize; 2], dots: &[[u8; 4]]) -> Option<[f32; 2]> {
        if self.pen[0] + size[0] + 1 > self.side {
            self.pen = [0, self.pen[1] + self.pen[2] + 1, 0];
        }
        let [x, y, high] = self.pen;
        if y + size[1] >= self.side || size[0] >= self.side {
            self.full = true;
            return None;
        }
        for (i, row) in dots.chunks(size[0].max(1)).enumerate() {
            self.sheet[(y + i) * self.side + x..][..row.len()].copy_from_slice(row);
        }
        self.pen = [x + size[0] + 1, y, high.max(size[1])];
        self.fresh = true;
        Some([x as f32, y as f32])
    }

    pub fn icon(&mut self, name: &str, x: f32, y: f32, part: u8) {
        let size = self.icons.get(name).map_or(16.0, |i| i.size);
        self.icon_in(name, area(x, y, size, size), part);
    }

    pub fn icon_in(&mut self, name: &str, area: Area, part: u8) {
        let own = match self.look.theme {
            Theme::Classic => None,
            theme => self
                .icons
                .get_key_value(format!("{}.{name}", theme.word()).as_str()),
        };
        let Some((name, icon)) = own.or_else(|| self.icons.get_key_value(name)) else {
            return;
        };
        let scale = area.w / icon.size * self.scale;
        let name = (*name, (scale * 64.0) as u16);
        let shot = match self.drawn.get(&name) {
            Some(shot) => *shot,
            None => {
                let (size, dots) = icon.draw(&self.look, scale);
                let Some(from) = self.keep([size; 2], &dots) else {
                    return;
                };
                let shot = Shot {
                    at: [0.0; 2],
                    size: [size as f32; 2],
                    from,
                    step: 0.0,
                };
                self.drawn.insert(name, shot);
                shot
            }
        };
        let [x, y] = self.at([area.x, area.y]).map(|v| (v * self.scale).round());
        self.shot(&shot, x, y, [255, 255, 255, part], 1.0);
    }

    fn shot(&mut self, shot: &Shot, x: f32, y: f32, tint: Tint, kind: f32) {
        let per = 1.0 / self.side as f32;
        let (x, y) = (x + shot.at[0], y + shot.at[1]);
        let ([w, h], [u, v]) = (shot.size, shot.from);
        self.quad(
            None,
            [x, y, x + w, y + h],
            [u * per, v * per, (u + w) * per, (v + h) * per],
            tint,
            kind,
        );
    }

    fn letter(&mut self, face: Face, px: u16, c: char, part: u8) -> Shot {
        if let Some(shot) = self.shots.get(&(face, px, c, part)) {
            return *shot;
        }
        let letter =
            self.letters
                .draw(face, f32::from(px), c, self.fringe, f32::from(part) / PARTS);
        let mut shot = Shot {
            at: letter.at.map(|v| v as f32),
            size: [0.0; 2],
            from: [0.0; 2],
            step: letter.step,
        };
        if !letter.dots.is_empty()
            && let Some(from) = self.keep(letter.size, &letter.dots)
        {
            shot.size = letter.size.map(|v| v as f32);
            shot.from = from;
        }
        self.shots.insert((face, px, c, part), shot);
        shot
    }

    pub fn wide(&mut self, face: Face, size: f32, words: &str) -> f32 {
        let px = (size * self.scale).round() as u16;
        let sum: f32 = words
            .chars()
            .map(|c| self.letters.step(face, f32::from(px), c))
            .sum();
        sum / self.scale
    }

    pub fn words(&mut self, face: Face, size: f32, at: [f32; 2], words: &str, tint: Tint) {
        let px = (size * self.scale).round() as u16;
        let [left, top] = self.at(at).map(|v| (v * self.scale).round());
        let mut x = left;
        let y = top + (size.max(12.0) * self.scale).round();
        let from = x;
        for c in words.chars() {
            let near = (x * PARTS).round();
            let whole = (near / PARTS).floor();
            let shot = self.letter(face, px, c, (near - whole * PARTS) as u8);
            if shot.size[0] > 0.0 {
                self.shot(&shot, whole, y, tint, 0.0);
            }
            x += shot.step;
        }
        let high = size.max(12.0) + 4.0;
        let place = area(at[0], at[1], (x - from) / self.scale, high);
        let shown = self.clips.last().map_or(place, |c| c.cross(&place));
        let [left, top] = self.at(at);
        if let Some(seen) = &mut self.seen
            && shown.w > 0.0
            && shown.h > 0.0
        {
            let place = area(left, top, place.w, place.h);
            seen.push((place.times(self.zoom), words.into()));
        }
    }

    pub fn end(&mut self) {
        let gl = self.gl.clone();
        unsafe {
            gl.viewport(0, 0, self.size[0] as i32, self.size[1] as i32);
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.enable(glow::SCISSOR_TEST);
            gl.enable(glow::BLEND);
            gl.use_program(Some(self.program));
            let per = gl.get_uniform_location(self.program, "per");
            gl.uniform_2_f32(per.as_ref(), 2.0 / self.size[0], 2.0 / self.size[1]);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
            if self.fresh {
                self.fresh = !upload(&gl, glow::TEXTURE_2D, [self.side; 2], &self.sheet);
            }
            let channel = if gl.old {
                gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.buffer));
                Self::attributes(&gl);
                let channel = gl.get_uniform_location(self.program, "channel");
                gl.uniform_3_f32(channel.as_ref(), 1.0, 0.0, 0.0);
                channel
            } else {
                gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC1_COLOR);
                gl.bind_vertex_array(self.array);
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.buffer));
                None
            };
            for layer in &self.layers {
                if layer.dots.is_empty() {
                    continue;
                }
                gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes(&layer.dots), glow::STREAM_DRAW);
                for (i, (kind, from)) in layer.runs.iter().enumerate() {
                    let to = layer.runs.get(i + 1).map_or(layer.dots.len(), |r| r.1);
                    let [x, y, w, h] = kind.clip;
                    gl.scissor(x, self.size[1] as i32 - y - h, w.max(0), h.max(0));
                    let image = kind.image.unwrap_or(self.texture);
                    gl.bind_texture(glow::TEXTURE_2D, Some(image));
                    let draw = || gl.draw_arrays(glow::TRIANGLES, *from as i32, (to - from) as i32);
                    if kind.separate {
                        for [r, g, b] in [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]] {
                            gl.color_mask(r > 0., g > 0., b > 0., false);
                            gl.uniform_3_f32(channel.as_ref(), r, g, b);
                            draw();
                        }
                        gl.color_mask(true, true, true, true);
                    } else {
                        draw();
                    }
                }
            }
            if !gl.old {
                gl.bind_vertex_array(None);
            }
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);
        }
    }
}
