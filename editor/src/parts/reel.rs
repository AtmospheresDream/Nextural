use super::share::time;
use crate::look::{rgb, view};
use crate::paint::{Area, Image, area};
use crate::ui::Ui;
use crate::window::{Button, Shape, Waker};
use nextural_publish::{Film, PART, Run};
use nxfilm::{HEIGHT, RATE, WIDTH};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

const LOW: f32 = 64.0;
const GRIP: f32 = 9.0;

type Shown = (u32, Result<Vec<[u8; 4]>, String>);

pub struct Reel {
    pub run: Run,
    pub fault: Option<String>,
    ask: Sender<u32>,
    told: Receiver<Shown>,
    waits: bool,
    asked: Option<u32>,
    image: Option<Image>,
    at: f64,
    plays: bool,
    last: Instant,
    part: (u32, u32),
}

fn shows(mut film: Film, asked: &Receiver<u32>, tell: &Sender<Shown>) {
    let mut raw = vec![];
    while let Ok(mut n) = asked.recv() {
        n = asked.try_iter().last().unwrap_or(n);
        let done = film.picture(n, &mut raw).map(|()| {
            let dots = raw.as_chunks::<3>().0;
            dots.iter().map(|[r, g, b]| [*r, *g, *b, 255]).collect()
        });
        if tell.send((n, done.map_err(|e| e.text))).is_err() {
            return;
        }
        Waker.wake();
    }
}

pub fn moved(part: (u32, u32), to: Option<u32>, from: Option<u32>, all: u32) -> (u32, u32) {
    let (least, most) = (*PART.start(), *PART.end());
    match (from, to) {
        (Some(from), _) => {
            let from = from.min(all.saturating_sub(least));
            let last = (from + most).min(all);
            (from, part.1.clamp((from + least).min(last), last))
        }
        (_, Some(to)) => {
            let to = to.clamp(least.min(all), all);
            (
                part.0.clamp(to.saturating_sub(most), to - least.min(to)),
                to,
            )
        }
        _ => part,
    }
}

impl Reel {
    pub fn new(run: Run, film: Film) -> Reel {
        let (ask, asked) = channel();
        let (tell, told) = channel();
        let show = move || shows(film, &asked, &tell);
        let _ = std::thread::Builder::new().name("film".into()).spawn(show);
        Reel {
            part: run.part,
            at: f64::from(run.part.0),
            run,
            fault: None,
            ask,
            told,
            waits: false,
            asked: None,
            image: None,
            plays: true,
            last: Instant::now(),
        }
    }

    fn brings(&mut self, ui: &Ui) {
        for (_, dots) in self.told.try_iter() {
            self.waits = false;
            match dots {
                Ok(dots) => {
                    let size = [WIDTH as u32, HEIGHT as u32];
                    self.image = Image::new(&ui.gl, size, &dots);
                }
                Err(why) => {
                    self.fault = Some(why);
                    self.plays = false;
                }
            }
        }
        let last = self.run.seconds * RATE - 1;
        let want = ((self.at * f64::from(RATE)) as u32).min(last);
        if !self.waits && self.asked != Some(want) {
            self.asked = Some(want);
            self.waits = self.ask.send(want).is_ok();
        }
    }

    fn runs(&mut self, ui: &mut Ui) {
        let by = self.last.elapsed().as_secs_f64().min(0.25);
        self.last = Instant::now();
        if self.plays {
            self.at += by;
            if self.at >= f64::from(self.part.1) {
                self.at = f64::from(self.part.0);
            }
            ui.wake_in(Duration::from_millis(15));
        }
    }

