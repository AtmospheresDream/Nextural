use super::survey::{Seen, look};
use crate::desk::Desk;
use crate::doc::{disk, manifest};
use crate::live;
use crate::look::view;
use crate::paint::{Image, area};
use crate::settings;
use crate::ui::{Ui, id};
use crate::view::scene::Scene;
use crate::window::{Waker, day};
use glow::HasContext;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::SystemTime;

const KEPT: usize = 10;
const LARGEST: [i32; 2] = [1280, 960];

enum Job {
    Keep(String, nxmap::Image),
    Plan(PathBuf),
    Picture(String),
}

enum Told {
    Plan(PathBuf, Box<Seen>),
    Picture(String, Option<nxmap::Image>),
}

struct Worker {
    jobs: Sender<Job>,
    told: Receiver<Told>,
    thread: JoinHandle<()>,
}

pub struct Known {
    pub path: PathBuf,
    pub title: String,
    pub map: String,
    pub count: usize,
    pub when: String,
    pub plan: Option<PathBuf>,
    pub stem: String,
    pub seen: Option<Arc<Seen>>,
}

#[derive(Default)]
pub struct Shared {
    worker: Option<Worker>,
    from: Option<(Vec<PathBuf>, u64)>,
    pub known: Vec<Known>,
    asked: String,
    shown: Option<(String, Option<Image>)>,
}

fn folder() -> PathBuf {
    settings::data().join("last")
}

fn stem(folder: &Path, name: &str) -> String {
    let real = folder.canonicalize().unwrap_or(folder.into());
    let sum = id(&real.to_string_lossy());
    format!("{}-{:08x}", disk::id_of(name), sum as u32)
}

fn tidy(folder: &Path) {
    let made = |p: &PathBuf| fs::metadata(p).and_then(|m| m.modified()).ok();
    let files = fs::read_dir(folder).into_iter().flatten().flatten();
    let mut all: Vec<PathBuf> = files.map(|e| e.path()).collect();
    all.retain(|p| p.extension().is_some_and(|e| e == "txt"));
    all.sort_by_key(made);
    for old in all.iter().rev().skip(KEPT) {
        let _ = fs::remove_file(old.with_extension("png"));
        let _ = fs::remove_file(old);
    }
}

fn put(folder: &Path, name: &str, bytes: &[u8]) {
    if let Err(why) = settings::replace(&folder.join(name), bytes) {
        eprintln!("{}: {why}", folder.join(name).display());
    }
}

fn plan(path: &Path) -> Seen {
    let text = disk::read(path).ok().flatten().unwrap_or_default();
    let plan = serde_json::from_str(text.trim_start_matches('\u{feff}'));
    plan.map_or(Seen::default(), |plan| look(&plan))
}

fn works(jobs: &Receiver<Job>, tell: &Sender<Told>) {
    for job in jobs {
        let told = match job {
            Job::Keep(stem, image) => {
                put(&folder(), &format!("{stem}.png"), &image.encode());
                tidy(&folder());
                continue;
            }
            Job::Plan(path) => {
                let seen = Box::new(plan(&path));
                Told::Plan(path, seen)
            }
            Job::Picture(stem) => {
                let data = fs::read(folder().join(format!("{stem}.png"))).ok();
                let image = data.and_then(|d| nxmap::Image::decode(&d));
                Told::Picture(stem, image)
            }
        };
        if tell.send(told).is_err() {
            return;
        }
        Waker.wake();
    }
}

