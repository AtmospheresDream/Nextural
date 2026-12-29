use crate::keys;
use crate::paint::area;
use crate::ui::{Field, Ui};
use crate::window::{self, Answer, Want, Window};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const TOO_SOON: Duration = Duration::from_millis(200);

#[derive(Clone)]
pub struct Ask {
    pub name: &'static str,
    pub title: &'static str,
    pub want: Want,
    pub kinds: &'static [(&'static str, &'static str)],
    pub ending: &'static str,
    pub folder: PathBuf,
    pub file: String,
}

struct Open {
    ask: Ask,
    ticket: usize,
    since: Instant,
    again: bool,
    sure: Option<PathBuf>,
}

#[derive(Default)]
pub struct Files {
    open: Option<Open>,
    tickets: usize,
    own: Option<String>,
    fault: String,
    done: Option<(&'static str, Option<PathBuf>)>,
    starts: bool,
    more: Vec<PathBuf>,
    pub given: Vec<Option<PathBuf>>,
}

fn at(ask: &Ask) -> Option<PathBuf> {
    match ask.want {
        Want::Save => Some(ask.folder.join(&ask.file)),
        _ => ask.folder.is_dir().then(|| ask.folder.clone()),
    }
}

fn with_ending(path: PathBuf, ending: &str) -> (PathBuf, bool) {
    let mut path = path;
    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
        let more = format!(".{}", ending.to_lowercase());
        let mut name = name.trim_end().to_owned();
        while !ending.is_empty() && name.to_lowercase().ends_with(&more.repeat(2)) {
            name.truncate(name.len() - more.len());
        }
        path.set_file_name(name);
    }
    let has = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(ending));
    if ending.is_empty() || has {
        return (path, false);
    }
    let mut name = path.into_os_string();
    name.push(".");
    name.push(ending);
    (name.into(), true)
}

fn check(ask: &Ask, path: &Path) -> Result<(), &'static str> {
    match ask.want {
        Want::Open | Want::Many if !path.is_file() => Err("There is no such file."),
        Want::Folder if !path.is_dir() => Err("There is no such folder."),
        Want::Save if path.is_dir() => Err("That is a folder. Add a name for the file."),
        Want::Save if !path.parent().is_some_and(Path::is_dir) => Err("There is no such folder."),
        _ => Ok(()),
    }
}

impl Files {
    pub fn ask(&mut self, ask: Ask) {
        if let Some(open) = &self.open
            && open.ask.name == ask.name
            && self.own.is_none()
        {
            self.type_it("The window for choosing a file did not answer. Type the path instead.");
            return;
        }
        self.own = None;
        self.more.clear();
        self.tickets += 1;
        self.open = Some(Open {
            ask,
            ticket: self.tickets,
            since: Instant::now(),
            again: false,
            sure: None,
        });
        self.starts = true;
    }

    pub fn take(&mut self, name: &str) -> Option<Option<PathBuf>> {
        self.done.take_if(|d| d.0 == name).map(|d| d.1)
    }

    pub fn take_all(&mut self, name: &str) -> Option<Vec<PathBuf>> {
        let first = self.take(name)?;
        let more = std::mem::take(&mut self.more);
        Some(first.into_iter().chain(more).collect())
    }

    pub fn waits(&self) -> bool {
        self.open.is_some()
    }

    fn type_it(&mut self, why: &str) {
        if let Some(open) = &self.open {
            let start = match open.ask.want {
                Want::Save => open.ask.folder.join(&open.ask.file),
                _ => open.ask.folder.clone(),
            };
            self.own.get_or_insert(start.to_string_lossy().into_owned());
            self.fault = why.into();
        }
    }

    fn end(&mut self, path: Option<PathBuf>) {
        if let Some(open) = self.open.take() {
            self.done = Some((open.ask.name, path));
        }
        self.own = None;
        self.fault.clear();
    }

    fn chosen(&mut self, path: PathBuf, asked: bool, ui: &mut Ui) {
        let Some(open) = &mut self.open else {
            return;
        };
        let named = open.ask.want == Want::Save && !open.ask.ending.is_empty();
        let path = if named && path.is_dir() {
            path.join(&open.ask.file)
        } else {
            path
        };
        let (path, added) = match open.ask.want {
            Want::Save => with_ending(path, open.ask.ending),
            _ => (path, false),
        };
        let path = std::path::absolute(&path).unwrap_or(path);
        if let Err(why) = check(&open.ask, &path) {
            self.own = Some(path.to_string_lossy().into_owned());
            self.fault = why.into();
        } else if open.ask.want == Want::Save && path.exists() && (added || !asked) {
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            open.sure = Some(path);
            ui.ask(
                "files.replace",
                "Replace the file?",
                &format!("{name} is there already."),
                &["Replace", "Cancel"],
            );
        } else {
            self.end(Some(path));
        }
    }

    pub fn run(&mut self, window: &mut Window) {
        if !std::mem::take(&mut self.starts) || !self.given.is_empty() {
            return;
        }
        if let Some(open) = &mut self.open {
            open.since = Instant::now();
            window.ask(
                open.ask.want,
                open.ask.kinds,
                at(&open.ask).as_deref(),
                open.ticket,
            );
        }
    }

