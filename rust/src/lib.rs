#![deny(unsafe_code)]
#![deny(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic
)]

pub mod bans;
pub mod content;
pub mod coop;
pub mod crypto;
pub mod ffi;
pub mod gamedata;
pub mod mods;
pub mod net;
pub mod store;
pub mod vfs;
