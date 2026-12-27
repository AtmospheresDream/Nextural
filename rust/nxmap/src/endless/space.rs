use serde_json::{Map, Value};

pub type Spot = [i32; 3];

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u32, floor: u32, attempt: u32) -> Self {
        let mut rng = Self(u64::from(seed) << 32 | u64::from(floor));
        rng.0 = rng.draw() ^ u64::from(attempt);
        rng
    }

    pub fn draw(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    pub fn below(&mut self, n: u32) -> u32 {
        (self.draw() >> 32) as u32 % n.max(1)
    }

    pub fn range(&mut self, low: i32, high: i32) -> i32 {
        low + self.below(high.saturating_sub(low).max(0) as u32 + 1) as i32
    }

    pub fn chance(&mut self, percent: u32) -> bool {
        self.below(100) < percent
    }

    pub fn pick<'a, T>(&mut self, from: &'a [T]) -> Option<&'a T> {
        from.get(self.below(from.len() as u32) as usize)
    }

    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            items.swap(i, self.below(i as u32 + 1) as usize);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub min: Spot,
    pub max: Spot,
}

impl Area {
    pub fn around(at: Spot, side: i32, height: i32) -> Self {
        Self {
            min: [at[0] - side / 2, at[1], at[2] - side / 2],
            max: [at[0] + side / 2, at[1] + height, at[2] + side / 2],
        }
    }

    pub fn meets(&self, other: &Self) -> bool {
        (0..3).all(|a| self.min[a] < other.max[a] && other.min[a] < self.max[a])
    }

    pub fn holds(&self, other: &Self) -> bool {
        (0..3).all(|a| self.min[a] <= other.min[a] && other.max[a] <= self.max[a])
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Start,
    Fight,
    Arena,
    Quiet,
    Key,
    Secret,
    Boss,
    Exit,
}

#[derive(Clone, Debug)]
pub struct Room {
    pub name: String,
    pub area: Area,
    pub role: Role,
    pub step: u32,
    pub open_sky: bool,
    pub yard: bool,
    pub kind: &'static str,
    pub corners: Vec<[i32; 2]>,
    pub keep: Vec<Area>,
    pub solid: Vec<Area>,
    pub stands: Vec<Area>,
}

impl Room {
    pub fn floor(&self) -> i32 {
        self.area.min[1]
    }

    pub fn free(&self, wanted: &Area) -> bool {
        self.area.holds(wanted) && !self.keep.iter().chain(&self.solid).any(|a| a.meets(wanted))
    }

    pub fn take(&mut self, area: Area) {
        self.solid.push(area);
    }

    pub fn spots(&self, side: i32, height: i32) -> Vec<Spot> {
        let mut out = Vec::new();
        let floor = Area {
            min: self.area.min,
            max: [self.area.max[0], self.area.min[1], self.area.max[2]],
        };
        for stand in std::iter::once(&floor).chain(&self.stands) {
            let mut x = stand.min[0] + side / 2 + 32;
            while x + side / 2 + 32 <= stand.max[0] {
                let mut z = stand.min[2] + side / 2 + 32;
                while z + side / 2 + 32 <= stand.max[2] {
                    let at = [x, stand.max[1], z];
                    if self.free(&Area::around(at, side, height)) {
                        out.push(at);
                    }
                    z += 64;
                }
                x += 64;
            }
        }
        out
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Open,
    Door,
    Key(u8),
    Switch(i32),
    Hidden,
}

#[derive(Clone, Debug)]
pub struct Link {
    pub from: usize,
    pub to: usize,
    pub way: Way,
    pub mouths: [Spot; 2],
    pub width: i32,
    pub height: i32,
    pub path: Vec<Spot>,
    pub halls: Vec<Area>,
}

#[derive(Clone, Debug)]
pub struct Roof {
    pub room: Option<usize>,
    pub area: Area,
    pub reached: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hide {
    Roof,
    Alcove,
    Wall,
}

#[derive(Clone, Debug)]
pub struct Nook {
    pub at: Spot,
    pub hide: Hide,
    pub room: Option<usize>,
    pub front: Spot,
}

#[derive(Clone, Copy, Debug)]
pub struct Leap {
    pub room: usize,
    pub tag: i64,
    pub at: Spot,
    pub angle: i32,
}

#[derive(Clone, Debug, Default)]
pub struct Floor {
    pub number: u32,
    pub rooms: Vec<Room>,
    pub links: Vec<Link>,
    pub start: (Spot, i32),
    pub exit: (Spot, i32),
    pub plan: Map<String, Value>,
    pub windows: Vec<Area>,
    pub roofs: Vec<Roof>,
    pub climbs: Vec<Area>,
    pub nooks: Vec<Nook>,
    pub leaps: Vec<Leap>,
    pub marks: Vec<(usize, Spot)>,
    last_tag: i64,
}

impl Floor {
    pub fn new(number: u32) -> Self {
        Self {
            number,
            last_tag: 100,
            ..Self::default()
        }
    }

    pub fn tag(&mut self) -> i64 {
        self.last_tag += 1;
        self.last_tag
    }

    pub fn add(&mut self, key: &str, part: Value) {
        let list = self
            .plan
            .entry(key)
            .or_insert_with(|| Value::Array(Vec::new()));
        if let Value::Array(list) = list {
            list.push(part);
        }
    }

    pub fn ways_of(&self, room: usize) -> impl Iterator<Item = &Link> {
        self.links
            .iter()
            .filter(move |l| l.from == room || l.to == room)
    }
}
