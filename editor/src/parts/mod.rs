pub mod browser;
pub mod campaign;
pub mod checks;
pub mod column;
pub mod explorer;
pub mod find;
pub mod first;
pub mod flat;
pub mod fresh;
pub mod hand;
pub mod home;
pub mod last;
pub mod log;
pub mod map_sheet;
pub mod papers;
pub mod pieces;
pub mod play;
pub mod reel;
pub mod sample;
pub mod script;
pub mod share;
pub mod shelf;
pub mod sides;
pub mod space;
pub mod stock;
pub mod story;
pub mod strip;
pub mod survey;
pub mod ties;
pub mod toolbox;
pub mod tour;
pub mod values;
pub mod work;

use crate::commands::Do;
use crate::desk::Desk;
use crate::files::Files;
use crate::paint::Area;
use crate::ui::Ui;

pub trait Part {
    fn tick(&mut self, _ui: &mut Ui, _desk: &mut Desk, _files: &mut Files) {}

    fn show(&mut self, _ui: &mut Ui, _area: Area, _slot: usize, _desk: &mut Desk) {}

    fn over(&mut self, _ui: &mut Ui, _desk: &mut Desk) {}

    fn order(&mut self, _id: Do, _ui: &mut Ui, _desk: &mut Desk, _files: &mut Files) -> bool {
        false
    }
}

#[derive(Default)]
pub struct Parts {
    pub work: work::Work,
    pub strip: strip::Strip,
    pub flat: flat::Flat,
    pub space: space::Space,
    pub column: column::Column,
    pub script: script::Script,
    pub checks: checks::Checks,
    pub log: log::Log,
    pub campaign: campaign::Campaign,
    pub play: play::Play,
    pub first: first::First,
    pub tour: tour::Tour,
    pub toolbox: toolbox::Toolbox,
    pub explorer: explorer::Explorer,
}

impl Parts {
    pub fn all(&mut self) -> [&mut dyn Part; 14] {
        [
            &mut self.work,
            &mut self.strip,
            &mut self.flat,
            &mut self.space,
            &mut self.column,
            &mut self.script,
            &mut self.checks,
            &mut self.log,
            &mut self.campaign,
            &mut self.play,
            &mut self.first,
            &mut self.tour,
            &mut self.toolbox,
            &mut self.explorer,
        ]
    }
}
