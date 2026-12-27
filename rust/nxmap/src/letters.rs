pub fn spelled(letter: char) -> Option<&'static str> {
    Some(match letter {
        'ä' | 'æ' => "ae",
        'ö' | 'œ' => "oe",
        'ü' => "ue",
        'Ä' | 'Æ' => "Ae",
        'Ö' | 'Œ' => "Oe",
        'Ü' => "Ue",
        'ß' => "ss",
        'ẞ' => "SS",
        'à' | 'á' | 'â' | 'ã' | 'å' | 'ą' | 'ă' => "a",
        'À' | 'Á' | 'Â' | 'Ã' | 'Å' | 'Ą' | 'Ă' => "A",
        'ç' | 'ć' | 'č' => "c",
        'Ç' | 'Ć' | 'Č' => "C",
        'ď' | 'đ' | 'ð' => "d",
        'Ď' | 'Đ' | 'Ð' => "D",
        'è' | 'é' | 'ê' | 'ë' | 'ę' | 'ě' => "e",
        'È' | 'É' | 'Ê' | 'Ë' | 'Ę' | 'Ě' => "E",
        'ğ' => "g",
        'Ğ' => "G",
        'ì' | 'í' | 'î' | 'ï' | 'ı' => "i",
        'Ì' | 'Í' | 'Î' | 'Ï' | 'İ' => "I",
        'ł' => "l",
        'Ł' => "L",
        'ñ' | 'ń' | 'ň' => "n",
        'Ñ' | 'Ń' | 'Ň' => "N",
        'ò' | 'ó' | 'ô' | 'õ' | 'ø' | 'ő' => "o",
        'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ø' | 'Ő' => "O",
        'ř' => "r",
        'Ř' => "R",
        'ś' | 'š' | 'ş' | 'ș' => "s",
        'Ś' | 'Š' | 'Ş' | 'Ș' => "S",
        'ť' | 'ț' | 'ţ' => "t",
        'Ť' | 'Ț' | 'Ţ' => "T",
        'þ' => "th",
        'Þ' => "Th",
        'ù' | 'ú' | 'û' | 'ů' | 'ű' => "u",
        'Ù' | 'Ú' | 'Û' | 'Ů' | 'Ű' => "U",
        'ý' | 'ÿ' => "y",
        'Ý' | 'Ÿ' => "Y",
        'ź' | 'ż' | 'ž' => "z",
        'Ź' | 'Ż' | 'Ž' => "Z",
        '‘' | '’' | '‚' => "'",
        '“' | '”' | '„' | '«' | '»' => "\"",
        '–' | '—' => "-",
        '…' => "...",
        '\u{a0}' | '\u{202f}' => " ",
        _ => return None,
    })
}

pub fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last = None;
    for letter in text.chars() {
        match (letter, last) {
            _ if letter.is_ascii() => out.push(letter),
            ('\u{308}', Some('a' | 'o' | 'u' | 'A' | 'O' | 'U')) => out.push('e'),
            _ => out.push_str(spelled(letter).unwrap_or_default()),
        }
        last = Some(letter);
    }
    out
}

pub fn odd(text: &str) -> Option<char> {
    text.chars().find(|c| !c.is_ascii())
}

pub const LACKS: &str = "The game has no";

pub fn about(letter: char) -> String {
    match spelled(letter) {
        Some(plain) => format!("{LACKS} {letter}. Write {plain} for it."),
        None => format!("{LACKS} {letter}. It only has the letters a to z."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_the_game_does_not_have_are_spelled_out() {
        assert_eq!(plain("Große Halle"), "Grosse Halle");
        assert_eq!(plain("Kühlhaus Süd"), "Kuehlhaus Sued");
        assert_eq!(plain("Ku\u{308}hl"), "Kuehl");
        assert_eq!(plain("Café „Łódź“ – 1\n2"), "Cafe \"Lodz\" - 1\n2");
        assert_eq!(plain("Привет 1"), " 1");
        assert_eq!(odd("Halle"), None);
        assert_eq!(odd("Tür"), Some('ü'));
        assert_eq!(about('ü'), "The game has no ü. Write ue for it.");
    }
}
