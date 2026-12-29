pub mod code;
pub mod commands;
pub mod desk;
#[cfg(windows)]
mod dialog;
pub mod doc;
pub mod drive;
pub mod files;
pub mod frame;
pub mod keys;
pub mod live;
pub mod look;
pub mod make;
mod older;
pub mod paint;
pub mod parts;
pub mod plan;
pub mod settings;
mod testbed;
pub mod tools;
pub mod ui;
pub mod view;
pub mod window;

use desk::Desk;
use drive::{Drive, Now};
use files::Files;
use frame::Frame;
use glow::HasContext;
use nextural_publish::Site;
use parts::Parts;
use settings::Settings;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use ui::Ui;
use window::{Event, Window};

const PASSES: usize = 6;
const LONGEST: Duration = Duration::from_secs(60);
const LEAST: [f32; 2] = [860.0, 540.0];
const HELP: &str = "quarry [mod.txt or its folder]
  --drive FILE   do what the file says, - reads from standard input
  --sample       show made-up content
  --gl21         use OpenGL 2.1 even if the driver offers 3.3
  --game FOLDER  where Zortch is installed, if it is not found by itself
  --site ADDRESS  publish to a site on this computer, http://127.0.0.1:PORT;
                  with --drive nothing else is ever asked
  --version";

struct App {
    ui: Ui,
    desk: Desk,
    parts: Parts,
    files: Files,
    frame: Frame,
    drive: Option<Drive>,
    queue: VecDeque<Event>,
    set: Settings,
    kept: String,
    per: f32,
}

impl App {
    fn paint(&mut self, window: &mut Window) -> Result<(), String> {
        let start = Instant::now();
        let (points, dots) = window.size();
        if dots[0] < 1 || dots[1] < 1 {
            return Ok(());
        }
        let most = [0, 1].map(|i| dots[i] as f32 / LEAST[i]);
        let scale = match self.drive.as_ref().map(|d| d.scale) {
            Some(scale) => scale.unwrap_or(1.0),
            None => window.scale(),
        };
        let scale = (scale * self.desk.letters)
            .min(most[0])
            .min(most[1])
            .max(0.5);
        self.per = dots[0] as f32 / points[0].max(1) as f32 / scale;
        for _ in 0..PASSES {
            if let Some(event) = self.drive.as_mut().and_then(Drive::feed) {
                self.queue.push_back(event);
            }
            for event in self.ui.take(&mut self.queue, self.per) {
                match event {
                    Event::Quit => self.frame.quit(&mut self.ui),
                    Event::Title => window.toggle_full(),
                    Event::File(path) => self.desk.dropped.push(path),
                    _ => {}
                }
            }
            self.ui.paint.fringe = scale < 1.5 && !self.set.grey_letters;
            let look = self.desk.theme.look(self.desk.dark);
            self.ui.begin(dots, scale, look);
            self.frame.show(
                &mut self.ui,
                window,
                &mut self.desk,
                &mut self.parts,
                &mut self.files,
            );
            self.ui.finish();
            if self.drive.is_some() || self.queue.is_empty() && !self.ui.wants_more() {
                break;
            }
        }
        let drawn = start.elapsed();
        if let Some(drive) = &mut self.drive
            && let Some(path) = drive.picture.take()
            && let Err(why) = shoot(&self.ui.gl, dots, &path)
        {
            eprintln!("{}: {why}", path.display());
        }
        window.swap()?;
        if let Some(drive) = &mut self.drive {
            drive
                .times
                .push([drawn, start.elapsed()].map(|t| t.as_secs_f32() * 1000.0));
        } else {
            window.cursor(self.ui.cursor);
            window.grab(self.ui.grab);
        }
        let points = |v: f32| (v / self.per) as i32;
        window.typing(self.ui.typing.map(|a| [a.x, a.y, a.w, a.h].map(points)));
        self.files.run(window);
        Ok(())
    }

    fn wait(&self) -> Duration {
        if !self.queue.is_empty() || self.ui.wants_more() {
            return Duration::ZERO;
        }
        let drive = self.drive.as_ref().and_then(Drive::sleeps);
        let times = [self.ui.wake(), drive].into_iter().flatten();
        let next = times
            .map(|t| t.saturating_duration_since(Instant::now()))
            .min();
        next.unwrap_or(LONGEST)
    }

    fn keep(&mut self, window: &Window) {
        let first = &self.desk.first;
        if self.drive.is_some() || first.asks && !first.old && !first.taken {
            return;
        }
        self.set.full = window.full();
        if !self.set.full {
            let scale = window.scale();
            self.set.size = window.size().0.map(|v| v as f32 / scale);
        }
        let words = settings::write(&self.desk, &self.set);
        if words != self.kept {
            let file = settings::config().join("settings.txt");
            if let Err(why) = settings::replace(&file, words.as_bytes()) {
                eprintln!("{}: {why}", file.display());
            }
            self.kept = words;
        }
    }
}

fn shoot(gl: &glow::Context, dots: [i32; 2], path: &Path) -> Result<(), String> {
    let [w, h] = dots.map(|v| v as usize);
    let mut pixels = vec![0u8; w * h * 4];
    unsafe {
        gl.finish();
        gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
        let into = glow::PixelPackData::Slice(Some(&mut pixels));
        gl.read_pixels(
            0,
            0,
            dots[0],
            dots[1],
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            into,
        );
    }
    let rows = pixels.chunks_exact(w * 4).rev();
    let image = nxmap::Image {
        width: w,
        height: h,
        pixels: rows
            .flat_map(|r| r.as_chunks::<4>().0)
            .map(|p| [p[0], p[1], p[2], 255])
            .collect(),
    };
    std::fs::write(path, image.encode()).map_err(|e| e.to_string())
}

