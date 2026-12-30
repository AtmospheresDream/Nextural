use crate::map::Vec3;
use crate::vector::{dot, sub};
use std::collections::{HashMap, VecDeque};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, LazyLock, Mutex};

type Pixels = Arc<[[u8; 4]]>;
type Key = (u64, usize);
const LIMIT: usize = 24 * 1024 * 1024;

#[derive(Default)]
struct Store {
    images: HashMap<Key, Pixels>,
    order: VecDeque<Key>,
    size: usize,
}

static STORE: LazyLock<Mutex<Store>> = LazyLock::new(Mutex::default);

#[derive(Clone, Default)]
pub struct Stamp(DefaultHasher);

impl Stamp {
    pub fn add(&mut self, v: impl Hash) {
        v.hash(&mut self.0);
    }
    pub fn point(&mut self, v: Vec3) {
        self.add(v.map(f32::to_bits));
    }
    pub fn id(&self) -> u64 {
        self.0.finish()
    }

    pub fn get(&self, count: usize) -> Option<Pixels> {
        let store = STORE.lock().ok()?;
        store.images.get(&(self.id(), count)).cloned()
    }

    pub fn put(&self, data: Vec<[u8; 4]>) -> Pixels {
        let data: Pixels = data.into();
        if data.len() > LIMIT || data.is_empty() {
            return data;
        }
        let Ok(mut store) = STORE.lock() else {
            return data;
        };
        let key = (self.id(), data.len());
        if store.images.contains_key(&key) {
            return data;
        }
        while store.size + data.len() > LIMIT || store.images.len() >= 65536 {
            let Some(old) = store.order.pop_front() else {
                break;
            };
            store.images.remove(&old);
            store.size -= old.1;
        }
        store.size += data.len();
        store.order.push_back(key);
        store.images.insert(key, data.clone());
        data
    }
}

pub struct Bounds {
    low: Vec3,
    high: Vec3,
}

impl Bounds {
    pub fn new(points: impl Iterator<Item = Vec3>) -> Self {
        let mut low = [f32::INFINITY; 3];
        let mut high = [f32::NEG_INFINITY; 3];
        for p in points {
            for i in 0..3 {
                low[i] = low[i].min(p[i]);
                high[i] = high[i].max(p[i]);
            }
        }
        Self { low, high }
    }

    pub fn expanded(self, margin: f32) -> Self {
        Self {
            low: self.low.map(|v| v - margin),
            high: self.high.map(|v| v + margin),
        }
    }

    pub fn distance(&self, at: Vec3) -> f32 {
        let delta = sub(
            at,
            [0, 1, 2].map(|i| at[i].clamp(self.low[i], self.high[i])),
        );
        dot(delta, delta)
    }

    pub fn near(&self, at: Vec3, radius: f32) -> bool {
        self.distance(at) <= (radius + 4.0).powi(2)
    }
}
