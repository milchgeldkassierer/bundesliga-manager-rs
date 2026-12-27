//! The language of the game (`docs/i18n/PLAN.md`): German unless `--lang <code>` or
//! `BMP_LANG` selects one of the catalogues in `translations/`.
//!
//! The catalogues of [`EMBEDDED`] are part of the program. A file `translations/<code>.po`
//! in the working directory or beside the program is read instead of the embedded one, so
//! a translator sees a changed file at the next start without building the program, and a
//! language the program does not know yet can be tried the same way.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use bmp_i18n::Catalog;

/// Whether the first screen offers the languages without being asked to
/// (`docs/i18n/PLAN.md`, decision D9). On since 2026-12-19 at the owner's word, although the
/// translations are still unreviewed drafts. With `false` a language is only reached with
/// `--lang`, and `--lang-choice` or `BMP_LANG_CHOICE` shows the buttons for one run.
pub const CHOICE_BY_DEFAULT: bool = true;

/// The languages the first screen offers, each named in itself: code and name. Names, not
/// texts of the game: they are never translated.
pub const CHOICES: [(&str, &[u8]); 3] =
    [("de", b"DEUTSCH"), ("it", b"ITALIANO"), ("en", b"ENGLISH")];

/// Set by `--lang-choice`.
static CHOICE: AtomicBool = AtomicBool::new(false);
/// Whether `--lang` or `BMP_LANG` named the language of this run.
static NAMED: AtomicBool = AtomicBool::new(false);
/// The file that remembers the language chosen on the first screen.
static SETTINGS: Mutex<Option<PathBuf>> = Mutex::new(None);

/// The language files built into the program: code and text.
const EMBEDDED: [(&str, &str); 2] = [
    ("it", include_str!("../../../translations/it.po")),
    ("en", include_str!("../../../translations/en.po")),
];

/// The codes `--lang` accepts without a file: German and the embedded languages.
pub fn known() -> Vec<&'static str> {
    std::iter::once(bmp_i18n::GERMAN)
        .chain(EMBEDDED.iter().map(|(code, _)| *code))
        .collect()
}

/// `translations/<code>.po` in the working directory or beside the program.
fn file(code: &str) -> Option<PathBuf> {
    let name = format!("{code}.po");
    let beside = std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.join("translations")));
    [
        std::env::current_exe()
            .ok()
            .map(|p| p.with_file_name("data/texts")),
        Some(PathBuf::from("translations")),
        beside,
    ]
    .into_iter()
    .flatten()
    .map(|dir| dir.join(&name))
    .find(|path| path.is_file())
}

/// The catalogue of language `code`: from its file when there is one, else the embedded
/// one. `None` for German.
pub fn load(code: &str) -> Result<Option<Catalog>, String> {
    if code == bmp_i18n::GERMAN {
        return Ok(None);
    }
    let valid = (2..=8).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_lowercase());
    if !valid {
        return Err(format!(
            "--lang {code}: not a language code such as it or en"
        ));
    }
    if let Some(path) = file(code) {
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        // Merge overrides over the built-in catalogue so older files keep new entries.
        let base = EMBEDDED
            .iter()
            .find(|(lang, _)| *lang == code)
            .map_or("", |(_, po)| *po);
        return Catalog::from_po(code, &[base, &text])
            .map(Some)
            .map_err(|e| format!("{}: {e}", path.display()));
    }
    let embedded = EMBEDDED.iter().find(|(c, _)| *c == code);
    let (_, text) = embedded.ok_or_else(|| {
        format!(
            "--lang {code}: no translations/{code}.po and not one of {}",
            known().join(", ")
        )
    })?;
    Catalog::from_po(code, &[text]).map(Some)
}

