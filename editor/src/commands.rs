use crate::desk::{Desk, LAYOUTS, Page, Pane, Tool};
use crate::keys::{self, Mods};
use crate::parts::play::{GIFTS, LEVELS, State};
use crate::tools::{handles, magnet::Snap};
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
    FlipAcross    "edit.flip-across" "Flip across"                      "Ctrl+L"       [Edit 2]  "flipx"  Chosen;
    FlipDeep      "edit.flip-deep"   "Flip deep"                        "Ctrl+I"       [Edit 2]  "flipz"  Chosen;
    Group         "edit.group"       "Group"                            "Ctrl+G"       [Edit 3]  ""       Chosen;
    Ungroup       "edit.ungroup"     "Ungroup"                          "Ctrl+U"       [Edit 3]  ""       Chosen;
    SameKind      "edit.same"        "Choose all of the same kind"      ""             [Edit 3]  ""       Chosen;
    Find          "edit.find"        "Find by name..."                  "Ctrl+F"       [Edit 3]  "look"   Map;

    FindTag       "edit.find-tag"    "Find a tag..."                    "Ctrl+Shift+F" [Edit 3]  "look"   Map;
    DropThings    "edit.drop"        "Drop selected things..."          "Ctrl+D"       [Edit 4]  ""       Chosen;
    Repeat        "edit.repeat"      "Repeat selection..."              "Ctrl+Shift+D" [Edit 4]  ""       Chosen;

    Grid          "view.grid"        "Grid"                             "Shift+G"      [View 0]  "grid"   Always;
    Snap          "view.snap"        "Snapping"                         "Shift+W"      [View 0]  "snap"   Always;
    SnapParts     "view.snap-parts"  "Snap to parts"                    ""             [View 0]  ""       Always;
    SnapBoth      "view.snap-both"   "Snap to parts and grid"           ""             [View 0]  ""       Always;
    Finer         "view.finer"       "Smaller grid"                     "["            [View 0]  ""       Always;
    Coarser       "view.coarser"     "Larger grid"                      "]"            [View 0]  ""       Always;
    Lock          "view.lock"        "Texture lock"                     "Shift+K"      [View 0]  "lock"   Always;
    Go            "view.go"          "Go to the selected"               "Ctrl+E"       [View 1]  "mid"    Chosen;
    FitMap        "view.fit-map"     "Show the whole map"               "Ctrl+Shift+E" [View 1]  ""       Map;
    Hide          "view.hide"        "Hide the selected"                "H"            [View 1]  "hide"   Chosen;
    HideRest      "view.hide-rest"   "Hide the rest"                    "Ctrl+H"       [View 1]  "rest"   Chosen;
    ShowAll       "view.show-all"    "Show all"                         "U"            [View 1]  "all"    Hidden;
    Freeze        "view.freeze"      "Lock selected"                    "K"            [View 1]  "lock"   Chosen;
    FreezeKind    "view.freeze-kind" "Lock this kind"                   "Ctrl+K"       [View 1]  ""       Chosen;
    OnlyThings    "view.things"      "Pick things only"                 "Shift+T"      [View 1]  ""       Map;
    Unlock        "view.unlock"      "Unlock all"                       "Alt+K"        [View 1]  "lock"   Map;
    One           "view.one"         "One view large, and back"         "Shift+Z"      [View 2]  "one"    Always;
    Grid3         "view.grid-3d"     "Grid in 3D"                       ""             [View 2]  "grid3"  Always;
    Arrows        "view.arrows"      "Handles"                          ""             [View 2]  "giz"    Always;
    Script        "view.script"      "Script"                           "F4"           [View 3]  "scr"    Always;
    Problems      "view.problems"    "Problems"                         "F7"           [View 3]  "err"    Always;
    Log           "view.log"         "Log of the last run"              "F8"           [View 3]  "note"   Always;
    Dark          "view.dark"        "Dark colours"                     ""             [View 4]  ""       Always;
    Larger        "view.larger"      "Larger letters"                   "Ctrl+Plus"    [View 4]  ""       Always;
    Smaller       "view.smaller"     "Smaller letters"                  "Ctrl+-"       [View 4]  ""       Always;
    Reset         "view.reset"       "Reset the window"                 ""             [View 4]  ""       Always;

    Campaign      "map.campaign"     "Campaign page, and back"          "Ctrl+M"       [Map 0]   "camp"   Always;
    NewMap        "map.new"          "New map..."                       ""             [Map 0]   ""       Mod;
    CheckAll      "map.check-all"    "Check all maps"                   ""             [Map 1]   ""       Mod;
    FullLight     "map.light"        "Full light"                       ""             [Map 1]   "bulb"   Map;
    JumpNodes     "map.jump-nodes"   "Add jump nodes"                   ""             [Map 1]   ""       Map;
    Numbers       "map.numbers"      "Numbers of the map..."            ""             [Map 1]   "num"    Map;
    GoTo          "map.go-to"        "Go to a place..."                 ""             [Map 1]   ""       Map;
    Height        "map.height"       "Take height"                      "Y"            [Map 1]   "aim"    Map;
    SnapHeight    "map.snap-height"  "Take height on grid"              "Shift+Y"      [Map 1]   ""       Map;
    ClearHeight   "map.clear-height" "Clear work height"                "Alt+Y"        [Map 1]   ""       Map;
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
    PaintFacing   "tools.facing"     "Paint matching faces..."          "Ctrl+Shift+A" [Tools 4] ""       Chosen;
    AddPictures   "tools.pictures"   "Add own pictures..."              ""             [Tools 4] "add"    Mod;
    Replace       "tools.replace"    "Replace a texture everywhere..."  ""             [Tools 4] "tex"    Map;
    Game          "tools.game"       "Folder of Zortch..."              ""             [Tools 4] ""       Always;
    Keys          "tools.keys"       "Keys..."                          ""             [Tools 4] ""       Always;

    HelpKeys      "help.keys"        "Keys on one page"                 "F1"           [Help 0]  ""       Always;
    HelpScript    "help.script"      "Script functions"                 ""             [Help 0]  ""       Always;
    About         "help.about"       "About"                            ""             [Help 1]  ""       Always;

    MoreConnect   "pop.connect"      "Connect"                          ""             -         "links"  Chosen;
    OpenScript    "pop.script"       "Open its script"                  ""             -         "scr"    Chosen;
    AlignWest     "align.west"       "West sides"                       ""             -         "al"     Chosen;
    AlignMiddle   "align.middle"     "Middles across"                   ""             -         "ac"     Chosen;
    AlignEast     "align.east"       "East sides"                       ""             -         "ar"     Chosen;
    AlignNorth    "align.north"      "North sides"                      ""             -         "at"     Chosen;
    AlignCentre   "align.centre"     "Middles deep"                     ""             -         "ac"     Chosen;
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