fn known(path: &Path) -> Known {
    let folder = if path.is_dir() {
        path
    } else {
        path.parent().unwrap_or(path)
    };
    let name = folder.file_name().unwrap_or_default().to_string_lossy();
    let text = disk::read(&folder.join(disk::MANIFEST)).ok().flatten();
    let there = |file: &str| folder.join(file).is_file();
    let (manifest, plans) = text.map_or_else(
        || (manifest::Manifest::default(), vec![]),
        |text| disk::maps(&text, &|_| None, &there),
    );
    let stem = stem(folder, &name);
    let note = self::folder().join(format!("{stem}.txt"));
    let left = fs::read_to_string(&note).unwrap_or_default();
    let at = plans.iter().position(|p| *p == left).unwrap_or(0);
    let (map, plan) = match (manifest.maps.get(at), plans.get(at)) {
        (Some(row), Some(plan)) => (row.title.clone(), Some(folder.join(plan))),
        _ => {
            let own = path.file_name().unwrap_or_default().to_string_lossy();
            let lone = path.is_file() && disk::is_plan(&own);
            (String::new(), lone.then(|| path.to_path_buf()))
        }
    };
    let files = [Some(note), Some(path.into()), plan.clone()];
    let made = |p: PathBuf| fs::metadata(p).ok()?.modified().ok();
    let when = files.into_iter().flatten().filter_map(made).max();
    let title = if manifest.title.is_empty() {
        name.into_owned()
    } else {
        manifest.title
    };
    Known {
        path: path.into(),
        title,
        map,
        count: plans.len(),
        when: when.map_or("It is not there any more".into(), |t: SystemTime| day(t)),
        plan: plan.filter(|p| p.is_file()),
        stem,
        seen: None,
    }
}

impl Shared {
    fn send(&mut self, job: Job) {
        let worker = self.worker.get_or_insert_with(|| {
            let (jobs, inbox) = channel();
            let (tell, told) = channel();
            let thread = std::thread::spawn(move || works(&inbox, &tell));
            Worker { jobs, told, thread }
        });
        let _ = worker.jobs.send(job);
    }

    pub fn tick(&mut self, ui: &Ui, recent: &[PathBuf], turns: u64) {
        let now = (recent.to_vec(), turns);
        if self.from.as_ref() != Some(&now) {
            self.known = recent.iter().map(|p| known(p)).collect();
            self.from = Some(now);
            (self.asked, self.shown) = (String::new(), None);
            let plans: Vec<_> = self.known.iter().filter_map(|k| k.plan.clone()).collect();
            for plan in plans {
                self.send(Job::Plan(plan));
            }
        }
        let told: Vec<Told> = self.worker.iter().flat_map(|w| w.told.try_iter()).collect();
        for one in told {
            match one {
                Told::Plan(path, seen) => {
                    let seen: Arc<Seen> = Arc::new(*seen);
                    let mine = |k: &&mut Known| k.plan.as_ref() == Some(&path);
                    for known in self.known.iter_mut().filter(mine) {
                        known.seen = Some(seen.clone());
                    }
                }
                Told::Picture(stem, image) => {
                    let image = image.and_then(|i| {
                        Image::new(&ui.gl, [i.width as u32, i.height as u32], &i.pixels)
                    });
                    self.shown = Some((stem, image));
                }
            }
        }
    }

    pub fn picture(&mut self, stem: &str) -> Option<Option<&Image>> {
        if self.asked != stem {
            self.asked = stem.into();
            self.send(Job::Picture(stem.into()));
        }
        let shown = self.shown.as_ref().filter(|s| s.0 == stem);
        shown.map(|s| s.1.as_ref())
    }

    pub fn end(&mut self) {
        if let Some(Worker { jobs, told, thread }) = self.worker.take() {
            drop(jobs);
            let _ = thread.join();
            drop(told);
        }
    }
}

pub fn leaves(ui: &mut Ui, desk: &mut Desk) {
    let (Some(folder), Some(map)) = (desk.doc.folder(), desk.doc.map()) else {
        return;
    };
    let name = folder.file_name().unwrap_or_default().to_string_lossy();
    let (stem, map) = (stem(folder, &name), map.to_owned());
    if desk.sample || desk.live.shape.draw.corners.is_empty() {
        return;
    }
    put(&self::folder(), &format!("{stem}.txt"), map.as_bytes());
    let image = shoot(ui, desk);
    if !is_black(&image) {
        desk.last.send(Job::Keep(stem, image));
    }
    desk.last.from = None;
}

