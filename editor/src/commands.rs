use crate::desk::{Desk, LAYOUTS, Page, Pane, See, Tool};
use crate::keys::{self, Mods};
use crate::look::Theme;
use crate::parts::play::{GIFTS, LEVELS, State};
use crate::tools::{handles, magnet::Snap, sides};
use crate::ui::Row;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Menu {
    File,
    Edit,
    View,
    Map,
    Tools,
    Help,
}

pub const MENUS: [&str; 6] = ["File", "Edit", "View", "Map", "Tools", "Help"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum When {
    Always,
    Mod,
    Map,
    Chosen,
    Undo,
    Redo,
    Copied,
    Hidden,
    Script,
    Playing,
}

pub struct Command {
    pub id: Do,
    pub word: &'static str,
    pub name: &'static str,
    pub key: &'static str,
    pub menu: Option<(Menu, u8)>,
    pub icon: &'static str,
    pub when: When,
}

macro_rules! commands {
    ($($id:ident $word:literal $name:literal $key:literal $menu:tt $icon:literal $when:ident;)*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
        pub enum Do { $($id),* }

        pub const ALL: &[Command] = &[$(Command {
            id: Do::$id,
            word: $word,
            name: $name,
            key: $key,
            menu: place!($menu),
            icon: $icon,
            when: When::$when,
        }),*];
    };
}

macro_rules! place {
    (-) => {
        None
    };
    ([$menu:ident $group:literal]) => {
        Some((Menu::$menu, $group))
    };
}

commands! {
    New           "file.new"         "New mod..."                       "Ctrl+N"       [File 0]  "new"    Always;
    Open          "file.open"        "Open..."                          "Ctrl+O"       [File 0]  "dirs"   Always;
    Save          "file.save"        "Save"                             "Ctrl+S"       [File 1]  "save"   Mod;
    SaveCopy      "file.copy"        "Save a copy..."                   ""             [File 1]  ""       Mod;
    MakeZip       "file.zip"         "Make ZIP..."                      ""             [File 1]  ""       Mod;
    Publish       "file.publish"     "Publish..."                       ""             [File 1]  ""       Mod;
    Close         "file.close"       "Close"                            ""             [File 2]  ""       Always;

    Undo          "edit.undo"        "Undo"                             "Ctrl+Z"       [Edit 0]  "undo"   Undo;
    Redo          "edit.redo"        "Redo"                             "Ctrl+Y"       [Edit 0]  "redo"   Redo;
    Cut           "edit.cut"         "Cut"                              "Ctrl+X"       [Edit 1]  ""       Chosen;
    Copy          "edit.copy"        "Copy"                             "Ctrl+C"       [Edit 1]  ""       Chosen;
    Paste         "edit.paste"       "Paste"                            "Ctrl+V"       [Edit 1]  ""       Copied;
    Delete        "edit.delete"      "Delete"                           "Del"          [Edit 1]  ""       Chosen;
    Turn          "edit.turn"        "Turn by 90 degrees"               "Ctrl+R"       [Edit 2]  "turn"   Chosen;
    FlipAcross    "edit.flip-across" "Flip left and right"              "Ctrl+L"       [Edit 2]  "flipx"  Chosen;
    FlipDeep      "edit.flip-deep"   "Flip front and back"              "Ctrl+I"       [Edit 2]  "flipz"  Chosen;
    Group         "edit.group"       "Group"                            "Ctrl+G"       [Edit 3]  ""       Chosen;
    Ungroup       "edit.ungroup"     "Ungroup"                          "Ctrl+U"       [Edit 3]  ""       Chosen;
    SameKind      "edit.same"        "Choose all of the same kind"      ""             [Edit 3]  ""       Chosen;
    Walls         "edit.walls"       "Choose all walls"                 "Ctrl+Shift+W" [Edit 3]  "wall"   Chosen;
    Find          "edit.find"        "Find by name..."                  "Ctrl+F"       [Edit 3]  "look"   Map;

    FindTag       "edit.find-tag"    "Find by signal number..."         "Ctrl+Shift+F" [Edit 3]  "look"   Map;
    DropThings    "edit.drop"        "Put on the floor below..."        "Ctrl+D"       [Edit 4]  ""       Chosen;
    Repeat        "edit.repeat"      "Repeat the selected..."           "Ctrl+Shift+D" [Edit 4]  ""       Chosen;

    Grid          "view.grid"        "Grid"                             "Shift+G"      [View 0]  "grid"   Always;
    Snap          "view.snap"        "Snapping"                         "Shift+W"      [View 0]  "snap"   Always;
    SnapParts     "view.snap-parts"  "Snap to parts"                    ""             [View 0]  ""       Always;
    SnapBoth      "view.snap-both"   "Snap to parts and grid"           ""             [View 0]  ""       Always;
    Finer         "view.finer"       "Smaller grid"                     "["            [View 0]  ""       Always;
    Coarser       "view.coarser"     "Larger grid"                      "]"            [View 0]  ""       Always;
    Lock          "view.lock"        "Textures move along"              "Shift+K"      [View 0]  "lock"   Always;
    Go            "view.go"          "Go to the selected"               "Ctrl+E"       [View 1]  "mid"    Chosen;
    FitMap        "view.fit-map"     "Show the whole map"               "Ctrl+Shift+E" [View 1]  ""       Map;
    Hide          "view.hide"        "Hide the selected"                "H"            [View 1]  "hide"   Chosen;
    HideRest      "view.hide-rest"   "Hide the rest"                    "Ctrl+H"       [View 1]  "rest"   Chosen;
    ShowAll       "view.show-all"    "Show all"                         "U"            [View 1]  "all"    Hidden;
    Freeze        "view.freeze"      "Lock the selected"                "K"            [View 1]  "lock"   Chosen;
    FreezeKind    "view.freeze-kind" "Lock all of this kind"            "Ctrl+K"       [View 1]  ""       Chosen;
    OnlyThings    "view.things"      "Click things, not walls"          "Shift+T"      [View 1]  ""       Map;
    Unlock        "view.unlock"      "Unlock all"                       "Alt+K"        [View 1]  "lock"   Map;
    One           "view.one"         "One view large, and back"         "Shift+Z"      [View 2]  "one"    Always;
    Grid3         "view.grid-3d"     "Grid in 3D"                       ""             [View 2]  "grid3"  Always;
    Arrows        "view.arrows"      "Handles"                          ""             [View 2]  "giz"    Always;
    Rules         "view.rules"       "Rules"                            ""             [View 3]  "scr"    Map;
    Script        "view.script"      "Script"                           "F4"           [View 3]  "scr"    Always;
    Problems      "view.problems"    "Problems"                         "F7"           [View 3]  "err"    Always;
    Log           "view.log"         "Log of the last run"              "F8"           [View 3]  "note"   Always;
    Toolbox       "view.toolbox"     "Toolbox"                          ""             [View 3]  "t.props" Always;
    Explorer      "view.explorer"    "Map Explorer"                     ""             [View 3]  "t.folder" Always;
    Properties    "view.properties"  "Properties"                       ""             [View 3]  "t.props" Always;
    Output        "view.output"      "Script output"                    ""             [View 3]  "scr"    Always;
    StartPage     "view.start"       "Start Page"                       ""             [View 3]  "t.start-page" Always;
    Dark          "view.dark"        "Dark colours"                     ""             [View 4]  ""       Always;
    Larger        "view.larger"      "Larger letters"                   "Ctrl+Plus"    [View 4]  ""       Always;
    Smaller       "view.smaller"     "Smaller letters"                  "Ctrl+-"       [View 4]  ""       Always;
    Reset         "view.reset"       "Reset the window"                 ""             [View 4]  ""       Always;

    Campaign      "map.campaign"     "All maps of this mod"             "Ctrl+M"       [Map 0]   "camp"   Always;
    NewMap        "map.new"          "New map..."                       ""             [Map 0]   ""       Mod;
    MapProperties "map.properties"   "Light and map properties"         ""             [Map 0]   "t.props" Map;
    CheckAll      "map.check-all"    "Check all maps"                   ""             [Map 1]   ""       Mod;
    FullLight     "map.light"        "Light as in the game"             ""             [Map 1]   "bulb"   Map;
    JumpNodes     "map.jump-nodes"   "Add jumps for enemies"            ""             [Map 1]   ""       Map;
    Numbers       "map.numbers"      "What is in the map..."            ""             [Map 1]   "num"    Map;
    GoTo          "map.go-to"        "Go to a place..."                 ""             [Map 1]   ""       Map;
    Height        "map.height"       "Draw at this height"              "Y"            [Map 1]   "aim"    Map;
    SnapHeight    "map.snap-height"  "Draw at this height, on the grid" "Shift+Y"      [Map 1]   ""       Map;
    ClearHeight   "map.clear-height" "Draw on the floor again"          "Alt+Y"        [Map 1]   ""       Map;
    Play          "map.play"         "Play from the camera"             "F9"           [Map 2]   "play"   Map;
    PlayStart     "map.play-start"   "Play from the start of the map"   ""             [Map 2]   ""       Map;
    PlayCampaign  "map.play-all"     "Play the campaign"                ""             [Map 2]   ""       Mod;
    StopPlay      "map.stop"         "Stop the game"                    "Shift+F9"     [Map 2]   "stop"   Playing;

    Select        "tool.select"      "Select"                           "Shift+S"      [Tools 0] ""       Always;
    Move          "tool.move"        "Move"                             "W"            [Tools 0] "move"   Map;
    Spin          "tool.turn"        "Turn"                             "E"            [Tools 0] "rot"    Map;
    Scale         "tool.scale"       "Scale"                            "R"            [Tools 0] "scale"  Map;
    Room          "tool.room"        "Room"                             "Shift+R"      [Tools 1] ""       Always;
    Door          "tool.door"        "Door"                             "Shift+D"      [Tools 1] ""       Always;
    Block         "tool.block"       "Block"                            "Shift+B"      [Tools 1] ""       Always;
    Lift          "tool.lift"        "Lift"                             "Shift+F"      [Tools 1] ""       Always;
    Thing         "tool.thing"       "Thing"                            "Shift+E"      [Tools 2] ""       Always;
    Light         "tool.light"       "Light"                            "Shift+L"      [Tools 2] ""       Always;
    Connect       "tool.connect"     "Connect"                          "Shift+C"      [Tools 2] ""       Always;
    Texture       "tool.texture"     "Texture"                          "Shift+A"      [Tools 3] ""       Always;
    Slice         "tool.cut"         "Cut"                              "Shift+X"      [Tools 3] ""       Always;
    FrameDoor     "tools.frame"      "Door with frame"                  "Ctrl+Shift+B" [Tools 4] ""       Map;
    PaintFacing   "tools.facing"     "Paint walls that match..."        "Ctrl+Shift+A" [Tools 4] ""       Chosen;
    AddPictures   "tools.pictures"   "Add your own pictures..."         ""             [Tools 4] "add"    Mod;
    Replace       "tools.replace"    "Replace a texture everywhere..."  ""             [Tools 4] "tex"    Map;
    Game          "tools.game"       "Folder of Zortch..."              ""             [Tools 4] ""       Always;
    Keys          "tools.keys"       "Keys..."                          ""             [Tools 4] ""       Always;

    FirstMap      "help.first"       "Make your first map..."           ""             [Help 0]  ""       Always;
    Tour          "help.tour"        "Chapters of the tour..."         ""             [Help 0]  ""       Always;
    TourWhere     "help.where"       "Where do I find ...?"            ""             [Help 0]  ""       Map;
    HelpKeys      "help.keys"        "Keys on one page"                 "F1"           [Help 0]  ""       Always;
    HelpScript    "help.script"      "Script functions"                 ""             [Help 0]  ""       Always;
    About         "help.about"       "About"                            ""             [Help 1]  ""       Always;

    MoreConnect   "pop.connect"      "Connect"                          ""             -         "links"  Chosen;
    OpenScript    "pop.script"       "Open its script"                  ""             -         "scr"    Chosen;
    Behind        "pop.behind"       "Choose what lies behind"          ""             -         ""       Chosen;
    Whole         "pop.whole"        "Choose the whole room"            ""             -         "whole"  Chosen;
    AlignWest     "align.west"       "West sides"                       ""             -         "al"     Chosen;
    AlignMiddle   "align.middle"     "Middles, west to east"            ""             -         "ac"     Chosen;
    AlignEast     "align.east"       "East sides"                       ""             -         "ar"     Chosen;
    AlignNorth    "align.north"      "North sides"                      ""             -         "at"     Chosen;
    AlignCentre   "align.centre"     "Middles, north to south"          ""             -         "ac"     Chosen;
    AlignSouth    "align.south"      "South sides"                      ""             -         "ab"     Chosen;
    AlignFloor    "align.floor"      "Floors"                           ""             -         "ab"     Chosen;
    AlignRoof     "align.roof"       "Tops"                             ""             -         "at"     Chosen;
    CornerAdd     "corner.add"       "Add a corner here"                ""             -         "corn"   Chosen;
    CornerTake    "corner.take"      "Take this corner out"             ""             -         "corn"   Chosen;
    ScriptName    "script.name"      "Name"                             ""             -         "ptr"    Script;
    ScriptPlace   "script.place"     "Place"                            ""             -         "aim"    Script;
    ScriptOut     "script.out"       "Open in another program"          ""             -         "out"    Script;
    ScriptWide    "script.wide"      "Whole width"                      ""             -         "wide"   Script;
}

pub fn of(id: Do) -> &'static Command {
    &ALL[id as usize]
}

