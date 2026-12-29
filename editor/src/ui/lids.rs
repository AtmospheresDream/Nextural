use super::{Id, Side, Ui, id, place};
use crate::keys;
use crate::look::SHADOW;
use crate::paint::{Area, area};
use std::time::{Duration, Instant};

pub struct Lid {
    pub id: Id,
    pub shown: bool,
    anchor: Option<Area>,
    focus: Id,
}

pub struct Question {
    name: Id,
    title: String,
    words: String,
    buttons: Vec<String>,
    calm: bool,
}

#[derive(Default)]
pub struct Tip {
    id: Id,
    since: Option<Instant>,
    words: Option<(Area, String, String, Side)>,
    over: bool,
}

const OVER: [&str; 2] = ["question", "files"];
const REST: Duration = Duration::from_millis(500);
pub const LARGER: f32 = 1.2;

impl Tip {
    pub fn begin(&mut self) {
        if !self.over {
            self.id = 0;
            self.since = None;
        }
        self.over = false;
        self.words = None;
    }
}

impl Ui {
    pub fn hint(&mut self, name: &str, area: Area, words: &str, key: &str, side: Side) {
        if !self.over(area) || self.held.is_some() {
            return;
        }
        let id = id(name);
        self.tip.over = true;
        if self.tip.id != id {
            self.tip.id = id;
            self.tip.since = Some(Instant::now());
        }
        let since = self.tip.since.map_or(Duration::ZERO, |t| t.elapsed());
        if since < REST {
            self.wake_in(REST - since);
        } else {
            self.tip.words = Some((area.times(self.zoom), words.into(), key.into(), side));
        }
    }

    pub fn hush(&mut self) {
        self.tip.words = None;
    }

    pub fn shadow(&mut self, box_: Area, by: f32) {
        if self.look().is_classic() {
            let place = area(box_.x + by, box_.y + by, box_.w, box_.h);
            self.paint.fill(place, SHADOW);
        }
    }

    fn larger(&mut self, size: [f32; 2], show: impl FnOnce(&mut Ui) -> bool) -> bool {
        if self.look().is_classic() || self.zoom != 1.0 {
            return show(self);
        }
        let fits = |i: usize| (self.size[i] - 8.0) / size[i];
        let by = LARGER.min(fits(0)).min(fits(1)).max(1.0);
        self.zoomed(by, show)
    }

    pub fn show_tip(&mut self) {
        let Some((area_, words, key, side)) = self.tip.words.take() else {
            return;
        };
        if self.pressed.is_some() || !self.is_free() && self.popup.is_some() {
            return;
        }
        let look = self.look();
        let layer = self.paint.layer(4);
        let (one, two) = (self.whole(&words), self.whole(&key));
        let gap = if key.is_empty() { 0.0 } else { 10.0 };
        let wide = one + two + gap + 14.0;
        let at = match side {
            Side::Right => [area_.x + area_.w + 4.0, area_.y + 12.0],
            Side::Above => [area_.x, area_.y - 26.0],
            Side::Below => [area_.x, area_.y + area_.h + 6.0],
        };
        let x = at[0].min(self.size[0] - wide - 4.0).max(2.0);
        let y = if at[1] + 22.0 > self.size[1] {
            area_.y - 24.0
        } else {
            at[1]
        };
        let tip = area(x, y, wide, 20.0);
        self.shadow(tip, 2.0);
        self.paint.fill(tip, look.tip);
        let edge = if look.is_classic() {
            crate::look::rgb(0x76_76_76)
        } else {
            look.line2
        };
        self.paint.frame(tip, edge);
        self.say([x + 7.0, y + 2.0], &words, look.ink);
        self.say([x + 7.0 + one + gap, y + 2.0], &key, look.dim);
        self.paint.layer(layer);
    }

    fn open(&mut self, name: &str, anchor: Option<Area>) {
        let own = id(name);
        if self.lids.iter().any(|l| l.id == own) {
            return;
        }
        let mut focus = self.focus;
        if anchor.is_none() && !OVER.contains(&name) {
            if OVER.iter().any(|o| self.is_open(o)) {
                return;
            }
            focus = self.lids.first().map_or(focus, |l| l.focus);
            self.lids.clear();
        }
        self.leave();
        self.lids.push(Lid {
            id: own,
            shown: true,
            anchor,
            focus,
        });
    }

    pub fn open_panel(&mut self, name: &str, anchor: Area) {
        self.open(name, Some(anchor.times(self.zoom)));
    }

    pub fn open_dialog(&mut self, name: &str) {
        self.open(name, None);
    }

    pub fn is_open(&self, name: &str) -> bool {
        let id = id(name);
        self.lids.iter().any(|l| l.id == id)
    }

    pub fn close(&mut self, name: &str) {
        let id = id(name);
        if let Some(at) = self.lids.iter().position(|l| l.id == id) {
            self.leave();
            self.focus = self.lids[at].focus;
            self.lids.truncate(at);
        }
    }

