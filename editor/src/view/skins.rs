use super::assets::{Library, Sources};
use crate::look::Tint;
use crate::paint::Image;
use crate::plan::rows;
use crate::ui::Ui;
use crate::window::Waker;
use nxmap::Stock;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

const EACH: usize = 6;
const EACH_SMALL: usize = 32;
const LARGEST: usize = 4096;
const SMALL: usize = 128;
const HANDS: usize = 3;

#[derive(Default)]
pub(super) struct Retry {
    attempts: u8,
    next: Option<Instant>,
}

impl Retry {
    pub(super) fn failed(&mut self) -> bool {
        self.attempts = self.attempts.saturating_add(1);
        let delay = match self.attempts {
            1 => 100,
            2 => 400,
            3 => 2000,
            4 => 5000,
            _ => 30000,
        };
        self.next = Some(Instant::now() + Duration::from_millis(delay));
        self.attempts == 3
    }

    pub(super) fn waiting(&self) -> bool {
        self.next.is_some() && self.attempts < 3
    }

    pub(super) fn due(&mut self, ui: &mut Ui) -> bool {
        let Some(next) = self.next else { return false };
        let left = next.saturating_duration_since(Instant::now());
        if left.is_zero() {
            self.next = None;
            true
        } else {
            ui.wake_in(left);
            false
        }
    }
}

fn middle(image: &nxmap::Image) -> Tint {
    let mut sum = [0u64; 3];
    let mut weight = 0;
    for &[r, g, b, a] in &image.pixels {
        weight += u64::from(a);
        for (s, v) in sum.iter_mut().zip([r, g, b]) {
            *s += u64::from(a) * u64::from(v);
        }
    }
    let [r, g, b] = sum.map(|v| (v / weight.max(1)).clamp(24, 192) as u8);
    [r, g, b, 255]
}

pub(super) fn checker() -> [Tint; 64] {
    let mut dots = [[54, 37, 57, 255]; 64];
    for (i, dot) in dots.iter_mut().enumerate() {
        if (i / 16 + i % 8 / 2) % 2 == 0 {
            *dot = [233, 97, 169, 255];
        }
    }
    dots
}

#[derive(Clone, Default)]
struct Place {
    round: u64,
    scan: u64,
    files: Arc<Sources>,
    root: Option<PathBuf>,
    painted: Arc<Value>,
    game: Option<PathBuf>,
}

#[derive(Clone, Default)]
pub struct Textures {
    pub game: Option<PathBuf>,
    pub files: Arc<Sources>,
}

impl Textures {
    pub fn bake<T>(&self, build: impl FnOnce() -> T) -> T {
        let place = Place {
            game: self.game.clone(),
            files: self.files.clone(),
            ..Place::default()
        };
        let shelf = std::cell::OnceCell::new();
        nxmap::reflection::with_textures(
            move |name| {
                shelf
                    .get_or_init(|| {
                        let mut shelf = Shelf::default();
                        shelf.turn_to(&place);
                        shelf
                    })
                    .image(name, &place)
                    .ok()
            },
            build,
        )
    }
}

#[derive(Default)]
struct Queue {
    place: Place,
    whole: Vec<String>,
    small: Vec<String>,
    closed: bool,
}

type Work = (Mutex<Queue>, Condvar);

enum Answer {
    Names(Option<PathBuf>, Vec<String>),
    Image {
        round: u64,
        name: String,
        small: bool,
        size: [u32; 2],
        image: Result<nxmap::Image, String>,
    },
}

#[derive(Default)]
pub struct Skins {
    whole: HashMap<String, Option<Image>>,
    small: HashMap<String, Option<Rc<Image>>>,
    colours: HashMap<String, Tint>,
    failed: HashMap<(String, bool), Retry>,
    last_scan: Option<Instant>,
    marker: Option<Image>,
    sizes: HashMap<String, [u32; 2]>,
    asked: HashSet<(String, bool)>,
    wanted: Vec<(String, bool)>,
    work: Option<(Arc<Work>, Receiver<Answer>)>,
    place: Place,
    pub library: Library,
    pub version: u64,
    pub stock: Vec<String>,
    pub own: Vec<String>,
}

