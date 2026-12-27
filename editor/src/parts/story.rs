use crate::code::helper::with_line;
use crate::desk::Desk;
use crate::doc::{disk, manifest};

const MAIN: &str = "scripts/main.luau";
const NAMES: [&str; 2] = ["story", "shows_story"];
const SCRIPT: &str = include_str!("../../starts/story.luau");
const WIDE: usize = 35;
pub const ROOM: usize = 15;

pub fn lines(words: &str) -> usize {
    let row = |row: &str| {
        let (mut lines, mut long) = (0, 0);
        for word in row.split_whitespace() {
            if long == 0 || long + word.len() > WIDE {
                (lines, long) = (lines + 1, word.len());
            } else {
                long += 1 + word.len();
            }
        }
        lines.max(1)
    };
    words.lines().filter(|l| !l.is_empty()).map(row).sum()
}

pub fn file(map: &str) -> String {
    format!("ui/story/{map}.txt")
}

fn shows(desk: &mut Desk) -> Result<(&'static str, bool), String> {
    for name in NAMES {
        match desk.doc.text(&format!("scripts/{name}.luau"))? {
            None => return Ok((name, false)),
            Some(text) if text.contains("ui/story/") => return Ok((name, true)),
            Some(_) => {}
        }
    }
    Err("The names of the script that shows a story are all taken in this mod.".into())
}

pub fn write(desk: &mut Desk, map: &str, title: &str, words: &str) -> Result<(), String> {
    let words = words.trim_end();
    let own = file(map);
    let step = format!("Story of {title}");
    if desk.doc.back_to_text(&step, &own, words) {
        return Ok(());
    }
    if words.is_empty() {
        return desk.doc.write_all(&step, true, &[(&own, None)]);
    }
    let words = format!("{words}\n");
    let mut all = vec![(own, words)];
    let (name, there) = shows(desk)?;
    let shows = format!("scripts/{name}.luau");
    if !there {
        all.push((shows.clone(), SCRIPT.into()));
    }
    let script = desk.doc.manifest().script.clone();
    let main = if script.is_empty() { MAIN } else { &script };
    if main != shows {
        let old = desk.doc.text(main)?.unwrap_or_default();
        all.push((main.into(), with_line(&old, name)));
    }
    if script.is_empty() {
        let text = desk.doc.text(disk::MANIFEST)?;
        let text = text.ok_or("There is no mod.txt here yet.")?;
        let text = manifest::set(&text, "", "script", MAIN);
        all.push((disk::MANIFEST.into(), text));
    }
    let all: Vec<(&str, Option<&str>)> = all
        .iter()
        .map(|(file, text)| (file.as_str(), Some(text.as_str())))
        .collect();
    desk.doc.write_all(&step, true, &all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_counted_as_the_script_breaks_them() {
        assert_eq!(lines(""), 0);
        assert_eq!(lines("The lift stopped.\n\nNow walk."), 2);
        assert_eq!(lines(&"a".repeat(90)), 1);
        let one = "aaaaaaaaaaaaaaaaa bbbbbbbbbbbbbbbbbb";
        assert_eq!((one.len(), lines(one)), (36, 1));
        assert_eq!(lines(&format!("{one} c")), 2);
    }
}
