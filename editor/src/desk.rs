use crate::commands::Do;
use crate::doc::Doc;
use crate::live::Live;
use crate::look::Theme;
use crate::paint::Area;
use crate::parts;
use crate::plan::{Class, Place, kinds::other_title};
use crate::tools::Tools;
use crate::tools::draft::Draft;
use crate::tools::magnet::{Magnet, Snap};
use crate::ui::{Side, Ui};
use crate::view::light::Light;
use crate::view::models::Models;
use crate::view::pick::{self, Struck};
use crate::view::skins::Skins;
use crate::view::sky::Sky;
use crate::view::wire::Wire;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tool {
    #[default]
    Select,
    Room,
    Door,
    Block,
    Lift,
    Thing,
    Light,
    Connect,
    Texture,
    Cut,
}

pub const TOOLS: [&[(Tool, Do, &str)]; 4] = [
    &[(Tool::Select, Do::Select, "tool.select")],
    &[
        (Tool::Room, Do::Room, "tool.room"),
        (Tool::Door, Do::Door, "tool.door"),
        (Tool::Block, Do::Block, "tool.block"),
        (Tool::Lift, Do::Lift, "tool.lift"),
    ],
    &[
        (Tool::Thing, Do::Thing, "tool.thing"),
        (Tool::Light, Do::Light, "tool.light"),
        (Tool::Connect, Do::Connect, "tool.conn"),
    ],
    &[
        (Tool::Texture, Do::Texture, "tool.tex"),
        (Tool::Cut, Do::Slice, "tool.cut"),
    ],
];