fn smaller(image: &nxmap::Image, most: usize) -> nxmap::Image {
    let step = image.width.max(image.height).div_ceil(most).max(1);
    let (width, height) = ((image.width / step).max(1), (image.height / step).max(1));
    let mut pixels = Vec::with_capacity(width * height);
    for y in 0..height {
        for x in 0..width {
            let mut sum = [0u32; 4];
            for i in 0..step * step {
                let dot = image.at(
                    (x * step + i % step).min(image.width - 1),
                    (y * step + i / step).min(image.height - 1),
                );
                for (to, from) in sum.iter_mut().zip(dot) {
                    *to += u32::from(from);
                }
            }
            pixels.push(sum.map(|v| (v / (step * step) as u32) as u8));
        }
    }
    nxmap::Image {
        width,
        height,
        pixels,
    }
}

#[derive(Default)]
struct Shelf {
    game: Option<PathBuf>,
    stock: Option<Stock>,
    fault: String,
    scan: u64,
    paths: HashMap<String, String>,
    liquids: HashMap<&'static str, String>,
    round: u64,
    painted: HashMap<String, nxmap::Image>,
}

impl Shelf {
    fn turn_to(&mut self, place: &Place) -> bool {
        if self.round != place.round {
            self.round = place.round;
            let painted = nxmap::painted(&json!({"pictures": *place.painted}));
            self.painted = painted.into_iter().collect();
        }
        if self.game == place.game && self.scan == place.scan {
            return false;
        }
        self.game.clone_from(&place.game);
        self.scan = place.scan;
        self.stock = place
            .game
            .as_ref()
            .and_then(|g| Stock::open(g).map_err(|e| self.fault = e).ok());
        self.paths.clear();
        self.liquids.clear();
        for path in self.stock.iter().flat_map(Stock::names) {
            let Some((folder, name)) = path.strip_suffix(".png").and_then(|p| p.rsplit_once('/'))
            else {
                continue;
            };
            if folder == "data/glob" {
                let liquid = match name {
                    "lava" => "liquid:lava",
                    "watertop" => "liquid:water",
                    _ => continue,
                };
                self.liquids.insert(liquid, path.to_owned());
            } else if folder.ends_with("mapskin") {
                self.paths
                    .entry(name.into())
                    .or_insert_with(|| path.to_owned());
            }
        }
        true
    }

    fn image(&self, name: &str, place: &Place) -> Result<nxmap::Image, String> {
        let stock = || {
            self.stock.as_ref().ok_or_else(|| {
                if place.game.is_none() {
                    "Choose the Zortch folder.".into()
                } else {
                    self.fault.clone()
                }
            })
        };
        let data = if let Some(path) = self.liquids.get(name) {
            stock()?.read(path)?
        } else if let Some(sky) = name.strip_prefix("sky:") {
            if let Some(own) = sky.strip_prefix("@sky/") {
                let root = place.root.as_ref().ok_or("No mod folder.")?;
                let folder = crate::doc::disk::inside(root, &format!("sky/{own}"))?;
                crate::doc::disk::picture(&folder, "sky_ft").ok_or("Cannot read sky_ft.png.")?
            } else {
                stock()?.read(&format!("data/sky/{sky}/sky_ft.png"))?
            }
        } else if let Some(image) = nxmap::shaft_image(name) {
            return Ok(image);
        } else if let Some(image) = self.painted.get(name) {
            return Ok(image.clone());
        } else if let Some(data) = place.files.map_picture(name)? {
            data
        } else if let Some(path) = self.paths.get(name) {
            stock()?.read(path)?
        } else if matches!(name, "fullblack" | "fullwhite") {
            let v = if name == "fullblack" { 0 } else { 255 };
            return Ok(nxmap::Image {
                width: 1,
                height: 1,
                pixels: vec![[v, v, v, 255]],
            });
        } else {
            stock()?;
            return Err("No matching picture in the mod or game archives.".into());
        };
        nxmap::Image::preview(&data).ok_or_else(|| "Cannot decode the PNG.".into())
    }
}