pub fn named(word: &str) -> Option<&'static Command> {
    ALL.iter().find(|c| c.word == word)
}

pub fn at(tag: usize) -> Option<Do> {
    ALL.get(tag).map(|c| c.id)
}

pub fn silent(letter: u8, desk: &Desk) -> String {
    let letter = letter.to_ascii_uppercase() as char;
    let key = format!("Shift+{letter}");
    match ALL.iter().find(|c| desk.key(c.id) == key) {
        Some(c) => format!("{letter} alone does nothing. {key} is: {}.", c.name),
        None => format!("{letter} does nothing here. F1 shows all keys."),
    }
}

impl Command {
    pub fn keys(&self, desk: &Desk) -> Option<(u32, Mods)> {
        keys::read(desk.key(self.id))
    }

    pub fn can(&self, desk: &Desk) -> bool {
        let facts = &desk.facts;
        if self.id == Do::Group && facts.chosen < 2 {
            return false;
        }
        if self.id == Do::Whole && desk.doc.chosen_sides().is_empty() {
            return false;
        }
        if desk.theme == Theme::Classic && DOCKED.contains(&self.id) {
            return false;
        }
        if self.id == Do::Behind && desk.flat.behind.len() < 2 {
            return false;
        }
        match self.when {
            When::Always => true,
            When::Mod => facts.opened,
            When::Map => facts.map,
            When::Chosen => facts.chosen > 0 && desk.page == Page::Map,
            When::Undo => facts.undo.is_some(),
            When::Redo => facts.redo.is_some(),
            When::Copied => facts.copied && desk.page == Page::Map,
            When::Hidden => facts.hidden > 0 && desk.page == Page::Map,
            When::Script => desk.pane == Some(Pane::Script),
            When::Playing => desk.play.state != State::Rest,
        }
    }

