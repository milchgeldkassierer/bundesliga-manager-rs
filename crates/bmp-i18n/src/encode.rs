//! Between Unicode, in which translations are written, and the bytes the game draws.
//!
//! The game's text is code page 437 with a twist (`docs/re/font.md`): the bitmap fonts have
//! the 95 glyphs of ASCII, and seven of them are German letters that took the places of
//! `[ ] { | } ~` (and of `\` for Ö, reachable only through its CP437 code). The sources
//! write the German letters either way: `b"VERL{NGERN"` or `b"VERF\x9aGBAR"`.
//! `tools/i18n/textenc.py` is the same table for the translation tool.

/// The mod's euro sign (`bmp_formats::font::EURO`).
pub const EURO: u8 = 0xd5;

/// The German letters in the font slots, and in CP437.
const SLOTS: [(u8, char); 6] = [
    (b'[', 'Ä'),
    (b']', 'Ü'),
    (b'{', 'ä'),
    (b'|', 'ö'),
    (b'}', 'ü'),
    (b'~', 'ß'),
];
const CP437: [(u8, char); 7] = [
    (0x8e, 'Ä'),
    (0x99, 'Ö'),
    (0x9a, 'Ü'),
    (0x84, 'ä'),
    (0x94, 'ö'),
    (0x81, 'ü'),
    (0xe1, 'ß'),
];

/// The letters other languages need that the port drew glyphs for, and their byte codes
/// (`bmp_formats::font::ACCENT_CODES`; IBM code page 850). The game installs the glyphs
/// when a language is selected; German never writes these codes.
pub const ACCENTS: [(u8, char); 14] = [
    (0x85, 'à'),
    (0x8a, 'è'),
    (0x82, 'é'),
    (0x8d, 'ì'),
    (0x95, 'ò'),
    (0x97, 'ù'),
    (0xb7, 'À'),
    (0xd4, 'È'),
    (0x90, 'É'),
    (0xde, 'Ì'),
    (0xe3, 'Ò'),
    (0xeb, 'Ù'),
    (0xa6, 'ª'),
    (0xa7, 'º'),
];

/// The characters of a byte text of the game; `None` when it holds a byte that is no text.
pub fn decode(text: &[u8]) -> Option<String> {
    text.iter()
        .map(|&b| {
            let german = SLOTS
                .iter()
                .chain(&CP437)
                .chain(&ACCENTS)
                .find(|&&(code, _)| code == b);
            match german {
                Some(&(_, c)) => Some(c),
                None if b == EURO => Some('€'),
                None if (0x20..0x7f).contains(&b) || b == b'\n' => Some(char::from(b)),
                None => None,
            }
        })
        .collect()
}

/// Whether a byte text writes its German letters in CP437 (`\x84`) instead of the font
/// slots (`{`): code that upper-cases or compares text only knows the CP437 codes
/// (`text_to_upper_de`), so a translation follows its German text.
pub fn uses_cp437(text: &[u8]) -> bool {
    text.iter().any(|b| CP437.iter().any(|(code, _)| code == b))
}

/// What is drawn for a character the fonts have no glyph for, i.e. one that is not in
/// [`ACCENTS`] (`docs/i18n/PLAN.md`, "Glyphs"): the letter without its accent, in Italian
/// followed by an apostrophe as Italian text without accented letters is traditionally
/// written. `None`: the character cannot be drawn at all.
pub fn fallback(c: char, lang: &str) -> Option<String> {
    let plain = match c {
        'œ' => "oe",
        'Œ' => "OE",
        'æ' => "ae",
        'Æ' => "AE",
        '«' | '»' | '“' | '”' => "\"",
        '‘' | '’' => "'",
        '¿' => "?",
        '¡' => "!",
        '–' | '—' => "-",
        '…' => "...",
        '\u{a0}' => " ",
        _ => "",
    };
    if !plain.is_empty() {
        return Some(plain.to_string());
    }
    let base = match c {
        'à' | 'á' | 'â' | 'ã' | 'å' => 'a',
        'À' | 'Á' | 'Â' | 'Ã' | 'Å' => 'A',
        'ç' => 'c',
        'Ç' => 'C',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'È' | 'É' | 'Ê' | 'Ë' => 'E',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'Ì' | 'Í' | 'Î' | 'Ï' => 'I',
        'ñ' => 'n',
        'Ñ' => 'N',
        'ò' | 'ó' | 'ô' | 'õ' => 'o',
        'Ò' | 'Ó' | 'Ô' | 'Õ' => 'O',
        'ù' | 'ú' | 'û' => 'u',
        'Ù' | 'Ú' | 'Û' => 'U',
        'ý' | 'ÿ' => 'y',
        'Ý' | 'Ÿ' => 'Y',
        _ => return None,
    };
    let mut out = String::from(base);
    if lang == "it" {
        out.push('\'');
    }
    Some(out)
}