fn works(work: &Work, first: bool, send: &SyncSender<Answer>) {
    let mut shelf = Shelf::default();
    loop {
        let (place, name, small) = {
            let Ok(mut queue) = work.0.lock() else {
                return;
            };
            loop {
                if queue.closed {
                    return;
                }
                if let Some(name) = queue.whole.pop() {
                    break (queue.place.clone(), name, false);
                }
                if let Some(name) = queue.small.pop() {
                    break (queue.place.clone(), name, true);
                }
                if first && (shelf.game != queue.place.game || shelf.scan != queue.place.scan) {
                    break (queue.place.clone(), String::new(), true);
                }
                match work.1.wait(queue) {
                    Ok(next) => queue = next,
                    Err(_) => return,
                }
            }
        };
        if shelf.turn_to(&place) && first {
            let mut names: Vec<String> = shelf.paths.keys().cloned().collect();
            names.sort();
            let _ = send.send(Answer::Names(place.game.clone(), names));
            Waker.wake();
        }
        if name.is_empty() {
            continue;
        }
        let image = shelf.image(&name, &place);
        let size = image
            .as_ref()
            .map_or([0; 2], |i| [i.width as u32, i.height as u32]);
        let limit = if small { SMALL } else { LARGEST };
        let image = image.map(|i| {
            if i.width.max(i.height) > limit {
                smaller(&i, limit)
            } else {
                i
            }
        });
        let answer = Answer::Image {
            round: place.round,
            name,
            small,
            size,
            image,
        };
        if send.send(answer).is_err() {
            return;
        }
        Waker.wake();
    }
}

impl Drop for Skins {
    fn drop(&mut self) {
        if let Some((work, _)) = &self.work
            && let Ok(mut queue) = work.0.lock()
        {
            queue.closed = true;
            work.1.notify_all();
        }
    }
}

impl Skins {
    fn want(&mut self, name: &str, small: bool) {
        if !name.is_empty() && self.asked.insert((name.into(), small)) {
            self.wanted.push((name.into(), small));
        }
    }

    pub fn get(&mut self, name: &str) -> Option<glow::Texture> {
        self.image(name).map(Image::raw)
    }

    pub fn surface(&mut self, name: &str) -> Option<glow::Texture> {
        self.get(name).or_else(|| {
            if matches!(self.whole.get(name), Some(None)) {
                self.marker.as_ref().map(Image::raw)
            } else {
                None
            }
        })
    }

    pub fn colour(&self, name: &str) -> Option<Tint> {
        self.colours.get(name).copied()
    }

    pub fn image(&mut self, name: &str) -> Option<&Image> {
        if !self.whole.contains_key(name) {
            self.want(name, false);
        }
        self.whole.get(name)?.as_ref()
    }

    pub fn tile(&mut self, name: &str) -> Option<&Rc<Image>> {
        if !self.small.contains_key(name) {
            self.want(name, true);
        }
        self.small.get(name)?.as_ref()
    }

    pub fn size(&self, name: &str) -> Option<[u32; 2]> {
        self.sizes.get(name).copied()
    }

    pub fn is_missing(&self, name: &str) -> bool {
        match self.whole.get(name) {
            Some(image) => image.is_none(),
            None => matches!(self.small.get(name), Some(None)),
        }
    }

