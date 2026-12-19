//! The width check of the plan (`docs/i18n/PLAN.md`): every text of every file in
//! `translations/` is measured with the game's font metrics against the room its screen
//! gives it. A translation that breaks a hard rule fails the build; one that is only wider
//! than the German text it replaces is listed (`tools/i18n.py check <language>` shows the
//! same list to a translator).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use bmp_formats::font::{EURO, FontId, FontSet, map_char};
use bmp_formats::hires_font;
use bmp_i18n::check::{Font, Limit, Metrics, Severity, Source, check, width};
use bmp_i18n::po::{self, Entry};
use bmp_i18n::{Catalog, encode};

/// The widths of the game's glyphs, taken from the 2x fonts of the repository: each 2x
/// glyph is twice as wide as the original's (`glyph_widths_are_the_originals` checks that
/// against the user's `BMMAIN.EXE` when `BMP_DATA` is set).
struct GameFonts {
    widths: [Vec<u32>; 3],
    euro: [u32; 3],
    /// The letters drawn for other languages, by byte code.
    accents: [Vec<(u8, u32)>; 3],
}

fn font_id(font: Font) -> FontId {
    match font {
        Font::Micro4 => FontId::Micro4,
        Font::Flow => FontId::Flow,
        Font::Newbold => FontId::Newbold,
    }
}

impl GameFonts {
    fn load() -> Self {
        let fonts = [Font::Micro4, Font::Flow, Font::Newbold];
        Self {
            widths: fonts.map(|f| {
                hires_font::glyphs(font_id(f))
                    .iter()
                    .map(|g| u32::from(g.width) / 2)
                    .collect()
            }),
            euro: fonts.map(|f| u32::from(hires_font::euro(font_id(f)).width) / 2),
            accents: fonts.map(|f| {
                bmp_formats::font::accent_glyphs(font_id(f))
                    .iter()
                    .map(|(code, g)| (*code, u32::from(g.width)))
                    .collect()
            }),
        }
    }
}

impl Metrics for GameFonts {
    /// `Gfx::text_width` with the mod's euro glyph installed.
    fn width(&self, font: Font, text: &[u8]) -> u32 {
        let k = font as usize - 1;
        text.iter()
            .map(|&c| match c {
                EURO => self.euro[k],
                c => match self.accents[k].iter().find(|a| a.0 == c) {
                    Some(a) => a.1,
                    None => self.widths[k][usize::from(map_char(c))],
                },
            })
            .sum()
    }
}

fn translations() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../translations")
}

fn read(name: &str) -> Vec<Entry> {
    let path = translations().join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    po::parse(&text).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// The German texts of both templates by (module, text).
fn template() -> HashMap<(String, String), Entry> {
    ["de.pot", "de.newspaper.pot"]
        .into_iter()
        .flat_map(read)
        .map(|e| ((e.ctxt.clone(), e.msgid.clone()), e))
        .collect()
}

/// The language files: every `<code>.po` and `<code>.<part>.po`.
fn language_files() -> Vec<(String, String)> {
    let mut files: Vec<_> = std::fs::read_dir(translations())
        .expect("translations/")
        .filter_map(|f| f.ok()?.file_name().into_string().ok())
        .filter(|name| name.ends_with(".po"))
        .map(|name| (name.split('.').next().unwrap().to_string(), name))
        .collect();
    files.sort();
    files
}

/// The encoder writes the letters of other languages by the codes the game has glyphs for.
#[test]
fn the_accent_codes_are_the_fonts() {
    let fonts: Vec<(u8, char)> = bmp_formats::font::ACCENT_CODES
        .iter()
        .map(|&(c, code)| (code, c))
        .collect();
    assert_eq!(fonts, encode::ACCENTS);
}

#[test]
fn glyph_widths_are_the_originals() {
    let Some(data) = bmp_formats::data_dir() else {
        eprintln!("BMP_DATA is not set: the glyph widths are not compared with BMMAIN.EXE");
        return;
    };
    let set = FontSet::load(&data).expect("fonts of BMMAIN.EXE");
    let fonts = GameFonts::load();
    for font in [Font::Micro4, Font::Flow, Font::Newbold] {
        let original = set.get(font_id(font));
        for (slot, glyph) in original.glyphs.iter().enumerate() {
            assert_eq!(
                fonts.widths[font as usize - 1][slot],
                u32::from(glyph.width),
                "{} glyph slot {slot}",
                font.name()
            );
        }
    }
}

/// Every entry of the templates states its room in a form the check understands, the
/// German text fits its own room, and it survives the way to the game's bytes and back.
#[test]
fn the_german_texts_fit_their_own_limits() {
    let fonts = GameFonts::load();
    let entries = template();
    assert!(entries.len() > 1000, "{} entries", entries.len());
    let mut sources = [0usize; 3];
    for e in entries.values() {
        let limit = Limit::of(e).unwrap_or_else(|err| panic!("{:?}: {err}", e.msgid));
        sources[limit.source as usize] += 1;
        let Some(font) = limit.font else { continue };
        let cp437 = e.field("encoding") == Some("cp437");
        let wide = width(&fonts, font, &e.msgid, bmp_i18n::GERMAN, cp437);
        assert!(
            wide <= limit.px,
            "{:?}: {wide} px, room is {}",
            e.msgid,
            limit.px
        );
        for line in e.msgid.split('\n') {
            let (bytes, missing) = encode::encode(line, bmp_i18n::GERMAN, cp437);
            assert!(missing.is_empty(), "{:?}: {missing:?}", e.msgid);
            assert_eq!(encode::decode(&bytes).as_deref(), Some(line));
        }
        assert!(
            check(&fonts, e, &e.msgid, bmp_i18n::GERMAN)
                .unwrap()
                .is_empty()
        );
    }
    assert!(sources[Source::Measured as usize] > 0 && sources[Source::Derived as usize] > 0);
}

/// No translation breaks a hard rule: wider than the box the code names or than the screen,
/// a lost slot or blank, more lines, a character no font can draw. Texts that are only
/// wider than their German text are counted and printed, they need a look at the screen.
#[test]
fn the_translations_fit_their_screens() {
    let fonts = GameFonts::load();
    let template = template();
    for (lang, name) in language_files() {
        let mut errors = Vec::new();
        let mut warnings = 0;
        let mut translated = 0;
        for e in read(&name).into_iter().filter(|e| !e.obsolete) {
            let Some(source) = template.get(&(e.ctxt.clone(), e.msgid.clone())) else {
                errors.push(format!(
                    "{:?} of {} is not in the template: run `tools/i18n.py update {lang}`",
                    e.msgid, e.ctxt
                ));
                continue;
            };
            translated += usize::from(!e.msgstr.is_empty());
            for p in check(&fonts, source, &e.msgstr, &lang).unwrap() {
                match p.severity {
                    Severity::Error => {
                        errors.push(format!("{:?} -> {:?}: {}", e.msgid, e.msgstr, p.message))
                    }
                    Severity::Warning => warnings += 1,
                }
            }
        }
        println!("{name}: {translated} translated, {warnings} wider than the German text");
        assert!(errors.is_empty(), "{name}:\n{}", errors.join("\n"));
    }
}

/// Every language file loads as the catalogue the game uses.
#[test]
fn the_language_files_load_as_catalogues() {
    for (lang, name) in language_files() {
        let text = std::fs::read_to_string(translations().join(&name)).unwrap();
        let catalog = Catalog::from_po(&lang, &[&text]).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(catalog.code(), lang);
    }
}