impl Command {
    pub fn keys(&self, desk: &Desk) -> Option<(u32, Mods)> {
        keys::read(desk.key(self.id))
    }

    pub fn can(&self, desk: &Desk) -> bool {
        let facts = &desk.facts;
        if self.id == Do::Group && facts.chosen < 2 {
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
            Do::One => desk.large.is_some(),
            Do::Script => desk.pane == Some(Pane::Script),
            Do::Problems => desk.pane == Some(Pane::Problems),
            Do::Log => desk.pane == Some(Pane::Log),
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

    pub fn title(&self, desk: &Desk) -> String {
        match (self.id, &desk.facts.undo, &desk.facts.redo) {
            (Do::Undo, Some(words), _) | (Do::Redo, _, Some(words)) if !words.is_empty() => {
                format!("{}: {words}", self.name)
            }
            _ => self.name.into(),
        }
    }

    pub fn row(&self, desk: &Desk) -> Row {
        Row {
            words: self.title(desk),
            key: desk.key(self.id).replace("Plus", "+"),
            icon: self.icon,
            mark: self.on(desk) && Tool::of(self.id).is_none_or(|t| t == desk.tool),
            off: !self.can(desk),
            tag: self.id as usize,
            ..Row::default()
        }
    }
}

pub fn rows(menu: Menu, desk: &Desk) -> Vec<Row> {
    let mut out: Vec<Row> = vec![];
    let mut group = 0;
    for command in ALL {
        let Some((_, next)) = command.menu.filter(|m| m.0 == menu) else {
            continue;
        };
        if next != group && !out.is_empty() {
            out.push(Row::bar());
        }
        group = next;
        out.push(command.row(desk));
        match command.id {
            Do::Open => out.push(recent(desk)),
            Do::PlayStart => out.extend([difficulty(desk), gifts(desk)]),
            Do::One => out.push(layouts(desk)),
            _ => {}
        }
    }
    out
}

pub const RECENT: usize = 1000;
pub const LEVEL: usize = 2000;
pub const LAYOUT: usize = 3000;
pub const GIFT: usize = 4000;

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
    fn the_menus_hold_every_command_once_in_whole_groups() {
        let desk = Desk::default();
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
                if !row.bar && ALL.len() > row.tag && row.more.is_empty() && row.words != "Recent" {
                    assert!(seen.insert(row.tag), "{}", row.words);
                }
            }
            let groups: Vec<u8> = ALL
                .iter()
                .filter_map(|c| c.menu.filter(|m| m.0 == menu).map(|m| m.1))
                .collect();
            assert!(groups.is_sorted(), "{menu:?}");
        }
        assert_eq!(seen.len(), ALL.iter().filter(|c| c.menu.is_some()).count());
    }

    #[test]
    fn nothing_that_needs_a_map_is_possible_without_one() {
        let desk = Desk::default();
        for word in [
            "file.save",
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
