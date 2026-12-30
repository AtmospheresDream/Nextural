pub mod ffi;
#[cfg(test)]
#[allow(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::unwrap_used
)]
mod tests;
mod world;

pub const HERD: u16 = 512;
pub const NAME: usize = 32;
pub const PEOPLE: u8 = 25;
pub const DAMAGE: f32 = 10_000.0;
const HEALTH: f32 = 10_000_000.0;
const LIFE: f32 = 1_000_000.0;
const TAU: f32 = core::f32::consts::TAU;

pub const ROW: u8 = 1;
pub const AIM: u8 = 2;
pub const ROTATION: u8 = 4;
pub const PARTS: u8 = 8;
pub const VITAL: u8 = 16;
pub const JUMP: u8 = 32;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Head {
    pub round: u32,
    pub load: u32,
    pub number: u16,
    pub stamp: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Beat {
    pub id: u16,
    pub turnover: u16,
    pub has: u8,
    pub pos: [f32; 3],
    pub turn: f32,
    pub frame: f32,
    pub row: [f32; 3],
    pub state: i32,
    pub pitch: f32,
    pub rotation: [f32; 4],
    pub roll: f32,
    pub pulse: f32,
    pub parts: [f32; 3],
    pub hp: f32,
    pub rise: f32,
    pub done: u8,
    pub flags: u8,
    pub target: u8,
    pub shot: u8,
    pub hit: u8,
    pub over: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Meet {
    pub id: u16,
    pub turnover: u16,
    pub over: u8,
    pub reference: u32,
    pub kind: [u8; NAME + 1],
    pub pos: [f32; 3],
    pub turn: f32,
    pub hp_max: f32,
    pub scale: f32,
    pub tint: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct End {
    pub id: u16,
    pub turnover: u16,
    pub how: u8,
    pub by: u8,
    pub stamp: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hit {
    pub id: u16,
    pub turnover: u16,
    pub part: i16,
    pub damage: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Touch {
    pub id: u16,
    pub damage: f32,
    pub push: [f32; 3],
}

pub const SHOT: u8 = 0;
pub const SOUND: u8 = 1;
pub const BLOOD: u8 = 2;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Act {
    pub what: u8,
    pub turnover: u16,
    pub id: u16,
    pub number: u16,
    pub stamp: u16,
    pub name: [u8; NAME + 1],
    pub target: u8,
    pub pellet: u8,
    pub pos: [f32; 3],
    pub speed: [f32; 3],
    pub rotation: [f32; 4],
    pub damage: f32,
    pub life: f32,
    pub special: f32,
}

impl Default for Meet {
    fn default() -> Self {
        Self {
            id: 0,
            turnover: 0,
            over: 0,
            reference: 0,
            kind: [0; NAME + 1],
            pos: [0.0; 3],
            turn: 0.0,
            hp_max: 0.0,
            scale: 0.0,
            tint: [0.0; 3],
        }
    }
}

impl Default for Act {
    fn default() -> Self {
        Self {
            what: 0,
            turnover: 0,
            id: 0,
            number: 0,
            stamp: 0,
            name: [0; NAME + 1],
            target: 0,
            pellet: 0,
            pos: [0.0; 3],
            speed: [0.0; 3],
            rotation: [0.0; 4],
            damage: 0.0,
            life: 0.0,
            special: 0.0,
        }
    }
}

pub struct Put<'a> {
    room: &'a mut [u8],
    used: usize,
    full: bool,
}

impl<'a> Put<'a> {
    pub fn new(room: &'a mut [u8], used: usize) -> Self {
        Self {
            room,
            used,
            full: false,
        }
    }

    pub fn used(&self) -> Option<usize> {
        (!self.full).then_some(self.used)
    }

    fn bytes(&mut self, b: &[u8]) {
        let end = self.used.saturating_add(b.len());
        match self.room.get_mut(self.used..end) {
            Some(to) => {
                to.copy_from_slice(b);
                self.used = end;
            }
            None => self.full = true,
        }
    }

    fn u8(&mut self, v: u8) {
        self.bytes(&[v]);
    }
    fn u16(&mut self, v: u16) {
        self.bytes(&v.to_le_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.bytes(&v.to_le_bytes());
    }
    fn f32(&mut self, v: f32) {
        self.u32(v.to_bits());
    }
    fn i16(&mut self, v: f32, step: f32) {
        let n = (v * step).round().clamp(-32767.0, 32767.0) as i16;
        self.u16(n as u16);
    }
    fn up(&mut self, v: f32, step: f32) {
        self.u16((v * step).round().clamp(0.0, 65535.0) as u16);
    }
    fn angle(&mut self, v: f32) {
        self.u16((v.rem_euclid(TAU) / TAU * 65536.0).round() as u32 as u16);
    }
    fn place(&mut self, v: &[f32; 3]) {
        for x in v {
            let n = (x * 16.0).round().clamp(-8_388_607.0, 8_388_607.0) as i32;
            let b = n.to_le_bytes();
            self.bytes(b.first_chunk::<3>().unwrap_or(&[0; 3]));
        }
    }
    fn name(&mut self, v: &[u8; NAME + 1]) {
        let n = v.iter().position(|b| *b == 0).unwrap_or(NAME).min(NAME);
        self.u8(n as u8);
        self.bytes(v.get(..n).unwrap_or(&[]));
    }
    fn spin(&mut self, v: &[f32; 4]) {
        for x in v {
            self.i16(*x, 32767.0);
        }
    }
    fn who(&mut self, id: u16, turnover: u16, more: u8) {
        self.u16(id | (turnover & 1) << 9 | u16::from(more & 63) << 10);
        self.u16(turnover);
    }
}

pub struct Take<'a> {
    left: &'a [u8],
}

impl<'a> Take<'a> {
    pub fn new(left: &'a [u8]) -> Self {
        Self { left }
    }

    pub fn done(&self) -> bool {
        self.left.is_empty()
    }

    fn bytes<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (b, rest) = self.left.split_first_chunk::<N>()?;
        self.left = rest;
        Some(*b)
    }
    fn u8(&mut self) -> Option<u8> {
        self.bytes().map(u8::from_le_bytes)
    }
    fn at_most(&mut self, most: u8) -> Option<u8> {
        self.u8().filter(|v| *v <= most)
    }
    fn u16(&mut self) -> Option<u16> {
        self.bytes().map(u16::from_le_bytes)
    }
    fn u32(&mut self) -> Option<u32> {
        self.bytes().map(u32::from_le_bytes)
    }
    fn f32(&mut self, least: f32, most: f32) -> Option<f32> {
        self.u32()
            .map(f32::from_bits)
            .filter(|v| v.is_finite() && *v >= least && *v <= most)
    }
    fn i16(&mut self, step: f32) -> Option<f32> {
        self.u16().map(|v| f32::from(v as i16) / step)
    }
    fn up(&mut self, step: f32) -> Option<f32> {
        self.u16().map(|v| f32::from(v) / step)
    }
    fn angle(&mut self) -> Option<f32> {
        self.u16().map(|v| f32::from(v as i16) / 65536.0 * TAU)
    }
    fn place(&mut self) -> Option<[f32; 3]> {
        let mut v = [0.0; 3];
        for x in &mut v {
            let [a, b, c] = self.bytes::<3>()?;
            *x = (i32::from_le_bytes([0, a, b, c]) >> 8) as f32 / 16.0;
        }
        Some(v)
    }
    fn name(&mut self) -> Option<[u8; NAME + 1]> {
        let n = usize::from(self.at_most(NAME as u8)?);
        let (text, rest) = self.left.split_at_checked(n)?;
        if n == 0 || !text.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_') {
            return None;
        }
        let mut v = [0; NAME + 1];
        v.get_mut(..n)?.copy_from_slice(text);
        self.left = rest;
        Some(v)
    }
    fn spin(&mut self) -> Option<[f32; 4]> {
        let mut v = [0.0; 4];
        for x in &mut v {
            *x = self.i16(32767.0)?;
        }
        Some(v)
    }
    fn who(&mut self) -> Option<(u16, u16, u8)> {
        let v = self.u16()?;
        let generation = self.u16()?;
        (generation != 0 && generation & 1 == v >> 9 & 1).then_some((
            v & (HERD - 1),
            generation,
            (v >> 10) as u8,
        ))
    }
}

pub trait Entry: Copy + Default {
    fn put(&self, p: &mut Put);
    fn take(t: &mut Take) -> Option<Self>;
}

impl Entry for Head {
    fn put(&self, p: &mut Put) {
        p.u32(self.round);
        p.u32(self.load);
        p.u16(self.number);
        p.u16(self.stamp);
    }
    fn take(t: &mut Take) -> Option<Self> {
        Some(Self {
            round: t.u32()?,
            load: t.u32()?,
            number: t.u16()?,
            stamp: t.u16()?,
        })
    }
}

impl Entry for Beat {
    fn put(&self, p: &mut Put) {
        p.who(self.id, self.turnover, self.has);
        p.place(&self.pos);
        p.angle(self.turn);
        p.up(self.frame, 32.0);
        if self.has & ROW != 0 {
            p.u16(self.state.clamp(-32768, 32767) as i16 as u16);
            p.up(self.row[0], 32.0);
            p.up(self.row[1], 32.0);
            p.i16(self.row[2], 1024.0);
            p.u8(self.done);
        }
        if self.has & AIM != 0 {
            p.i16(self.pitch, 8192.0);
        }
        if self.has & ROTATION != 0 {
            p.spin(&self.rotation);
        }
        if self.has & PARTS != 0 {
            p.i16(self.roll, 4096.0);
            p.f32(self.pulse);
            self.parts.iter().for_each(|v| p.f32(*v));
        }
        if self.has & VITAL != 0 {
            p.f32(self.hp);
            p.i16(self.rise, 32.0);
            p.u8(self.flags);
            p.u8(self.target | self.over << 5);
            p.u8(self.shot);
            p.u8(self.hit);
        }
    }

    fn take(t: &mut Take) -> Option<Self> {
        let (id, turnover, has) = t.who()?;
        let mut b = Self {
            id,
            turnover,
            has,
            pos: t.place()?,
            turn: t.angle()?,
            frame: t.up(32.0)?,
            ..Self::default()
        };
        if has & ROW != 0 {
            b.state = i32::from(t.u16()? as i16);
            b.row = [t.up(32.0)?, t.up(32.0)?, t.i16(1024.0)?];
            b.done = t.at_most(1)?;
        }
        if has & AIM != 0 {
            b.pitch = t.i16(8192.0)?;
        }
        if has & ROTATION != 0 {
            b.rotation = t.spin()?;
        }
        if has & PARTS != 0 {
            b.roll = t.i16(4096.0)?;
            b.pulse = t.f32(-1000.0, 1000.0)?;
            for v in &mut b.parts {
                *v = t.f32(-100_000.0, 100_000.0)?;
            }
        }
        if has & VITAL != 0 {
            b.hp = t.f32(-HEALTH, HEALTH)?;
            b.rise = t.i16(32.0)?;
            b.flags = t.at_most(31)?;
            let who = t.u8()?;
            b.target = Some(who & 31).filter(|v| *v <= PEOPLE)?;
            b.over = Some(who >> 5).filter(|v| *v <= 4)?;
            b.shot = t.u8()?;
            b.hit = t.u8()?;
        }
        Some(b)
    }
}

impl Entry for Meet {
    fn put(&self, p: &mut Put) {
        p.who(self.id, self.turnover, self.over);
        p.u32(self.reference);
        p.name(&self.kind);
        p.place(&self.pos);
        p.angle(self.turn);
        p.f32(self.hp_max);
        p.f32(self.scale);
        self.tint.iter().for_each(|v| p.up(*v, 4096.0));
    }
    fn take(t: &mut Take) -> Option<Self> {
        let (id, turnover, over) = t.who()?;
        Some(Self {
            id,
            turnover,
            over: Some(over).filter(|v| *v <= 4)?,
            reference: t.u32().filter(|v| *v != 4095)?,
            kind: t.name()?,
            pos: t.place()?,
            turn: t.angle()?,
            hp_max: t.f32(0.0, HEALTH)?,
            scale: t.f32(0.01, 100.0)?,
            tint: [t.up(4096.0)?, t.up(4096.0)?, t.up(4096.0)?],
        })
    }
}

impl Entry for End {
    fn put(&self, p: &mut Put) {
        p.who(self.id, self.turnover, self.how);
        p.u8(self.by);
        p.u16(self.stamp);
    }
    fn take(t: &mut Take) -> Option<Self> {
        let (id, turnover, how) = t.who()?;
        Some(Self {
            id,
            turnover,
            how: Some(how).filter(|v| (1..=4).contains(&(v & 31)))?,
            by: t.at_most(PEOPLE)?,
            stamp: t.u16()?,
        })
    }
}

impl Entry for Hit {
    fn put(&self, p: &mut Put) {
        p.who(self.id, self.turnover, 0);
        p.u16(self.part as u16);
        p.f32(self.damage);
    }
    fn take(t: &mut Take) -> Option<Self> {
        let (id, turnover, 0) = t.who()? else {
            return None;
        };
        Some(Self {
            id,
            turnover,
            part: Some(t.u16()? as i16).filter(|v| (-1..=1000).contains(v))?,
            damage: t.f32(f32::MIN_POSITIVE, DAMAGE)?,
        })
    }
}

impl Entry for Touch {
    fn put(&self, p: &mut Put) {
        p.u16(self.id);
        p.f32(self.damage);
        self.push.iter().for_each(|v| p.i16(*v, 64.0));
    }
    fn take(t: &mut Take) -> Option<Self> {
        Some(Self {
            id: t.u16().filter(|v| *v <= HERD)?,
            damage: t.f32(0.0, DAMAGE)?,
            push: [t.i16(64.0)?, t.i16(64.0)?, t.i16(64.0)?],
        })
    }
}

impl Entry for Act {
    fn put(&self, p: &mut Put) {
        let high = if self.what == SHOT {
            (self.target & 16) >> 2
        } else {
            0
        };
        p.who(self.id, self.turnover, self.what | high);
        p.u16(self.number);
        p.u16(self.stamp);
        match self.what {
            SHOT => {
                p.name(&self.name);
                p.u8((self.target & 15) | self.pellet << 4);
                p.place(&self.pos);
                self.speed.iter().for_each(|v| p.i16(*v, 64.0));
                p.spin(&self.rotation);
                p.f32(self.damage);
                p.f32(self.life);
                p.f32(self.special);
            }
            SOUND => {
                p.name(&self.name);
                p.u8((self.special * 100.0).round().clamp(0.0, 200.0) as u8);
            }
            _ => p.f32(self.damage),
        }
    }
    fn take(t: &mut Take) -> Option<Self> {
        let (id, turnover, tag) = t.who()?;
        let what = if tag == SHOT | 4 { SHOT } else { tag };
        let mut a = Self {
            what,
            id,
            turnover,
            number: t.u16()?,
            stamp: t.u16()?,
            ..Self::default()
        };
        match what {
            SHOT => {
                a.name = t.name()?;
                let who = t.u8()?;
                a.target = Some((who & 15) | ((tag & 4) << 2)).filter(|v| *v <= PEOPLE)?;
                a.pellet = who >> 4;
                a.pos = t.place()?;
                a.speed = [t.i16(64.0)?, t.i16(64.0)?, t.i16(64.0)?];
                a.rotation = t.spin()?;
                a.damage = t.f32(0.0, DAMAGE)?;
                a.life = t.f32(0.0, LIFE)?;
                a.special = t.f32(-LIFE, LIFE)?;
            }
            SOUND => {
                a.name = t.name()?;
                a.special = f32::from(t.at_most(200)?) / 100.0;
            }
            BLOOD => a.damage = t.f32(0.0, DAMAGE)?,
            _ => return None,
        }
        Some(a)
    }
}

pub fn read<T: Entry>(data: &[u8], out: &mut [T]) -> Option<(Head, usize)> {
    if data.len() > 1000 {
        return None;
    }
    let mut t = Take::new(data);
    let head = Head::take(&mut t)?;
    let mut n = 0;
    for to in out.iter_mut() {
        if t.done() {
            break;
        }
        *to = T::take(&mut t)?;
        n = usize::saturating_add(n, 1);
    }
    t.done().then_some((head, n))
}
