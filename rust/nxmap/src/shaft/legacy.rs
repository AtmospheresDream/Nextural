use super::{Body, Image, Mesh, P, SIDE, Vertex, less, plus, shaft_axis, times};

pub fn image(name: &str) -> Option<Image> {
    let digits = name.strip_prefix("nxshaft")?;
    if digits.len() != 6 || !digits.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let [_, r, g, b] = u32::from_str_radix(digits, 16).ok()?.to_be_bytes();
    let fade = |v: f32| {
        let t = v.clamp(0., 1.);
        t * t * (3. - 2. * t)
    };
    let pixels = (0..SIDE * SIDE)
        .map(|i| {
            let x = (i % SIDE) as f32 / (SIDE - 1) as f32;
            let y = (i / SIDE % (SIDE / 2)) as f32 / (SIDE / 2 - 1) as f32;
            let rim = x.min(1. - x);
            let rays = 0.64
                + 0.17 * (x * 58.).sin()
                + 0.12 * (x * 111.).sin()
                + 0.08 * (x * 87. + 1.5).cos()
                + 0.04 * (x * 226.).cos();
            let strength = if i < SIDE * SIDE / 2 {
                fade(6. * rim) * fade(10. * y) * fade(6. * (1. - y)) * (1.16 - 0.72 * y) * rays
            } else {
                let d = ((2. * x - 1.).powi(4) + (2. * y - 1.).powi(4))
                    .sqrt()
                    .sqrt();
                fade(2.1 * (1. - d)) * (0.72 + rays * 0.86)
            };
            let [r, g, b] = [r, g, b].map(|v| (f32::from(v) * strength).round() as u8);
            [r, g, b, 255]
        })
        .collect();
    Some(Image {
        width: SIDE,
        height: SIDE,
        pixels,
    })
}

pub fn mesh(body: &Body) -> Mesh {
    let mut mesh = Mesh::default();
    let axis = shaft_axis(body);
    let near = |p: P| (p[axis] - body.home[axis]).abs() < 0.01;
    let borders = body
        .parts
        .iter()
        .flat_map(|b| &b.faces)
        .flatten()
        .copied()
        .filter(|p| near(*p))
        .fold(
            ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]),
            |(lo, hi), p| {
                (
                    [0, 1, 2].map(|k| lo[k].min(p[k])),
                    [0, 1, 2].map(|k| hi[k].max(p[k])),
                )
            },
        );
    for face in body.parts.iter().flat_map(|b| &b.faces) {
        if face.len() != 4 || !face.iter().any(|&p| near(p)) {
            continue;
        }
        let first = mesh.vertices.len() as u32;
        let lid = face.iter().all(|&p| near(p));
        let start = (0..4)
            .find(|&i| near(face[i]) && near(face[(i + 1) % 4]))
            .unwrap_or(0);
        if !lid && body.parts.len() > 1 {
            let a = face[start];
            let b = face[(start + 1) % 4];
            let outer = (0..3).any(|k| {
                k != axis
                    && (a[k] - b[k]).abs() < 0.01
                    && ((a[k] - borders.0[k]).abs() < 0.01 || (a[k] - borders.1[k]).abs() < 0.01)
            });
            if !outer {
                continue;
            }
        }
        let top = if lid { 0.5 } else { 0. };
        for (i, [x, y]) in [[0., 0.], [1., 0.], [1., 1.], [0., 1.]]
            .into_iter()
            .enumerate()
        {
            let mut p = face[(start + i) % 4];
            if !lid {
                let opposite = face[(start + (i ^ 1)) % 4];
                let inset = if i < 2 { 0.24 } else { 0.38 };
                p = plus(p, times(less(opposite, p), inset));
            }
            mesh.vertices.push(Vertex {
                at: less(p, body.home).map(|v| v as f32),
                uv: [(1. + 126. * x) / 128., top + (1. + 62. * y) / 128.],
                light_uv: [0.3125, 0.84375],
                color: [255; 4],
            });
        }
        mesh.triangles
            .extend([[first, first + 2, first + 1], [first, first + 3, first + 2]]);
    }
    let (min, max) = crate::shape::limits(&body.parts);
    mesh.min = less(min, body.home).map(|v| v as f32);
    mesh.max = less(max, body.home).map(|v| v as f32);
    mesh
}
