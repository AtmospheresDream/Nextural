use super::{Space, space_line};
use crate::commands::Do;
use crate::desk::{Desk, Kind};
use crate::keys;
use crate::look::{thin, view as colour};
use crate::plan::rows;
use crate::ui::{Touch, Ui};
use crate::view::{Flat, pick};

type Point = [f64; 3];

#[derive(Clone, Copy)]
enum Source {
    Point(Point),
    Ray(Point, Point),
}

#[derive(Default)]
pub struct Height {
    under: Option<Source>,
    waiting: Option<bool>,
}

fn sample(desk: &Desk, source: Source, snap: bool) -> Option<Point> {
    let mut at = match source {
        Source::Point(at) => at,
        Source::Ray(from, ray) => {
            pick::support(&desk.live.shape.geometry, from, ray, pick::Target::Visible)?.at
        }
    };
    let step = if snap {
        f64::from(desk.grid.size)
    } else {
        0.001
    };
    at[1] = (at[1] / step).round() * step;
    Some(at)
}

fn take(desk: &mut Desk, source: Source, snap: bool) {
    if let Some(at) = sample(desk, source, snap) {
        desk.doc.plane = Some(at);
        desk.height.waiting = None;
        desk.say(&format!(
            "New pieces start at height {}. Draw in Top. {} ends that.",
            rows::number(at[1]),
            desk.key(Do::ClearHeight)
        ));
    } else {
        desk.say(
            "Nothing there to take the height from. Click a floor or the top of a block. Esc ends.",
        );
        desk.height.waiting = Some(snap);
    }
}

pub fn order(id: Do, desk: &mut Desk) -> bool {
    match id {
        Do::Height | Do::SnapHeight => {
            let snap = id == Do::SnapHeight;
            if let Some(source) = desk.height.under {
                take(desk, source, snap);
            } else {
                desk.height.waiting = Some(snap);
                desk.say("Click a floor or the top of a block. In Front and Side click the height itself. Esc ends.");
            }
        }
        Do::ClearHeight => {
            desk.height.waiting = None;
            desk.doc.plane = None;
            desk.say("New pieces start on the floor again.");
        }
        _ => {
            desk.height.waiting = None;
            return false;
        }
    }
    true
}

pub fn tick(ui: &mut Ui, desk: &mut Desk) {
    desk.height.under = None;
    if desk.height.waiting.is_some() && ui.key(keys::ESC).is_some() {
        desk.height.waiting = None;
        desk.say("");
    }
}

fn pointer(ui: &mut Ui, desk: &mut Desk, touch: &Touch, source: Source) -> bool {
    let waiting = desk.height.waiting;
    if touch.over {
        desk.height.under = Some(source);
        if let Some(snap) = waiting
            && touch.click
        {
            take(desk, source, snap);
            ui.again();
        }
    }
    waiting.is_some()
}

pub fn flat(ui: &mut Ui, desk: &mut Desk, view: &Flat, touch: &Touch) -> bool {
    let mut at = view.to_map(ui.mouse);
    let source = if view.kind == Kind::Top {
        at[1] = 1e6;
        Source::Ray(at, [0.0, -1.0, 0.0])
    } else {
        Source::Point(at)
    };
    pointer(ui, desk, touch, source)
}

pub fn space(ui: &mut Ui, desk: &mut Desk, view: &Space, touch: &Touch) -> bool {
    pointer(
        ui,
        desk,
        touch,
        Source::Ray(view.eye.at, view.ray(ui.mouse)),
    )
}

fn grid(at: Point, mut line: impl FnMut(Point, Point, bool)) {
    for axis in [0, 2] {
        for i in -4i32..=4 {
            let mut p = at;
            p[axis] += f64::from(i) * 128.0;
            let mut q = p;
            p[2 - axis] -= 512.0;
            q[2 - axis] += 512.0;
            line(p, q, i.abs() == 4 || i == 0);
        }
    }
}

fn tint(strong: bool) -> [u8; 4] {
    thin(colour::TRIGGER, if strong { 190 } else { 74 })
}

pub fn flat_over(ui: &mut Ui, desk: &Desk, view: &Flat) {
    let Some(at) = desk.doc.plane else { return };
    let area = view.area;
    ui.paint.clip(area);
    let [_, y] = view.to_view(at);
    let label = if view.kind == Kind::Top {
        grid(at, |p, q, strong| {
            ui.paint
                .line(view.to_view(p), view.to_view(q), 1.0, tint(strong))
        });
        area.y + 14.0
    } else {
        ui.paint.across(area.x, y, area.w, tint(true));
        (y - 12.0).clamp(area.y + 12.0, (area.y + area.h - 12.0).max(area.y + 12.0))
    };
    ui.tag(
        [area.x + 96.0, label],
        &format!("Y {}", rows::number(at[1])),
        colour::TRIGGER,
    );
    ui.paint.unclip();
}

pub fn space_over(ui: &mut Ui, desk: &Desk, view: &Space) {
    let Some(at) = desk.doc.plane else { return };
    ui.paint.clip(view.area);
    grid(at, |p, q, strong| space_line(ui, view, p, q, tint(strong)));
    ui.tag(
        [view.area.x + 96.0, view.area.y + 14.0],
        &format!("Y {}", rows::number(at[1])),
        colour::TRIGGER,
    );
    ui.paint.unclip();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_and_snapped_heights_share_one_plane() {
        let desk = Desk::default();
        let at = Source::Point([0.0, -100.25, 32.0]);
        assert_eq!(sample(&desk, at, false), Some([0.0, -100.25, 32.0]));
        assert_eq!(sample(&desk, at, true), Some([0.0, -128.0, 32.0]));
        grid([0.0, -100.25, 32.0], |p, q, _| {
            assert_eq!([p[1], q[1]], [-100.25; 2])
        });
    }
}
