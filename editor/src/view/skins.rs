use crate::doc::disk;
use crate::paint::Image;
use crate::plan::rows;
use crate::window::Waker;
use nxmap::Stock;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant, SystemTime};

const EACH: usize = 6;
const EACH_SMALL: usize = 32;
const LARGEST: usize = 4096;
const SMALL: usize = 128;
const HANDS: usize = 3;
const REST: Duration = Duration::from_secs(1);

#[derive(Clone, Default)]
struct Place {
    round: u64,
    folders: Vec<PathBuf>,
    painted: Arc<Value>,
    game: Option<PathBuf>,
}

#[derive(Default)]
struct Queue {
    place: Place,
    whole: Vec<String>,
    small: Vec<String>,
}

type Work = (Mutex<Queue>, Condvar);

enum Answer {
    Names(Vec<String>),
    Image {
        round: u64,
        name: String,
        small: bool,
        size: [u32; 2],
        image: Option<nxmap::Image>,
    },
}

type Files = BTreeMap<String, (Option<SystemTime>, u64)>;

#[derive(Default)]
pub struct Skins {
    whole: HashMap<String, Option<Image>>,
    small: HashMap<String, Option<Rc<Image>>>,
    sizes: HashMap<String, [u32; 2]>,
    asked: HashSet<(String, bool)>,
    wanted: Vec<(String, bool)>,
    work: Option<(Arc<Work>, Receiver<Answer>)>,
    place: Place,
    files: Files,
    seen: Option<Instant>,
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
    paths: HashMap<String, String>,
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
        if self.game == place.game {
            return false;
        }
        self.game.clone_from(&place.game);
        self.stock = place.game.as_ref().and_then(|g| Stock::open(g).ok());
        self.paths.clear();
        for path in self.stock.iter().flat_map(Stock::names) {
            if let Some((folder, file)) = path.rsplit_once('/')
                && let Some(name) = file.strip_suffix(".png")
                && folder.ends_with("mapskin")
            {
                self.paths
                    .entry(name.into())
                    .or_insert_with(|| path.to_owned());
            }
        }
        true
    }

    fn image(&self, name: &str, place: &Place) -> Option<nxmap::Image> {
        if let Some(sky) = name.strip_prefix("sky:") {
            let data = match sky.strip_prefix("@sky/") {
                Some(own) if !own.contains(['/', '\\', ':']) && !matches!(own, "" | "." | "..") => {
                    let root = place.folders.last()?.parent()?;
                    std::fs::read(root.join("sky").join(own).join("sky_ft.png")).ok()?
                }
                Some(_) => return None,
                None => self
                    .stock
                    .as_ref()?
                    .read(&format!("data/sky/{sky}/sky_ft.png"))
                    .ok()?,
            };
            return nxmap::Image::decode(&data).filter(|i| i.width.max(i.height) <= LARGEST);
        }
        if let Some(image) = self.painted.get(name) {
            return Some(image.clone());
        }
        let own = |folder: &PathBuf| disk::picture(folder, name);
        let data = place.folders.iter().find_map(own);
        let data = data.or_else(|| self.stock.as_ref()?.read(self.paths.get(name)?).ok());
        if data.is_none() && matches!(name, "fullblack" | "fullwhite") {
            let v = if name == "fullblack" { 0 } else { 255 };
            return Some(nxmap::Image {
                width: 1,
                height: 1,
                pixels: vec![[v, v, v, 255]],
            });
        }
        nxmap::Image::decode(&data?).filter(|i| i.width.max(i.height) <= LARGEST)
    }
}