    pub fn show(&mut self, ui: &mut Ui) {
        if self.open.is_some() && !self.given.is_empty() {
            self.starts = false;
            match self.given.remove(0) {
                Some(path) => self.chosen(path, false, ui),
                None => self.end(None),
            }
        }
        for (ticket, answer) in window::answers() {
            let Some(open) = self.open.as_mut().filter(|o| o.ticket == ticket) else {
                continue;
            };
            match answer {
                Answer::More(path) => self.more.push(path),
                Answer::Chosen(path) => {
                    self.own = None;
                    self.chosen(path, true, ui);
                }
                Answer::Dropped if open.since.elapsed() < TOO_SOON => {
                    if cfg!(target_os = "linux") && !open.again {
                        open.again = true;
                        window::take_zenity();
                        self.starts = true;
                        ui.again();
                    } else {
                        self.type_it(
                            "No window for choosing a file came up. Type the path instead.",
                        );
                    }
                }
                Answer::Dropped => self.end(None),
                Answer::Failed(why) => {
                    eprintln!("file dialog: {why}");
                    self.type_it(
                        "This system has no window for choosing a file. Type the path instead.",
                    );
                }
            }
        }
        match ui.answer("files.replace") {
            Some(0) => {
                let path = self.open.as_mut().and_then(|o| o.sure.take());
                self.end(path);
            }
            Some(_) => self.end(None),
            None => {}
        }
        self.show_own(ui);
    }

    fn show_own(&mut self, ui: &mut Ui) {
        let (Some(open), Some(words)) = (&self.open, self.own.clone()) else {
            return;
        };
        if open.sure.is_some() {
            return;
        }
        let title = open.ask.title;
        let go = if open.ask.want == Want::Save {
            "Save"
        } else {
            "Open"
        };
        if !ui.is_open("files") {
            ui.open_dialog("files");
            ui.focus("files.path");
        }
        let fault = self.fault.clone();
        let (mut typed, mut done, mut look) = (None, false, false);
        let stays = ui.dialog("files", title, [560.0, 134.0], |ui, mut room| {
            let tint = ui.look().ink;
            let line = room.top(20.0);
            ui.say_in(line, &fault, tint);
            room.top(4.0);
            let style = Field {
                live: true,
                hint: "Path",
                ..Field::default()
            };
            let enter = ui.pressed_in("files.path", &[keys::ENTER, keys::PAD_ENTER]);
            typed = ui.field("files.path", room.top(22.0), &words, &style);
            let mut foot = room.bottom(24.0);
            let cancel = ui.button("files.cancel", foot.right(80.0), "Cancel", true);
            foot.right(8.0);
            let some = !typed.as_ref().unwrap_or(&words).trim().is_empty();
            done = ui.button("files.go", foot.right(80.0), go, some) || enter && some;
            foot.right(8.0);
            let box_ = area(foot.x, foot.y, 110.0, foot.h);
            look = ui.button("files.look", box_, "Look for it...", true);
            if cancel {
                ui.close("files");
            }
        });
        if let Some(words) = &typed {
            self.own = Some(words.clone());
            ui.again();
        }
        let words = typed.unwrap_or(words);
        if !stays {
            self.end(None);
        } else if done {
            ui.close("files");
            self.own = None;
            self.chosen(PathBuf::from(words.trim()), false, ui);
            ui.again();
        } else if look {
            ui.close("files");
            self.own = None;
            if let Some(open) = &mut self.open {
                self.tickets += 1;
                open.ticket = self.tickets;
                open.again = true;
            }
            self.starts = true;
            ui.again();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ending_is_added_once() {
        let add = |p: &str| with_ending(p.into(), "zip");
        assert_eq!(add("/a/Neue Höhle ß"), ("/a/Neue Höhle ß.zip".into(), true));
        assert_eq!(add("/a/b.zip"), ("/a/b.zip".into(), false));
        assert_eq!(add("/a/b.ZIP"), ("/a/b.ZIP".into(), false));
        assert_eq!(add("/a/v1.2"), ("/a/v1.2.zip".into(), true));
        assert_eq!(add("/a/b.zip.Zip"), ("/a/b.zip".into(), false));
        assert_eq!(add("/a/b.zip "), ("/a/b.zip".into(), false));
        assert_eq!(with_ending("/a/b".into(), ""), ("/a/b".into(), false));
    }

    #[test]
    fn saving_asks_with_folder_and_name_together() {
        let ask = Ask {
            name: "zip",
            title: "",
            want: Want::Save,
            kinds: &[],
            ending: "zip",
            folder: "/tmp".into(),
            file: "mine.zip".into(),
        };
        assert_eq!(at(&ask), Some("/tmp/mine.zip".into()));
        assert!(check(&ask, Path::new("/tmp")).is_err());
        assert!(check(&ask, Path::new("/tmp/no such folder/x.zip")).is_err());
    }
}