/// The bytes the game draws for `text` in language `lang`, with the German letters in
/// CP437 when `cp437` is set and in the font slots otherwise, and the characters that
/// have no glyph: they are drawn by their [`fallback`], or as a blank when they have none.
pub fn encode(text: &str, lang: &str, cp437: bool) -> (Vec<u8>, Vec<char>) {
    let mut out = Vec::with_capacity(text.len());
    let mut missing = Vec::new();
    for c in text.chars() {
        let german = if cp437 {
            CP437.iter().find(|&&(_, g)| g == c)
        } else {
            // Ö has no slot of its own: its glyph is reached through the CP437 code.
            SLOTS
                .iter()
                .find(|&&(_, g)| g == c)
                .or(CP437.iter().find(|&&(_, g)| g == c && c == 'Ö'))
        };
        match german {
            Some(&(code, _)) => out.push(code),
            None if c == '€' => out.push(EURO),
            None if ACCENTS.iter().any(|a| a.1 == c) => {
                out.extend(ACCENTS.iter().find(|a| a.1 == c).map(|a| a.0));
            }
            // Between the singular and the plural of a translation (`crate::count_form`).
            None if c == '|' => out.push(crate::FORMS),
            // The slots of these characters hold the German letters.
            None if !cp437 && "[]{}~".contains(c) => {
                missing.push(c);
                out.push(b' ');
            }
            None if (' '..='~').contains(&c) || c == '\n' => out.push(c as u8),
            None => {
                missing.push(c);
                match fallback(c, lang) {
                    Some(drawn) => out.extend_from_slice(drawn.as_bytes()),
                    None => out.push(b' '),
                }
            }
        }
    }
    (out, missing)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn german_letters_in_both_spellings() {
        assert_eq!(decode(b"VERL{NGERN").unwrap(), "VERLäNGERN");
        assert_eq!(
            decode(b"AUSW[RTS, DR]CKEN, Fu~ball").unwrap(),
            "AUSWÄRTS, DRÜCKEN, Fußball"
        );
        assert_eq!(
            decode(b"VERF\x9aGBAR \x99L 5 \xd5").unwrap(),
            "VERFÜGBAR ÖL 5 €"
        );
        assert_eq!(decode(b"\x01"), None);
        assert!(uses_cp437(b"VERF\x9aGBAR") && !uses_cp437(b"VERL{NGERN"));
        assert_eq!(
            encode("AUSWÄRTS Öl für 5 €", "de", false).0,
            b"AUSW[RTS \x99l f}r 5 \xd5"
        );
        assert_eq!(encode("AUSWÄRTS Öl", "de", true).0, b"AUSW\x8eRTS \x99l");
    }

    /// Every German text comes back as it was written, in the spelling it was written in.
    #[test]
    fn german_round_trip() {
        for text in [
            &b"Zur}ck zum B}ro"[..],
            b"L\x8eDT DIE SPIELST\x8eNDE",
            b"Stra~e 12 !",
        ] {
            let unicode = decode(text).unwrap();
            assert_eq!(
                encode(&unicode, "de", uses_cp437(text)),
                (text.to_vec(), vec![])
            );
        }
    }

    #[test]
    fn letters_without_a_glyph() {
        // The letters the port drew glyphs for are written by their codes.
        assert_eq!(
            encode("PERCHÉ è così 1ª", "it", false),
            (b"PERCH\x90 \x8a cos\x8d 1\xa6".to_vec(), vec![])
        );
        assert_eq!(decode(b"PERCH\x90 \x8a").unwrap(), "PERCHÉ è");
        assert_eq!(
            encode("Perchê î", "it", false),
            (b"Perche' i'".to_vec(), vec!['ê', 'î'])
        );
        assert_eq!(
            encode("Être âgé à l'œil", "fr", false).0,
            b"Etre ag\x82 \x85 l'oeil"
        );
        assert_eq!(encode("¿Año?", "es", false).0, b"?Ano?");
        // Brackets cannot be drawn: their glyphs are Ä and Ü.
        assert_eq!(
            encode("[x]", "en", false),
            (b" x ".to_vec(), vec!['[', ']'])
        );
        assert_eq!(fallback('Ж', "it"), None);
        assert_eq!(encode("Ж", "it", false), (b" ".to_vec(), vec!['Ж']));
    }
}
