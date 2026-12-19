//! The language layer (`docs/i18n/PLAN.md`): German is compiled into the program as it
//! always was, and any other language is a catalogue of translations looked up by the
//! German text.
//!
//! A text is identified by the module it stands in and its German wording, as in gettext:
//! `text!(b"SAISONENDE")` in `crates/bmp/src/game/office.rs` is the entry
//! `bmp::game::office` + "SAISONENDE" of `translations/<language>.po`. With no language
//! selected, which is the state every thread starts in, [`tr`] returns the very slice it
//! was given, so the German game cannot change by going through this layer. With a
//! language selected, a text without a translation stays German.
//!
//! The selected language belongs to the thread, like the league layout of `bmp-game`:
//! the game runs on one thread, and tests that select a language do not disturb the tests
//! beside them.

pub mod check;
pub mod encode;
pub mod po;

use std::borrow::Cow;
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Mutex;

/// The code of the built-in language.
pub const GERMAN: &str = "de";

/// A text of the program by its address: the module name's, the text's, and its length.
type Place = (usize, usize, usize);

/// The translations of one language.
pub struct Catalog {
    code: String,
    /// Translation by (module, German text in Unicode).
    entries: HashMap<(String, String), String>,
    /// Translation by German text alone, where every module that translates the text
    /// translates it the same way: for a text that is drawn by another module than the
    /// one it stands in.
    anywhere: HashMap<String, Option<String>>,
    /// The sign between the thousands of a number (`X-Thousands-Separator` of the file's
    /// header), `.` as in German unless the language says otherwise.
    thousands: u8,
    /// Translations of byte texts already encoded, by the address of the German literal
    /// and of the module name: a lookup after the first allocates nothing.
    encoded: Mutex<HashMap<Place, &'static [u8]>>,
    /// The same for UTF-8 texts.
    strings: Mutex<HashMap<Place, &'static str>>,
}

impl std::fmt::Debug for Catalog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Catalog({}, {} texts)", self.code, self.entries.len())
    }
}

impl Catalog {
    /// Reads the catalogue of language `code` from the text of one or more PO files
    /// (`translations/<code>.po`). Entries without a translation and obsolete entries
    /// are left out; drafts (marked `fuzzy`) are used like any other translation.
    pub fn from_po(code: &str, files: &[&str]) -> Result<Catalog, String> {
        let mut entries = HashMap::new();
        let mut anywhere: HashMap<String, Option<String>> = HashMap::new();
        let mut thousands = b'.';
        for text in files {
            if let Some(sign) = po::header_field(text, "X-Thousands-Separator") {
                thousands = match sign.as_bytes() {
                    [sign @ (b'.' | b',' | b' ' | b'\'')] => *sign,
                    _ => {
                        return Err(format!(
                            "X-Thousands-Separator: {sign:?} is not . , ' or a blank"
                        ));
                    }
                };
            }
            for e in po::parse(text)? {
                if !e.obsolete && !e.msgstr.is_empty() {
                    anywhere
                        .entry(e.msgid.clone())
                        .and_modify(|known| {
                            if known.as_deref() != Some(e.msgstr.as_str()) {
                                *known = None;
                            }
                        })
                        .or_insert_with(|| Some(e.msgstr.clone()));
                    entries.insert((e.ctxt, e.msgid), e.msgstr);
                }
            }
        }
        Ok(Catalog {
            code: code.to_string(),
            entries,
            anywhere,
            thousands,
            encoded: Mutex::default(),
            strings: Mutex::default(),
        })
    }

    /// The language code, e.g. `"it"`.
    pub fn code(&self) -> &str {
        &self.code
    }

    /// How many texts the catalogue translates.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The translation of the German text `german` (in Unicode) of module `ctxt`. A text
    /// the module has no entry for (it is drawn by another module than the one it stands
    /// in, or by a module inside a file) takes the translation the other modules agree on;
    /// a named use (`module|name`) is only ever its own entry.
    pub fn get(&self, ctxt: &str, german: &str) -> Option<&str> {
        self.entries
            .get(&(ctxt.to_string(), german.to_string()))
            .or_else(|| {
                if ctxt.contains('|') {
                    return None;
                }
                self.anywhere.get(german)?.as_ref()
            })
            .map(String::as_str)
    }