/// Selects the language named by `--lang` (`arg`) or else by `BMP_LANG` for this run.
/// German, the default, selects nothing: the game then never enters a catalogue.
pub fn select(arg: Option<&str>) -> Result<(), String> {
    let env = std::env::var("BMP_LANG").ok();
    let Some(code) = arg.or(env.as_deref()).filter(|c| !c.is_empty()) else {
        return Ok(());
    };
    NAMED.store(true, Ordering::Relaxed);
    if let Some(catalog) = load(code)? {
        bmp_i18n::install(catalog);
    }
    Ok(())
}

/// Shows the language buttons on the first screen in this run (`--lang-choice`).
pub fn offer_choice() {
    CHOICE.store(true, Ordering::Relaxed);
}

/// Whether the first screen offers the languages and remembers the chosen one.
pub fn choice_offered() -> bool {
    CHOICE_BY_DEFAULT
        || CHOICE.load(Ordering::Relaxed)
        || std::env::var_os("BMP_LANG_CHOICE").is_some_and(|v| !v.is_empty())
}

/// The file beside the data directory `data` that remembers the chosen language, like
/// `Ansicht.ini` remembers the look.
pub fn settings_file(data: &Path) -> PathBuf {
    data.with_file_name("Sprache.ini")
}

/// The language code `file` remembers; `None` before the first choice.
fn remembered(file: &Path) -> Option<String> {
    if let Some(i)=crate::settings::current(){return i.get("Start","sprache").map(str::to_owned);}
    let text = std::fs::read_to_string(file).ok()?;
    let code = text.trim();
    (!code.is_empty()).then(|| code.to_string())
}

/// Makes `code` the language of the game's texts from now on.
pub fn switch(code: &str) -> Result<(), String> {
    match load(code)? {
        Some(catalog) => {
            bmp_i18n::install(catalog);
        }
        None => bmp_i18n::set_language(None),
    }
    Ok(())
}

/// Where the first screen offers the languages: names the file that remembers the choice
/// and selects the remembered language, unless `--lang` or `BMP_LANG` named one. A
/// remembered language that cannot be loaded any more leaves the game German.
pub fn recall(file: PathBuf) {
    if !choice_offered() {
        return;
    }
    if !NAMED.load(Ordering::Relaxed)
        && let Some(code) = remembered(&file)
        && let Err(e) = switch(&code)
    {
        eprintln!("{}: {e}", file.display());
    }
    *SETTINGS.lock().unwrap() = Some(file);
}

/// The player's choice on the first screen: selects `code` and remembers it.
pub fn choose(code: &str) -> Result<(), String> {
    switch(code)?;
    if crate::settings::change(|i|i.set("Start","sprache",code)){return Ok(());}
    if let Some(file) = SETTINGS.lock().unwrap().as_ref()
        && let Err(e) = std::fs::write(file, code)
    {
        eprintln!("{}: {e}", file.display());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn german_needs_no_catalogue_and_the_embedded_languages_load() {
        assert!(load("de").unwrap().is_none());
        for code in known().into_iter().skip(1) {
            let catalog = load(code).unwrap().expect("a catalogue");
            assert_eq!(catalog.code(), code);
        }
        assert!(load("xx").unwrap_err().contains("translations/xx.po"));
        assert!(load("../it").is_err());
        assert!(load("IT").is_err());
    }

    /// The first screen shows the language buttons (`docs/i18n/PLAN.md`, D9), and every
    /// language they offer can be loaded.
    #[test]
    fn the_choice_is_on_and_every_offered_language_loads() {
        // Change this line together with the constant.
        const { assert!(CHOICE_BY_DEFAULT) };
        for (code, name) in CHOICES {
            assert!(known().contains(&code), "{code}");
            assert!(name.iter().all(u8::is_ascii_uppercase));
        }
    }

    #[test]
    fn the_chosen_language_is_remembered_beside_the_data() {
        let dir = std::env::temp_dir().join(format!("bmp-lang-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("data")).unwrap();
        let file = settings_file(&dir.join("data"));
        assert_eq!(file, dir.join("Sprache.ini"));
        assert_eq!(remembered(&file), None);
        std::fs::write(&file, "it\n").unwrap();
        assert_eq!(remembered(&file).as_deref(), Some("it"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
