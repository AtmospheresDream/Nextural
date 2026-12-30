pub const FILE: &str = "scripts/map.luau";
pub const TEXT: &str = include_str!("helper/map.luau");
pub const TYPES: &str = include_str!("helper/types.luau");
const MARK: &str = "local QUARRY = ";

pub fn is_ours(text: &str) -> bool {
    if !text.starts_with(MARK) {
        return false;
    }
    let (length, digest) = match number(text) {
        2 => (8525, 0xddb1b7ccee298b23),
        3 => (17411, 0x4e8673fa484a4aaa),
        4 => (24464, 0x5366b448eeadae74),
        _ => return true,
    };
    let old = text.replace("\r\n", "\n");
    old.len() == length
        && old.bytes().fold(0xcbf29ce484222325u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        }) == digest
}

fn number(text: &str) -> u32 {
    let rest = text.strip_prefix(MARK).and_then(|r| r.lines().next());
    rest.and_then(|n| n.trim().parse().ok()).unwrap_or(0)
}

pub fn is_old(text: &str) -> bool {
    is_ours(text) && number(text) < number(TEXT)
}

pub fn names_file(map: &str) -> String {
    format!("scripts/names/{map}.luau")
}

const TAKEN: [&str; 3] = ["map", "main", "story"];

pub fn map_file(map: &str, main: &str) -> String {
    let own = format!("scripts/{map}.luau");
    if TAKEN.contains(&map) || own == main {
        format!("scripts/maps/{map}.luau")
    } else {
        own
    }
}

pub fn head(map: &str) -> String {
    format!("local map = require(\"map\")(\"{map}\")\n")
}

pub fn is_made(file: &str, text: &str) -> bool {
    file.starts_with("scripts/names/") || file == FILE && is_ours(text)
}

pub fn with_line(main: &str, map: &str) -> String {
    let line = format!("require(\"{map}\")\n");
    let sheet = super::sheet::Sheet::new(main);
    let mut requires = sheet.calls.iter();
    if requires.any(|c| c.on == "require" && c.first.as_deref() == Some(map)) {
        return main.into();
    }
    let first = sheet
        .tokens
        .iter()
        .find(|t| t.kind != super::lex::Kind::Note);
    let at = first.map_or(main.len(), |t| sheet.range(sheet.line(t.from), main).start);
    let gap = if at == 0 || main[..at].ends_with('\n') {
        ""
    } else {
        "\n"
    };
    format!("{}{gap}{line}{}", &main[..at], &main[at..])
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::code::host::Checker;

    #[test]
    fn the_helper_is_sound_and_offers_what_its_types_say() {
        assert!(is_ours(TEXT) && !is_old(TEXT) && is_old("local QUARRY = 0\n"));
        assert!(!is_ours("local QUARRY = 3\nreturn custom\n"));
        let checker = Checker::new().unwrap();
        checker.put("map", Some(TEXT));
        checker.put("names/a", Some("return {}\n"));
        let rows = checker.check("map");
        assert!(rows.iter().all(|r| r.kind != "syntax"), "{rows:?}");
        for name in ["thing", "on", "say"] {
            assert!(TEXT.contains(&format!("\n        {name} = ")) && TYPES.contains(name));
        }
    }

    #[test]
    fn a_map_never_shares_its_script_with_another_part() {
        let of = |map| map_file(map, "scripts/first.luau");
        assert_eq!(of("hall"), "scripts/hall.luau");
        for map in ["map", "main", "story", "first"] {
            assert_eq!(of(map), format!("scripts/maps/{map}.luau"));
        }
    }

    #[test]
    fn a_map_is_named_once_in_the_first_script() {
        assert_eq!(with_line("", "hall"), "require(\"hall\")\n");
        let main = "-- mine\n\nlocal a = 1\n";
        let with = with_line(main, "hall");
        assert_eq!(with, "-- mine\n\nrequire(\"hall\")\nlocal a = 1\n");
        assert_eq!(with_line(&with, "hall"), with);
        assert_eq!(with_line("-- mine", "hall"), "-- mine\nrequire(\"hall\")\n");
    }
}
