//! The language of the game (`docs/i18n/PLAN.md`): German unless `--lang <code>` or
//! `BMP_LANG` selects one of the catalogues in `translations/`.
//!
//! The catalogues of [`EMBEDDED`] are part of the program. A file `translations/<code>.po`
//! in the working directory or beside the program is read instead of the embedded one, so
//! a translator sees a changed file at the next start without building the program, and a
//! language the program does not know yet can be tried the same way.

use std::path::PathBuf;

use bmp_i18n::Catalog;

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
    [Some(PathBuf::from("translations")), beside]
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
        return Catalog::from_po(code, &[&text])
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
    if let Some(catalog) = load(code)? {
        bmp_i18n::install(catalog);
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
}
