use super::grips::Around;
use super::magnet;
use super::pull::Spin;
use crate::commands::Do;
use crate::desk::Desk;
use crate::plan::size::{self, Limits};
use crate::plan::{Place, kinds, near, rows};
use crate::view;
use serde_json::Value;
use std::cell::RefCell;
use std::sync::Arc;

type Row = (&'static str, Value);

#[derive(Default)]
pub struct Draft {
    pub more: Vec<Row>,
    pub around: RefCell<Around>,
    pub spin: Option<Spin>,
    map: Option<String>,
    shown: Option<(Arc<Value>, Vec<Row>)>,
}

pub fn noun(list: &str, row: &Value) -> String {
    match list {
        "movers" => kinds::kind_words("movers", rows::word(row, "kind")).to_lowercase(),
        "corridors" => "opening".into(),
        "stairs" => "stairs".into(),
        list => list.trim_end_matches('s').into(),
    }
}

pub fn takes(id: Do, desk: &mut Desk) -> bool {
    match id {
        Do::Undo | Do::Delete => drop(desk),
        Do::Redo | Do::Paste | Do::SameKind | Do::Group | Do::Ungroup => return true,
        Do::Copy
        | Do::Cut
        | Do::Hide
        | Do::HideRest
        | Do::Freeze
        | Do::FreezeKind
        | Do::Save
        | Do::SaveCopy
        | Do::MakeZip => {
            keep(desk);
            return false;
        }
        Do::Play | Do::PlayStart | Do::PlayCampaign => {
            keep(desk);
            return false;
        }
        Do::Go => {
            if let Some(limits) = limits(desk) {
                view::fit(desk, limits, true);
                let inside = list(desk) == Some("rooms");
                view::look_at(desk, limits, inside);
            }
        }
        _ => return false,
    }
    true
}

pub fn is_on(desk: &Desk) -> bool {
    desk.column.fresh.is_some()
}

pub fn list(desk: &Desk) -> Option<&'static str> {
    desk.column.fresh.as_ref().map(|f| f.0.list)
}

pub fn row(desk: &Desk) -> Option<&Value> {
    desk.column.fresh.as_ref().map(|f| &f.1)
}

pub fn limits(desk: &Desk) -> Option<Limits> {
    let (place, row) = desk.column.fresh.as_ref()?;
    size::limits(place.list, row)
}

pub fn begin(desk: &mut Desk, list: &'static str, row: Value) {
    if !desk.doc.chosen().is_empty() || !desk.doc.chosen_sides().is_empty() {
        desk.doc.choose(&[]);
    }
    desk.draft.map = desk.doc.map().map(str::to_owned);
    desk.say("Enter keeps it, Esc drops it.");
    desk.column.fresh = Some((rows::next(desk.doc.kept(), list), row));
}

pub fn warns(desk: &mut Desk) {
    let Some((min, max)) = limits(desk) else {
        return;
    };
    let near = near::rooms(desk.doc.kept());
    let touches = |r: &near::Room| (0..3).all(|i| r.limits.0[i] < max[i] && r.limits.1[i] > min[i]);
    if !near.iter().any(touches) {
        desk.say("This lies outside every room, so it would not be there in the game.");
    }
}

pub fn drop(desk: &mut Desk) {
    magnet::clear(desk);
    if desk.column.fresh.take().is_some() || desk.draft.shown.is_some() {
        desk.draft = Draft::default();
        desk.doc.drop_sketch();
        desk.say("");
    }
}

fn add(plan: &mut Value, all: &[Row]) -> Vec<Place> {
    let put = |(list, row): &Row| rows::add(plan, list, row.clone());
    all.iter().filter_map(put).collect()
}

pub fn show(desk: &mut Desk) {
    if desk.draft.map.as_deref() != desk.doc.map() {
        desk.column.fresh = None;
    }
    let kept = desk.doc.kept().clone();
    let Some((place, row)) = &mut desk.column.fresh else {
        if desk.draft.shown.is_some() {
            drop(desk);
        }
        return;
    };
    *place = rows::next(&kept, place.list);
    let mut all = vec![(place.list, row.clone())];
    all.extend(desk.draft.more.iter().cloned());
    let same = |(was, rows): &(Arc<Value>, Vec<Row>)| Arc::ptr_eq(was, &kept) && *rows == all;
    if desk.doc.is_sketch() && desk.draft.shown.as_ref().is_some_and(same) {
        return;
    }
    let mut places: Vec<Place> = vec![];
    for (list, _) in &all {
        let count = places.iter().filter(|p| p.list == *list).count();
        let next = rows::next(&kept, list).index.unwrap_or(0);
        places.push(Place::row(list, next + count));
    }
    desk.doc.sketch(&places, |plan| {
        add(plan, &all);
    });
    desk.draft.shown = Some((kept, all));
}

pub fn keep(desk: &mut Desk) {
    let Some((place, row)) = desk.column.fresh.take() else {
        return;
    };
    let mut all = vec![(place.list, row)];
    all.append(&mut desk.draft.more);
    desk.draft = Draft::default();
    let what = noun(place.list, &all[0].1);
    let room = size::limits(place.list, &all[0].1).filter(|_| place.list == "rooms");
    let first = near::rooms(desk.doc.kept()).is_empty();
    let new = desk
        .doc
        .change(&format!("New {what}"), |plan| add(plan, &all));
    desk.doc.choose(&new[..new.len().min(1)]);
    desk.put = desk.doc.picks();
    if let Some(room) = room.filter(|_| first) {
        view::look_at(desk, room, true);
    }
    let lit = all.iter().any(|(list, _)| *list == "lights") && place.list != "lights";
    let doors = match new.len().saturating_sub(1 + usize::from(lit)) {
        0 => String::new(),
        1 => "a door".to_owned(),
        n => format!("{n} doors"),
    };
    let more = match (doors.as_str(), lit) {
        ("", false) => String::new(),
        ("", true) => " with a light".to_owned(),
        (doors, false) => format!(" with {doors}"),
        (doors, true) => format!(" with {doors} and a light"),
    };
    desk.say(&format!("New {what}{more}. Undo takes it away again."));
}