    /// The sign between the thousands of a number.
    pub fn thousands(&self) -> u8 {
        self.thousands
    }

    /// The translation of the German byte text `german` in the game's bytes, written with
    /// the same codes for the German letters as `german` uses.
    pub fn bytes(&self, ctxt: &str, german: &[u8]) -> Option<Vec<u8>> {
        let text = self.get(ctxt, &encode::decode(german)?)?;
        Some(encode::encode(text, &self.code, encode::uses_cp437(german)).0)
    }
}

thread_local! {
    static ACTIVE: Cell<Option<&'static Catalog>> = const { Cell::new(None) };
}

/// Selects the language of this thread: a catalogue, or `None` for German.
pub fn set_language(catalog: Option<&'static Catalog>) {
    ACTIVE.with(|a| a.set(catalog));
}

/// Keeps `catalog` for the rest of the program run and selects it.
pub fn install(catalog: Catalog) -> &'static Catalog {
    let catalog: &'static Catalog = Box::leak(Box::new(catalog));
    set_language(Some(catalog));
    catalog
}

/// The selected catalogue; `None` while the game is German.
pub fn catalog() -> Option<&'static Catalog> {
    ACTIVE.with(Cell::get)
}

/// The code of the selected language.
pub fn language() -> &'static str {
    catalog().map_or(GERMAN, |c| c.code())
}

/// Runs `f` with `catalog` selected and restores the language selected before.
pub fn with_language<R>(catalog: Option<&'static Catalog>, f: impl FnOnce() -> R) -> R {
    struct Restore(Option<&'static Catalog>);
    impl Drop for Restore {
        fn drop(&mut self) {
            set_language(self.0);
        }
    }
    let _restore = Restore(ACTIVE.with(|a| a.replace(catalog)));
    f()
}

/// Whether a language other than German is selected.
pub fn translated() -> bool {
    catalog().is_some()
}

/// The sign between the thousands of a number in the selected language (`.` in German).
pub fn thousands() -> u8 {
    catalog().map_or(b'.', Catalog::thousands)
}

/// The byte that separates the singular of a translation from its plural
/// (`" ANNO| ANNI"` in the language file; `|` itself is the glyph of `ö`).
pub const FORMS: u8 = 0;

/// The form of the translated text `text` for the count `n`: the part before [`FORMS`]
/// for one, the part after it for any other count; a text without forms is itself.
pub fn count_form(text: &[u8], n: i32) -> &[u8] {
    match text.iter().position(|&b| b == FORMS) {
        Some(at) if n == 1 => &text[..at],
        Some(at) => &text[at + 1..],
        None => text,
    }
}

/// Whether the translated text `text` has a singular and a plural ([`count_form`]).
pub fn has_forms(text: &[u8]) -> bool {
    text.contains(&FORMS)
}

/// The mark that makes the number `n` an ordinal, from the translation `mark` of the
/// German full stop: `th` stands for the English marks (`1st`, `2nd`, `3rd`, `4th`,
/// `11th`), `e` for the French ones (`1re`, `2e`); any other mark is written as it is
/// (`.`, `ª`, `º`). German writes the next word directly after its full stop
/// (`6.SPIELTAG`); a mark that needs a blank there ends in one (`th `), and the blank is
/// kept.
pub fn ordinal_mark(n: u8, mark: &'static [u8]) -> &'static [u8] {
    let blank = mark.ends_with(b" ");
    let english: [&[u8]; 2] = match (n % 10, n % 100) {
        (_, 11..=13) => [b"th", b"th "],
        (1, _) => [b"st", b"st "],
        (2, _) => [b"nd", b"nd "],
        (3, _) => [b"rd", b"rd "],
        _ => [b"th", b"th "],
    };
    match mark.strip_suffix(b" ").unwrap_or(mark) {
        b"th" => english[usize::from(blank)],
        b"e" if n == 1 => [b"re".as_slice(), b"re "][usize::from(blank)],
        _ => mark,
    }
}

fn key(ctxt: &'static str, ptr: *const u8, len: usize) -> Place {
    (ctxt.as_ptr() as usize, ptr as usize, len)
}

/// The text `german` of module `ctxt` in the selected language: `german` itself while the
/// game is German or the catalogue has no translation of it. Use [`text!`], which passes
/// the module.
pub fn tr(ctxt: &'static str, german: &'static [u8]) -> &'static [u8] {
    let Some(catalog) = catalog() else {
        return german;
    };
    let key = key(ctxt, german.as_ptr(), german.len());
    let mut encoded = catalog.encoded.lock().expect("catalogue lock");
    encoded.entry(key).or_insert_with(|| {
        catalog
            .bytes(ctxt, german)
            .map_or(german, |t| Box::leak(t.into_boxed_slice()))
    })
}

/// [`tr`] for a German text that is not a literal of the program, e.g. one it has just
/// unscrambled.
pub fn tr_dyn<'a>(ctxt: &str, german: &'a [u8]) -> Cow<'a, [u8]> {
    match catalog().and_then(|c| c.bytes(ctxt, german)) {
        Some(t) => Cow::Owned(t),
        None => Cow::Borrowed(german),
    }
}

