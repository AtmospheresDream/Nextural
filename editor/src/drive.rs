use crate::commands;
use crate::desk::Desk;
use crate::files::Files;
use crate::keys::{self, Mods};
use crate::look::Theme;
use crate::ui::Ui;
use crate::window::{Button, Event, Waker, Window};
use std::collections::VecDeque;
use std::io::BufRead;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(5);
const STEPS: usize = 12;

pub enum Now {
    Go,
    Rest,
    End(i32),
}

pub struct Drive {
    lines: Receiver<String>,
    line: usize,
    events: VecDeque<Event>,
    wait: Option<Instant>,
    until: Option<(String, Instant)>,
    mouse: [f32; 2],
    mods: Mods,
    per: f32,
    settled: u8,
    near: Option<(Instant, bool)>,
    pub hands: bool,
    pub scale: Option<f32>,
    pub picture: Option<PathBuf>,
    pub times: Vec<[f32; 2]>,
}

fn waits_for_nearby(partial: bool, reported: bool) -> bool {
    !reported && !partial
}

#[test]
fn a_complete_map_after_nearby_rooms_can_continue() {
    assert!(!waits_for_nearby(false, true));
    assert!(waits_for_nearby(false, false));
}

fn two(words: &str) -> Option<[f32; 2]> {
    let (a, b) = words.split_once(',')?;
    Some([a.trim().parse().ok()?, b.trim().parse().ok()?])
}