fn run() -> Result<u8, String> {
    let mut gl21 = false;
    let (mut drive, mut sample, mut path) = (None, false, None);
    let (mut game, mut site) = (None, None);
    let mut words = std::env::args_os().skip(1);
    while let Some(word) = words.next() {
        match word.to_str() {
            Some("--drive") => {
                let from = words.next().ok_or("--drive needs a file")?;
                drive = Some(Drive::new(&from.to_string_lossy())?);
            }
            Some("--sample") => sample = true,
            Some("--gl21") => gl21 = true,
            Some("--game") => {
                let folder = PathBuf::from(words.next().ok_or("--game needs a folder")?);
                game = Some(nxrun::games::folder(&folder)?);
            }
            Some("--site") => {
                let address = words.next().ok_or("--site needs an address")?;
                let address = address.to_string_lossy();
                site = Some(Site::local(&address).map_err(|f| f.text)?);
            }
            Some("--version") => {
                println!("quarry {}", env!("CARGO_PKG_VERSION"));
                return Ok(0);
            }
            Some(other) if other.starts_with('-') => {
                println!("{HELP}");
                return Ok(u8::from(other != "--help"));
            }
            _ => path = Some(PathBuf::from(word)),
        }
    }
    let mut desk = Desk::default();
    let (kept, set) = if drive.is_some() {
        (String::new(), settings::read("", &mut desk))
    } else {
        let file = settings::config().join("settings.txt");
        let kept = settings::kept(&file);
        let set = settings::start(&kept, &mut desk);
        (kept, set)
    };
    desk.game = game
        .or_else(|| desk.play.game.clone())
        .or_else(|| nxrun::games().into_iter().next());
    desk.campaign.site = match site {
        Some(site) => site,
        None if drive.is_some() => Site::local("http://127.0.0.1:9").map_err(|f| f.text)?,
        None => Site::default(),
    };
    let open = |old| -> Result<_, String> {
        let window = Window::new("Quarry", set.size, set.full, old)?;
        let gl = paint::Gl::new(window.gl(), old)?;
        let ui = Ui::new(&gl)?;
        unsafe { gl.clear(glow::COLOR_BUFFER_BIT) };
        window.swap()?;
        Ok((window, ui))
    };
    let (mut window, mut ui) = if gl21 {
        open(true)
    } else {
        open(false).or_else(|_| open(true))
    }?;
    if drive.is_some() {
        ui.places = Some(Default::default());
        ui.paint.seen = Some(vec![]);
    }
    let mut icon = ui.paint.picture("quarry", 4.0);
    window.icon(64, &mut icon);
    if sample {
        parts::sample::start(&mut desk);
    }
    desk.wanted.extend(path);
    let mut app = App {
        ui,
        desk,
        parts: Parts::default(),
        files: Files::default(),
        frame: Frame::default(),
        drive,
        queue: VecDeque::new(),
        set,
        kept,
        per: 1.0,
    };
    app.paint(&mut window)?;
    let mut busy = true;
    while !app.frame.done {
        window.wait(if busy { Duration::ZERO } else { app.wait() });
        let due = app.ui.wants_more() || app.ui.wake().is_some_and(|t| t <= Instant::now());
        let mut painted = Ok(());
        let events = window.poll(&mut |w| {
            if painted.is_ok() {
                painted = app.paint(w);
            }
        });
        painted?;
        let driven = app.drive.is_some();
        let deaf = app.drive.as_ref().is_some_and(|d| !d.hands);
        let fresh = !events.is_empty();
        app.queue.extend(
            events
                .into_iter()
                .filter(|e| !deaf || matches!(e, Event::Quit)),
        );
        let mut go = fresh || due || !app.queue.is_empty();
        if let Some(drive) = &mut app.drive {
            let moves = app.ui.wants_more() || !app.queue.is_empty() || app.desk.is_busy();
            match drive.next(
                &mut app.ui,
                &mut app.desk,
                &mut app.files,
                &window,
                app.per,
                moves,
            ) {
                Now::Go => (go, busy) = (true, true),
                Now::Rest => busy = false,
                Now::End(code) => return Ok(code as u8),
            }
        }
        if !driven {
            busy = false;
        }
        if go {
            app.paint(&mut window)?;
        }
        if app.queue.is_empty() {
            app.keep(&window);
        }
    }
    app.keep(&window);
    parts::last::leaves(&mut app.ui, &mut app.desk);
    app.desk.last.end();
    app.desk.doc.end();
    Ok(0)
}

pub fn main() -> std::process::ExitCode {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|word| word == "--watch")
    {
        nxrun::watch::main();
        return std::process::ExitCode::SUCCESS;
    }
    std::panic::set_hook(Box::new(|what| {
        let words = format!("{what}\n");
        let file = settings::data().join("crash.txt");
        let _ = settings::replace(&file, words.as_bytes());
        if std::thread::current().name() != Some("main") {
            eprintln!("{words}");
            return;
        }
        window::tell(
            "Quarry has stopped",
            &format!("{words}\nThis was written to {}.", file.display()),
        );
    }));
    match run() {
        Ok(code) => std::process::ExitCode::from(code),
        Err(why) => {
            window::tell("Quarry", &why);
            std::process::ExitCode::from(1)
        }
    }
}

#[cfg(target_os = "linux")]
#[unsafe(no_mangle)]
extern "C" fn hypotf(x: f32, y: f32) -> f32 {
    let [x, y] = [x, y].map(f64::from);
    (x * x + y * y).sqrt() as f32
}
