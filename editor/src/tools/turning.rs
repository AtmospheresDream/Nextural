use super::grips;
use crate::commands::Do;
use crate::desk::Desk;
use crate::plan::corners::{self, Spot};
use crate::plan::near;
use crate::plan::size::{self, Limits};
use crate::plan::turn::{self, How};
use crate::plan::{Place, rows};
use serde_json::json;

fn round(plan: &serde_json::Value, all: &[Place], limits: Limits) -> [f64; 2] {
    let at = match all {
        [one] => rows::row(plan, one).and_then(|r| size::point(r, "at")),
        _ => None,
    };
    let [x, _, z] = at.unwrap_or_else(|| size::middle(limits));
    [x, z]
}

fn turns(how: How, what: &str, desk: &mut Desk) {
    let Some(target) = grips::target(desk) else {
        return;
    };
    let slip = if matches!(how, How::Turn(_)) && target.sized {
        grips::settle(target.limits, desk)
    } else {
        [0.0; 3]
    };
    if let Some((place, row)) = &mut desk.column.fresh {
        let mut small = json!({ place.list: [row.take()] });
        let all = [Place::row(place.list, 0)];
        let about = round(&small, &all, target.limits);
        turn::turn(&mut small, &all, about, how);
        rows::shift_all(&mut small, &all, slip, desk.lock);
        *row = small[place.list][0].take();
        return;
    }
    let all = target.places;
    if all.iter().all(rows::is_way) {
        desk.say("A door turns with its rooms.");
        return;
    }
    let about = round(desk.doc.kept(), &all, target.limits);
    let all = desk.doc.with_inside(&all, &[]);
    let words = super::select::words(desk, what);
    let lock = desk.lock;
    let was = desk.doc.kept().clone();
    desk.doc.change(&words, |plan| {
        turn::turn(plan, &all, about, how);
        rows::shift_all(plan, &all, slip, lock);
    });
    if was == *desk.doc.kept() {
        desk.say("It looks the same this way round.");
    } else {
        desk.say(&words);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum To {
    Low,
    Middle,
    High,
}

fn lines_up(axis: usize, to: To, words: &str, desk: &mut Desk) {
    let all: Vec<(Place, Limits)> = desk
        .doc
        .chosen()
        .iter()
        .filter(|p| !rows::is_way(p))
        .filter_map(|p| Some((*p, grips::limits_of(desk, p)?.0)))
        .collect();
    let Some((_, main)) = all.last().copied().filter(|_| all.len() > 1) else {
        desk.say("Choose two or more things. They line up with the one chosen last.");
        return;
    };
    let spot = |(min, max): Limits| match to {
        To::Low => min[axis],
        To::Middle => f64::midpoint(min[axis], max[axis]),
        To::High => max[axis],
    };
    let lock = desk.lock;
    let but: Vec<Place> = all.iter().map(|a| a.0).collect();
    let along = |p: &Place| desk.doc.with_inside(&[*p], &but);
    let along: Vec<Vec<Place>> = but.iter().map(along).collect();
    let moved = desk.doc.change(words, |plan| {
        let mut count = 0;
        for ((_, own), places) in all.iter().zip(&along) {
            let mut by = [0.0; 3];
            by[axis] = spot(main) - spot(*own);
            if by[axis] != 0.0 {
                rows::shift_all(plan, places, by, lock);
                count += 1;
            }
        }
        count
    });
    desk.say(&format!("{words}: {moved} moved"));
}

pub fn corner_near(desk: &Desk) -> Option<(Place, Spot)> {
    let (at, reach) = desk.flat.spot?;
    let sides = super::sides::places(desk);
    let [place] = [desk.doc.chosen(), &sides].concat()[..] else {
        return None;
    };
    let place = &place;
    let row = desk.doc.row(place)?;
    let spot = corners::near(place.list, row, at, reach)?;
    let can = match spot {
        Spot::Corner(_) => corners::can_take(place.list, row),
        Spot::Wall(..) => corners::can_add(place.list, row),
    };
    can.then_some((*place, spot))
}

fn corner(desk: &mut Desk) {
    let Some((place, spot)) = corner_near(desk) else {
        desk.say("Click with the right button on a wall or a corner in the Top view.");
        return;
    };
    let words = match spot {
        Spot::Corner(_) => "Take a corner out",
        Spot::Wall(..) => "Add a corner",
    };
    let at = match spot {
        Spot::Wall(_, at) => at.map(|v| desk.snapped(v)),
        Spot::Corner(_) => [0.0; 2],
    };
    let pins = near::pins(desk.doc.kept(), &[place]);
    desk.doc.change(words, |plan| {
        if let Some(row) = rows::row_mut(plan, &place) {
            match spot {
                Spot::Corner(i) => corners::take(place.list, row, i),
                Spot::Wall(i, _) => corners::add(place.list, row, i, at).is_some(),
            };
        }
        near::pin(plan, &pins);
    });
    desk.doc.choose(&[place]);
    desk.say(match spot {
        Spot::Corner(_) => "The corner is gone. Undo brings it back.",
        Spot::Wall(..) => "Drag the new corner where you want it.",
    });
}

pub fn order(id: Do, desk: &mut Desk) -> bool {
    match id {
        Do::Turn => turns(How::Turn(-90.0), "Turn", desk),
        Do::FlipAcross => turns(How::Across, "Flip", desk),
        Do::FlipDeep => turns(How::Deep, "Flip", desk),
        Do::CornerAdd | Do::CornerTake => corner(desk),
        Do::AlignWest => lines_up(0, To::Low, "Line up west sides", desk),
        Do::AlignMiddle => lines_up(0, To::Middle, "Line up middles, west to east", desk),
        Do::AlignEast => lines_up(0, To::High, "Line up east sides", desk),
        Do::AlignNorth => lines_up(2, To::Low, "Line up north sides", desk),
        Do::AlignCentre => lines_up(2, To::Middle, "Line up middles, north to south", desk),
        Do::AlignSouth => lines_up(2, To::High, "Line up south sides", desk),
        Do::AlignFloor => lines_up(1, To::Low, "Line up floors", desk),
        Do::AlignRoof => lines_up(1, To::High, "Line up tops", desk),
        _ => return false,
    }
    true
}
