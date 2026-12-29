use crate::calm::{self, Change};
use crate::crew;
use crate::eye::{self, FLASHES_MAX, Part, Shown};
use crate::film::{Film, GROUP_MAX, MARK, SECONDS_MAX, damaged, head};
use crate::picture::RAW;
use crate::seek::group;
use crate::{RATE, Wrong};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const FINE: u8 = 4;
const PIECE: usize = RAW * RATE as usize;
pub const PART_MAX: u64 = 25 << 20;
const SHORTEST: u32 = 2;
const LONGEST: u32 = 90;

pub const HITS: u8 = 31;
pub const OPEN: u8 = 32;
pub const DULL: u8 = 64;
pub const CHANGING: u8 = 128;

type Packed = (u32, u8, u8, Result<Vec<u8>, Wrong>);

pub struct Packer {
    mods: PathBuf,
    out: PathBuf,
    body: File,
    groups: Vec<(u32, u8)>,
    waiting: BTreeMap<u32, (u8, u8, Vec<u8>)>,
    hands: Vec<JoinHandle<()>>,
    send: Sender<Packed>,
    packed: Receiver<Packed>,
    next: u32,
    written: u32,
    whole: bool,
}

fn no_room(e: std::io::Error) -> Wrong {
    Wrong::new("disk", format!("The film cannot be written: {e}"))
}

pub fn clear(mods: &Path) {
    for entry in fs::read_dir(mods).into_iter().flatten().flatten() {
        if entry
            .file_name()
            .to_string_lossy()
            .starts_with("test_film_")
        {
            let _ = fs::remove_file(entry.path());
        }
    }
}

fn read_piece(path: &Path) -> Result<(Vec<u8>, u8, u8), Wrong> {
    let broken = || Wrong::new("film", "A piece of the film is broken.".into());
    let mut raw = Vec::with_capacity(PIECE + 3);
    File::open(path)
        .and_then(|f| f.take(PIECE as u64 + 3).read_to_end(&mut raw))
        .map_err(|_| broken())?;
    let hits = raw.pop().ok_or_else(broken)?;
    let flags = raw.pop().ok_or_else(broken)?;
    if raw.len() == PIECE {
        Ok((raw, flags, hits))
    } else {
        Err(broken())
    }
}

impl Packer {
    pub fn new(mods: &Path, out: &Path) -> Result<Self, Wrong> {
        clear(mods);
        let mut options = File::options();
        options.read(true).write(true).create(true).truncate(true);
        let body = options.open(out.with_extension("body")).map_err(no_room)?;
        let (send, packed) = channel();
        Ok(Self {
            mods: mods.to_owned(),
            out: out.to_owned(),
            body,
            groups: Vec::new(),
            waiting: BTreeMap::new(),
            hands: Vec::new(),
            send,
            packed,
            next: 1,
            written: 0,
            whole: false,
        })
    }

    fn collect(&mut self) -> Result<(), Wrong> {
        while let Ok((n, flags, hits, group)) = self.packed.try_recv() {
            self.waiting.insert(n, (flags, hits, group?));
        }
        while let Some((flags, hits, group)) = self.waiting.remove(&(self.written + 1)) {
            self.written += 1;
            if flags & 1 != 0 {
                self.groups.clear();
                self.body.set_len(0).map_err(no_room)?;
                self.body.seek(SeekFrom::Start(0)).map_err(no_room)?;
            }
            self.whole = flags & 2 != 0;
            if self.groups.len() < SECONDS_MAX {
                self.body.write_all(&group).map_err(no_room)?;
                let changing = if flags & 4 != 0 { CHANGING } else { 0 };
                let dull = if flags & 8 != 0 { DULL } else { 0 };
                let open = if flags & 16 != 0 { OPEN } else { 0 };
                self.groups
                    .push((group.len() as u32, hits.min(HITS) | open | changing | dull));
            }
        }
        self.hands.retain(|hand| !hand.is_finished());
        Ok(())
    }

    pub fn step(&mut self) -> Result<u32, Wrong> {
        self.collect()?;
        while self.hands.len() < crew::hands() {
            let path = self.mods.join(format!("test_film_{}.yuv", self.next));
            if !path.exists() {
                break;
            }
            let (raw, flags, hits) = read_piece(&path)?;
            let _ = fs::remove_file(&path);
            let (send, n) = (self.send.clone(), self.next);
            self.next += 1;
            self.hands.push(std::thread::spawn(move || {
                let data = group(&raw, FINE);
                let data = if data.len() > GROUP_MAX {
                    Err(Wrong::new(
                        "film",
                        "A second of the film is too large.".into(),
                    ))
                } else {
                    Ok(data)
                };
                let _ = send.send((n, flags, hits, data));
            }));
        }
        Ok(self.groups.len() as u32)
    }

    pub fn whole(&self) -> bool {
        self.whole
    }