    pub fn show(&mut self, ui: &mut Ui, room: Area, live: bool) -> Option<(u32, u32)> {
        self.runs(ui);
        self.brings(ui);
        let look = ui.look();
        let mut rest = room;
        let low = rest.bottom(LOW);
        let inner = rest.shrink(12.0);
        let size = (inner.w / WIDTH as f32).min(inner.h / HEIGHT as f32);
        let (w, h) = (WIDTH as f32 * size, HEIGHT as f32 * size);
        let [x, y] = inner.middle();
        let box_ = area((x - w / 2.0).round(), (y - h / 2.0).round(), w, h);
        match &self.image {
            Some(image) => ui.paint.image(image, box_, [0.0, 0.0, 1.0, 1.0]),
            None => ui.paint.fill(box_, view::ROOM),
        }
        if ui.touch("film.picture", box_).click {
            self.plays = !self.plays;
        }
        if let Some(why) = &self.fault {
            ui.tag([x, box_.y + 24.0], why, rgb(0xff_9d_90));
        }
        ui.paint.fill(low, look.ground);
        ui.paint.across(low.x, low.y, low.w, look.line2);
        let button = area(low.x + 10.0, low.y + 10.0, 60.0, 24.0);
        let words = if self.plays { "Pause" } else { "Play" };
        if ui.button("film.play", button, words, true) {
            self.plays = !self.plays;
        }
        let now = format!("{} of {}", time(self.at as u32), time(self.run.seconds));
        ui.say([low.x + 10.0, low.y + 41.0], &now, look.ink);
        let (from, to) = self.part;
        let words = if self.run.seconds <= *PART.start() {
            "The whole film goes out.".into()
        } else {
            format!(
                "This part goes out: {} to {}, {} seconds. Pull its ends to change it.",
                time(from),
                time(to),
                to - from
            )
        };
        let bar = area(low.x + 88.0, low.y + 12.0, low.w - 108.0, 20.0);
        ui.say_in(area(bar.x, low.y + 41.0, bar.w, 16.0), &words, look.ink);
        self.bar(ui, bar, live)
    }

    fn bar(&mut self, ui: &mut Ui, bar: Area, live: bool) -> Option<(u32, u32)> {
        let look = ui.look();
        let all = self.run.seconds;
        let per = bar.w / all.max(1) as f32;
        let at = |s: f64| bar.x + (s as f32 * per).round();
        let (left, right) = (at(self.part.0.into()), at(self.part.1.into()));
        ui.paint.fill(bar, look.field);
        ui.paint
            .fill(area(left, bar.y, right - left, bar.h), look.on);
        ui.paint.frame(bar, look.line2);
        for s in self.run.avoid() {
            let (a, b) = (at(s.0.into()), at(s.1.min(all).into()));
            ui.paint
                .fill(area(a, bar.y + bar.h - 4.0, b - a, 3.0), view::FAULT);
        }
        let touch = ui.touch("film.bar", bar);
        let spot = f64::from((ui.mouse[0] - bar.x) / per).clamp(0.0, f64::from(all));
        if touch.held == Some(Button::Left) {
            self.at = spot;
        }
        let mut out = None;
        for (name, x) in [("film.from", left - GRIP), ("film.to", right)] {
            let grip = area(x, bar.y - 3.0, GRIP, bar.h + 6.0);
            let touch = ui.touch(name, grip);
            if touch.over || touch.held.is_some() {
                ui.cursor = Shape::Across;
            }
            ui.paint.fill(grip, look.on_line);
            ui.paint.frame(grip, look.edge);
            if touch.held != Some(Button::Left) || !live {
                continue;
            }
            self.plays = false;
            let second = Some(spot.round() as u32);
            if name == "film.from" {
                self.part = moved(self.part, None, second, all);
                self.at = self.part.0.into();
            } else {
                self.part = moved(self.part, second, None, all);
                self.at = f64::from(self.part.1) - 0.1;
            }
            if touch.drop.is_some() && self.part != self.run.part {
                self.run.part = self.part;
                out = Some(self.part);
            }
            ui.again();
        }
        let x = at(self.at);
        ui.paint
            .fill(area(x - 1.0, bar.y - 3.0, 2.0, bar.h + 6.0), look.ink);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_part_keeps_its_length_between_two_and_ninety_seconds() {
        assert_eq!(moved((10, 30), None, Some(28), 200), (28, 30));
        assert_eq!(moved((10, 30), None, Some(199), 200), (198, 200));
        assert_eq!(moved((150, 170), None, Some(0), 200), (0, 90));
        assert_eq!(moved((10, 30), Some(12), None, 200), (10, 12));
        assert_eq!(moved((10, 30), Some(180), None, 200), (90, 180));
        assert_eq!(moved((0, 2), Some(0), None, 2), (0, 2));
    }
}