fn works(work: &Work, first: bool, send: &Sender<Answer>) {
    let mut shelf = Shelf::default();
    loop {
        let (place, name, small) = {
            let Ok(mut queue) = work.0.lock() else {
                return;
            };
            loop {
                if let Some(name) = queue.whole.pop() {
                    break (queue.place.clone(), name, false);
                }
                if let Some(name) = queue.small.pop() {
                    break (queue.place.clone(), name, true);
                }
                if first && shelf.game != queue.place.game {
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
            let _ = send.send(Answer::Names(names));
            Waker.wake();
        }
        if name.is_empty() {
            continue;
        }
        let image = shelf.image(&name, &place);
        let size = image
            .as_ref()
            .map_or([0; 2], |i| [i.width as u32, i.height as u32]);
        let image = match image {
            Some(image) if small => Some(smaller(&image, SMALL)),
            image => image,
        };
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

impl Skins {
    fn want(&mut self, name: &str, small: bool) {
        if !name.is_empty() && self.asked.insert((name.into(), small)) {
            self.wanted.push((name.into(), small));
        }
    }

    pub fn get(&mut self, name: &str) -> Option<glow::Texture> {
        self.image(name).map(Image::raw)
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
        matches!(self.whole.get(name), Some(None)) || matches!(self.small.get(name), Some(None))
    }

    pub fn is_busy(&self) -> bool {
        self.asked.len() > self.whole.len() + self.small.len()
    }

    pub fn forget(&mut self) {
        self.whole.clear();
        self.small.clear();
        self.sizes.clear();
        self.asked.clear();
        self.wanted.clear();
        self.place.round += 1;
        if let Some((work, _)) = &self.work
            && let Ok(mut queue) = work.0.lock()
        {
            queue.whole.clear();
            queue.small.clear();
        }
    }

    pub fn look_again(&mut self) {
        self.seen = None;
    }

    pub fn folders(mod_folder: Option<&Path>, map: Option<&str>) -> Vec<PathBuf> {
        let Some(folder) = mod_folder else {
            return vec![];
        };
        let beside = map.and_then(|m| m.rsplit_once('/')).map(|m| m.0);
        let all = beside.into_iter().chain(["mapskin"]);
        all.filter_map(|dir| disk::inside(folder, dir).ok())
            .collect()
    }

    fn files(&self) -> Files {
        let mut out = Files::new();
        for folder in &self.place.folders {
            for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
                let file = entry.file_name().to_string_lossy().into_owned();
                if let Some(name) = file.strip_suffix(".png")
                    && let Ok(meta) = entry.metadata()
                {
                    out.entry(name.into())
                        .or_insert((meta.modified().ok(), meta.len()));
                }
            }
        }
        out
    }

    fn looks(&mut self, painted: Option<&Value>) {
        if self.seen.is_some_and(|t| t.elapsed() < REST) {
            return;
        }
        self.seen = Some(Instant::now());
        let files = self.files();
        if files != self.files {
            self.files = files;
            self.forget();
        }
        let names = painted.and_then(Value::as_array).into_iter().flatten();
        let names = names.map(|p| rows::word(p, "name").to_owned());
        self.own = names.chain(self.files.keys().cloned()).collect();
        self.own.sort();
        self.own.dedup();
    }

    pub fn tick(
        &mut self,
        gl: &Rc<crate::paint::Gl>,
        folders: Vec<PathBuf>,
        game: Option<&PathBuf>,
        painted: Option<&Value>,
    ) -> bool {
        let same = painted.map_or(self.place.painted.is_null(), |p| *p == *self.place.painted);
        if self.place.folders != folders || !same {
            self.place.folders = folders;
            self.place.painted = Arc::new(painted.cloned().unwrap_or_default());
            self.forget();
            self.look_again();
        }
        self.place.game = game.cloned();
        self.looks(painted);
        let (mut whole, mut small) = (0, 0);
        let mut more = false;
        let (work, answers) = self.work.get_or_insert_with(|| {
            let work: Arc<Work> = Arc::default();
            let (send, answers) = channel();
            for i in 0..HANDS {
                let (work, send) = (work.clone(), send.clone());
                let _ = std::thread::Builder::new()
                    .name("skins".into())
                    .spawn(move || works(&work, i == 0, &send));
            }
            (work, answers)
        });
        while let Ok(answer) = answers.try_recv() {
            match answer {
                Answer::Names(names) => self.stock = names,
                Answer::Image {
                    round,
                    name,
                    small: is_small,
                    size,
                    image,
                } if round == self.place.round => {
                    let made = image.and_then(|i| {
                        let size = [i.width as u32, i.height as u32];
                        Image::new(gl, size, &i.pixels)
                    });
                    if size != [0; 2] {
                        self.sizes.insert(name.clone(), size);
                    }
                    if is_small {
                        self.small.insert(name, made.map(Rc::new));
                        small += 1;
                    } else {
                        self.whole.insert(name, made);
                        whole += 1;
                    }
                }
                Answer::Image { .. } => {}
            }
            if whole >= EACH || small >= EACH_SMALL {
                more = true;
                break;
            }
        }
        if let Ok(mut queue) = work.0.lock() {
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
        more
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_black_needs_no_file() {
        let image = Shelf::default().image("fullblack", &Place::default());
        assert_eq!(image.map(|i| i.pixels), Some(vec![[0, 0, 0, 255]]));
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
