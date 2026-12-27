use crate::crew;
use crate::eye::{Look, Shown};
use crate::picture::{HEIGHT, Picture, WIDTH};
use crate::play::Player;
use crate::{RATE, Wrong};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::Mutex;

pub const MARK: &[u8; 8] = b"NXFILM1\n";
pub const SECONDS_MAX: usize = 600;
pub const GROUP_MAX: usize = 8 << 20;
const HEAD: usize = 20;

#[derive(Clone, Copy)]
pub struct Place {
    at: u64,
    size: u32,
    pub mark: u8,
}

pub struct Film {
    file: Mutex<File>,
    quality: u8,
    places: Vec<Place>,
    size: u64,
    playing: Option<(usize, u32, Player)>,
    looks: Option<Vec<Look>>,
}

pub fn damaged(what: &str) -> Wrong {
    Wrong::new("film", format!("This is not a whole film: {what}."))
}

pub fn head(quality: u8, groups: &[(u32, u8)]) -> Vec<u8> {
    let mut out = MARK.to_vec();
    out.extend((WIDTH as u16).to_le_bytes());
    out.extend((HEIGHT as u16).to_le_bytes());
    out.extend([RATE as u8, quality, 0, 0]);
    out.extend((groups.len() as u32).to_le_bytes());
    for (size, mark) in groups {
        out.extend((size | u32::from(*mark) << 24).to_le_bytes());
    }
    out
}

impl Film {
    pub fn open(path: &Path) -> Result<Self, Wrong> {
        let cannot = |e| Wrong::new("film", format!("Cannot read {}: {e}", path.display()));
        let mut file = File::open(path).map_err(cannot)?;
        let size = file.metadata().map_err(cannot)?.len();
        let mut head = [0; HEAD];
        file.read_exact(&mut head)
            .map_err(|_| damaged("it is too short"))?;
        let (mark, rest) = head.split_first_chunk::<8>().ok_or(damaged("no head"))?;
        let [w0, w1, h0, h1, rate, quality, 0, 0, g0, g1, g2, g3] = *rest else {
            return Err(damaged("its head is wrong"));
        };
        if mark != MARK
            || usize::from(u16::from_le_bytes([w0, w1])) != WIDTH
            || usize::from(u16::from_le_bytes([h0, h1])) != HEIGHT
            || u32::from(rate) != RATE
            || !(1..=31).contains(&quality)
        {
            return Err(damaged("its head is wrong"));
        }
        let count = u32::from_le_bytes([g0, g1, g2, g3]) as usize;
        if count == 0 || count > SECONDS_MAX {
            return Err(damaged("it has no pictures or too many"));
        }
        let mut list = vec![0; count * 4];
        file.read_exact(&mut list)
            .map_err(|_| damaged("it is too short"))?;
        let mut at = (HEAD + list.len()) as u64;
        let mut places = Vec::with_capacity(count);
        for four in list.as_chunks::<4>().0 {
            let [a, b, c, mark] = *four;
            let size = u32::from_le_bytes([a, b, c, 0]);
            if size as usize > GROUP_MAX {
                return Err(damaged("a second is too large"));
            }
            places.push(Place { at, size, mark });
            at += u64::from(size);
        }
        if at != size {
            return Err(damaged("its length is wrong"));
        }
        Ok(Self {
            file: Mutex::new(file),
            quality,
            places,
            size,
            playing: None,
            looks: None,
        })
    }

    pub fn seconds(&self) -> u32 {
        self.places.len() as u32
    }

    pub fn pictures(&self) -> u32 {
        self.seconds() * RATE
    }

    pub fn size(&self) -> u64 {
        self.size
    }

    pub fn quality(&self) -> u8 {
        self.quality
    }

    pub fn places(&self, from: u32, to: u32) -> Result<&[Place], Wrong> {
        self.places
            .get(from as usize..to as usize)
            .filter(|p| !p.is_empty())
            .ok_or_else(|| {
                Wrong::new(
                    "short",
                    format!("The film has no part from {from} to {to}."),
                )
            })
    }

    pub fn group(&self, place: Place) -> Result<Vec<u8>, Wrong> {
        let mut data = vec![0; place.size as usize];
        let mut file = self.file.lock().map_err(|_| damaged("it cannot be read"))?;
        file.seek(SeekFrom::Start(place.at))
            .and_then(|_| file.read_exact(&mut data))
            .map_err(|_| damaged("it cannot be read"))?;
        Ok(data)
    }

    pub fn play(
        &self,
        place: Place,
        mut each: impl FnMut(&Picture) -> Result<(), Wrong>,
    ) -> Result<(), Wrong> {
        let mut player = Player::new(self.group(place)?, self.quality);
        for _ in 0..RATE {
            each(player.next().ok_or(damaged("a second is broken"))?)?;
        }
        if player.whole() {
            Ok(())
        } else {
            Err(damaged("a second is broken"))
        }
    }

    pub fn picture(&mut self, n: u32, rgb: &mut Vec<u8>) -> Result<(), Wrong> {
        let (group, inside) = ((n / RATE) as usize, n % RATE);
        let place = *self
            .places(group as u32, group as u32 + 1)?
            .first()
            .ok_or(damaged("no second"))?;
        let mut playing = match self.playing.take() {
            Some((g, next, player)) if g == group && next <= inside => (g, next, player),
            Some((g, next, player)) if g == group && next == inside + 1 => {
                crate::color::paint(player.shown(), rgb);
                self.playing = Some((g, next, player));
                return Ok(());
            }
            _ => (group, 0, Player::new(self.group(place)?, self.quality)),
        };
        while playing.1 <= inside {
            playing.2.next().ok_or(damaged("a second is broken"))?;
            playing.1 += 1;
        }
        crate::color::paint(playing.2.shown(), rgb);
        self.playing = Some(playing);
        Ok(())
    }

    pub fn raw(&self, from: u32, to: u32, out: &mut impl Write) -> Result<(), Wrong> {
        let mut raw = Vec::new();
        for place in self.places(from, to)? {
            self.play(*place, |picture| {
                picture.write(&mut raw);
                out.write_all(&raw)
                    .map_err(|e| Wrong::new("disk", format!("Cannot write the pictures: {e}")))
            })?;
        }
        Ok(())
    }

    pub fn looks(&mut self) -> Result<&[Look], Wrong> {
        if self.looks.is_none() {
            let me = &*self;
            let all = crew::each(self.places.len(), |i| {
                let mut out = Vec::with_capacity(RATE as usize);
                let place = me.places.get(i).ok_or(damaged("no second"))?;
                me.play(*place, |picture| {
                    out.push(Look::new(picture));
                    Ok(())
                })?;
                Ok(out)
            })?;
            self.looks = Some(all.into_iter().flatten().collect());
        }
        self.looks.as_deref().ok_or(damaged("no pictures"))
    }

    pub fn flashes(&mut self, from: u32, to: u32) -> Result<f32, Wrong> {
        self.places(from, to)?;
        let looks = self.looks()?;
        let part = looks.get((from * RATE) as usize..(to * RATE) as usize);
        Ok(Shown::whole(part.unwrap_or_default()).flashes())
    }

    pub fn marks(&self) -> Vec<u8> {
        self.places.iter().map(|p| p.mark).collect()
    }
}
