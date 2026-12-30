use super::{Cube, Gl, Grid, Mesh, program};
use crate::paint::Image;
use glow::HasContext;
use nxmap::moving::Corner as Highlight;
use nxmap::reflection::{Corner, Reflections};
use std::rc::Rc;

const POINTS: &str = "ATTR(0) vec3 at; ATTR(1) vec3 ray; ATTR(2) vec3 amount;
uniform mat4 grid; SEND vec3 way; SEND vec3 strength;
void main(){way=ray; strength=amount; gl_Position=grid*vec4(at,1.0);}";
const DOTS: &str = "TAKE vec3 way; TAKE vec3 strength; uniform samplerCube sheet;
uniform sampler2D masks; uniform bool spot; OUTPUT
void main(){
if(spot){
    shown=vec4(strength*SAMPLE(masks,way.xy).rgb,0.0);
}else{
    shown=vec4(CUBE(sheet,way).rgb*strength.x,0.0);
}
}";

fn attributes(mesh: &Mesh) {
    layout::<Corner>(mesh, 3, 1)
}

fn layout<T>(mesh: &Mesh, coordinates: i32, channels: i32) {
    let gl = &mesh.gl;
    unsafe {
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(mesh.buffer));
        for (index, count, start) in [(0, 3, 0), (1, coordinates, 12), (2, channels, 24)] {
            gl.vertex_attrib_pointer_f32(
                index,
                count,
                glow::FLOAT,
                false,
                size_of::<T>() as i32,
                start,
            );
            gl.enable_vertex_attrib_array(index);
        }
    }
}

pub struct Mirrors {
    mesh: Mesh,
    shader: glow::Program,
    cubes: Vec<Cube>,
    corners: Vec<Corner>,
    highlights: Vec<Highlight>,
    masks: Image,
}

impl Mirrors {
    pub fn new(gl: &Rc<Gl>, picture: &Reflections) -> Result<Self, String> {
        let cubes = picture
            .rooms
            .iter()
            .map(|room| Cube::new(gl, picture.side, &room.pixels))
            .collect::<Result<_, _>>()?;
        let pixels = &picture.field.masks;
        let masks = if pixels.is_empty() {
            Image::new(gl, [1, 1], &[[0; 4]])
        } else {
            Image::new(gl, [128, (pixels.len() / 128) as u32], pixels)
        }
        .ok_or("Cannot load reflection shapes")?;
        let mesh = Mesh::new(gl, attributes)?;
        let shader = program(gl, POINTS, DOTS, &["at", "ray", "amount"])?;
        Ok(Self {
            mesh,
            shader,
            cubes,
            corners: Vec::new(),
            highlights: Vec::new(),
            masks,
        })
    }

    pub fn draw(&mut self, grid: &Grid, eye: [f64; 3], picture: &Reflections) {
        let eye = eye.map(|v| v as f32);
        let gl = self.mesh.gl.clone();
        unsafe {
            gl.use_program(Some(self.shader));
            gl.uniform_1_i32(gl.get_uniform_location(self.shader, "masks").as_ref(), 1);
            gl.uniform_matrix_4_f32_slice(
                gl.get_uniform_location(self.shader, "grid").as_ref(),
                false,
                grid,
            );
            gl.active_texture(glow::TEXTURE0);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE);
            gl.depth_mask(false);
            gl.enable(glow::POLYGON_OFFSET_FILL);
            gl.polygon_offset(-0.25, -2.0);
            gl.depth_func(glow::LEQUAL);
            if self.mesh.array.is_some() {
                gl.bind_vertex_array(self.mesh.array)
            } else {
                attributes(&self.mesh)
            }
            for clear in [false, true] {
                for (room, cube) in picture.rooms.iter().zip(&self.cubes) {
                    room.vertices(eye, grid, clear, &mut self.corners);
                    if self.corners.is_empty() {
                        continue;
                    }
                    gl.bind_texture(glow::TEXTURE_CUBE_MAP, Some(cube.raw));
                    self.mesh.put(&self.corners);
                    gl.draw_arrays(glow::TRIANGLES, 0, self.corners.len() as i32);
                }
            }
            picture.highlights(eye, grid, &mut self.highlights);
            if !self.highlights.is_empty() {
                let spot = gl.get_uniform_location(self.shader, "spot");
                gl.uniform_1_i32(spot.as_ref(), 1);
                gl.active_texture(glow::TEXTURE1);
                gl.bind_texture(glow::TEXTURE_2D, Some(self.masks.raw));
                gl.tex_parameter_i32(
                    glow::TEXTURE_2D,
                    glow::TEXTURE_MIN_FILTER,
                    glow::LINEAR as i32,
                );
                gl.blend_func(glow::ONE_MINUS_DST_COLOR, glow::ONE);
                layout::<Highlight>(&self.mesh, 2, 3);
                self.mesh.put(&self.highlights);
                gl.draw_arrays(glow::TRIANGLES, 0, self.highlights.len() as i32);
                attributes(&self.mesh);
                gl.uniform_1_i32(spot.as_ref(), 0);
                gl.bind_texture(glow::TEXTURE_2D, None);
                gl.active_texture(glow::TEXTURE0);
                gl.blend_func(glow::ONE, glow::ONE);
            }
            if self.mesh.array.is_some() {
                gl.bind_vertex_array(None)
            }
            gl.bind_texture(glow::TEXTURE_CUBE_MAP, None);
            gl.disable(glow::POLYGON_OFFSET_FILL);
            gl.depth_mask(true);
            gl.disable(glow::BLEND);
        }
    }
}

impl Drop for Mirrors {
    fn drop(&mut self) {
        unsafe { self.mesh.gl.delete_program(self.shader) }
    }
}
