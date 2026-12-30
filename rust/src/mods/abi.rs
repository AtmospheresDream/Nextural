use super::*;
use std::ffi::c_void;

#[derive(Default, Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
#[repr(C)]
pub struct Version {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
}
impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}
#[derive(Default, Clone, Copy)]
#[repr(C)]
pub struct Dependency {
    pub(super) id: Id,
    pub compare: i32,
    pub version: Version,
}
#[derive(Default)]
#[repr(C)]
pub struct Campaign {
    pub(super) id: Name,
    pub(super) title: Field<49>,
    pub(super) description: Field<513>,
    pub(super) episodes: *mut Name,
    pub episode_count: usize,
    pub line: u32,
    pub endless: i32,
}
#[derive(Default)]
#[repr(C)]
pub struct Episode {
    pub(super) id: Name,
    pub(super) title: Field<49>,
    pub(super) maps: *mut Name,
    pub map_count: usize,
    pub line: u32,
}
#[derive(Default)]
#[repr(C)]
pub struct Map {
    pub(super) id: Name,
    pub(super) dir: Path,
    pub(super) title: Field<49>,
    pub(super) bgm: Field<33>,
    pub(super) sky: Field<33>,
    pub custom_bgm: i32,
    pub custom_sky: i32,
    pub plane: i32,
    pub has_sun: i32,
    pub explicit_dir: i32,
    pub sun: [f64; 4],
    pub line: u32,
}
#[derive(Default)]
#[repr(C)]
pub struct Manifest {
    pub(super) id: Id,
    pub(super) title: Field<49>,
    pub(super) author: Field<513>,
    pub(super) description: Field<513>,
    pub version: Version,
    pub has_game_build: i32,
    pub game_build: i32,
    pub scope: i32,
    pub net: i32,
    pub players: u32,
    pub memory_mb: u32,
    pub script_required: i32,
    pub(super) script: Path,
    pub(super) gamedata: [Path; 16],
    pub format: u8,
    pub gamedata_count: usize,
    pub(super) saves_from: [Version; 16],
    pub saves_from_count: usize,
    pub requires: *mut Dependency,
    pub requires_count: usize,
    pub(super) load_after: *mut Id,
    pub(super) conflicts: *mut Id,
    pub load_after_count: usize,
    pub conflict_count: usize,
    pub campaigns: *mut Campaign,
    pub campaign_count: usize,
    pub episodes: *mut Episode,
    pub episode_count: usize,
    pub maps: *mut Map,
    pub map_count: usize,
}
#[derive(Default)]
#[repr(C)]
pub struct Active {
    pub(super) enabled: *mut Id,
    pub enabled_count: usize,
    pub(super) last_campaign: Field<58>,
    pub lighting: u8,
    pub allow_hash_mismatch: i32,
}
#[derive(Default)]
#[repr(C)]
pub struct Order {
    pub(super) ids: *mut Id,
    pub count: usize,
}
#[derive(Default)]
#[repr(C)]
pub struct Issue {
    pub code: i32,
    pub line: u32,
    pub(super) text: Field<256>,
}
#[derive(Default)]
#[repr(C)]
pub struct Record {
    pub(super) folder: Id,
    pub manifest: Manifest,
    pub issue: Issue,
    pub requested: i32,
    pub enabled: i32,
    pub build_warning: i32,
    pub slot: i32,
    pub replaces_base_map: i32,
    pub trimmed: i32,
    pub asset_conflicts: usize,
    pub root: *mut c_void,
    pub manifest_hash: [u8; 32],
    pub manifest_size: usize,
    pub mark: [u8; 4],
}
#[derive(Default)]
#[repr(C)]
pub struct Set {
    pub mods: *mut Record,
    pub count: usize,
    pub enabled_count: usize,
    pub over_limit: usize,
    pub order: *mut usize,
    pub active: Active,
    pub priority: Order,
}