impl Drive {
    pub fn new(from: &str) -> Result<Drive, String> {
        let (send, lines) = channel();
        if from == "-" {
            std::thread::spawn(move || {
                for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                    if send.send(line).is_err() {
                        break;
                    }
                    Waker.wake();
                }
                drop(send);
                Waker.wake();
            });
        } else {
            let words = std::fs::read_to_string(from).map_err(|e| format!("{from}: {e}"))?;
            for line in words.lines() {
                let _ = send.send(line.into());
            }
        }
        Ok(Drive {
            lines,
            line: 0,
            events: VecDeque::new(),
            wait: None,
            until: None,
            mouse: [0.0; 2],
            mods: 0,
            per: 1.0,
            settled: 0,
            near: None,
            hands: false,
            scale: None,
            picture: None,
            times: vec![],
        })
    }

    pub fn feed(&mut self) -> Option<Event> {
        self.events.pop_front()
    }

    pub fn sleeps(&self) -> Option<Instant> {
        self.wait
    }

    pub fn next(
        &mut self,
        ui: &mut Ui,
        desk: &mut Desk,
        files: &mut Files,
        window: &Window,
        per: f32,
        busy: bool,
    ) -> Now {
        self.per = per;
        if !self.events.is_empty() || self.picture.is_some() {
            return Now::Go;
        }
        if let Some((start, reported)) = self.near {
            if waits_for_nearby(desk.live.shape.partial, reported) {
                if start.elapsed() > PATIENCE {
                    return self.fail("no nearby rooms appeared");
                }
                return Now::Go;
            }
            if !reported {
                self.near = Some((start, true));
                eprintln!(
                    "Nearby rooms after {:.2} ms",
                    start.elapsed().as_secs_f64() * 1000.
                );
            }
        }
        self.settled = if busy && self.near.is_none() {
            0
        } else {
            self.settled.saturating_add(1)
        };
        if self.settled < 2 {
            return Now::Go;
        }
        if let Some(until) = self.wait {
            if Instant::now() < until {
                return Now::Rest;
            }
            self.wait = None;
        }
        if let Some((words, end)) = &self.until {
            if !sees(ui, words) {
                if Instant::now() > *end {
                    return self.fail(&format!("never seen: {words}"));
                }
                self.wait = Some(Instant::now() + Duration::from_millis(20));
                return Now::Go;
            }
            self.until = None;
        }
        let line = match self.lines.try_recv() {
            Ok(line) => line,
            Err(TryRecvError::Empty) => return Now::Rest,
            Err(TryRecvError::Disconnected) => return Now::End(0),
        };
        self.line += 1;
        self.settled = 0;
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            self.settled = 2;
            return Now::Go;
        }
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        if word == "quit" {
            return Now::End(0);
        }
        match self.step(word, rest.trim(), ui, desk, files, window) {
            Ok(()) => Now::Go,
            Err(why) => self.fail(&format!("{line}: {why}")),
        }
    }

    fn fail(&self, why: &str) -> Now {
        eprintln!("line {}: {why}", self.line);
        Now::End(1)
    }

    fn place(&self, words: &str, ui: &Ui) -> Result<[f32; 2], String> {
        let Some(name) = words.strip_prefix('@') else {
            return two(words).ok_or_else(|| "a place is x,y or @name or @name+x,y".into());
        };
        let (name, off) = match name.split_once('+') {
            Some((name, off)) => (name, Some(two(off).ok_or("a place is @name+x,y")?)),
            None => (name, None),
        };
        let places = ui.places.as_ref().ok_or("no places")?;
        let other = commands::renamed(name).and_then(|n| places.get(&n));
        let alias = (name == "values.lighting")
            .then(|| places.get("values.quality"))
            .flatten();
        let area = places.get(name).or(alias).or(other).ok_or_else(|| {
            let start = name.split('.').next().unwrap_or(name);
            let mut near: Vec<&str> = places
                .keys()
                .filter(|k| k.starts_with(start))
                .map(String::as_str)
                .collect();
            near.sort_unstable();
            format!("{name} is not on the screen; near it: {}", near.join(" "))
        })?;
        if area.w <= 0.0 || area.h <= 0.0 {
            return Err(format!("{name} is hidden"));
        }
        Ok(match off {
            Some([x, y]) => [area.x + x, area.y + y],
            None => area.middle(),
        })
    }

    fn point(&self) -> [f32; 2] {
        self.mouse.map(|v| v / self.per)
    }

    fn go(&mut self, to: [f32; 2]) {
        let by = [0, 1].map(|i| (to[i] - self.mouse[i]) / self.per);
        self.mouse = to;
        self.events.push_back(Event::Motion(self.point(), by));
    }

    fn press(&mut self, which: Button, clicks: u8) {
        self.events
            .push_back(Event::Press(self.point(), which, clicks));
    }

    fn release(&mut self, which: Button) {
        self.events.push_back(Event::Release(self.point(), which));
    }

    fn key(&mut self, words: &str) -> Result<(), String> {
        let (code, mods) = keys::read(words).ok_or("no such key")?;
        self.events.push_back(Event::Key(code, mods | self.mods));
        self.events.push_back(Event::Let(code, self.mods));
        let letter = char::from_u32(code).filter(|c| code < 0x4000_0000 && !c.is_control());
        if let Some(c) =
            letter.filter(|_| !keys::ctrl(mods | self.mods) && !keys::alt(mods | self.mods))
        {
            let words = if keys::shift(mods | self.mods) {
                c.to_uppercase().to_string()
            } else {
                c.to_string()
            };
            self.events
                .insert(self.events.len() - 1, Event::Text(words));
        }
        Ok(())
    }

    fn step(
        &mut self,
        word: &str,
        rest: &str,
        ui: &mut Ui,
        desk: &mut Desk,
        files: &mut Files,
        window: &Window,
    ) -> Result<(), String> {
        let mut parts = rest.split_whitespace();
        let mut part = || parts.next().ok_or("something is missing");
        let button = |words: Option<&str>| match words {
            None | Some("left") => Ok(Button::Left),
            Some("middle") => Ok(Button::Middle),
            Some("right") => Ok(Button::Right),
            Some(_) => Err("left, middle or right"),
        };
        let number = |words: &str| words.parse::<f32>().map_err(|_| "not a number");
        match word {
            "size" => {
                let size = [number(part()?)? as i32, number(part()?)? as i32];
                window.resize(size);
            }
            "hands" => self.hands = true,
            "scale" => self.scale = Some(number(part()?)?),
            "colours" => {
                desk.dark = match part()? {
                    "dark" => true,
                    "light" => false,
                    _ => return Err("dark or light".into()),
                }
            }
            "look" => {
                desk.theme = Theme::named(part()?)
                    .ok_or("sandstone, olivine, granite, slate, bluestone or classic")?;
            }
            "first" => {
                desk.first.asks = true;
                desk.first.steady = true;
                desk.first.old = rest == "old";
            }
            "move" => {
                let to = self.place(part()?, ui)?;
                self.go(to);
            }
            "click" | "twice" | "press" | "release" => {
                let mut to = None;
                let mut which = None;
                for words in rest.split_whitespace() {
                    if ["left", "middle", "right"].contains(&words) {
                        which = Some(words);
                    } else {
                        to = Some(self.place(words, ui)?);
                    }
                }
                let which = button(which)?;
                if let Some(to) = to {
                    self.go(to);
                }
                if word != "release" {
                    self.press(which, 1);
                }
                if word != "press" {
                    self.release(which);
                }
                if word == "twice" {
                    self.press(which, 2);
                    self.release(which);
                }
            }
            "drag" => {
                let from = self.place(part()?, ui)?;
                let words = part()?;
                let to = match words.strip_prefix("by:") {
                    Some(by) => two(by)
                        .map(|b| [from[0] + b[0], from[1] + b[1]])
                        .ok_or("by:x,y")?,
                    None => self.place(words, ui)?,
                };
                let which = button(part().ok())?;
                self.go(from);
                self.press(which, 1);
                for i in 1..=STEPS {
                    let part = i as f32 / STEPS as f32;
                    self.go([0, 1].map(|k| from[k] + (to[k] - from[k]) * part));
                }
                self.release(which);
            }
            "wheel" => {
                let first = part()?;
                if let Ok(second) = part() {
                    let to = self.place(second, ui)?;
                    self.go(to);
                }
                self.events.push_back(Event::Wheel(number(first)?));
            }
            "hold" | "let" => {
                let (code, _) = keys::read(part()?).ok_or("no such key")?;
                let mask = match code {
                    0x4000_00E1 => 0x01,
                    0x4000_00E0 => 0x40,
                    0x4000_00E2 => 0x100,
                    _ => 0,
                };
                if word == "hold" {
                    self.mods |= mask;
                    self.events.push_back(Event::Key(code, self.mods));
                } else {
                    self.mods &= !mask;
                    self.events.push_back(Event::Let(code, self.mods));
                }
            }
            "key" => {
                for words in rest.split_whitespace() {
                    self.key(words)?;
                }
            }
            "type" => self
                .events
                .extend(rest.chars().map(|c| Event::Text(c.into()))),
            "do" => {
                let command = commands::named(rest).ok_or("no such command")?;
                if !command.can(desk) {
                    return Err("not possible now".into());
                }
                desk.order(command.id);
            }
            "open" => desk.dropped.push(rest.into()),
            "open-near" => {
                desk.dropped.push(rest.into());
                self.near = Some((Instant::now(), false));
            }
            "whole" => self.near = None,
            "answer" => files.given.push((rest != "none").then(|| rest.into())),
            "wait" => {
                self.wait = Some(Instant::now() + Duration::from_millis(number(part()?)? as u64))
            }
            "until" => self.until = Some((rest.into(), Instant::now() + PATIENCE)),
            "see" if !sees(ui, rest) => return Err("is not on the screen".into()),
            "miss" if sees(ui, rest) => return Err("is on the screen".into()),
            "see" | "miss" => {}
            "say" => println!("{rest}"),
            "eye" => {
                if !rest.is_empty() {
                    let mut values = [0.0; 5];
                    for v in &mut values {
                        *v = f64::from(number(part()?)?);
                    }
                    let [x, y, z, yaw, pitch] = values;
                    if parts.next().is_some()
                        || !values.iter().all(|n| n.is_finite() && n.abs() <= 65536.)
                        || pitch.abs() > 89.
                    {
                        return Err("camera outside the map or pitch out of range".into());
                    }
                    desk.space.at = [x, y, z];
                    desk.space.yaw = yaw.rem_euclid(360.);
                    desk.space.pitch = pitch;
                }
                let eye = &desk.space;
                let [x, y, z] = eye.at.map(f64::round);
                println!("eye {x} {y} {z} looks {:.0} {:.0}", eye.yaw, eye.pitch);
            }
            "list" => {
                let places = ui.places.iter().flatten();
                let mut all: Vec<String> = places
                    .filter(|p| p.0.starts_with(rest))
                    .map(|(name, a)| format!("{name} {},{} {}x{}", a.x, a.y, a.w, a.h))
                    .collect();
                all.sort_unstable();
                println!("{}", all.join("\n"));
            }
            "words" => {
                for (_, words) in ui.paint.seen.iter().flatten() {
                    println!("{words}");
                }
            }
            "picture" => self.picture = Some(rest.into()),
            "textures" => {
                use glow::HasContext;
                if !desk.shown.textures || desk.sky.cube().is_none() || desk.sky.missing.is_some() {
                    return Err("The sky or textured view is missing.".into());
                }
                let count = desk.skins.check()?;
                let mut models = 0;
                for zone in &desk.live.shape.geometry.things {
                    if crate::view::models::shows(zone) {
                        if let Some(why) = desk.models.missing.get(&zone.kind) {
                            return Err(format!("{} lacks {why}.", zone.kind));
                        }
                        if !desk.models.loaded(&zone.kind) {
                            return Err(format!("No model or sign for {}.", zone.kind));
                        }
                        models += 1;
                    }
                }
                let error = unsafe { ui.gl.get_error() };
                if error != glow::NO_ERROR {
                    return Err(format!("OpenGL error {error:#x}."));
                }
                println!("{count} full textures, {models} things and sky");
            }
            "report" => self.report(),
            _ => return Err("no such word".into()),
        }
        Ok(())
    }

    fn report(&mut self) {
        let count = self.times.len().max(1);
        for (i, name) in ["drawing", "whole frame"].iter().enumerate() {
            let mut all: Vec<f32> = self.times.iter().map(|t| t[i]).collect();
            all.sort_by(f32::total_cmp);
            let at = |part: f32| {
                all.get((count as f32 * part) as usize)
                    .or(all.last())
                    .copied()
                    .unwrap_or(0.0)
            };
            println!(
                "{name}: {} frames, middle {:.2} ms, 99 of 100 below {:.2} ms, longest {:.2} ms",
                all.len(),
                at(0.5),
                at(0.99),
                at(1.0)
            );
        }
        self.times.clear();
    }
}

fn sees(ui: &Ui, words: &str) -> bool {
    ui.paint.seen.iter().flatten().any(|s| s.1.contains(words))
}
