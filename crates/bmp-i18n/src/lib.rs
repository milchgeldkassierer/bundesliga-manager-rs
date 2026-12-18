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
        for text in files {
            for e in po::parse(text)? {
                if !e.obsolete && !e.msgstr.is_empty() {
                    entries.insert((e.ctxt, e.msgid), e.msgstr);
                }
            }
        }
        Ok(Catalog {
            code: code.to_string(),
            entries,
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

    /// The translation of the German text `german` (in Unicode) of module `ctxt`.
    pub fn get(&self, ctxt: &str, german: &str) -> Option<&str> {
        self.entries
            .get(&(ctxt.to_string(), german.to_string()))
            .map(String::as_str)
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
            assert_eq!(text!(b"[NDERN"), b"PERCHE'");
            assert_eq!(text!(b"\x8eNDERN"), b"PERCHE'");
            // No translation, an obsolete one, an unknown text: German.
            assert_eq!(text!(b"Zur}ck"), b"Zur}ck");
            assert_eq!(text!(b"ALT"), b"ALT");
            assert_eq!(text!(b"NEU"), b"NEU");
            assert_eq!(text_str!("Die Gäste"), "Gli ospiti");
            assert_eq!(tr_dyn("bmp_i18n::tests", b"[NDERN").as_ref(), b"PERCHE'");
            // The second lookup returns the same slice.
            const AGAIN: &[u8] = b"[NDERN";
            assert!(std::ptr::eq(text!(AGAIN), text!(AGAIN)));
            // A named use of the same wording is an entry of its own.
            assert_eq!(text!("button", b"[NDERN"), b"[NDERN");
        });
        assert_eq!(language(), GERMAN);
        assert_eq!(text!(b"[NDERN"), b"[NDERN");
    }

    #[test]
    fn another_module_is_another_text() {
        with_language(Some(sample()), || {
            assert_eq!(tr("bmp::game::office", b"[NDERN"), b"[NDERN");
        });
    }
}
