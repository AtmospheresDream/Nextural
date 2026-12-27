use super::bytes;
use crate::look::Tint;
use glow::HasContext;
use std::rc::Rc;

pub fn program(gl: &glow::Context, points: &str, dots: &str) -> Result<glow::Program, String> {
    unsafe {
        let program = gl.create_program()?;
        for (kind, text) in [(glow::VERTEX_SHADER, points), (glow::FRAGMENT_SHADER, dots)] {
            let shader = gl.create_shader(kind)?;
            gl.shader_source(shader, text);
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
    gl: Rc<glow::Context>,
    array: glow::VertexArray,
    buffer: glow::Buffer,
    lit: Option<glow::Buffer>,
    pub count: usize,
}

impl Mesh {
    fn new(gl: &Rc<glow::Context>) -> Result<Mesh, String> {
        unsafe {
            Ok(Mesh {
                gl: gl.clone(),
                array: gl.create_vertex_array()?,
                buffer: gl.create_buffer()?,
                lit: None,
                count: 0,
            })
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

    pub fn lines(gl: &Rc<glow::Context>) -> Result<Mesh, String> {
        let mesh = Mesh::new(gl)?;
        unsafe {
            gl.bind_vertex_array(Some(mesh.array));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(mesh.buffer));
            let wide = size_of::<Line>() as i32;
            gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, wide, 0);
            gl.vertex_attrib_pointer_f32(1, 3, glow::FLOAT, false, wide, 12);
            gl.vertex_attrib_pointer_f32(2, 4, glow::UNSIGNED_BYTE, true, wide, 24);
            for i in 0..3 {
                gl.enable_vertex_attrib_array(i);
                gl.vertex_attrib_divisor(i, 1);
            }
            gl.bind_vertex_array(None);
        }
        Ok(mesh)
    }

    pub fn faces(gl: &Rc<glow::Context>) -> Result<Mesh, String> {
        let mesh = Mesh::new(gl)?;
        unsafe {
            gl.bind_vertex_array(Some(mesh.array));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(mesh.buffer));
            let wide = size_of::<Corner>() as i32;
            gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, wide, 0);
            gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, wide, 12);
            gl.vertex_attrib_pointer_f32(2, 4, glow::UNSIGNED_BYTE, true, wide, 20);
            for i in 0..3 {
                gl.enable_vertex_attrib_array(i);
            }
            gl.bind_vertex_array(None);
        }
        Ok(mesh)
    }

    pub fn set_lines(&mut self, all: &[Line]) {
        self.put(all);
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
                gl.bind_vertex_array(Some(self.array));
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
                gl.vertex_attrib_pointer_f32(3, 3, glow::FLOAT, false, 12, 0);
                gl.enable_vertex_attrib_array(3);
                gl.bind_vertex_array(None);
                self.lit = Some(buffer);
            }
            gl.bind_buffer(glow::ARRAY_BUFFER, self.lit);
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes(all), glow::DYNAMIC_DRAW);
        }
    }
}

impl Drop for Mesh {
    fn drop(&mut self) {
        unsafe {
            self.gl.delete_vertex_array(self.array);
            self.gl.delete_buffer(self.buffer);
            if let Some(lit) = self.lit {
                self.gl.delete_buffer(lit);
            }
        }
    }
}

