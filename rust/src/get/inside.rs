use super::{Archive, Entry, open::owned, paper};
use crate::mods::Summary;
use crate::{content, gamedata, vfs};
use std::collections::BTreeMap;

pub const OPEN_WORK_MAX: u64 = 6_000_000_000;
const SMALL: u32 = 37;
const SOURCE_MAX: usize = 256 << 10;
const MOVERS_MAX: u32 = 16 << 20;
const PICTURES_MAX: u64 = 1 << 30;
const NEEDED: [(&str, &str); 3] = [
    ("map.mdx4", "cannot be played"),
    ("map.zone", "has no start, no things and no exit"),
    ("map.surf", "has no pictures on its walls"),
];
const ENDS: [&str; 24] = [
    "app", "biz", "cc", "co", "com", "de", "dev", "eu", "gg", "info", "io", "link", "ly", "me",
    "net", "online", "org", "ru", "shop", "site", "store", "top", "tv", "xyz",
];

type Placed<'a> = BTreeMap<String, &'a Entry<'a>>;

fn hidden(text: &str) -> Option<char> {
    text.chars().find(|&c| {
        matches!(c, '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
            || c.is_control() && c != '\t'
    })
}

fn address(text: &str) -> Option<&str> {
    let edge = |c: char| c.is_whitespace() || ",;()[]{}<>\"'|".contains(c);
    let found = text.split(edge).find(|word| {
        let low = word.to_lowercase();
        let host = low.trim_start_matches(['/', '\\']);
        let host = host.split(['/', ':', '?', '#']).next().unwrap_or_default();
        let host = host.trim_end_matches(['.', '!']);
        low.contains("://")
            || low.contains("www.")
            || host.rsplit_once('.').is_some_and(|(name, end)| {
                ENDS.contains(&end) && name.ends_with(|c: char| c.is_ascii_alphanumeric())
            })
    });
    found.map(|word| word.trim_end_matches(['.', '!']))
}

pub fn check_words(what: &str, text: &str) -> Result<(), String> {
    if let Some(c) = hidden(text) {
        let joined = if c == '\u{200d}' {
            " It joins several emoji into one. Take emoji that are one character."
        } else {
            ""
        };
        return Err(format!(
            "{what} has a hidden character in it, U+{:04X}.{joined}",
            u32::from(c)
        ));
    }
    match address(text) {
        Some(word) => Err(format!(
            "{what} has an address in it: {word}. Links are not allowed. If it is the end of a sentence, put a space after the dot."
        )),
        None => Ok(()),
    }
}

pub fn words(about: &Summary) -> Vec<(&'static str, &str)> {
    let mut all = vec![
        ("The title", about.title.as_str()),
        ("The author in mod.txt", &about.author),
        ("The description", &about.description),
    ];
    for campaign in &about.campaigns {
        all.push(("The title of a campaign", &campaign.title));
        let titles = campaign.episode_titles.iter();
        all.extend(titles.map(|t| ("The title of an episode", t.as_str())));
    }
    let titles = about.map_titles.iter();
    all.extend(titles.map(|t| ("The title of a level", t.as_str())));
    all
}

pub fn check_names(about: &Summary) -> Result<(), String> {
    let mut names = [("id", &about.id), ("title", &about.title)].into_iter();
    names
        .find(|(_, text)| owned(text))
        .map_or(Ok(()), |(what, text)| {
            Err(format!(
                "The {what} {text} is kept for Nextural itself. Take one without that name in it."
            ))
        })
}

fn placed<'a>(found: &'a Archive<'a>) -> Result<Placed<'a>, String> {
    let mut all: Placed<'a> = BTreeMap::new();
    for entry in found.entries.iter().filter(|e| !paper(e.path)) {
        let place = vfs::place(&found.about.id, &found.about.maps, entry.path)?;
        if let Some(other) = all.insert(place, entry) {
            return Err(format!(
                "{}: the game takes {} for the same file, only one of them can be in the mod",
                entry.path, other.path
            ));
        }
    }
    Ok(all)
}

fn named(found: &Archive<'_>, places: &Placed<'_>) -> Result<(), String> {
    let about = &found.about;
    let scripts = Some(&about.main).filter(|path| !path.is_empty());
    for path in scripts.into_iter().chain(&about.gamedata) {
        if !places.contains_key(&path.to_ascii_lowercase()) {
            return Err(format!(
                "mod.txt: it names {path}, but there is no such file in the mod"
            ));
        }
    }
    let entrance = |map: &str| {
        let endless = about.campaigns.iter().filter(|c| c.endless);
        endless
            .flat_map(|c| &c.episodes)
            .any(|(_, maps)| maps.first().is_some_and(|first| first == map))
    };
    for (map, folder) in about.maps.iter().filter(|(map, _)| !entrance(map)) {
        for (file, why) in NEEDED {
            if !places.contains_key(&format!("custom/map_{}__{map}/{file}", about.id)) {
                return Err(format!(
                    "The level {map} {why}, {folder}/{file} is missing."
                ));
            }
        }
    }
    Ok(())
}

fn bones(path: &str, data: &[u8], places: &Placed<'_>) -> Result<(), &'static str> {
    let skeleton = path
        .strip_suffix("_anim.xska")
        .and_then(|name| places.get(&format!("{name}.xskb")))
        .and_then(|entry| entry.data().ok());
    skeleton.map_or(Ok(()), |skeleton| content::bones(&skeleton, data))
}

fn readable(path: &str, entry: &Entry<'_>, data: &[u8], places: &Placed<'_>) -> Result<(), String> {
    let folder = path
        .strip_suffix("mover.script")
        .or_else(|| path.strip_suffix("map.zone"))
        .filter(|folder| folder.ends_with('/'));
    let movers = folder.and_then(|folder| places.get(&format!("{folder}moverdata.mdv4")));
    if movers.is_some_and(|movers| movers.size > MOVERS_MAX) {
        return Err("the moverData.mdv4 beside it is larger than any that the game reads".into());
    }
    let movers = movers
        .map(|movers| movers.data())
        .transpose()
        .map_err(|_| "the file beside it is damaged")?;
    let low = entry.path.to_ascii_lowercase();
    content::accept(&low, data, movers.as_deref().unwrap_or_default())?;
    if low.ends_with(".luau") {
        if data.len() > SOURCE_MAX {
            return Err("larger than 256 KiB, the game does not run it".into());
        }
        if data
            .first()
            .is_some_and(|c| *c < b' ' && !c.is_ascii_whitespace())
        {
            return Err("this is not a script in text form".into());
        }
        content::script(data)?;
    }
    if low.ends_with(".gd") {
        gamedata::usable(data)?;
    }
    bones(path, data, places).map_err(String::from)
}

pub fn check_inside(
    found: &Archive<'_>,
    of_the_game: impl Fn(u32, u32) -> bool,
) -> Result<(), String> {
    let places = placed(found)?;
    named(found, &places)?;
    let mut pictures: BTreeMap<&str, u64> = BTreeMap::new();
    for entry in found.entries.iter().filter(|e| paper(e.path)) {
        let data = entry.data().unwrap_or_default();
        if data.contains(&0) || std::str::from_utf8(&data).is_err() {
            return Err(format!("{}: this is not a text saved as UTF-8", entry.path));
        }
    }
    for (path, entry) in &places {
        let say = |why: &str| format!("{}: {why}", entry.path);
        if entry.size >= SMALL && of_the_game(entry.size, entry.crc) {
            return Err(say("this is a file of the game, it must not be in a mod"));
        }
        let data = entry.data().map_err(|_| say("the file is damaged"))?;
        readable(path, entry, &data, &places).map_err(|why| say(&why))?;
        if path.starts_with("custom/map_") && path.ends_with(".png") {
            let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
            let sum = pictures.entry(folder).or_default();
            *sum = sum.saturating_add(content::picture(&data));
            if *sum > PICTURES_MAX {
                return Err(say(
                    "the pictures of this level unpack to more than 1 GiB together, the game leaves some of them out",
                ));
            }
        }
    }
    Ok(())
}