    pub fn on(&self, desk: &Desk) -> bool {
        match self.id {
            Do::Grid => desk.grid.on,
            Do::Snap => desk.snaps() != Snap::Off,
            Do::SnapParts => desk.snaps() == Snap::Parts,
            Do::SnapBoth => desk.snaps() == Snap::Both,
            Do::Lock => desk.lock,
            Do::OnlyThings => desk.doc.only_things(),
            Do::Unlock => desk.doc.locked(),
            Do::FrameDoor => desk.tool == Tool::Door && desk.strip.frame,
            Do::Height => desk.doc.plane.is_some(),
            Do::Grid3 => desk.grid3,
            Do::Arrows => desk.arrows,
            Do::Dark => desk.dark,
            Do::One => desk.large.is_some() || !matches!(desk.windows.see, See::Split | See::Four),
            Do::Rules => desk.pane == Some(Pane::Script) && desk.script.rules,
            Do::Script => desk.pane == Some(Pane::Script) && !desk.script.rules,
            Do::Problems => desk.is_shown(Pane::Problems),
            Do::Log => desk.is_shown(Pane::Log),
            Do::Toolbox => desk.windows.toolbox,
            Do::Explorer => desk.windows.explorer,
            Do::Properties => desk.windows.properties,
            Do::Output => desk.is_shown(Pane::Log) && desk.windows.tab == 2,
            Do::StartPage => desk.windows.start,
            Do::Campaign => desk.page == Page::Campaign,
            Do::ScriptWide => desk.wide_script,
            Do::Move | Do::Spin | Do::Scale => {
                desk.tool == Tool::Select && handles::of(self.id) == Some(desk.strip.mode)
            }
            id => Tool::of(id) == Some(desk.tool),
        }
    }