    fn lid(
        &mut self,
        name: &str,
        frame: impl FnOnce(&mut Ui, Option<Area>) -> Area,
        show: impl FnOnce(&mut Ui, Area),
    ) -> bool {
        let id = id(name);
        let Some(at) = self.lids.iter().position(|l| l.id == id) else {
            return false;
        };
        self.lids[at].shown = true;
        let anchor = self.lids[at].anchor.map(|a| a.times(1.0 / self.zoom));
        let depth = std::mem::replace(&mut self.depth, at + 1);
        let layer = self.paint.layer((at + 1).min(2));
        let clip = self.paint.clipped();
        if clip.is_some() {
            self.paint.clip_anew();
        }
        let box_ = frame(self, anchor);
        let inner = box_.shrink(10.0);
        let writes = self.live() && self.writer.is_some();
        let ends = writes && self.has_key(keys::ESC);
        show(self, inner);
        let mut stays = true;
        if self.live() {
            let outside = anchor.is_some() && self.pressed.is_some() && !box_.has(self.mouse);
            if outside {
                self.pressed = None;
            }
            if outside || ends || self.take_key(keys::ESC).is_some() {
                self.close(name);
                stays = false;
            } else if box_.has(self.mouse) {
                self.pressed = None;
            }
        }
        if clip.is_some() {
            self.paint.unclip();
        }
        self.depth = depth;
        self.paint.layer(layer);
        stays && self.lids.iter().any(|l| l.id == id)
    }

    pub fn panel(&mut self, name: &str, size: [f32; 2], show: impl FnOnce(&mut Ui, Area)) -> bool {
        self.larger(size, |ui| ui.bare_panel(name, size, show))
    }

    pub fn bare_panel(
        &mut self,
        name: &str,
        size: [f32; 2],
        show: impl FnOnce(&mut Ui, Area),
    ) -> bool {
        self.lid(
            name,
            |ui, anchor| {
                let look = ui.look();
                let anchor = anchor.unwrap_or_default();
                let box_ = place(anchor, size[0], size[1], ui.size);
                ui.shadow(box_, 2.0);
                ui.paint.fill(box_, look.ground);
                ui.paint.frame(box_, look.line2);
                box_
            },
            show,
        )
    }

    pub fn dialog(
        &mut self,
        name: &str,
        title: &str,
        size: [f32; 2],
        show: impl FnOnce(&mut Ui, Area),
    ) -> bool {
        self.larger(size, |ui| ui.dialog_in(name, title, size, show))
    }

    fn dialog_in(
        &mut self,
        name: &str,
        title: &str,
        size: [f32; 2],
        show: impl FnOnce(&mut Ui, Area),
    ) -> bool {
        self.lid(
            name,
            |ui, _| {
                let look = ui.look();
                let [w, h] = [size[0].min(ui.size[0] - 8.0), size[1].min(ui.size[1] - 8.0)];
                let x = ((ui.size[0] - w) / 2.0).round();
                let y = ((ui.size[1] - h) / 2.4).round();
                let box_ = area(x, y, w, h);
                ui.shadow(box_, 3.0);
                ui.paint.fill(box_, look.ground);
                let mut rest = box_;
                let head = rest.top(26.0);
                ui.paint.fill(head, look.title);
                ui.paint.across(x, head.y + head.h, w, look.line);
                if look.is_classic() {
                    ui.bold([x + 10.0, y + 5.0], title, look.ink);
                } else {
                    ui.write_in(super::Style::Head, [x + 10.0, y + 3.0], title, look.ink);
                }
                ui.paint.frame(box_, look.line2);
                rest
            },
            show,
        )
    }

    pub fn ask(&mut self, name: &str, title: &str, words: &str, buttons: &[&str]) {
        self.ask_calmly(name, title, words, buttons);
        if let Some(question) = &mut self.question {
            question.calm = false;
        }
        if let Some(first) = buttons.first() {
            self.focus(&format!("question.{}", super::basic::slug(first)));
        }
    }

    pub fn ask_calmly(&mut self, name: &str, title: &str, words: &str, buttons: &[&str]) {
        self.question = Some(Question {
            name: id(name),
            title: title.into(),
            words: words.into(),
            buttons: buttons.iter().map(|b| (*b).into()).collect(),
            calm: true,
        });
        self.answered = None;
        self.open_dialog("question");
    }

    pub fn answer(&mut self, name: &str) -> Option<usize> {
        let id = id(name);
        self.answered.take_if(|a| a.0 == id).map(|a| a.1)
    }

    pub fn show_question(&mut self) {
        let Some(question) = self.question.take() else {
            return;
        };
        let look = self.look();
        let rows = self.wrap(&question.words, 380.0);
        let mut chosen = None;
        let high = 26.0 + 20.0 + rows.len() as f32 * 18.0 + 40.0;
        let stays = self.dialog(
            "question",
            &question.title,
            [420.0, high],
            |ui, mut room| {
                for row in &rows {
                    let line = room.top(18.0);
                    ui.say([line.x, line.y], row, look.ink);
                }
                let mut foot = room.bottom(24.0);
                for (i, words) in question.buttons.iter().enumerate().rev() {
                    let wide = (ui.wide(words) + 28.0).max(76.0).round();
                    let box_ = foot.right(wide);
                    foot.right(8.0);
                    let name = format!("question.{}", super::basic::slug(words));
                    if ui.button(&name, box_, words, true) {
                        chosen = Some(i);
                    }
                    if i == 0 && !question.calm {
                        ui.paint.frame(box_, look.on_line);
                    }
                }
                if ui.focus == 0 && ui.live() && !question.calm {
                    for code in [keys::ENTER, keys::PAD_ENTER] {
                        if ui.take_key(code).is_some() {
                            chosen = Some(0);
                        }
                    }
                }
            },
        );
        if !stays {
            chosen = chosen.or(Some(question.buttons.len()));
        }
        match chosen {
            Some(at) => {
                self.answered = Some((question.name, at));
                self.close("question");
                self.again = true;
            }
            None => self.question = Some(question),
        }
    }
}
