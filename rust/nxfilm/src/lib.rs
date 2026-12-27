mod calm;
mod coder;
mod color;
mod command;
mod crew;
mod eye;
mod film;
mod pack;
mod picture;
mod play;
mod seek;
mod waves;

pub use command::main;
pub use eye::Part;
pub use film::Film;
pub use pack::{Best, PART_MAX, Packer, best, clear, part, still, whole};
pub use picture::{HEIGHT, RAW, WIDTH};

pub const RATE: u32 = 30;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wrong {
    pub code: &'static str,
    pub text: String,
}

impl Wrong {
    pub fn new(code: &'static str, text: String) -> Self {
        Self { code, text }
    }
}

impl std::fmt::Display for Wrong {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}