/// [`tr`] for the UTF-8 texts of Mod 2026 (the match reports, the labels of the HD view).
pub fn tr_str(ctxt: &'static str, german: &'static str) -> &'static str {
    let Some(catalog) = catalog() else {
        return german;
    };
    let key = key(ctxt, german.as_ptr(), german.len());
    let mut strings = catalog.strings.lock().expect("catalogue lock");
    strings.entry(key).or_insert_with(|| {
        catalog
            .get(ctxt, german)
            .map_or(german, |t| Box::leak(t.to_string().into_boxed_str()))
    })
}

/// The German byte text `$german` of the module the macro stands in, in the selected
/// language: `text!(b"SAISONENDE")`, or `text!(HINT)` for a constant of the same module.
///
/// When one module uses the same German wording for two things that may need two
/// translations or have two rooms, a name keeps them apart: `text!("look", NAMES[k])`
/// with the note `// i18n: ctx=look` at the text is the entry `<module>|look`.
#[macro_export]
macro_rules! text {
    ($german:expr) => {
        $crate::tr(module_path!(), $german)
    };
    ($ctx:literal, $german:expr) => {
        $crate::tr(concat!(module_path!(), "|", $ctx), $german)
    };
}

/// [`text!`] for a UTF-8 text.
#[macro_export]
macro_rules! text_str {
    ($german:expr) => {
        $crate::tr_str(module_path!(), $german)
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    const PO: &str = r#"
# A sample.
msgid ""
msgstr ""
"Language: it\n"

#. id: 00000000 · sample
#, fuzzy
msgctxt "bmp_i18n::tests"
msgid "ÄNDERN"
msgstr "PERCHÉ"

msgctxt "bmp_i18n::tests"
msgid "Zurück"
msgstr ""

msgctxt "bmp_i18n::tests"
msgid "Die Gäste"
msgstr "Gli ospiti"

#~ msgctxt "bmp_i18n::tests"
#~ msgid "ALT"
#~ msgstr "VECCHIO"
"#;

    fn sample() -> &'static Catalog {
        Box::leak(Box::new(Catalog::from_po("it", &[PO]).unwrap()))
    }

    #[test]
    fn german_is_the_text_itself() {
        const GERMAN_TEXT: &[u8] = b"[NDERN";
        assert_eq!(language(), GERMAN);
        let t = text!(GERMAN_TEXT);
        assert!(std::ptr::eq(t, GERMAN_TEXT));
        assert!(std::ptr::eq(text_str!("Die Gäste"), "Die Gäste"));
    }

    #[test]
    fn a_selected_language_translates_and_falls_back_to_german() {
        let catalog = sample();
        assert_eq!(catalog.len(), 2);
        with_language(Some(catalog), || {
            assert_eq!(language(), "it");
            // The slot spelling of the German letters and the CP437 one are one entry.
            assert_eq!(text!(b"[NDERN"), b"PERCH\x90");
            assert_eq!(text!(b"\x8eNDERN"), b"PERCH\x90");
            // No translation, an obsolete one, an unknown text: German.
            assert_eq!(text!(b"Zur}ck"), b"Zur}ck");
            assert_eq!(text!(b"ALT"), b"ALT");
            assert_eq!(text!(b"NEU"), b"NEU");
            assert_eq!(text_str!("Die Gäste"), "Gli ospiti");
            assert_eq!(tr_dyn("bmp_i18n::tests", b"[NDERN").as_ref(), b"PERCH\x90");
            // The second lookup returns the same slice.
            const AGAIN: &[u8] = b"[NDERN";
            assert!(std::ptr::eq(text!(AGAIN), text!(AGAIN)));
            // A named use of the same wording is an entry of its own.
            assert_eq!(text!("button", b"[NDERN"), b"[NDERN");
        });
        assert_eq!(language(), GERMAN);
        assert_eq!(text!(b"[NDERN"), b"[NDERN");
    }

    /// A text drawn by another module than its own takes the one translation there is;
    /// two modules that translate it differently leave it German there.
    #[test]
    fn another_module_takes_the_translation_all_agree_on() {
        with_language(Some(sample()), || {
            assert_eq!(tr("bmp::game::office", b"[NDERN"), b"PERCH\x90");
        });
        let two = r#"
msgid ""
msgstr ""
"X-Thousands-Separator: ,\n"

msgctxt "a"
msgid "TORE"
msgstr "GOALS"

msgctxt "b"
msgid "TORE"
msgstr "GATES"

msgctxt "a"
msgid " JAHR"
msgstr " YEAR| YEARS"

msgctxt "a|ordinal"
msgid "."
msgstr "th"
"#;
        let catalog: &'static Catalog =
            Box::leak(Box::new(Catalog::from_po("en", &[two]).unwrap()));
        assert_eq!(thousands(), b'.');
        with_language(Some(catalog), || {
            assert!(translated());
            assert_eq!(tr("a", b"TORE"), b"GOALS");
            assert_eq!(tr("b", b"TORE"), b"GATES");
            assert_eq!(tr("c", b"TORE"), b"TORE");
            assert_eq!(thousands(), b',');
            let years = tr("a", b" JAHR");
            assert!(has_forms(years));
            assert_eq!(count_form(years, 1), b" YEAR");
            assert_eq!(count_form(years, 2), b" YEARS");
            assert_eq!(count_form(b" JAHR", 2), b" JAHR");
            let mark = tr("a|ordinal", b".");
            let marks: Vec<&[u8]> = [1, 2, 3, 4, 11, 12, 13, 21, 22, 101, 111]
                .map(|n| ordinal_mark(n, mark))
                .to_vec();
            let want: [&[u8]; 11] = [
                b"st", b"nd", b"rd", b"th", b"th", b"th", b"th", b"st", b"nd", b"st", b"th",
            ];
            assert_eq!(marks, want);
            assert_eq!(ordinal_mark(1, b"e"), b"re");
            assert_eq!(ordinal_mark(2, b"e"), b"e");
            assert_eq!(ordinal_mark(2, b"."), b".");
            assert_eq!(ordinal_mark(22, b"th "), b"nd ");
            assert_eq!(ordinal_mark(12, b"th "), b"th ");
            assert_eq!(ordinal_mark(1, b"e "), b"re ");
            assert_eq!(ordinal_mark(3, "ª ".as_bytes()), "ª ".as_bytes());
        });
        assert!(!translated());
    }
}