    pub fn finish(mut self) -> Result<Film, Wrong> {
        let begun = Instant::now();
        loop {
            self.step()?;
            let more = self.mods.join(format!("test_film_{}.yuv", self.next));
            if self.hands.is_empty() && !more.exists() {
                self.collect()?;
                break;
            }
            if begun.elapsed() > Duration::from_secs(120) {
                return Err(Wrong::new(
                    "film",
                    "The film was not packed in time.".into(),
                ));
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        if self.groups.is_empty() {
            return Err(Wrong::new("film", "The game gave no pictures.".into()));
        }
        self.body.seek(SeekFrom::Start(0)).map_err(no_room)?;
        let mut out = File::create(&self.out).map_err(no_room)?;
        out.write_all(&head(FINE, &self.groups)).map_err(no_room)?;
        std::io::copy(&mut self.body, &mut out).map_err(no_room)?;
        drop(out);
        Film::open(&self.out)
    }
}

impl Drop for Packer {
    fn drop(&mut self) {
        clear(&self.mods);
        let _ = fs::remove_file(self.out.with_extension("body"));
    }
}

fn write(out: &Path, quality: u8, groups: &[(Vec<u8>, u8)]) -> Result<(), Wrong> {
    let list: Vec<(u32, u8)> = groups.iter().map(|(g, h)| (g.len() as u32, *h)).collect();
    let mut file = File::create(out).map_err(no_room)?;
    file.write_all(&head(quality, &list)).map_err(no_room)?;
    for (group, _) in groups {
        file.write_all(group).map_err(no_room)?;
    }
    Ok(())
}

pub fn part(film: &mut Film, from: u32, to: u32, out: &Path) -> Result<Film, Wrong> {
    let long = to.saturating_sub(from);
    if long < SHORTEST || to > film.seconds() {
        return Err(Wrong::new(
            "short",
            format!("The part must have at least {SHORTEST} seconds."),
        ));
    }
    if long > LONGEST {
        return Err(Wrong::new(
            "long",
            format!("The part must have at most {LONGEST} seconds."),
        ));
    }
    film.places(from, to)?;
    let looks = film
        .looks()?
        .get((from * RATE) as usize..(to * RATE) as usize);
    let loud = || {
        Wrong::new(
            "flashes",
            "The part flashes too often. That can cause a seizure. Choose another part.".into(),
        )
    };
    let shown = Shown::whole(looks.unwrap_or_default());
    let (mut changes, mut tried) = calm::changes(&shown, 0).ok_or_else(loud)?;
    loop {
        let mut small = calmed(film, from, to, &changes, out)?;
        let shown = Shown::whole(small.looks()?);
        if shown.close() <= FLASHES_MAX {
            return Ok(small);
        }
        let (more, done) = calm::changes(&shown, tried + 1).ok_or_else(loud)?;
        tried = done;
        for (change, more) in changes.iter_mut().zip(more) {
            change.then(more);
        }
    }
}

fn calmed(film: &Film, from: u32, to: u32, changes: &[Change], out: &Path) -> Result<Film, Wrong> {
    let places = film.places(from, to)?;
    let rate = RATE as usize;
    let dims = |i: usize| changes.get(i * rate..(i + 1) * rate).unwrap_or_default();
    let at = |i: usize| places.get(i).copied().ok_or(damaged("no second"));
    let head_size = (MARK.len() + 12 + 4 * places.len()) as u64;
    let again = |i: usize, quality: u8| {
        let place = at(i)?;
        let mut raw = Vec::with_capacity(PIECE);
        let mut one = Vec::new();
        let mut dims = dims(i).iter();
        film.play(place, |picture| {
            picture.write(&mut one);
            if let Some(change) = dims.next() {
                calm::dim(&mut one, picture, change);
            }
            raw.extend_from_slice(&one);
            Ok(())
        })?;
        Ok((group(&raw, quality), place.mark))
    };
    let sum = |groups: &[(Vec<u8>, u8)]| groups.iter().map(|(g, _)| g.len() as u64).sum::<u64>();
    let first = crew::each(places.len(), |i| {
        if dims(i).iter().all(Change::none) {
            Ok((film.group(at(i)?)?, at(i)?.mark))
        } else {
            again(i, film.quality())
        }
    })?;
    if sum(&first) + head_size <= PART_MAX {
        write(out, film.quality(), &first)?;
        return Film::open(out);
    }
    let tried = places.len().div_ceil(9);
    let guess = |quality: u8| {
        let some = crew::each(places.len().div_ceil(tried), |i| again(i * tried, quality))?;
        Ok::<_, Wrong>(sum(&some) * places.len() as u64 / some.len() as u64)
    };
    let (mut low, mut high) = (film.quality() + 1, 31);
    while low < high {
        let middle = low.midpoint(high);
        if guess(middle)? * 103 / 100 + head_size <= PART_MAX {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    for quality in low..=31 {
        let all = crew::each(places.len(), |i| again(i, quality))?;
        if sum(&all) + head_size <= PART_MAX {
            write(out, quality, &all)?;
            return Film::open(out);
        }
    }
    Err(Wrong::new(
        "long",
        "The part does not fit into 25 MB. Choose a shorter one.".into(),
    ))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Best {
    pub from: u32,
    pub to: u32,
    pub score: f32,
}

pub fn best(film: &mut Film, avoid: &[Part]) -> Result<Option<Best>, Wrong> {
    let marks = film.marks();
    let found = eye::best(film.looks()?, &marks, avoid);
    Ok(found.map(|(from, to, score)| Best { from, to, score }))
}

pub fn still(film: &mut Film) -> Result<u32, Wrong> {
    let marks = film.marks();
    Ok(eye::still(film.looks()?, &marks))
}

pub fn whole(film: &mut Film, avoid: &[Part], quiet: bool) -> Result<Option<Part>, Wrong> {
    Ok(eye::longest(
        film.looks()?,
        avoid,
        SHORTEST as usize,
        LONGEST as usize,
        quiet,
    ))
}
