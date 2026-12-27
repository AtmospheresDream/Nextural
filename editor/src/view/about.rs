use std::collections::HashMap;
use std::sync::OnceLock;

const LIST: &str = include_str!("textures.txt");

fn all() -> &'static HashMap<String, Vec<&'static str>> {
    static ALL: OnceLock<HashMap<String, Vec<&'static str>>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all: HashMap<String, Vec<&str>> = HashMap::new();
        for line in LIST.lines() {
            let (words, names) = line.split_once(':').unwrap_or_default();
            for name in names.split_whitespace() {
                let tile = name.starts_with(|c: char| c.is_ascii_digit());
                let name = if tile {
                    format!("tile{name}")
                } else {
                    name.into()
                };
                all.entry(name).or_default().extend(words.split(' '));
            }
        }
        all
    })
}

pub fn words(name: &str) -> &'static [&'static str] {
    all().get(name).map_or(&[], Vec::as_slice)
}

pub fn fits(name: &str, find: &str) -> bool {
    let low = name.to_lowercase();
    find.split_whitespace()
        .all(|part| low.contains(part) || words(name).iter().any(|word| word.starts_with(part)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn textures_are_found_by_what_they_show() {
        assert!(fits("tile514", "rust"));
        assert!(fits("tile514", "rusty pan"));
        assert!(fits("tile514", "514"));
        assert!(fits("lightile03", "yellow lamp"));
        assert!(!fits("tile514", "snow"));
        assert!(!fits("my_wall", "rust"));
        assert!(fits("My_Wall", "wall"));
        assert!(all().len() > 480);
    }
}