const LINE_POINTS: &str = "#version 330 core
layout(location=0) in vec3 a; layout(location=1) in vec3 b; layout(location=2) in vec4 tint;
uniform mat4 grid; uniform vec2 size; uniform float wide; uniform float snap; uniform vec4 all;
out vec4 t; noperspective out float along;
void main(){
vec4 p=grid*vec4(a,1.0), q=grid*vec4(b,1.0);
float dp=p.z+p.w, dq=q.z+q.w;
if(dp<=0.0 && dq<=0.0){ gl_Position=vec4(2.0,2.0,2.0,1.0); t=vec4(0.0); along=0.0; return; }
if(dp<0.0) p=mix(p,q,dp/(dp-dq)); else if(dq<0.0) q=mix(q,p,dq/(dq-dp));
vec2 u=(p.xy/p.w*0.5+0.5)*size, v=(q.xy/q.w*0.5+0.5)*size;
if(snap>0.5){ float half_=mod(wide,2.0)*0.5; u=floor(u+0.499)+half_; v=floor(v+0.499)+half_; }
vec2 d=v-u; float long_=length(d); d=long_>0.0?d/long_:vec2(1.0,0.0); vec2 n=vec2(-d.y,d.x);
int i=gl_VertexID; float end=(i==1||i==2||i==4)?1.0:0.0, side=(i==2||i==4||i==5)?1.0:-1.0;
vec2 at=mix(u,v,end)+n*side*wide*0.5+d*(end*2.0-1.0)*0.5;
vec4 c=end>0.5?q:p; along=end*long_; t=tint*all;
gl_Position=vec4(at/size*2.0-1.0,c.z/c.w,1.0); }";
const LINE_DOTS: &str = "#version 330 core
in vec4 t; noperspective in float along; uniform float dash; out vec4 shown;
void main(){ if(dash>0.0 && mod(along,dash*2.0)>=dash) discard; shown=t; }";
const FACE_POINTS: &str = "#version 330 core
layout(location=0) in vec3 at; layout(location=1) in vec2 from; layout(location=2) in vec4 tint;
layout(location=3) in vec3 lit;
uniform mat4 grid; uniform vec4 all; uniform float shine; out vec2 f; out vec4 t; out vec3 l;
void main(){ f=from; l=lit; t=shine>0.5?all:tint*all; gl_Position=grid*vec4(at,1.0); }";
const FACE_DOTS: &str = "#version 330 core
in vec2 f; in vec4 t; in vec3 l; uniform sampler2D sheet; uniform sampler2D light;
uniform float bare; uniform float shine; out vec4 shown;
void main(){ vec4 s=bare>0.5?vec4(1.0):texture(sheet,f);
vec3 glow=shine<0.5?vec3(1.0):l.z<0.0?texture(light,l.xy).rgb:l;
shown=vec4(s.rgb*glow*t.rgb*t.a,s.a*t.a); if(shown.a<0.02) discard; }";
const SKY_POINTS: &str = "#version 330 core
layout(location=0) in vec3 at; uniform mat4 grid; uniform vec3 eye; out vec3 way;
void main(){ way=at-eye; gl_Position=grid*vec4(at,1.0); }";
const SKY_DOTS: &str = "#version 330 core
in vec3 way; uniform samplerCube sheet; out vec4 shown;
void main(){ shown=vec4(texture(sheet,way).rgb,1.0); }";

pub struct Cube {
    gl: Rc<glow::Context>,
    raw: glow::Texture,
}

impl Cube {
    pub fn new(gl: &Rc<glow::Context>, size: usize, dots: &[[u8; 4]]) -> Result<Cube, String> {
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
                gl.tex_image_2d(
                    glow::TEXTURE_CUBE_MAP_POSITIVE_X + i as u32,
                    0,
                    glow::RGBA8 as i32,
                    size as i32,
                    size as i32,
                    0,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(Some(bytes(side))),
                );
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
    gl: Rc<glow::Context>,
    line: glow::Program,
    face: glow::Program,
    sky: glow::Program,
}

impl Stage {
    pub fn new(gl: &Rc<glow::Context>) -> Result<Stage, String> {
        Ok(Stage {
            gl: gl.clone(),
            line: program(gl, LINE_POINTS, LINE_DOTS)?,
            face: program(gl, FACE_POINTS, FACE_DOTS)?,
            sky: program(gl, SKY_POINTS, SKY_DOTS)?,
        })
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
            gl.bind_vertex_array(Some(mesh.array));
            gl.draw_arrays_instanced(glow::TRIANGLES, 0, 6, mesh.count as i32);
            gl.bind_vertex_array(None);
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
        self.lit_faces(grid, mesh, range, image, tint, None);
    }

    pub fn lit_faces(
        &self,
        grid: &Grid,
        mesh: &Mesh,
        range: std::ops::Range<usize>,
        image: Option<glow::Texture>,
        tint: Tint,
        light: Option<glow::Texture>,
    ) {
        let gl = &self.gl;
        unsafe {
            gl.use_program(Some(self.face));
            let at = |name| gl.get_uniform_location(self.face, name);
            gl.uniform_matrix_4_f32_slice(at("grid").as_ref(), false, grid);
            let [r, g, b, a] = tint.map(|v| f32::from(v) / 255.0);
            gl.uniform_4_f32(at("all").as_ref(), r, g, b, a);
            gl.uniform_1_f32(at("bare").as_ref(), f32::from(u8::from(image.is_none())));
            gl.uniform_1_f32(at("shine").as_ref(), f32::from(u8::from(light.is_some())));
            gl.uniform_1_i32(at("light").as_ref(), 1);
            if light.is_some() {
                gl.active_texture(glow::TEXTURE1);
                gl.bind_texture(glow::TEXTURE_2D, light);
            }
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, image);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            gl.bind_vertex_array(Some(mesh.array));
            let end = range.end.min(mesh.count);
            let count = end.saturating_sub(range.start);
            gl.draw_arrays(glow::TRIANGLES, range.start as i32, count as i32);
            gl.bind_vertex_array(None);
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
            gl.bind_vertex_array(Some(mesh.array));
            let count = range.end.min(mesh.count).saturating_sub(range.start);
            gl.draw_arrays(glow::TRIANGLES, range.start as i32, count as i32);
            gl.bind_vertex_array(None);
            gl.bind_texture(glow::TEXTURE_CUBE_MAP, None);
        }
    }
}