    pub fn group(&self) -> &'static str {
        match (self.menu, self.word.split('.').next()) {
            (Some((menu, _)), _) => MENUS[menu as usize],
            (None, Some("align")) => "Line up",
            (None, Some("corner")) => "Corners",
            (None, Some("script")) => "Script",
            _ => "Right click",
        }
    }

    pub fn waits(&self, desk: &Desk) -> bool {
        handles::of(self.id).is_some() && !desk.ready
    }

    pub fn called(&self, theme: Theme) -> &'static str {
        match self.id {
            _ if theme == Theme::Classic => self.name,
            Do::Select => "Pointer",
            Do::Connect => "Connection",
            Do::Thing => "The last thing again",
            _ => self.name,
        }
    }

    pub fn title(&self, desk: &Desk) -> String {
        if self.id == Do::FirstMap && desk.tour.is_open(desk) {
            return "Go on with the tour".into();
        }
        if self.id == Do::FirstMap
            && let Some(words) = desk.tour.goes_on()
        {
            return words;
        }
        if self.id == Do::FirstMap && desk.tour.done {
            return "Start the tour again...".into();
        }
        if let Some(words) = sides::title_of(self.id, desk) {
            return words.into();
        }
        match (self.id, &desk.facts.undo, &desk.facts.redo) {
            (Do::Undo, Some(words), _) | (Do::Redo, _, Some(words)) if !words.is_empty() => {
                format!("{}: {words}", self.name)
            }
            _ => self.called(desk.theme).into(),
        }
    }

    pub fn row(&self, desk: &Desk) -> Row {
        Row {
            words: self.title(desk),
            key: desk.key(self.id).replace("Plus", "+"),
            icon: if desk.theme == Theme::Classic {
                self.icon
            } else {
                picture(self.id)
            },
            mark: self.on(desk) && Tool::of(self.id).is_none_or(|t| t == desk.tool),
            off: !self.can(desk),
            tag: self.id as usize,
            name: self.word,
            ..Row::default()
        }
    }
}

