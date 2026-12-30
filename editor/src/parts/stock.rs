mod listen;
use crate::desk::Desk;
use crate::keys::{ENTER, PAD_ENTER};
use crate::paint::{Area, area};
use crate::ui::{Field, List, Sheet, Ui, slug};
use crate::window::Waker;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::thread;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Names {
    Sounds,
    Music,
    Skies,
}

type Three = [BTreeSet<String>; 3];

#[derive(Default)]
pub struct Stock {
    game: Three,
    version: u64,
    own: Three,
    asked: Option<PathBuf>,
    waits: Option<Receiver<Three>>,
    find: String,
    player: listen::Player,
}

fn kind_of(path: &str) -> Option<(usize, &str)> {
    let mut parts = path.rsplit('/');
    let file = parts.next()?;
    let name = file.rsplit_once('.').map_or(file, |f| f.0);
    match (parts.next(), parts.next()) {
        (Some("sound" | "sound_glob" | "sound_dyn"), _) => Some((0, name)),
        (Some("bgm"), _) => Some((1, name)),
        (Some(sky), Some("sky")) => Some((2, sky)),
        _ => None,
    }
}

fn own(desk: &Desk) -> Three {
    let mut out = Three::default();
    for file in desk.skins.library.files.names() {
        if let Some((at, name)) = kind_of(file) {
            out[at].insert(name.into());
        }
    }
    for file in &desk.skins.library.files.local {
        if let Some(name) = file
            .strip_prefix("music/")
            .and_then(|f| f.strip_suffix(".ogg"))
            && !name.contains('/')
        {
            out[1].insert(format!("@music/{name}"));
        }
        if let Some((sky, _)) = file.strip_prefix("sky/").and_then(|f| f.split_once('/')) {
            out[2].insert(format!("@sky/{sky}"));
        }
    }
    out
}

pub fn tick(desk: &mut Desk) {
    if desk.column.stock.version != desk.skins.library.version {
        refresh(desk);
    }
    if let Some(why) = desk.column.stock.player.tick() {
        desk.say(&why)
    }
    if let Some(found) = desk.column.stock.waits.as_ref().map(Receiver::try_recv) {
        match found {
            Ok(found) => {
                desk.column.stock.game = found;
                desk.column.stock.waits = None;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(_) => desk.column.stock.waits = None,
        }
    }
}

fn refresh(desk: &mut Desk) {
    desk.column.stock.own = own(desk);
    desk.column.stock.version = desk.skins.library.version;
}

fn asks(desk: &mut Desk) {
    refresh(desk);
    let stock = &mut desk.column.stock;
    if stock.asked == desk.game {
        return;
    }
    stock.asked.clone_from(&desk.game);
    let Some(game) = desk.game.clone() else {
        return;
    };
    let (to, from) = channel();
    stock.waits = Some(from);
    thread::spawn(move || {
        let mut out = Three::default();
        let _ = nxmap::stock_files(&game, |path, _| {
            if let Some((at, name)) = kind_of(path) {
                out[at].insert(name.to_owned());
            }
        });
        let _ = to.send(out);
        Waker.wake();
    });
}

#[derive(Clone, Copy)]
pub struct Ask<'a> {
    pub sheet: &'a str,
    pub label: &'a str,
    pub names: Names,
    pub now: &'a str,
    pub usual: &'a str,
    pub changed: bool,
}

pub fn row(sheet: &mut Sheet, ask: &Ask, desk: &mut Desk) -> Option<String> {
    let &Ask {
        sheet: name,
        label,
        now,
        usual,
        changed,
        ..
    } = ask;
    let look = sheet.look();
    let line = sheet.row(label, 1, changed);
    let key = format!("{name}.{}", slug(label));
    let panel = format!("{key}.names");
    let touch = sheet.ui.touch(&key, line);
    let (words, tint) = if now.is_empty() {
        (usual, look.dim)
    } else {
        (now, look.ink)
    };
    let text = area(line.x + 4.0, line.y + 1.0, line.w - 22.0, 16.0);
    sheet.ui.say_in(text, words, tint);
    sheet
        .ui
        .arrow_down(line.x + line.w - 13.0, line.y + 7.0, look.edge);
    if touch.over {
        sheet.ui.paint.frame(line, look.on_line);
    }
    if touch.click {
        asks(desk);
        desk.column.stock.find.clear();
        sheet.ui.open_panel(&panel, line);
        sheet.ui.focus(&format!("{panel}.find"));
    }
    let mut out = None;
    sheet.ui.panel(&panel, [224.0, 300.0], |ui, room| {
        out = list(ui, &panel, room, ask, desk);
    });
    if out.is_some() {
        sheet.ui.close(&panel);
        sheet.ui.again();
    }
    out
}

