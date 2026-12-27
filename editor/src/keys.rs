pub type Mods = u16;
pub const SHIFT: Mods = 0x0003;
pub const CTRL: Mods = 0x00C0;
pub const ALT: Mods = 0x0100;
pub const ALT_GR: Mods = 0x4200;

pub const BACK: u32 = 8;
pub const TAB: u32 = 9;
pub const ENTER: u32 = 13;
pub const ESC: u32 = 27;
pub const SPACE: u32 = 32;
pub const DELETE: u32 = 127;
pub const F1: u32 = 0x4000_003A;
pub const HOME: u32 = 0x4000_004A;
pub const PAGE_UP: u32 = 0x4000_004B;
pub const END: u32 = 0x4000_004D;
pub const PAGE_DOWN: u32 = 0x4000_004E;
pub const RIGHT: u32 = 0x4000_004F;
pub const LEFT: u32 = 0x4000_0050;
pub const DOWN: u32 = 0x4000_0051;
pub const UP: u32 = 0x4000_0052;
pub const PAD_ENTER: u32 = 0x4000_0058;

const NAMES: [(&str, u32); 18] = [
    ("Backspace", BACK),
    ("Tab", TAB),
    ("Enter", ENTER),
    ("Esc", ESC),
    ("Space", SPACE),
    ("Del", DELETE),
    ("Home", HOME),
    ("End", END),
    ("PageUp", PAGE_UP),
    ("PageDown", PAGE_DOWN),
    ("Right", RIGHT),
    ("Left", LEFT),
    ("Down", DOWN),
    ("Up", UP),
    ("Plus", 0x2B),
    ("Shift", 0x4000_00E1),
    ("Ctrl", 0x4000_00E0),
    ("Alt", 0x4000_00E2),
];

pub fn shift(mods: Mods) -> bool {
    mods & SHIFT != 0
}

pub fn ctrl(mods: Mods) -> bool {
    mods & CTRL != 0 && mods & ALT_GR == 0
}

pub fn alt(mods: Mods) -> bool {
    mods & ALT != 0 && mods & ALT_GR == 0
}

fn plain(mods: Mods) -> [bool; 3] {
    [shift(mods), ctrl(mods), alt(mods)]
}

pub fn read(words: &str) -> Option<(u32, Mods)> {
    let mut mods = 0;
    let mut rest = words;
    loop {
        let (mask, next) = if let Some(next) = rest.strip_prefix("Ctrl+") {
            (0x40, next)
        } else if let Some(next) = rest.strip_prefix("Shift+") {
            (0x01, next)
        } else if let Some(next) = rest.strip_prefix("Alt+") {
            (0x100, next)
        } else {
            break;
        };
        mods |= mask;
        rest = next;
    }
    if let Some((_, code)) = NAMES.iter().find(|n| n.0 == rest) {
        return Some((*code, mods));
    }
    if let Some(n) = rest.strip_prefix('F').and_then(|n| n.parse::<u32>().ok()) {
        return (1..=12).contains(&n).then_some((F1 + n - 1, mods));
    }
    let mut letters = rest.chars();
    match (letters.next(), letters.next()) {
        (Some(c), None) => Some((c.to_ascii_lowercase() as u32, mods)),
        _ => None,
    }
}

pub fn write(code: u32, mods: Mods) -> Option<String> {
    let name = match NAMES.iter().find(|n| n.1 == code) {
        Some(("Shift" | "Ctrl", _)) => return None,
        Some((name, _)) => (*name).to_string(),
        None if (F1..F1 + 12).contains(&code) => format!("F{}", code - F1 + 1),
        None => {
            let letter = char::from_u32(code).filter(|c| code < 0x4000_0000 && !c.is_control())?;
            letter.to_uppercase().to_string()
        }
    };
    let part = |on: bool, words: &'static str| if on { words } else { "" };
    let [shift, ctrl, alt] = plain(mods);
    Some(
        [
            part(ctrl, "Ctrl+"),
            part(shift, "Shift+"),
            part(alt, "Alt+"),
            &name,
        ]
        .concat(),
    )
}

pub fn same(want: (u32, Mods), code: u32, mods: Mods) -> bool {
    let turned = want.0 == 0x2B && code == 0x3D && plain(mods) == plain(want.1 | 1);
    let pad = match want.0 {
        0x2B => code == 0x4000_0057,
        0x2D => code == 0x4000_0056,
        _ => false,
    };
    turned || (want.0 == code || pad) && plain(want.1) == plain(mods)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_read_as_they_are_written() {
        assert_eq!(read("Ctrl+Z"), Some((122, 0x40)));
        assert_eq!(read("Shift+W"), Some((119, 1)));
        assert_eq!(read("F9"), Some((0x4000_0042, 0)));
        assert_eq!(read("["), Some((91, 0)));
        assert_eq!(read("Ctrl+Plus"), Some((0x2B, 0x40)));
        assert_eq!(read("Nothing"), None);
        assert_eq!(read(""), None);
        assert_eq!(read("F13"), None);
    }

    #[test]
    fn pressed_keys_are_written_as_they_are_read() {
        for words in [
            "Ctrl+Z",
            "Shift+W",
            "F9",
            "[",
            "Ctrl+Shift+Del",
            "Ctrl+Plus",
        ] {
            let (code, mods) = read(words).unwrap_or_default();
            assert_eq!(write(code, mods).as_deref(), Some(words));
        }
        assert_eq!(write(0x4000_00E1, 1), None);
    }

    #[test]
    fn the_third_letter_on_a_key_is_no_command() {
        assert!(!ctrl(0x40 | 0x200) && ctrl(0x80) && !alt(0x200));
    }

    #[test]
    fn left_and_right_shift_are_the_same() {
        let want = (119, 1);
        assert!(same(want, 119, 1) && same(want, 119, 2) && same(want, 119, 2 | 0x1000));
        assert!(!same(want, 119, 0) && !same(want, 119, 0x41));
    }
}