const RENAMED: [(&str, Do); 20] = [
    ("flip-across", Do::FlipAcross),
    ("flip-deep", Do::FlipDeep),
    ("find-a-tag", Do::FindTag),
    ("drop-selected-things", Do::DropThings),
    ("repeat-selection", Do::Repeat),
    ("snap-to-the-grid", Do::Snap),
    ("texture-lock", Do::Lock),
    ("lock-selected", Do::Freeze),
    ("lock-this-kind", Do::FreezeKind),
    ("pick-things-only", Do::OnlyThings),
    ("coloured-arrows", Do::Arrows),
    ("campaign-page-and-back", Do::Campaign),
    ("full-light", Do::FullLight),
    ("add-jump-nodes", Do::JumpNodes),
    ("numbers-of-the-map", Do::Numbers),
    ("take-height", Do::Height),
    ("take-height-on-grid", Do::SnapHeight),
    ("clear-work-height", Do::ClearHeight),
    ("paint-matching-faces", Do::PaintFacing),
    ("add-own-pictures", Do::AddPictures),
];

pub fn renamed(name: &str) -> Option<String> {
    let old = name.strip_prefix("popup.")?;
    let (_, id) = RENAMED.iter().find(|r| r.0 == old)?;
    Some(format!("popup.{}", of(*id).word))
}

const DOCKED: [Do; 6] = [
    Do::MapProperties,
    Do::Toolbox,
    Do::Explorer,
    Do::Properties,
    Do::Output,
    Do::StartPage,
];

const WINDOWS: [Do; 9] = [
    Do::Toolbox,
    Do::Explorer,
    Do::Properties,
    Do::Problems,
    Do::Log,
    Do::Output,
    Do::StartPage,
    Do::Rules,
    Do::Script,
];