    pub fn missing_liquids(&self) -> impl Iterator<Item = &'static str> {
        ["liquid:water", "liquid:lava"]
            .into_iter()
            .filter(|name| self.is_missing(name))
    }

    pub fn check(&self) -> Result<usize, String> {
        if self.whole.is_empty() {
            return Err("No 3D textures were requested.".into());
        }
        for (name, small) in &self.asked {
            if !small && !matches!(self.whole.get(name), Some(Some(_))) {
                return Err(format!("No full picture for {name}."));
            }
        }
        Ok(self.whole.len())
    }

    pub fn is_busy(&self) -> bool {
        self.library.busy() || self.asked.len() > self.whole.len() + self.small.len()
    }

    pub fn forget(&mut self) {
        self.whole.clear();
        self.small.clear();
        self.sizes.clear();
        self.colours.clear();
        self.failed.clear();
        self.asked.clear();
        self.wanted.clear();
        self.version += 1;
        self.place.round += 1;
        if let Some((work, _)) = &self.work
            && let Ok(mut queue) = work.0.lock()
        {
            queue.whole.clear();
            queue.small.clear();
        }
    }

    pub fn look_again(&mut self) {
        self.library.refresh();
    }

    pub fn tick(
        &mut self,
        ui: &mut Ui,
        log: &mut crate::parts::log::Shared,
        root: Option<&Path>,
        game: Option<&PathBuf>,
        painted: Option<&Value>,
    ) -> bool {
        let same = painted.map_or(self.place.painted.is_null(), |p| *p == *self.place.painted);
        if !Arc::ptr_eq(&self.place.files, &self.library.files)
            || self.place.root.as_deref() != root
            || self.place.game.as_ref() != game
            || !same
        {
            self.place.root = root.map(Path::to_owned);
            self.place.files = self.library.files.clone();
            self.place.painted = Arc::new(painted.cloned().unwrap_or_default());
            if self.place.game.as_ref() != game {
                self.stock.clear()
            }
            self.place.game = game.cloned();
            self.forget();
            let names = painted.and_then(Value::as_array).into_iter().flatten();
            self.own = names
                .map(|p| rows::word(p, "name").to_owned())
                .chain(self.place.files.textures().map(str::to_owned))
                .collect();
            self.own.sort();
            self.own.dedup();
        }

        let (mut whole, mut small) = (0, 0);
        self.work.get_or_insert_with(|| {
            let work: Arc<Work> = Arc::default();
            let (send, answers) = sync_channel(EACH_SMALL);
            for i in 0..HANDS {
                let (work, send) = (work.clone(), send.clone());
                let _ = std::thread::Builder::new()
                    .name("skins".into())
                    .spawn(move || works(&work, i == 0, &send));
            }
            (work, answers)
        });
        while whole < EACH
            && small < EACH_SMALL
            && let Some(answer) = self
                .work
                .as_ref()
                .and_then(|(_, answers)| answers.try_recv().ok())
        {
            match answer {
                Answer::Names(game, names) => {
                    if game == self.place.game {
                        self.stock = names
                    }
                }
                Answer::Image {
                    round,
                    name,
                    small: is_small,
                    size,
                    image,
                } if round == self.place.round => {
                    let key = (name.clone(), is_small);
                    let made = image.and_then(|i| {
                        self.sizes.insert(name.clone(), size);
                        if is_small {
                            self.colours.insert(name.clone(), middle(&i));
                        }
                        let size = [i.width as u32, i.height as u32];
                        Image::new(&ui.gl, size, &i.pixels).ok_or_else(|| {
                            format!("OpenGL could not load {} × {} pixels.", size[0], size[1])
                        })
                    });
                    if is_small {
                        small += 1;
                    } else {
                        whole += 1;
                    }
                    let missing = self.is_missing(&name);
                    match made {
                        Ok(image) => {
                            self.failed.remove(&key);
                            if is_small {
                                self.small.insert(name.clone(), Some(Rc::new(image)));
                            } else {
                                self.whole.insert(name.clone(), Some(image));
                            }
                        }
                        Err(why) => {
                            if game.is_some() || self.own.binary_search(&name).is_ok() {
                                if !self.failed.entry(key).or_default().failed() {
                                    continue;
                                }
                                if !(missing || is_small && self.whole.contains_key(&name)) {
                                    let line = format!("Texture {name} – {why}");
                                    eprintln!("{line}");
                                    log.add(line, 4000);
                                }
                                if self.marker.is_none() {
                                    self.marker = Image::new(&ui.gl, [8, 8], &checker());
                                }
                            }
                            if is_small {
                                self.small.insert(name.clone(), None);
                            } else {
                                self.whole.insert(name.clone(), None);
                            }
                        }
                    }
                    if missing != self.is_missing(&name) {
                        self.version += 1;
                    }
                }
                Answer::Image { .. } => {}
            }
        }
        for (key, retry) in &mut self.failed {
            if retry.due(ui) {
                self.wanted.push(key.clone());
                if self
                    .last_scan
                    .is_none_or(|t| t.elapsed() >= Duration::from_secs(1))
                {
                    self.place.scan += 1;
                    self.last_scan = Some(Instant::now());
                }
            }
        }
        whole >= EACH || small >= EACH_SMALL
    }

    pub fn submit(&mut self) {
        if let Some((work, _)) = &self.work
            && let Ok(mut queue) = work.0.lock()
        {
            let news = !self.wanted.is_empty() || queue.place.game != self.place.game;
            if news || queue.place.round != self.place.round {
                queue.place = self.place.clone();
                for (name, small) in self.wanted.drain(..) {
                    if small {
                        queue.small.push(name);
                    } else {
                        queue.whole.push(name);
                    }
                }
                work.1.notify_all();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(clippy::unwrap_used)]
    fn the_picture_beside_a_map_wins_only_on_that_map() {
        let root = nxrun::files::Scratch(std::env::temp_dir().join(nxrun::files::unused()));
        let game = &root.0;
        let folder = game.join("mine");
        let png = |red| nxmap::Image {
            width: 1,
            height: 1,
            pixels: vec![[red, 0, 0, 255]],
        };
        let manifest = "format = 1\nid = mine\ntitle = Mine\nversion = 1.0.0\n";
        for (dir, red) in [("mapskin", 12), ("maps/one", 13)] {
            std::fs::create_dir_all(folder.join(dir)).unwrap();
            std::fs::write(folder.join(dir).join("brick.png"), png(red).encode()).unwrap();
        }
        let shelf = Shelf::default();
        for (map, red) in [("maps/one/plan.json", 13), ("maps/two/plan.json", 12)] {
            let files = super::super::assets::for_map(game, &folder, "mine", manifest, map);
            let place = Place {
                files: Arc::new(files),
                ..Default::default()
            };
            assert_eq!(
                shelf.image("brick", &place).unwrap().pixels,
                png(red).pixels
            );
            assert!(shelf.image("absent", &place).is_err());
        }
    }

    #[test]
    fn failed_requests_back_off_and_report_once() {
        let mut retry = Retry::default();
        let results: Vec<_> = (0..8).map(|_| retry.failed()).collect();
        assert_eq!(
            results,
            [false, false, true, false, false, false, false, false]
        );
        assert!(
            retry
                .next
                .is_some_and(|t| t > Instant::now() + Duration::from_secs(20))
        );
    }

    #[test]
    fn the_loading_colour_ignores_clear_pixels_and_mutes_white() {
        let image = nxmap::Image {
            width: 2,
            height: 1,
            pixels: vec![[1, 3, 9, 0], [255, 80, 60, 255]],
        };
        assert_eq!(middle(&image), [192, 80, 60, 255]);
    }

    #[test]
    fn plain_black_needs_no_file() {
        let image = Shelf::default().image("fullblack", &Place::default());
        assert_eq!(image.map(|i| i.pixels), Ok(vec![[0, 0, 0, 255]]));
    }

    #[test]
    fn a_large_picture_becomes_a_small_one_of_the_same_form() {
        let image = nxmap::Image {
            width: 512,
            height: 256,
            pixels: (0..512 * 256)
                .map(|i| {
                    if i % 512 < 256 {
                        [200, 0, 0, 255]
                    } else {
                        [0, 100, 0, 255]
                    }
                })
                .collect(),
        };
        let small = smaller(&image, 128);
        assert_eq!((small.width, small.height), (128, 64));
        assert_eq!(
            (small.at(3, 9), small.at(100, 9)),
            ([200, 0, 0, 255], [0, 100, 0, 255])
        );
        let thin = nxmap::Image {
            width: 300,
            height: 1,
            pixels: vec![[9; 4]; 300],
        };
        assert_eq!(smaller(&thin, 128).height, 1);
    }
}
