pub mod reflections;
use super::{Gl, bytes};
use crate::look::Tint;
use glow::HasContext;
use std::rc::Rc;

const MODERN: &str = "#version 330 core
#define ATTR(i) layout(location=i) in
#define SEND out
#define TAKE in
#define FLAT flat
#define LINEAR noperspective
#define OUTPUT out vec4 shown;
#define SAMPLE texture
#define CUBE texture
";
const OLD: &str = "#version 120
#define ATTR(i) attribute
#define SEND varying
#define TAKE varying
#define FLAT
#define LINEAR
#define OUTPUT
#define shown gl_FragColor
#define SAMPLE texture2D
#define CUBE textureCube
";

pub fn program(gl: &Gl, points: &str, dots: &str, names: &[&str]) -> Result<glow::Program, String> {
    unsafe {
        let program = gl.create_program()?;
        let head = if gl.old { OLD } else { MODERN };
        if gl.old {
            for (i, name) in names.iter().enumerate() {
                gl.bind_attrib_location(program, i as u32, name);
            }
        }
        for (kind, text) in [(glow::VERTEX_SHADER, points), (glow::FRAGMENT_SHADER, dots)] {
            let shader = gl.create_shader(kind)?;
            gl.shader_source(shader, &format!("{head}{text}"));
            gl.compile_shader(shader);
            if !gl.get_shader_compile_status(shader) {
                return Err(gl.get_shader_info_log(shader));
            }
            gl.attach_shader(program, shader);
            gl.delete_shader(shader);
        }
        gl.link_program(program);
        if !gl.get_program_link_status(program) {
            return Err(gl.get_program_info_log(program));
        }
        Ok(program)
    }
}

pub use nxmap::material::Pass;

pub type Grid = [f32; 16];

#[derive(Clone, Copy)]
pub struct Port {
    pub size: [f32; 2],
    pub scale: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Line {
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub tint: Tint,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct LineVertex(Line, f32);

#[repr(C)]
#[derive(Clone, Copy, PartialEq)]
pub struct Corner {
    pub at: [f32; 3],
    pub from: [f32; 2],
    pub tint: Tint,
}

#[derive(Clone, Copy)]
pub struct Pen {
    pub wide: f32,
    pub dash: f32,
    pub snap: bool,
    pub tint: Tint,
}

pub const PEN: Pen = Pen {
    wide: 1.0,
    dash: 0.0,
    snap: true,
    tint: [255; 4],
};

pub fn moved(grid: &Grid, by: [f64; 3]) -> Grid {
    let mut out = *grid;
    for i in 0..4 {
        out[12 + i] += (0..3).map(|k| grid[k * 4 + i] * by[k] as f32).sum::<f32>();
    }
    out
}

pub struct Mesh {
    gl: Rc<Gl>,
    array: Option<glow::VertexArray>,
    buffer: glow::Buffer,
    lit: Option<glow::Buffer>,
    pub count: usize,
}

impl Mesh {
    fn new(gl: &Rc<Gl>, attributes: fn(&Mesh)) -> Result<Mesh, String> {
        unsafe {
            let mesh = Mesh {
                gl: gl.clone(),
                array: gl.array()?,
                buffer: gl.create_buffer()?,
                lit: None,
                count: 0,
            };
            if mesh.array.is_some() {
                gl.bind_vertex_array(mesh.array);
                attributes(&mesh);
                gl.bind_vertex_array(None);
            }
            Ok(mesh)
        }
    }

    fn put<T: Copy>(&mut self, all: &[T]) {
        self.count = all.len();
        unsafe {
            self.gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.buffer));
            self.gl
                .buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes(all), glow::DYNAMIC_DRAW);
        }
    }

    pub fn lines(gl: &Rc<Gl>) -> Result<Mesh, String> {
        Mesh::new(gl, Mesh::line_attributes)
    }

    fn line_attributes(&self) {
        let gl = &self.gl;
        unsafe {
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.buffer));
            let wide = if gl.old {
                size_of::<LineVertex>()
            } else {
                size_of::<Line>()
            } as i32;
            gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, wide, 0);
            gl.vertex_attrib_pointer_f32(1, 3, glow::FLOAT, false, wide, 12);
            gl.vertex_attrib_pointer_f32(2, 4, glow::UNSIGNED_BYTE, true, wide, 24);
            for i in 0..3 {
                gl.enable_vertex_attrib_array(i);
                if !gl.old {
                    gl.vertex_attrib_divisor(i, 1);
                }
            }
            if gl.old {
                gl.vertex_attrib_pointer_f32(3, 1, glow::FLOAT, false, wide, 28);
                gl.enable_vertex_attrib_array(3);
            }
        }
    }

    pub fn faces(gl: &Rc<Gl>) -> Result<Mesh, String> {
        Mesh::new(gl, Mesh::face_attributes)
    }

    fn face_attributes(&self) {
        let gl = &self.gl;
        unsafe {
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.buffer));
            let wide = size_of::<Corner>() as i32;
            gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, wide, 0);
            gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, wide, 12);
            gl.vertex_attrib_pointer_f32(2, 4, glow::UNSIGNED_BYTE, true, wide, 20);
            for i in 0..3 {
                gl.enable_vertex_attrib_array(i);
            }
            if let Some(buffer) = self.lit {
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
                gl.vertex_attrib_pointer_f32(3, 3, glow::FLOAT, false, 12, 0);
                gl.enable_vertex_attrib_array(3);
            } else if gl.old {
                gl.disable_vertex_attrib_array(3);
            }
        }
    }

    fn bind_faces(&self) {
        if self.array.is_some() {
            unsafe { self.gl.bind_vertex_array(self.array) };
        } else {
            self.face_attributes();
        }
    }

    pub fn set_lines(&mut self, all: &[Line]) {
        if self.gl.old {
            let vertices: Vec<_> = all
                .iter()
                .flat_map(|&line| (0..6).map(move |i| LineVertex(line, i as f32)))
                .collect();
            self.put(&vertices);
        } else {
            self.put(all);
        }
    }

    pub fn set_faces(&mut self, all: &[Corner]) {
        self.put(all);
    }

    pub fn set_lit(&mut self, all: &[[f32; 3]]) {
        let gl = &self.gl;
        unsafe {
            if self.lit.is_none() {
                let Ok(buffer) = gl.create_buffer() else {
                    return;
                };
                self.lit = Some(buffer);
                if self.array.is_some() {
                    gl.bind_vertex_array(self.array);
                    self.face_attributes();
                    gl.bind_vertex_array(None);
                }
            }
            gl.bind_buffer(glow::ARRAY_BUFFER, self.lit);
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes(all), glow::DYNAMIC_DRAW);
        }
    }
}