fn list(ui: &mut Ui, name: &str, mut room: Area, ask: &Ask, desk: &mut Desk) -> Option<String> {
    let &Ask {
        names, now, usual, ..
    } = ask;
    let look = ui.look();
    let stock = &mut desk.column.stock;
    let style = Field {
        hint: "find, or type a name",
        icon: "look",
        live: true,
        ..Field::default()
    };
    let key = format!("{name}.find");
    let entered = ui.pressed_in(&key, &[ENTER, PAD_ENTER]);
    let typed = ui.field(&key, room.top(20.0), &stock.find.clone(), &style);
    if let Some(words) = typed {
        stock.find = words;
    }
    room.top(6.0);
    let find = stock.find.trim().to_lowercase();
    let at = names as usize;
    let all: Vec<String> = stock.own[at]
        .iter()
        .chain(stock.game[at].difference(&stock.own[at]))
        .filter(|n| {
            (names != Names::Skies || n.as_str() != usual) && n.to_lowercase().contains(&find)
        })
        .cloned()
        .collect();
    let extra = usize::from(!usual.is_empty() && find.is_empty());
    let odd = !find.is_empty() && !all.contains(&find);
    let count = all.len() + extra + usize::from(odd);
    if stock.waits.is_some() && all.is_empty() {
        ui.say([room.x, room.y + 4.0], "Reading the names", look.dim);
        return None;
    }
    let shown = |i: usize| -> &str {
        match i.checked_sub(extra) {
            None => usual,
            Some(i) => all.get(i).map_or(find.as_str(), String::as_str),
        }
    };
    let skies = names == Names::Skies;
    let rows = List {
        high: if skies { 40.0 } else { 18.0 },
        count,
        chosen: (0..count).find(|i| shown(*i) == now),
        lined: false,
    };
    ui.paint.fill(room, look.field);
    let pick = ui.list(&format!("{name}.list"), room, &rows, |ui, i, line, _| {
        let words = shown(i);
        let mut line = line;
        if names == Names::Sounds && i >= extra && i < extra + all.len() {
            let button = line.left(24.);
            ui.say([button.x + 6., button.y + 1.], ">", look.ink);
            ui.hint(
                &format!("{name}.play.{i}"),
                button,
                "Play this sound",
                "",
                crate::ui::Side::Below,
            );
            if ui.places.is_some() {
                ui.name(&format!("{name}.play.{}", slug(words)), button);
            }
        }
        if skies {
            let box_ = line.left(40.0).shrink(2.0);
            if let Some(tile) = desk.skins.tile(&format!("sky:{words}")) {
                ui.paint.image(tile, box_, [0.0, 0.0, 1.0, 1.0]);
            }
        }
        let line = area(
            line.x + 5.0,
            line.y + (line.h - 16.0) / 2.0,
            line.w - 8.0,
            16.0,
        );
        if odd && i + 1 == count {
            ui.say_in(line, &format!("Use {words}"), look.dim);
        } else {
            ui.say_in(line, words, look.ink);
        }
    });
    if let Some(p) = &pick
        && names == Names::Sounds
        && p.x.is_some_and(|x| x < 24.)
        && p.row >= extra
        && p.row < extra + all.len()
    {
        stock.player.ask(
            desk.game.clone(),
            desk.skins.library.files.clone(),
            shown(p.row),
        );
        return None;
    }
    let row = pick
        .map(|p| p.row)
        .or((entered && count > 0).then_some(0))?;
    Some(if row < extra {
        String::new()
    } else {
        shown(row).to_owned()
    })
}

#[test]
fn an_open_list_picks_up_new_music() {
    let mut desk = Desk::default();
    asks(&mut desk);
    let mut files = crate::view::assets::Sources::default();
    files.local.push("music/change.ogg".into());
    desk.skins.library.files = files.into();
    desk.skins.library.version += 1;
    tick(&mut desk);
    assert!(desk.column.stock.own[1].contains("@music/change"));
}
