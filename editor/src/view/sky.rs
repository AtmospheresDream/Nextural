use super::skins::{Retry, checker};
use crate::doc::disk;
use crate::paint::stage::Cube;
use crate::ui::Ui;
use crate::window::Waker;
use nxmap::{Image, Stock};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

const SIDES: [&str; 6] = ["ft", "rt", "bk", "lt", "up", "dn"];
const LARGEST: usize = 1024;
const CLOUDS: f32 = 0.5;

#[derive(Clone, Default, PartialEq)]
struct Wish {
    game: Option<PathBuf>,
    own: Option<PathBuf>,
    name: String,
    clouds: bool,
    version: u64,
}

type Sides = (usize, Vec<[u8; 4]>);

#[derive(Default)]
pub struct Sky {
    wish: Option<Wish>,
    work: Option<Receiver<Result<Sides, String>>>,
    retry: Retry,
    pub missing: Option<String>,
    cube: Option<Cube>,
}

fn spot([x, y, z]: [f32; 3]) -> (usize, [f32; 2]) {
    let [x, z] = [-x, -z];
    let [a, b, c] = [x.abs(), y.abs(), z.abs()];
    let (side, u, v) = if b >= a && b >= c {
        if y > 0.0 {
            (4, x / b, -z / b)
        } else {
            (5, x / b, z / b)
        }
    } else if a >= c {
        if x > 0.0 {
            (1, z / a, -y / a)
        } else {
            (3, -z / a, -y / a)
        }
    } else if z < 0.0 {
        (0, x / c, -y / c)
    } else {
        (2, -x / c, -y / c)
    };
    (side, [u, v].map(|v| f32::midpoint(v, 1.0)))
}

fn way(side: usize, s: f32, t: f32) -> [f32; 3] {
    match side {
        0 => [1.0, -t, -s],
        1 => [-1.0, -t, s],
        2 => [s, 1.0, t],
        3 => [s, -1.0, -t],
        4 => [s, -t, 1.0],
        _ => [-s, -t, -1.0],
    }
}

fn cloud(images: &[Image], [x, y, z]: [f32; 3]) -> Option<[f32; 3]> {
    if images.is_empty() || y <= 0.0 {
        return None;
    }
    let one = |image: &Image| {
        let dot = |v: f32, n: usize| ((v / y * CLOUDS).rem_euclid(1.0) * n as f32) as usize;
        let at = |v: f32, n: usize| dot(v, n).min(n - 1);
        image.at(at(x, image.width), at(z, image.height))
    };
    let mut sum = [0.0; 3];
    for dot in images.iter().map(one) {
        for i in 0..3 {
            sum[i] += f32::from(dot[i]) / images.len() as f32;
        }
    }
    Some(sum)
}

fn cube(images: &[Image], clouds: &[Image]) -> Option<Sides> {
    let size = images.iter().map(|i| i.width).max()?.clamp(1, LARGEST);
    let all = || images.iter().chain(clouds);
    if images.len() != 6 || all().any(|i| i.width == 0 || i.height == 0) {
        return None;
    }
    let mut out = Vec::with_capacity(size * size * 6);
    let at = |i: usize| (i as f32 + 0.5) / size as f32 * 2.0 - 1.0;
    for side in 0..6 {
        for y in 0..size {
            for x in 0..size {
                let way = way(side, at(x), at(y));
                let (side, [u, v]) = spot(way);
                let image = images.get(side)?;
                let dot = |v: f32, n: usize| ((v * n as f32).max(0.0) as usize).min(n - 1);
                let [r, g, b, a] = image.at(dot(u, image.width), dot(v, image.height));
                let mut front = [r, g, b];
                if a < 255
                    && let Some(back) = cloud(clouds, way)
                {
                    let part = f32::from(a) / 255.0;
                    front = [0, 1, 2]
                        .map(|i| (f32::from(front[i]) * part + back[i] * (1.0 - part)) as u8);
                }
                let [r, g, b] = front;
                out.push([r, g, b, 255]);
            }
        }
    }
    Some((size, out))
}

