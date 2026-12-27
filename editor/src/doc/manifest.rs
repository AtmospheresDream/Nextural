use super::disk;
use std::ops::Range;

pub const ENDING: &str = "ending";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MapRow {
    pub id: String,
    pub title: String,
    pub dir: String,
    pub music: String,
    pub sky: String,
    pub sun: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Episode {
    pub id: String,
    pub title: String,
    pub maps: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Campaign {
    pub id: String,
    pub title: String,
    pub about: String,
    pub episodes: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Manifest {
    pub id: String,
    pub title: String,
    pub version: String,
    pub author: String,
    pub about: String,
    pub script: String,
    pub numbers: Vec<String>,
    pub campaigns: Vec<Campaign>,
    pub episodes: Vec<Episode>,
    pub maps: Vec<MapRow>,
}

pub fn head(line: &str) -> Option<(&str, &str)> {
    let inside = line.trim().strip_prefix('[')?.strip_suffix(']')?.trim();
    let (kind, id) = inside
        .split_once(char::is_whitespace)
        .unwrap_or((inside, ""));
    Some((kind, id.trim()))
}

pub fn pair(line: &str) -> Option<(&str, &str)> {
    let line = line.trim();
    if line.starts_with('#') || head(line).is_some() {
        return None;
    }
    line.split_once('=').map(|(k, v)| (k.trim(), v.trim()))
}

fn list(value: &str) -> impl Iterator<Item = String> + '_ {
    let all = value.split([',', '\t', ' ']).filter(|w| !w.is_empty());
    all.map(str::to_owned)
}

fn row(id: &str) -> MapRow {
    MapRow {
        id: id.into(),
        title: id.into(),
        dir: format!("maps/map_{id}"),
        ..MapRow::default()
    }
}

pub fn read(text: &str) -> Manifest {
    let mut out = Manifest::default();
    let mut section = ("", "");
    for line in text.trim_start_matches('\u{feff}').lines() {
        if let Some(new) = head(line) {
            section = new;
            let id = section.1.to_owned();
            match section.0 {
                "map" => out.maps.push(row(&id)),
                "episode" => out.episodes.push(Episode {
                    id,
                    ..Episode::default()
                }),
                "campaign" => out.campaigns.push(Campaign {
                    id,
                    ..Campaign::default()
                }),
                _ => {}
            }
            continue;
        }
        let Some((key, value)) = pair(line) else {
            continue;
        };
        let one = match section.0 {
            "" => match key {
                "id" => &mut out.id,
                "title" => &mut out.title,
                "version" => &mut out.version,
                "author" => &mut out.author,
                "description" => &mut out.about,
                "script" => &mut out.script,
                "gamedata" => {
                    out.numbers.extend(list(value));
                    continue;
                }
                _ => continue,
            },
            "campaign" => match (out.campaigns.last_mut(), key) {
                (Some(now), "title") => &mut now.title,
                (Some(now), "description") => &mut now.about,
                (Some(now), "episode") => {
                    now.episodes.extend(list(value));
                    continue;
                }
                _ => continue,
            },
            "episode" => match (out.episodes.last_mut(), key) {
                (Some(now), "title") => &mut now.title,
                (Some(now), "maps") => {
                    now.maps.extend(list(value).filter(|w| w != ENDING));
                    continue;
                }
                _ => continue,
            },
            "map" => match (out.maps.last_mut(), key) {
                (Some(now), "title") => &mut now.title,
                (Some(now), "dir") => &mut now.dir,
                (Some(now), "bgm") => &mut now.music,
                (Some(now), "sky") => &mut now.sky,
                (Some(now), "sun") => &mut now.sun,
                _ => continue,
            },
            _ => continue,
        };
        value.clone_into(one);
    }
    for map in out.maps.iter_mut().filter(|m| !disk::is_plain(&m.dir)) {
        map.dir = row(&map.id).dir;
    }
    let menu: Vec<String> = out
        .campaigns
        .iter()
        .flat_map(|c| c.episodes.clone())
        .collect();
    let after = usize::MAX;
    out.episodes
        .sort_by_key(|e| menu.iter().position(|id| *id == e.id).unwrap_or(after));
    let order: Vec<String> = out.episodes.iter().flat_map(|e| e.maps.clone()).collect();
    for id in &order {
        if !out.maps.iter().any(|m| m.id == *id) {
            out.maps.push(row(id));
        }
    }
    out.maps
        .sort_by_key(|m| order.iter().position(|id| *id == m.id).unwrap_or(after));
    out
}

fn found(lines: &[String], section: &str) -> Option<Range<usize>> {
    let (kind, id) = section.split_once(' ').unwrap_or((section, ""));
    let from = if section.is_empty() {
        0
    } else {
        lines.iter().position(|l| head(l) == Some((kind, id)))? + 1
    };
    let more = lines.iter().skip(from).position(|l| head(l).is_some());
    Some(from..more.map_or(lines.len(), |n| from + n))
}

fn parts(text: &str) -> (&'static str, &'static str, Vec<String>) {
    let plain = text.strip_prefix('\u{feff}');
    let mark = if plain.is_some() { "\u{feff}" } else { "" };
    let end = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let lines = plain.unwrap_or(text).split_inclusive('\n');
    let whole = |line: &str| {
        if line.ends_with('\n') {
            line.to_owned()
        } else {
            format!("{line}{end}")
        }
    };
    (mark, end, lines.map(whole).collect())
}

pub fn set(text: &str, section: &str, key: &str, value: &str) -> String {
    let value = value.replace(char::is_control, " ");
    let value = value.trim();
    let new = if value.is_empty() {
        String::new()
    } else {
        format!("{key} = {value}")
    };
    put(text, section, &|k| k == key, &new)
}

pub fn put(text: &str, section: &str, mine: &dyn Fn(&str) -> bool, new: &str) -> String {
    let (mark, end, mut lines) = parts(text);
    let range = match found(&lines, section) {
        Some(range) => range,
        None if new.is_empty() => return text.into(),
        None => {
            if lines.last().is_some_and(|l| !l.trim().is_empty()) {
                lines.push(end.into());
            }
            lines.push(format!("[{section}]{end}"));
            lines.len()..lines.len()
        }
    };
    let has = |line: &String| pair(line).is_some_and(|p| mine(p.0));
    let old: Vec<usize> = range.clone().filter(|i| has(&lines[*i])).collect();
    let line = format!("{new}{end}");
    match old.first() {
        Some(first) if !new.is_empty() => {
            if pair(&lines[*first]) != pair(new) {
                lines[*first] = line;
            }
            old.iter().skip(1).rev().for_each(|i| {
                lines.remove(*i);
            });
        }
        Some(_) => old.iter().rev().for_each(|i| {
            lines.remove(*i);
        }),
        None if new.is_empty() => {}
        None => {
            let last = range.clone().rev().find(|i| pair(&lines[*i]).is_some());
            lines.insert(last.map_or(range.start, |i| i + 1), line);
        }
    }
    format!("{mark}{}", lines.concat())
}

pub fn drop_section(text: &str, section: &str) -> String {
    let (mark, _, mut lines) = parts(text);
    if let Some(range) = found(&lines, section).filter(|_| !section.is_empty()) {
        let next = range.end;
        let above = (range.start..next).rev();
        let kept = above.take_while(|i| lines[*i].trim_start().starts_with('#'));
        let kept = kept.count();
        lines.drain(range.start - 1..next - kept);
    }
    format!("{mark}{}", lines.concat())
}

pub fn arrange(text: &str, new: &[Episode]) -> String {
    let old = read(text);
    let mut out = text.to_owned();
    for gone in &old.episodes {
        if !new.iter().any(|e| e.id == gone.id) {
            out = drop_section(&out, &format!("episode {}", gone.id));
        }
    }
    let mut menus: Vec<(String, Vec<String>)> = old
        .campaigns
        .iter()
        .map(|c| (c.id.clone(), vec![]))
        .collect();
    if menus.is_empty() {
        out = set(&out, "campaign main", "title", &old.title);
        menus.push(("main".into(), vec![]));
    }
    let mut now = 0;
    for episode in new {
        let own = old
            .campaigns
            .iter()
            .position(|c| c.episodes.contains(&episode.id));
        now = own.unwrap_or(now);
        menus[now].1.push(episode.id.clone());
        let section = format!("episode {}", episode.id);
        out = set(&out, &section, "title", &episode.title);
        let maps = episode.maps.join(" ");
        out = set(&out, &section, "maps", &format!("{maps} {ENDING}"));
    }
    for (id, episodes) in menus {
        let section = format!("campaign {id}");
        out = if episodes.is_empty() {
            drop_section(&out, &section)
        } else if old
            .campaigns
            .iter()
            .any(|c| c.id == id && c.episodes == episodes)
        {
            out
        } else {
            set(&out, &section, "episode", &episodes.join(", "))
        };
    }
    out
}

pub fn local_id(title: &str, taken: &dyn Fn(&str) -> bool) -> String {
    let mut id = String::new();
    for c in nxmap::letters::plain(title.trim()).to_lowercase().chars() {
        match c {
            'a'..='z' | '0'..='9' => id.push(c),
            _ if !id.is_empty() && !id.ends_with('_') => id.push('_'),
            _ => {}
        }
    }
    id.truncate(20);
    let id = id.trim_end_matches('_');
    let id = if id.is_empty() { "map" } else { id };
    let free = |id: &String| *id != ENDING && nxparse::vfs::map_id_ok(id) && !taken(id);
    let more = (2..).map(|n| format!("{id}_{n}"));
    std::iter::once(id.to_owned())
        .chain(more)
        .find(free)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEMO: &str = "# the head\nformat = 1\nid = demo\ntitle = Demo\n\n[campaign main]\ntitle = Demo\nepisode = one\nepisode = two\n\n# first part\n[episode one]\ntitle = One\nmaps = a b ending\n\n[episode two]\ntitle = Two\nmaps = c ending\n\n# the yard\n[map b]\ntitle = Yard\nbgm = x\n";

    #[test]
    fn maps_stand_in_the_order_they_are_played() {
        let text = "\u{feff}id = demo\r\ntitle = Demo = 1\nauthor = Me\n\n[campaign a]\ntitle = No\n[episode one]\nmaps = second, first third ending\n[ map  first ]\ntitle = First\n# dir = no\ndir = maps/old\n[map second]\nbgm = x\n[map spare]\n";
        let got = read(text);
        assert_eq!((got.id.as_str(), got.title.as_str()), ("demo", "Demo = 1"));
        assert_eq!(got.author, "Me");
        let maps: Vec<_> = got
            .maps
            .iter()
            .map(|m| (m.id.as_str(), m.title.as_str(), m.dir.as_str()))
            .collect();
        assert_eq!(
            maps,
            [
                ("second", "second", "maps/map_second"),
                ("first", "First", "maps/old"),
                ("third", "third", "maps/map_third"),
                ("spare", "spare", "maps/map_spare")
            ]
        );
        assert_eq!(got.maps.first().map(|m| m.music.as_str()), Some("x"));
        assert_eq!(read("no manifest at all"), Manifest::default());
    }

    #[test]
    fn one_line_changes_and_the_rest_stays() {
        let new = set(DEMO, "map b", "bgm", "zortch61");
        assert_eq!(new, DEMO.replace("bgm = x", "bgm = zortch61"));
        let new = set(DEMO, "", "author", "Me\nand you ");
        assert_eq!(
            new,
            DEMO.replace("title = Demo\n\n", "title = Demo\nauthor = Me and you\n\n")
        );
        assert_eq!(set(DEMO, "map b", "bgm", ""), DEMO.replace("bgm = x\n", ""));
        assert_eq!(set(DEMO, "map z", "bgm", ""), DEMO);
        let new = set(DEMO, "map a", "title", "Start");
        assert_eq!(new, format!("{DEMO}\n[map a]\ntitle = Start\n"));
        let windows = "\u{feff}id = x\r\n[map a]\r\ntitle = A";
        assert_eq!(
            set(windows, "map a", "sky", "night"),
            "\u{feff}id = x\r\n[map a]\r\ntitle = A\r\nsky = night\r\n"
        );
    }

    #[test]
    fn maps_move_between_episodes_and_empty_ones_go() {
        let mut order = read(DEMO).episodes;
        assert_eq!(arrange(DEMO, &order), DEMO);
        let c = order[1].maps.remove(0);
        order[0].maps.insert(1, c);
        order.remove(1);
        let new = arrange(DEMO, &order);
        assert_eq!(
            new,
            "# the head\nformat = 1\nid = demo\ntitle = Demo\n\n[campaign main]\ntitle = Demo\nepisode = one\n\n# first part\n[episode one]\ntitle = One\nmaps = a c b ending\n\n# the yard\n[map b]\ntitle = Yard\nbgm = x\n"
        );
        order.push(Episode {
            id: "last".into(),
            title: "Last".into(),
            maps: vec!["b".into()],
        });
        order[0].maps.pop();
        let new = read(&arrange(&new, &order));
        assert_eq!(new.episodes, order);
        assert_eq!(new.campaigns[0].episodes, ["one", "last"]);
    }

    #[test]
    fn a_title_becomes_a_free_name() {
        let taken = |id: &str| id == "yard" || id == "yard_2";
        for (title, id) in [
            ("Yard", "yard_3"),
            ("  The Old -- Yard! ", "the_old_yard"),
            ("Ending", "ending_2"),
            ("Größe", "groesse"),
            ("!", "map"),
        ] {
            assert_eq!(local_id(title, &taken), id);
            assert!(nxparse::vfs::map_id_ok(id), "{id}");
        }
    }
}