pub fn shown(desk: &Desk) -> impl Iterator<Item = &'static Command> {
    let classic = desk.theme == Theme::Classic;
    ALL.iter().filter(move |c| match c.id {
        Do::Dark => classic,
        id => !classic || !DOCKED.contains(&id),
    })
}

fn listed(menu: Menu, desk: &Desk) -> Vec<(u8, &'static Command)> {
    let own = |c: &'static Command| Some((c.menu.filter(|m| m.0 == menu)?.1, c));
    let mut all: Vec<_> = shown(desk).filter_map(own).collect();
    if desk.theme == Theme::Classic {
        return all;
    }
    match menu {
        Menu::File => all.insert(1, (0, of(Do::NewMap))),
        Menu::Tools => all.retain(|c| c.1.id != Do::Thing),
        Menu::View => all.sort_by_key(|(group, c)| {
            let window = WINDOWS.iter().position(|id| *id == c.id);
            (window.is_none(), *group != 4, *group, window)
        }),
        _ => {}
    }
    all
}

pub fn picture(id: Do) -> &'static str {
    match id {
        Do::Cut => "scissors",
        Do::Copy => "copy",
        Do::Paste => "paste",
        Do::Delete => "bin",
        Do::NewMap => "t.new-map",
        Do::Freeze | Do::Unlock => "t.padlock",
        Do::Lock => "t.bricks",
        Do::Open => "t.folder",
        Do::Select => "ptr",
        Do::Room => "t.room",
        Do::Door | Do::FrameDoor => "t.door",
        Do::Block => "t.block",
        Do::Lift => "t.lift",
        Do::Slice => "t.cut",
        Do::Texture => "tex",
        Do::Light => "bulb",
        Do::Connect => "links",
        Do::Thing => "t.enemy",
        id => of(id).icon,
    }
}

pub fn rows(menu: Menu, desk: &Desk) -> Vec<Row> {
    let mut out: Vec<Row> = vec![];
    let mut group = 0;
    let classic = desk.theme == Theme::Classic;
    for (next, command) in listed(menu, desk) {
        if next != group && !out.is_empty() {
            out.push(Row::bar());
        }
        group = next;
        if command.id == Do::Larger && !classic {
            out.push(themes(desk));
        }
        out.push(command.row(desk));
        match command.id {
            Do::Open => out.push(recent(desk)),
            Do::PlayStart => out.extend([difficulty(desk), gifts(desk)]),
            Do::One if classic => out.push(layouts(desk)),
            Do::Dark => out.push(themes(desk)),
            _ => {}
        }
    }
    out
}

pub const RECENT: usize = 1000;
pub const LEVEL: usize = 2000;
pub const LAYOUT: usize = 3000;
pub const GIFT: usize = 4000;
pub const LOOK: usize = 5000;

fn under(words: &str, more: Vec<Row>) -> Row {
    Row {
        words: words.into(),
        off: more.is_empty(),
        more,
        ..Row::default()
    }
}

fn choices<'a>(words: impl Iterator<Item = &'a str>, on: usize, tag: usize) -> Vec<Row> {
    let row = |(i, words)| Row {
        mark: i == on,
        ..Row::new(words, tag + i)
    };
    words.enumerate().map(row).collect()
}

fn recent(desk: &Desk) -> Row {
    let paths: Vec<String> = desk
        .recent
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    under(
        "Recent",
        choices(paths.iter().map(String::as_str), usize::MAX, RECENT),
    )
}

pub fn difficulty(desk: &Desk) -> Row {
    under(
        "Difficulty",
        choices(LEVELS.into_iter(), desk.play.level, LEVEL),
    )
}

pub fn gifts(desk: &Desk) -> Row {
    let row = |(i, gift): (usize, &(&str, _))| Row {
        mark: desk.play.gifts[i],
        ..Row::new(gift.0, GIFT + i)
    };
    under("Play with", GIFTS.iter().enumerate().map(row).collect())
}

fn layouts(desk: &Desk) -> Row {
    let on = LAYOUTS.iter().position(|l| l.0 == desk.layout).unwrap_or(0);
    under(
        "Layout of the views",
        choices(LAYOUTS.iter().map(|l| l.1), on, LAYOUT),
    )
}