fn is_black(image: &nxmap::Image) -> bool {
    let lit = |p: &&[u8; 4]| p[..3].iter().any(|v| *v > 24);
    image.pixels.iter().filter(lit).count() * 50 < image.pixels.len()
}

fn shoot(ui: &mut Ui, desk: &mut Desk) -> nxmap::Image {
    let scale = ui.paint.scale();
    let [w, h] = [0, 1].map(|i| (ui.size[i] * scale).round().min(LARGEST[i] as f32));
    let room = area(0.0, 0.0, w / scale, h / scale);
    let grid = desk.space.grid(room);
    ui.port(room, view::GROUND);
    let shape: Arc<live::Shape> = desk.live.shape.clone();
    let eye = desk.space.at;
    let sky = desk.sky.cube().map(|cube| (eye, cube));
    let draw = (shape.version, &shape.draw, eye, crate::view::shown(desk));
    let light = desk.light.fit(&shape);
    Scene::default().show(ui, &grid, draw, Some(&mut desk.skins), sky, light);
    let classic = ui.look().is_classic();
    desk.models.show(
        ui,
        &shape,
        |place| (classic || place.list != "lights").then_some(grid),
        |_| [255; 4],
    );
    let [x, y, w, h] = ui.paint.dots(room);
    let low = (ui.size[1] * scale).round() as i32 - y - h;
    let mut raw = vec![0u8; (w * h * 4) as usize];
    unsafe {
        ui.gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
        let into = glow::PixelPackData::Slice(Some(&mut raw));
        let (kind, part) = (glow::RGBA, glow::UNSIGNED_BYTE);
        ui.gl.read_pixels(x, low.max(0), w, h, kind, part, into);
    }
    let rows = raw.chunks_exact(w as usize * 4).rev();
    let dots = rows.flat_map(|r| r.as_chunks::<4>().0);
    nxmap::Image {
        width: w as usize,
        height: h as usize,
        pixels: dots.map(|p| [p[0], p[1], p[2], 255]).collect(),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_without_light_does_not_replace_a_good_one() {
        let of = |lit: usize| nxmap::Image {
            width: 100,
            height: 1,
            pixels: (0..100)
                .map(|i| [if i < lit { 90 } else { 9 }; 4])
                .collect(),
        };
        assert!(is_black(&of(0)) && is_black(&of(1)));
        assert!(!is_black(&of(2)) && !is_black(&of(60)));
    }

    #[test]
    fn ten_pictures_are_kept_and_each_folder_has_its_own() {
        let root = std::env::temp_dir().join(format!("quarry-last-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for i in 0..12 {
            put(&root, &format!("mod{i:02}.txt"), b"maps/map_first/plan.txt");
            put(&root, &format!("mod{i:02}.png"), b"picture");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        fs::write(root.join("note.md"), "mine").unwrap();
        tidy(&root);
        let there = |name: &str| root.join(name).exists();
        assert!(!there("mod00.png") && !there("mod01.txt"));
        assert!(there("mod02.png") && there("mod11.txt") && there("note.md"));
        assert_ne!(
            stem(&root.join("a/try"), "try"),
            stem(&root.join("b/try"), "try")
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_mod_is_known_by_its_title_and_the_map_that_was_left() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/two_rooms");
        let one = known(&folder.join(disk::MANIFEST));
        assert_eq!((one.title.as_str(), one.count), ("Two Rooms", 2));
        assert!(!one.map.is_empty() && one.plan.is_some_and(|p| p.is_file()));
        let gone = known(Path::new("/nowhere/at_all/mod.txt"));
        assert_eq!((gone.title.as_str(), gone.count), ("at_all", 0));
        assert!(gone.plan.is_none() && gone.when.contains("not there"));
    }
}