impl Drop for Mesh {
    fn drop(&mut self) {
        unsafe {
            if let Some(array) = self.array {
                self.gl.delete_vertex_array(array);
            }
            self.gl.delete_buffer(self.buffer);
            if let Some(lit) = self.lit {
                self.gl.delete_buffer(lit);
            }
        }
    }
}

const LINE_POINTS: &str = "ATTR(0) vec3 a; ATTR(1) vec3 b; ATTR(2) vec4 tint;
#if __VERSION__ == 120
attribute float corner;
#define INDEX int(corner)
#else
#define INDEX gl_VertexID
#endif
uniform mat4 grid; uniform vec2 size; uniform float wide; uniform float snap; uniform vec4 all;
SEND vec4 t; LINEAR SEND float along;
void main(){
vec4 p=grid*vec4(a,1.0), q=grid*vec4(b,1.0);
float dp=p.z+p.w, dq=q.z+q.w;
if(dp<=0.0 && dq<=0.0){ gl_Position=vec4(2.0,2.0,2.0,1.0); t=vec4(0.0); along=0.0; return; }
if(dp<0.0) p=mix(p,q,dp/(dp-dq)); else if(dq<0.0) q=mix(q,p,dq/(dq-dp));
vec2 u=(p.xy/p.w*0.5+0.5)*size, v=(q.xy/q.w*0.5+0.5)*size;
if(snap>0.5){ float half_=mod(wide,2.0)*0.5; u=floor(u+0.499)+half_; v=floor(v+0.499)+half_; }
vec2 d=v-u; float long_=length(d); d=long_>0.0?d/long_:vec2(1.0,0.0); vec2 n=vec2(-d.y,d.x);
int i=INDEX; float end=(i==1||i==2||i==4)?1.0:0.0, side=(i==2||i==4||i==5)?1.0:-1.0;
vec2 at=mix(u,v,end)+n*side*wide*0.5+d*(end*2.0-1.0)*0.5;
vec4 c=end>0.5?q:p; along=end*long_; t=tint*all;
gl_Position=vec4(at/size*2.0-1.0,c.z/c.w,1.0); }";
const LINE_DOTS: &str = "TAKE vec4 t; LINEAR TAKE float along; uniform float dash; OUTPUT
void main(){ if(dash>0.0 && mod(along,dash*2.0)>=dash) discard; shown=t; }";
const FACE_POINTS: &str = "ATTR(0) vec3 at; ATTR(1) vec2 from; ATTR(2) vec4 tint;
ATTR(3) vec3 lit;
uniform mat4 grid; uniform vec4 all; uniform float shine; SEND vec2 f; SEND vec4 t; SEND vec3 l;
void main(){ f=from; l=lit; t=shine>0.5&&lit.z>-1.5?all:tint*all; gl_Position=grid*vec4(at,1.0); }";
const FACE_DOTS: &str =
    "TAKE vec2 f; TAKE vec4 t; TAKE vec3 l; uniform sampler2D sheet; uniform sampler2D light;