impl Tool {
    pub fn help(self) -> &'static str {
        match self {
            Tool::Select => {
                "Drag moves it, Shift and drag copies it. In 3D, Shift and drag pushes a wall."
            }
            Tool::Room => {
                "Drag a box in Top. It cuts out a room, which stays when you let go. Esc drops it."
            }
            Tool::Door => "Click a wall between two rooms. Esc ends.",
            Tool::Block => {
                "Drag a box in Top, Front or Side. It stays when you let go. Esc drops it."
            }
            Tool::Lift => {
                "Drag a box in Top where the lift stands. It stays when you let go. Esc drops it."
            }
            Tool::Thing => "Click puts down a thing. Esc ends.",
            Tool::Light => "Click puts down a light. Esc ends.",
            Tool::Connect => "Click a switch or an enemy, then what it sets off. Esc ends.",
            Tool::Texture => "Click takes a texture, right click puts it on. Esc ends.",
            Tool::Cut => "Drag a line across a block. Enter cuts it there, Esc drops the line.",
        }
    }

    pub fn of(id: Do) -> Option<Tool> {
        TOOLS
            .iter()
            .copied()
            .flatten()
            .find(|t| t.1 == id)
            .map(|t| t.0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Page {
    #[default]
    Map,
    Campaign,
    Publish,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pane {
    Script,
    Problems,
    Log,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Layout {
    #[default]
    Four,
    Beside,
    Over,
}

pub const LAYOUTS: [(Layout, &str); 3] = [
    (Layout::Four, "Four views"),
    (Layout::Beside, "Two side by side"),
    (Layout::Over, "Two, one over the other"),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Space,
    Top,
    Front,
    Side,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Space, Kind::Top, Kind::Front, Kind::Side];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Space => "3D",
            Kind::Top => "Top",
            Kind::Front => "Front",
            Kind::Side => "Side",
        }
    }

    pub fn axes(self) -> (usize, usize, f64) {
        match self {
            Kind::Space | Kind::Top => (0, 2, 1.0),
            Kind::Front => (0, 1, -1.0),
            Kind::Side => (2, 1, -1.0),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum See {
    Plan,
    #[default]
    Split,
    Space,
    Front,
    Side,
    Four,
}

pub const DOCK: [&str; 3] = ["Problems", "Log", "Script output"];

pub const FOLDED: [&str; 9] = [
    "enemies",
    "weapons",
    "health",
    "keys",
    "triggers",
    "switches",
    "sounds",
    "scenery",
    "furniture",
];

#[derive(Clone, Debug)]
pub struct Windows {
    pub toolbox: bool,
    pub explorer: bool,
    pub properties: bool,
    pub dock: Option<bool>,
    pub tab: usize,
    pub see: See,
    pub flat: Kind,
    pub split: f32,
    pub part: f32,
    pub wide: [Option<f32>; 2],
    pub front: usize,
    pub textures: bool,
    pub start: bool,
    pub docs: [bool; 3],
    pub from_start: bool,
    pub folded: HashSet<&'static str>,
    pub find: String,
    pub open: HashSet<String>,
    pub wants: Option<String>,
    pub returns: bool,
    pub rooms: [Area; 4],
}

impl Default for Windows {
    fn default() -> Self {
        Windows {
            toolbox: true,
            explorer: true,
            properties: true,
            dock: None,
            tab: 0,
            see: See::default(),
            flat: Kind::Top,
            split: 0.5,
            part: 0.4,
            wide: [None; 2],
            front: 0,
            textures: false,
            start: false,
            docs: [true, false, false],
            from_start: true,
            folded: FOLDED.into_iter().collect(),
            find: String::new(),
            open: HashSet::new(),
            wants: None,
            returns: false,
            rooms: [Area::default(); 4],
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Grid {
    pub on: bool,
    pub snap: bool,
    pub loose: bool,
    pub size: u32,
}

pub const GRIDS: [u32; 9] = [1, 2, 4, 8, 16, 32, 64, 128, 256];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    pub rooms: bool,
    pub blocks: bool,
    pub doors: bool,
    pub enemies: bool,
    pub items: bool,
    pub triggers: bool,
    pub lights: bool,
    pub names: bool,
    pub sizes: bool,
    pub links: bool,
    pub lighting: bool,
    pub textures: bool,
}

impl Shown {
    pub fn has(&self, class: Class) -> bool {
        match class {
            Class::Room => self.rooms,
            Class::Block => self.blocks,
            Class::Door => self.doors,
            Class::Enemy => self.enemies,
            Class::Item => self.items,
            Class::Trigger => self.triggers,
            Class::Light => self.lights,
        }
    }

    pub fn uncover(&mut self, class: Class) {
        match class {
            Class::Room => self.rooms = true,
            Class::Block => self.blocks = true,
            Class::Door => self.doors = true,
            Class::Enemy => self.enemies = true,
            Class::Item => self.items = true,
            Class::Trigger => self.triggers = true,
            Class::Light => self.lights = true,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Facts {
    pub opened: bool,
    pub map: bool,
    pub campaign_title: String,
    pub map_title: String,
    pub chosen: usize,
    pub undo: Option<String>,
    pub redo: Option<String>,
    pub unsaved: bool,
    pub copied: bool,
    pub hidden: usize,
    pub errors: usize,
    pub warnings: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Status {
    pub said: String,
    pub bad: bool,
    pub count: u64,
    pub chosen: String,
    pub place: String,
    pub zoom: String,
    pub more: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Want {
    Thing,
    Spot,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Aimed {
    Thing(Place),
    Spot([f64; 3]),
}

#[derive(Default)]
pub struct Aim {
    waits: Option<(&'static str, Want)>,
    found: Option<(&'static str, Aimed)>,
}

pub struct Desk {
    pub doc: Doc,
    pub live: Live,
    pub skins: Skins,
    pub models: Models,
    pub sky: Sky,
    pub light: Light,
    pub wire: Option<Wire>,
    pub tools: Tools,
    pub sides: crate::tools::sides::Shared,
    pub draft: Draft,
    pub height: crate::tools::height::Height,
    pub preview: Option<crate::tools::preview::Preview>,
    pub put: u64,
    pub aim: Aim,
    pub game: Option<PathBuf>,
    pub tool: Tool,
    pub page: Page,
    pub pane: Option<Pane>,
    pub wide_script: bool,
    pub views: [Kind; 4],
    pub active: usize,
    pub large: Option<usize>,
    pub layout: Layout,
    pub dock: f32,
    pub split: [f32; 2],
    pub grid: Grid,
    pub magnet: Magnet,
    pub lock: bool,
    pub grid3: bool,
    pub arrows: bool,
    pub ready: bool,
    pub grasp: Option<(u64, [f64; 3])>,
    pub dark: bool,
    pub letters: f32,
    pub theme: Theme,
    pub windows: Windows,
    pub shown: Shown,
    pub facts: Facts,
    pub status: Status,
    pub recent: Vec<PathBuf>,
    pub orders: Vec<Do>,
    pub wanted: Vec<PathBuf>,
    pub dropped: Vec<PathBuf>,
    pub keys: HashMap<Do, String>,
    pub strip: parts::strip::Shared,
    pub work: parts::work::Shared,
    pub flat: parts::flat::Shared,
    pub space: parts::space::Shared,
    pub column: parts::column::Shared,
    pub browser: parts::browser::Shared,
    pub script: parts::script::Shared,
    pub checks: parts::checks::Shared,
    pub log: parts::log::Shared,
    pub campaign: parts::campaign::Shared,
    pub play: parts::play::Shared,
    pub first: parts::first::Shared,
    pub last: parts::last::Shared,
    pub tour: parts::tour::Shared,
    pub sample: bool,
    pub samples: parts::sample::Shared,
}

impl Default for Desk {
    fn default() -> Self {
        Desk {
            doc: Doc::default(),
            live: Live::default(),
            skins: Skins::default(),
            models: Models::default(),
            sky: Sky::default(),
            light: Light::default(),
            wire: None,
            tools: Tools::default(),
            sides: Default::default(),
            draft: Draft::default(),
            height: Default::default(),
            preview: None,
            put: 0,
            aim: Aim::default(),
            game: None,
            tool: Tool::Select,
            page: Page::Map,
            pane: None,
            wide_script: false,
            views: Kind::ALL,
            active: 1,
            large: None,
            layout: Layout::Four,
            dock: 96.0,
            split: [0.5; 2],
            grid: Grid {
                on: true,
                snap: false,
                loose: false,
                size: 64,
            },
            magnet: Magnet::default(),
            lock: true,
            grid3: false,
            arrows: true,
            ready: false,
            grasp: None,
            dark: false,
            letters: 1.0,
            theme: Theme::Classic,
            windows: Windows::default(),
            shown: Shown {
                rooms: true,
                blocks: true,
                doors: true,
                enemies: true,
                items: true,
                triggers: false,
                lights: true,
                names: true,
                sizes: true,
                links: false,
                lighting: true,
                textures: true,
            },
            facts: Facts::default(),
            status: Status::default(),
            recent: vec![],
            orders: vec![],
            wanted: vec![],
            dropped: vec![],
            keys: HashMap::new(),
            strip: Default::default(),
            work: Default::default(),
            flat: Default::default(),
            space: Default::default(),
            column: Default::default(),
            browser: Default::default(),
            script: Default::default(),
            checks: Default::default(),
            log: Default::default(),
            campaign: Default::default(),
            play: Default::default(),
            first: Default::default(),
            last: Default::default(),
            tour: Default::default(),
            sample: false,
            samples: Default::default(),
        }
    }
}

impl Desk {
    pub fn order(&mut self, id: Do) {
        self.orders.push(id);
    }

    pub fn can_pick(&self, place: Place) -> bool {
        !self.doc.locked() || self.now(place).is_some_and(|p| self.doc.pickable(p))
    }

    pub fn strikes(&self, from: [f64; 3], ray: [f64; 3]) -> Option<Struck> {
        let shown = crate::view::shown(self);
        let shape = &self.live.shape;
        let model = self.shown.textures.then_some(&self.models);
        let hit = pick::space_with(
            shape,
            &shown,
            from,
            ray,
            |p| self.can_pick(p),
            |kind| model.is_none_or(|m| m.get(kind).is_none()),
        );
        let model = model.and_then(|m| m.strikes(shape, &shown, from, ray, |p| self.can_pick(p)));
        let near = |(_, far): &(Place, f64)| hit.as_ref().is_none_or(|h| *far < h.far);
        match model.filter(near) {
            Some((place, far)) => Some(Struck {
                place,
                side: None,
                at: [0, 1, 2].map(|i| from[i] + ray[i] * far),
                normal: ray.map(|v| -v),
                far,
                texture: String::new(),
                moves: false,
            }),
            None => hit,
        }
    }

    pub fn is_shown(&self, pane: Pane) -> bool {
        if self.theme == Theme::Classic || pane == Pane::Script {
            return self.pane == Some(pane);
        }
        let tab = usize::from(pane == Pane::Log);
        self.windows.dock == Some(true) && self.windows.tab == tab
    }

    pub fn fails(&mut self, why: &str) {
        self.say(why);
        self.status.bad = true;
    }

    pub fn say(&mut self, words: &str) {
        self.status.bad = false;
        self.status.said = words.trim_end().replace('\n', ". ");
        self.status.count += 1;
    }

    pub fn words(&self) -> &str {
        let quiet = !self.facts.map || self.page != Page::Map;
        if !self.status.said.is_empty() || quiet {
            &self.status.said
        } else if self.preview.is_some() {
            "Green shows what you get. Enter does it, Esc drops it."
        } else if self.column.fresh.is_some() && self.draft.rests {
            "It stays. Pull a white square to change it, Ctrl+Z takes it back."
        } else if self.column.fresh.is_some() {
            "Enter keeps it, Esc drops it."
        } else if self.tool == Tool::Select && !self.doc.chosen().is_empty() {
            crate::tools::handles::words(self)
        } else if self.tool == Tool::Select && !self.doc.chosen_sides().is_empty() {
            crate::tools::sides::help(self)
        } else {
            self.helps(self.tool)
        }
    }

    pub fn helps(&self, tool: Tool) -> &'static str {
        if tool == Tool::Texture && self.theme != Theme::Classic {
            return "Click a wall to pick up its texture. Right click a wall to put the chosen texture on it.";
        }
        tool.help()
    }

    pub fn title(&self, place: &Place) -> String {
        let whole = Place {
            part: None,
            ..*place
        };
        if !self.live.is_fresh(&self.doc) {
            return crate::plan::title(self.doc.plan(), place);
        }
        let title = self.live.shape.titles.get(&whole).cloned();
        title.unwrap_or_else(|| other_title(self.doc.plan(), &whole))
    }

    pub fn now(&self, place: Place) -> Option<Place> {
        self.doc.now(place, self.live.shape.version)
    }

    pub fn is_busy(&self) -> bool {
        !self.sample
            && (!self.live.is_fresh(&self.doc)
                || self.skins.is_busy()
                || self.models.is_busy()
                || self.sky.is_busy()
                || self.light.is_busy()
                || self.script.code.is_busy())
    }

    pub fn aim_at(&mut self, name: &'static str, want: Want) {
        self.aim = Aim {
            waits: Some((name, want)),
            found: None,
        };
        self.say(match want {
            Want::Thing => "Click a thing in a view. Esc ends.",
            Want::Spot => "Click a place in a view. Esc ends.",
        });
    }

    pub fn aims(&self) -> Option<Want> {
        self.aim.waits.map(|w| w.1)
    }

    pub fn aim_hit(&mut self, hit: Aimed) {
        if let Some((name, _)) = self.aim.waits.take() {
            self.aim.found = Some((name, hit));
        }
    }

    pub fn aimed(&mut self, name: &str) -> Option<Aimed> {
        self.aim.found.take_if(|f| f.0 == name).map(|f| f.1)
    }

    pub fn finer(&mut self, by: i32) {
        let at = GRIDS.iter().position(|g| *g == self.grid.size).unwrap_or(6) as i32;
        self.grid.size = GRIDS[(at + by).clamp(0, GRIDS.len() as i32 - 1) as usize];
    }

    pub fn snaps(&self) -> Snap {
        match (self.magnet.parts, self.grid.snap) {
            (false, false) => Snap::Off,
            (true, false) => Snap::Parts,
            (_, true) => Snap::Both,
        }
    }

    pub fn snap_to(&mut self, to: Snap) {
        if to != Snap::Off {
            self.magnet.again = to;
        }
        self.magnet.parts = to != Snap::Off;
        self.grid.snap = to == Snap::Both;
    }

    pub fn snapped(&self, value: f64) -> f64 {
        if !self.grid.snap || self.grid.loose {
            return value.round();
        }
        let step = f64::from(self.grid.size);
        (value / step).round() * step
    }

    pub fn key(&self, id: Do) -> &str {
        self.keys
            .get(&id)
            .map_or(crate::commands::of(id).key, String::as_str)
    }

    pub fn hint(&self, ui: &mut Ui, name: &str, area: Area, id: Do, side: Side) {
        let words = crate::commands::of(id).called(self.theme);
        let words = words.trim_end_matches('.');
        ui.hint(name, area, words, &self.key(id).replace("Plus", "+"), side);
    }
}