fn themes(desk: &Desk) -> Row {
    let row = |(i, theme): (usize, Theme)| Row {
        mark: theme == desk.theme,
        name: theme.word(),
        ..Row::new(theme.told(), LOOK + i)
    };
    let all = Theme::ALL.into_iter().enumerate();
    under("Look", all.map(row).collect())
}

pub fn aligns(desk: &Desk) -> Row {
    let all = [
        Do::AlignWest,
        Do::AlignMiddle,
        Do::AlignEast,
        Do::AlignNorth,
        Do::AlignCentre,
        Do::AlignSouth,
        Do::AlignFloor,
        Do::AlignRoof,
    ];
    let mut row = under("Line up", some(&all, desk));
    row.off = desk.doc.chosen().len() < 2;
    row
}

pub fn some(all: &[Do], desk: &Desk) -> Vec<Row> {
    all.iter().map(|id| of(*id).row(desk)).collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_command_has_its_own_word_and_key() {
        let (mut words, mut keys) = (HashSet::new(), HashSet::new());
        for (i, command) in ALL.iter().enumerate() {
            assert_eq!(command.id as usize, i);
            assert!(words.insert(command.word), "{}", command.word);
            if !command.key.is_empty() {
                assert!(keys::read(command.key).is_some(), "{}", command.key);
                assert!(keys.insert(command.key), "{}", command.key);
            }
        }
    }

    #[test]
    fn a_letter_without_a_command_names_the_nearest_one() {
        let desk = Desk::default();
        assert_eq!(
            silent(b'b', &desk),
            "B alone does nothing. Shift+B is: Block."
        );
        assert_eq!(
            silent(b'j', &desk),
            "J does nothing here. F1 shows all keys."
        );
    }

    #[test]
    fn help_offers_the_tour_again_to_who_has_seen_it() {
        let mut desk = Desk::default();
        assert_eq!(of(Do::FirstMap).title(&desk), "Make your first map...");
        desk.tour.done = true;
        assert_eq!(of(Do::FirstMap).title(&desk), "Start the tour again...");
    }

    #[test]
    fn the_menus_hold_every_command_once_in_whole_groups() {
        let mut desk = Desk {
            theme: Theme::Sandstone,
            ..Desk::default()
        };
        let menus = [
            Menu::File,
            Menu::Edit,
            Menu::View,
            Menu::Map,
            Menu::Tools,
            Menu::Help,
        ];
        let mut seen = HashSet::new();
        for menu in menus {
            for row in rows(menu, &desk) {
                let twice = menu == Menu::File && row.tag == Do::NewMap as usize;
                if !row.bar
                    && !twice
                    && ALL.len() > row.tag
                    && row.more.is_empty()
                    && row.words != "Recent"
                {
                    assert!(seen.insert(row.tag), "{}", row.words);
                }
            }
            let groups: Vec<u8> = ALL
                .iter()
                .filter_map(|c| c.menu.filter(|m| m.0 == menu).map(|m| m.1))
                .collect();
            assert!(groups.is_sorted(), "{menu:?}");
        }
        let listed = ALL.iter().filter(|c| c.menu.is_some()).count();
        assert_eq!(seen.len(), listed - 2);
        let view = rows(Menu::View, &desk);
        let first: Vec<_> = view.iter().take(11).map(|r| r.words.as_str()).collect();
        assert_eq!(first[..3], ["Toolbox", "Map Explorer", "Properties"]);
        assert_eq!(first[7..9], ["Rules", "Script"]);
        assert!(view[9].bar && first[10] == "Look", "{first:?}");
        assert_eq!(rows(Menu::File, &desk)[1].words, "New map...");
        desk.theme = Theme::Classic;
        let classic = rows(Menu::View, &desk);
        assert!(!classic.iter().any(|r| r.words == "Toolbox"));
        assert!(
            !rows(Menu::Map, &desk)
                .iter()
                .any(|r| r.tag == Do::MapProperties as usize)
        );
    }

    #[test]
    fn nothing_that_needs_a_map_is_possible_without_one() {
        let desk = Desk::default();
        for word in [
            "file.save",
            "map.properties",
            "edit.undo",
            "edit.copy",
            "view.hide",
            "map.play",
            "map.numbers",
        ] {
            assert!(!named(word).unwrap().can(&desk), "{word}");
        }
        assert!(named("file.open").unwrap().can(&desk));
    }
}