fn find(wish: &Wish) -> Result<Sides, String> {
    let stock = wish.game.as_ref().and_then(|g| Stock::open(g).ok());
    let picture = |name: &str, part: &str| {
        let data = match (name.strip_prefix("@sky/"), &wish.own) {
            (Some(name), Some(own)) => {
                let folder = disk::inside(own, &format!("sky/{name}")).ok()?;
                disk::picture(&folder, part)?
            }
            (Some(_), _) => return None,
            (None, _) => {
                let path = format!("data/sky/{name}/{part}.png");
                stock.as_ref()?.read(&path).ok()?
            }
        };
        Image::preview(&data)
    };
    let mut sides = Vec::with_capacity(6);
    for side in SIDES {
        let part = format!("sky_{side}");
        sides.push(picture(&wish.name, &part).ok_or_else(|| format!("Cannot read {part}.png."))?);
    }
    let clouds: Vec<Image> = ["cloud_top", "cloud_bot"]
        .iter()
        .filter(|_| wish.clouds)
        .filter_map(|part| picture(&wish.name, part))
        .collect();
    cube(&sides, &clouds).ok_or_else(|| "Invalid sky pictures.".into())
}

impl Sky {
    pub fn tick(
        &mut self,
        ui: &mut Ui,
        log: &mut crate::parts::log::Shared,
        game: Option<&PathBuf>,
        own: Option<&Path>,
        sky: &str,
        version: u64,
    ) -> bool {
        let mut words = sky.split_whitespace();
        let name = words.next().unwrap_or("default");
        let wish = Wish {
            game: game.cloned(),
            own: own.filter(|_| name.starts_with('@')).map(Into::into),
            name: name.into(),
            version: if name.starts_with('@') { version } else { 0 },
            clouds: words.any(|w| w == "plane"),
        };
        let changed = self.wish.as_ref() != Some(&wish);
        if changed {
            *self = Self {
                wish: Some(wish.clone()),
                ..Self::default()
            };
        }
        let found = self.work.as_ref().and_then(|w| w.try_recv().ok());
        let received = found.is_some();
        if let Some(found) = found {
            self.work = None;
            match found.and_then(|(size, dots)| Cube::new(&ui.gl, size, &dots)) {
                Ok(cube) => {
                    self.cube = Some(cube);
                    self.missing = None;
                    self.retry = Retry::default();
                }
                Err(why) if (game.is_some() || wish.own.is_some()) && self.retry.failed() => {
                    self.missing = Some(wish.name.clone());
                    self.cube = Cube::new(&ui.gl, 8, &checker().repeat(6)).ok();
                    let line = format!("Sky {} – {why}", wish.name);
                    eprintln!("{line}");
                    log.add(line, 4000);
                }
                Err(_) => {}
            }
        }
        if changed || self.retry.due(ui) {
            let (send, back) = channel();
            self.work = Some(back);
            let _ = std::thread::Builder::new()
                .name("sky".into())
                .spawn(move || {
                    if send.send(find(&wish)).is_ok() {
                        Waker.wake();
                    }
                });
        }
        received
    }

    pub fn is_busy(&self) -> bool {
        self.work.is_some() || self.retry.waiting()
    }

    pub fn cube(&self) -> Option<&Cube> {
        self.cube.as_ref()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn every_side_of_the_sky_is_seen_the_right_way_round() {
        let near = |a: ([f32; 3], usize, [f32; 2])| {
            let (side, at) = spot(a.0);
            assert_eq!(side, a.1, "{:?}", a.0);
            assert!((at[0] - a.2[0]).abs() + (at[1] - a.2[1]).abs() < 0.02);
        };
        near(([-0.99, 0.0, 1.0], 0, [1.0, 0.5]));
        near(([-1.0, 0.0, 0.99], 1, [0.0, 0.5]));
        near(([-1.0, 0.0, -0.99], 1, [1.0, 0.5]));
        near(([0.99, 0.0, -1.0], 2, [1.0, 0.5]));
        near(([1.0, 0.0, 0.99], 3, [1.0, 0.5]));
        near(([0.0, 1.0, 0.99], 4, [0.5, 1.0]));
        near(([0.0, -1.0, 0.99], 5, [0.5, 0.0]));
        near(([0.0, 0.99, 1.0], 0, [0.5, 0.0]));
    }

    #[test]
    fn clouds_show_only_through_the_clear_parts() {
        let one = |dot: [u8; 4]| Image {
            width: 1,
            height: 1,
            pixels: vec![dot],
        };
        let mut sides = vec![[9, 9, 9, 255]; 6];
        sides[4] = [200, 0, 0, 0];
        let sides: Vec<Image> = sides.into_iter().map(one).collect();
        let clouds = [one([10, 20, 30, 255]), one([30, 40, 50, 255])];
        let (_, dots) = cube(&sides, &clouds).unwrap();
        assert_eq!(dots[2], [20, 30, 40, 255]);
        assert_eq!(dots[4], [9, 9, 9, 255]);
        let (_, dots) = cube(&sides, &[]).unwrap();
        assert_eq!(dots[2], [200, 0, 0, 255]);
    }
}