uniform float bare; uniform float shine; uniform float mask; OUTPUT
void main(){ vec4 s=bare>0.5?vec4(1.0):SAMPLE(sheet,f);
if(mask>0.5){ if(s.a<0.55) discard; s=vec4(s.rgb/s.a,1.0); }
vec3 glow=shine<0.5?vec3(1.0):l.z<0.0?SAMPLE(light,l.xy).rgb:l;
if(shine>0.5 && l.z<-1.5){vec2 p=(l.xy-0.5)*2.0;float k=max(0.0,1.0-dot(p,p));glow=vec3(k*k*(-l.z-1.0));}
if(shine<0.0) glow*=clamp((1.0/gl_FragCoord.w-8.0)/136.0,0.0,1.0);
shown=vec4(s.rgb*glow*t.rgb*t.a,s.a*t.a); if(shown.a<0.02) discard; }";
const SKY_POINTS: &str = "ATTR(0) vec3 at; uniform mat4 grid; uniform vec3 eye; SEND vec3 way;
void main(){ way=at-eye; gl_Position=grid*vec4(at,1.0); }";
const SKY_DOTS: &str = "TAKE vec3 way; uniform samplerCube sheet; OUTPUT
void main(){ shown=vec4(CUBE(sheet,way).rgb,1.0); }";

pub struct Cube {
    gl: Rc<Gl>,
    raw: glow::Texture,
}

impl Cube {
    pub fn new(gl: &Rc<Gl>, size: usize, dots: &[[u8; 4]]) -> Result<Cube, String> {
        let kind = glow::TEXTURE_CUBE_MAP;
        unsafe {
            let raw = gl.create_texture()?;
            gl.bind_texture(kind, Some(raw));
            for (name, value) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_R, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(kind, name, value as i32);
            }
            for (i, side) in dots.chunks_exact(size * size).take(6).enumerate() {
                if !super::upload(
                    gl,
                    glow::TEXTURE_CUBE_MAP_POSITIVE_X + i as u32,
                    [size; 2],
                    side,
                ) {
                    gl.delete_texture(raw);
                    return Err("The driver could not load the sky.".into());
                }
            }
            gl.bind_texture(kind, None);
            Ok(Cube {
                gl: gl.clone(),
                raw,
            })
        }
    }
}

impl Drop for Cube {
    fn drop(&mut self) {
        unsafe { self.gl.delete_texture(self.raw) }
    }
}

pub struct Stage {
    gl: Rc<Gl>,
    line: glow::Program,
    face: glow::Program,
    sky: glow::Program,
}

