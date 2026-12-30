use super::manifest::{self, pair};
use nxparse::gamedata::KeyInfo;

#[derive(PartialEq)]
pub struct Inputs {
    pub id: String,
    pub files: Vec<Vec<u8>>,
}

impl Inputs {
    pub fn group(&self) -> nxparse::gamedata::Group<'_> {
        (
            &self.id,
            self.files.iter().map(|b| Some(b.as_slice())).collect(),
        )
    }
}

pub const FILE: &str = "gamedata/numbers.gd";
pub const LEVELS: [(&str, &str); 7] = [
    ("skill.visitor", "Visitor"),
    ("skill.pushover", "Pushover"),
    ("skill.warrior", "Warrior"),
    ("skill.dominator", "Dominator"),
    ("skill.subjugator", "Subjugator"),
    ("skill.maxed", "Maxed"),
    ("skill.not_that_maxed", "Not That Maxed"),
];
const WORDS: [(&str, &str); 12] = [
    ("jump_speed", "How high the player jumps"),
    ("stateRatio", "How quickly enemies act"),
    ("autoRespawn", "Enemies get up again"),
    ("maxCreep", "Creeps at the same time"),
    ("burnDamage", "Damage of fire"),
    ("noItemDrop", "Enemies drop nothing"),
    ("playerHurt", "Damage to the player"),
    ("playerDmg", "Damage by the player"),
    ("bossHealthRatio", "Health of bosses"),
    ("bossSkill", "Cleverness of bosses"),
    ("runAndGun", "Enemies shoot while they run"),
    ("damage", "damage"),
];

pub fn words(key: &str) -> &str {
    WORDS.iter().find(|w| w.0 == key).map_or(key, |w| w.1)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Own {
    pub times: bool,
    pub number: f64,
}

fn short(number: f64) -> String {
    number.to_string()
}

pub fn shown(info: &KeyInfo, number: f64) -> String {
    match (info.kind, number) {
        ("bool", 0.0) => "no".into(),
        ("bool", _) => "yes".into(),
        _ => short(number),
    }
}

impl Own {
    pub fn shown(&self, info: &KeyInfo) -> String {
        if self.times {
            format!("x {}", short(self.number))
        } else {
            shown(info, self.number)
        }
    }

    pub fn read(words: &str, info: &KeyInfo) -> Result<Option<Own>, String> {
        let words = words.trim().to_lowercase().replace(',', ".");
        if words.is_empty() {
            return Ok(None);
        }
        let own = |times, number| Ok(Some(Own { times, number }));
        if info.kind == "bool" {
            return match words.as_str() {
                "yes" | "y" | "1" | "on" => own(false, 1.0),
                "no" | "n" | "0" | "off" => own(false, 0.0),
                _ => Err("Write yes or no.".into()),
            };
        }
        let number = |words: &str| {
            let number = words.trim().parse::<f64>().ok();
            number.filter(|n| n.is_finite() && (*n >= 0. || info.min < 0.))
        };
        let wrong = "Write a number such as 255, or x 1.5 for half as much again.";
        if let Some(more) = words.strip_prefix(['x', '*']) {
            return own(true, number(more).filter(|n| *n >= 0.).ok_or(wrong)?);
        }
        if let Some(part) = words.strip_suffix('%') {
            return own(
                true,
                number(part).filter(|n| *n >= 0.).ok_or(wrong)? / 100.0,
            );
        }
        let number = number(&words).ok_or(wrong)?;
        if !(info.min..=info.max).contains(&number) {
            let (min, max) = (short(info.min), short(info.max));
            return Err(format!("From {min} to {max}."));
        }
        if info.kind == "i32" && number.fract() != 0.0 {
            return Err("Only whole numbers.".into());
        }
        own(false, number)
    }
}

fn same(line: &str, key: &str) -> bool {
    line.trim_end_matches('*').trim_end() == key
}

pub fn get(text: &str, section: &str, key: &str) -> Option<Own> {
    let mut inside = false;
    let mut out = None;
    for line in text.trim_start_matches('\u{feff}').lines() {
        if let Some(head) = manifest::head(line) {
            inside = head == (section, "");
        } else if inside
            && let Some((name, value)) = pair(line).filter(|p| same(p.0, key))
            && let Ok(number) = value.parse()
        {
            let times = name.ends_with('*');
            out = Some(Own { times, number });
        }
    }
    out
}

pub fn set(text: &str, section: &str, key: &str, own: Option<Own>) -> String {
    let new = own.map(|own| {
        let sign = if own.times { "*=" } else { "=" };
        format!("{key} {sign} {}", short(own.number))
    });
    let new = new.unwrap_or_default();
    manifest::put(text, section, &|name| same(name, key), &new)
}

pub fn says(text: &str) -> Vec<(String, Own)> {
    nxparse::gamedata::keys()
        .filter_map(|k| {
            let own = get(text, k.section, k.key)?;
            let level = LEVELS.iter().find(|l| l.0 == k.section);
            let what = match (level, k.key) {
                (Some(level), key) => format!("{}, {}", level.1, words(key).to_lowercase()),
                (None, "jump_speed") => words(k.key).into(),
                (None, key) => format!(
                    "{}, {key}",
                    crate::plan::kinds::kind_words("actors", k.section)
                ),
            };
            Some((what, own))
        })
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_changed_line_by_line_and_the_game_takes_them() {
        let text = "# mine\n[beast_brute]\nhealth *= 1.5 \ndamage = 35\n\n[player]\n# high\n";
        let info = |section: &str, key: &str| {
            let mut all = nxparse::gamedata::keys();
            all.find(|k| k.section == section && k.key == key).unwrap()
        };
        let health = info("beast_brute", "health");
        let old = get(text, "beast_brute", "health").unwrap();
        assert_eq!(old.shown(&health), "x 1.5");
        assert_eq!(get(text, "player", "health"), None);
        let new = Own::read("255", &health).unwrap();
        let text = set(text, "beast_brute", "health", new);
        assert!(text.contains("# mine\n[beast_brute]\nhealth = 255\ndamage = 35\n"));
        let jump = Own::read("120%", &info("player", "jump_speed")).unwrap();
        let text = set(&text, "player", "jump_speed", jump);
        assert!(text.contains("[player]\njump_speed *= 1.2\n# high\n"));
        let text = set(
            &text,
            "skill.maxed",
            "autoRespawn",
            Own::read("no", &info("skill.maxed", "autoRespawn")).unwrap(),
        );
        assert!(text.ends_with("[skill.maxed]\nautoRespawn = 0\n"));
        let all: Vec<String> = says(&text).into_iter().map(|s| s.0).collect();
        assert!(all.contains(&"Brute, health".to_owned()), "{all:?}");
        assert_eq!(all.len(), 4);
        let text = set(&text, "beast_brute", "health", None);
        assert!(!text.contains("health"));
        for wrong in ["abc", "-3", "1000000", "x"] {
            assert!(Own::read(wrong, &health).is_err(), "{wrong}");
        }
        for level in LEVELS {
            assert!(nxparse::gamedata::keys().any(|k| k.section == level.0));
        }
    }
}