impl Stage {
    pub fn new(gl: &Rc<Gl>) -> Result<Stage, String> {
        let stage = Stage {
            gl: gl.clone(),
            line: program(gl, LINE_POINTS, LINE_DOTS, &["a", "b", "tint", "corner"])?,
            face: program(gl, FACE_POINTS, FACE_DOTS, &["at", "from", "tint", "lit"])?,
            sky: program(gl, SKY_POINTS, SKY_DOTS, &["at"])?,
        };
        if !gl.old {
            unsafe {
                while gl.get_error() != glow::NO_ERROR {}
                let array = gl.create_vertex_array()?;
                gl.bind_vertex_array(Some(array));
                gl.vertex_attrib_divisor(0, 1);
                gl.use_program(Some(stage.line));
                gl.draw_arrays_instanced(glow::TRIANGLES, 0, 6, 1);
                gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC1_COLOR);
                gl.blend_func(glow::ONE, glow::ZERO);
                gl.use_program(None);
                gl.bind_vertex_array(None);
                gl.delete_vertex_array(array);
                if gl.get_error() != glow::NO_ERROR {
                    return Err("The driver cannot draw instanced lines or blend letters.".into());
                }
            }
        }
        Ok(stage)
    }

    pub fn solid(&self, on: bool) {
        self.depth(on);
        self.one_side(on);
    }

    pub fn depth(&self, on: bool) {
        unsafe {
            self.gl.depth_func(glow::LEQUAL);
            if on {
                self.gl.enable(glow::DEPTH_TEST);
            } else {
                self.gl.disable(glow::DEPTH_TEST);
            }
        }
    }

    pub fn once(&self, on: bool) {
        self.depth(on);
        unsafe { self.gl.depth_func(glow::LESS) };
    }

    pub fn one_side(&self, on: bool) {
        unsafe {
            if on {
                self.gl.enable(glow::CULL_FACE);
            } else {
                self.gl.disable(glow::CULL_FACE);
            }
        }
    }

    pub fn lines(&self, port: &Port, grid: &Grid, mesh: &Mesh, pen: &Pen) {
        let gl = &self.gl;
        let wide = (pen.wide * port.scale).round().max(1.0);
        unsafe {
            gl.use_program(Some(self.line));
            let at = |name| gl.get_uniform_location(self.line, name);
            gl.uniform_matrix_4_f32_slice(at("grid").as_ref(), false, grid);
            gl.uniform_2_f32(at("size").as_ref(), port.size[0], port.size[1]);
            gl.uniform_1_f32(at("wide").as_ref(), wide);
            gl.uniform_1_f32(at("dash").as_ref(), (pen.dash * port.scale).round());
            gl.uniform_1_f32(at("snap").as_ref(), f32::from(u8::from(pen.snap)));
            let [r, g, b, a] = pen.tint.map(|v| f32::from(v) / 255.0);
            gl.uniform_4_f32(at("all").as_ref(), r, g, b, a);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            if gl.old {
                mesh.line_attributes();
                gl.draw_arrays(glow::TRIANGLES, 0, mesh.count as i32);
            } else {
                gl.bind_vertex_array(mesh.array);
                gl.draw_arrays_instanced(glow::TRIANGLES, 0, 6, mesh.count as i32);
                gl.bind_vertex_array(None);
            }
            gl.disable(glow::BLEND);
        }
    }

    pub fn faces(
        &self,
        grid: &Grid,
        mesh: &Mesh,
        range: std::ops::Range<usize>,
        image: Option<glow::Texture>,
        tint: Tint,
    ) {
        self.lit_faces(grid, mesh, range, image, tint, (None, Pass::Solid, false));
    }

    pub fn lit_faces(
        &self,
        grid: &Grid,
        mesh: &Mesh,
        range: std::ops::Range<usize>,
        image: Option<glow::Texture>,
        tint: Tint,
        (light, pass, beam): (Option<glow::Texture>, Pass, bool),
    ) {
        let gl = &self.gl;
        unsafe {
            gl.use_program(Some(self.face));
            let at = |name| gl.get_uniform_location(self.face, name);
            gl.uniform_matrix_4_f32_slice(at("grid").as_ref(), false, grid);
            let [r, g, b, a] = tint.map(|v| f32::from(v) / 255.0);
            gl.uniform_4_f32(at("all").as_ref(), r, g, b, a);
            gl.uniform_1_f32(at("bare").as_ref(), f32::from(u8::from(image.is_none())));
            gl.uniform_1_f32(
                at("shine").as_ref(),
                if beam {
                    -1.
                } else {
                    f32::from(u8::from(light.is_some()))
                },
            );
            gl.uniform_1_f32(at("mask").as_ref(), f32::from(u8::from(pass == Pass::Mask)));
            gl.uniform_1_i32(at("light").as_ref(), 1);
            if light.is_some() {
                gl.active_texture(glow::TEXTURE1);
                gl.bind_texture(glow::TEXTURE_2D, light);
            }
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, image);
            gl.enable(glow::BLEND);
            let clear = pass >= Pass::Blend;
            if clear {
                gl.depth_mask(false);
            }
            gl.blend_func(
                glow::ONE,
                if pass == Pass::Add {
                    glow::ONE
                } else {
                    glow::ONE_MINUS_SRC_ALPHA
                },
            );
            let pool = pass == Pass::Add && light.is_some();
            if pool {
                gl.enable(glow::POLYGON_OFFSET_FILL);
                gl.polygon_offset(-1., -1.);
            }
            mesh.bind_faces();
            let end = range.end.min(mesh.count);
            let count = end.saturating_sub(range.start);
            gl.draw_arrays(glow::TRIANGLES, range.start as i32, count as i32);
            if pool {
                gl.disable(glow::POLYGON_OFFSET_FILL);
            }
            if clear {
                gl.depth_mask(true);
            }
            if !gl.old {
                gl.bind_vertex_array(None);
            }
            gl.disable(glow::BLEND);
        }
    }

    pub fn sky(
        &self,
        grid: &Grid,
        eye: [f64; 3],
        mesh: &Mesh,
        range: std::ops::Range<usize>,
        cube: &Cube,
    ) {
        let gl = &self.gl;
        let [x, y, z] = eye.map(|v| v as f32);
        unsafe {
            gl.use_program(Some(self.sky));
            let at = |name| gl.get_uniform_location(self.sky, name);
            gl.uniform_matrix_4_f32_slice(at("grid").as_ref(), false, grid);
            gl.uniform_3_f32(at("eye").as_ref(), x, y, z);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_CUBE_MAP, Some(cube.raw));
            mesh.bind_faces();
            let count = range.end.min(mesh.count).saturating_sub(range.start);
            gl.draw_arrays(glow::TRIANGLES, range.start as i32, count as i32);
            if !gl.old {
                gl.bind_vertex_array(None);
            }
            gl.bind_texture(glow::TEXTURE_CUBE_MAP, None);
        }
    }
}
