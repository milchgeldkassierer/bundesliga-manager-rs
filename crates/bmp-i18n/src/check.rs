//! Whether a translation fits where the game draws it.
//!
//! The screens are fixed layouts of 320x240 pixels and the fonts are proportional, so the
//! room of a text is a width in pixels in one font. `tools/i18n.py extract` writes the
//! room of every text into the template (`translations/de.pot`, the comment line
//! `max: ...`) and says where the figure comes from:
//!
//! * **measured**: the code names the box (a centred text between two x positions, a
//!   line of a message box, a button). A translation wider than that is an error.
//! * **derived**: the code does not name a box; the room is the width of the German text
//!   (or of the widest German text of the same list), and where the left edge is known,
//!   the screen edge is the hard limit. Wider than the German is a warning: it needs a
//!   look at the screen.
//! * **free**: running text that the game wraps.
//!
//! `tools/i18n.py check` applies the same rules for translators; the test
//! `tests/translations.rs` applies them to every file in `translations/`.

use crate::encode;
use crate::po::Entry;

/// The bitmap fonts, numbered as the graphics library numbers them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Font {
    Micro4 = 1,
    Flow = 2,
    Newbold = 3,
}

impl Font {
    pub fn name(self) -> &'static str {
        match self {
            Font::Micro4 => "micro4",
            Font::Flow => "flow",
            Font::Newbold => "newbold",
        }
    }

    fn by_name(name: &str) -> Option<Font> {
        [Font::Micro4, Font::Flow, Font::Newbold]
            .into_iter()
            .find(|f| f.name() == name)
    }
}

/// Where a limit comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Measured,
    Derived,
    Free,
}

/// The room of a text, read from the `max:` line of its template entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limit {
    pub source: Source,
    /// Width in pixels in `font`; 0 when the text is not drawn with a bitmap font.
    pub px: u32,
    /// Characters: the limit of a text without a bitmap font, otherwise a guide only.
    pub chars: u32,
    pub font: Option<Font>,
    /// Pixels from the text's left edge to the screen edge, 0 when unknown.
    pub edge: u32,
}

impl Limit {
    /// Reads `"137 px | about 20 characters | font flow | measured: centred ..."`,
    /// `"9 characters | derived: ..."` or `"free | ..."`.
    pub fn parse(max: &str) -> Result<Limit, String> {
        let mut limit = Limit {
            source: Source::Free,
            px: 0,
            chars: 0,
            font: None,
            edge: 0,
        };
        let number = |t: &str| t.parse::<u32>().map_err(|e| format!("{max}: {e}"));
        for (k, part) in max.split('|').map(str::trim).enumerate() {
            if k == 0 && part == "free" {
                return Ok(limit);
            } else if let Some(px) = part.strip_suffix(" px")
                && let Some(edge) = px.strip_prefix("screen edge at ")
            {
                limit.edge = number(edge)?;
            } else if let Some(px) = part.strip_suffix(" px") {
                limit.px = number(px)?;
            } else if let Some(n) = part.strip_suffix(" characters") {
                limit.chars = number(n.strip_prefix("about ").unwrap_or(n))?;
            } else if let Some(name) = part.strip_prefix("font ") {
                limit.font = Some(Font::by_name(name).ok_or_else(|| format!("{max}: font"))?);
            } else if part.starts_with("measured") {
                limit.source = Source::Measured;
            } else if part.starts_with("derived") {
                limit.source = Source::Derived;
            } else {
                return Err(format!("{max}: '{part}' is not understood"));
            }
        }
        if limit.source == Source::Free {
            return Err(format!("{max}: neither measured nor derived nor free"));
        }
        Ok(limit)
    }

    /// The limit of a template entry; an entry without a `max:` line is free.
    pub fn of(entry: &Entry) -> Result<Limit, String> {
        Limit::parse(entry.field("max").unwrap_or("free"))
    }
}

/// The widths of the glyphs, as the game measures them (`Gfx::text_width`).
pub trait Metrics {
    /// The width of the byte text `text` in `font`, in pixels.
    fn width(&self, font: Font, text: &[u8]) -> u32;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    /// The translation cannot be used as it is.
    Error,
    /// The translation may not fit: it is wider than the German text it replaces.
    Warning,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub severity: Severity,
    pub message: String,
}

fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.split(['^', '\n'])
}

fn blanks(text: &str) -> (usize, usize) {
    (
        text.len() - text.trim_start_matches(' ').len(),
        text.len() - text.trim_end_matches(' ').len(),
    )
}

/// The `{name}` slots of a match report text.
fn brace_slots(text: &str) -> Vec<&str> {
    let mut slots = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let Some(len) = rest[open..].find('}') else {
            break;
        };
        let name = &rest[open + 1..open + len];
        if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphabetic()) {
            slots.push(name);
        }
        rest = &rest[open + len + 1..];
    }
    slots
}

/// The width of the widest line of `text`, drawn as language `lang` draws it.
pub fn width(metrics: &dyn Metrics, font: Font, text: &str, lang: &str, cp437: bool) -> u32 {
    lines(text)
        .map(|l| metrics.width(font, &encode::encode(l, lang, cp437).0))
        .max()
        .unwrap_or(0)
}

/// What is wrong with `translation` as the text of language `lang` for the template entry
/// `source`. An empty translation has no problems: the text stays German.
pub fn check(
    metrics: &dyn Metrics,
    source: &Entry,
    translation: &str,
    lang: &str,
) -> Result<Vec<Problem>, String> {
    let mut problems = Vec::new();
    if translation.is_empty() {
        return Ok(problems);
    }
    let limit = Limit::of(source)?;
    let german = source.msgid.as_str();
    let cp437 = source.field("encoding") == Some("cp437");
    let mut report = |severity, message: String| problems.push(Problem { severity, message });
    // The mark after an ordinal number may end in a blank the German full stop does not
    // need (`6.SPIELTAG`, `6th MATCHDAY`).
    let mark = source.ctxt.contains("|ordinal") && blanks(translation) == (0, 1);
    if blanks(german) != blanks(translation) && !mark {
        let (before, after) = blanks(german);
        report(
            Severity::Error,
            format!("blanks at the ends differ: German has {before} before and {after} after"),
        );
    }
    if source.field("slots").is_some() {
        for slot in ['$', '#', '^'] {
            let (want, have) = (
                german.matches(slot).count(),
                translation.matches(slot).count(),
            );
            if want != have {
                report(
                    Severity::Error,
                    format!("{have} x '{slot}' instead of {want}"),
                );
            }
        }
    }
    if source.field("slots").is_some() {
        // The game fills names and numbers in the order the German text has them.
        let order = |t: &str| -> String { t.chars().filter(|c| "$#".contains(*c)).collect() };
        if order(german) != order(translation)
            && german.matches(['$', '#']).count() == translation.matches(['$', '#']).count()
        {
            report(
                Severity::Error,
                format!(
                    "'$' and '#' must stay in the German order {}",
                    order(german)
                ),
            );
        }
    }
    let known = brace_slots(german);
    for slot in brace_slots(translation) {
        if !known.contains(&slot) {
            report(Severity::Error, format!("unknown slot {{{slot}}}"));
        }
    }
    let Some(font) = limit.font else {
        let longest = lines(translation)
            .map(|l| l.chars().count())
            .max()
            .unwrap_or(0) as u32;
        if limit.source != Source::Free && limit.chars != 0 && longest > limit.chars {
            report(
                Severity::Warning,
                format!("{longest} characters, room is {}", limit.chars),
            );
        }
        return Ok(problems);
    };
    if lines(translation).count() > lines(german).count() {
        report(
            Severity::Error,
            format!(
                "{} lines instead of {}",
                lines(translation).count(),
                lines(german).count()
            ),
        );
    }
    // Singular and plural of a unit after a number (`crate::count_form`): each is drawn
    // alone. Anywhere else the sign cannot be written.
    let forms = source.field("forms").is_some();
    if translation.contains('|') && !forms {
        report(
            Severity::Error,
            "cannot be drawn: | (it parts singular and plural, and this text has no forms)"
                .to_string(),
        );
    }
    let (_, missing) = encode::encode(translation, lang, cp437);
    let undrawable: String = missing
        .into_iter()
        .filter(|&c| encode::fallback(c, lang).is_none())
        .collect();
    if !undrawable.is_empty() {
        report(Severity::Error, format!("cannot be drawn: {undrawable}"));
    }
    let wide = translation
        .split(if forms { '|' } else { '\0' })
        .map(|part| width(metrics, font, part, lang, cp437))
        .max()
        .unwrap_or(0);
    if limit.px != 0 && wide > limit.px {
        let hard = limit.source == Source::Measured || (limit.edge != 0 && wide > limit.edge);
        report(
            if hard {
                Severity::Error
            } else {
                Severity::Warning
            },
            format!(
                "{wide} px in {}, room is {} px: {} px too wide",
                font.name(),
                limit.px,
                wide - limit.px
            ),
        );
    }
    Ok(problems)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every glyph six pixels wide.
    struct Mono;
    impl Metrics for Mono {
        fn width(&self, _font: Font, text: &[u8]) -> u32 {
            6 * text.len() as u32
        }
    }

    fn entry(msgid: &str, comments: &[&str]) -> Entry {
        Entry {
            ctxt: "m".into(),
            msgid: msgid.into(),
            comments: comments.iter().map(|c| c.to_string()).collect(),
            ..Entry::default()
        }
    }

    fn errors(source: &Entry, translation: &str) -> Vec<(Severity, String)> {
        check(&Mono, source, translation, "it")
            .unwrap()
            .into_iter()
            .map(|p| (p.severity, p.message))
            .collect()
    }

    #[test]
    fn limits_are_read_from_the_template() {
        let l = Limit::parse(
            "137 px | about 20 characters | font flow | measured: centred between x=151 and x=288",
        )
        .unwrap();
        assert_eq!(
            (l.source, l.px, l.chars, l.font, l.edge),
            (Source::Measured, 137, 20, Some(Font::Flow), 0)
        );
        let l = Limit::parse("78 px | about 19 characters | font micro4 | derived: width of the German text | screen edge at 308 px").unwrap();
        assert_eq!(
            (l.source, l.px, l.font, l.edge),
            (Source::Derived, 78, Some(Font::Micro4), 308)
        );
        let l =
            Limit::parse("9 characters | derived: length of the German text; drawn into a picture")
                .unwrap();
        assert_eq!(
            (l.source, l.px, l.chars, l.font),
            (Source::Derived, 0, 9, None)
        );
        assert_eq!(
            Limit::parse("free | running text, the game wraps it")
                .unwrap()
                .source,
            Source::Free
        );
        assert!(Limit::parse("12 parsecs").is_err());
        assert!(Limit::parse("12 px | font flow").is_err());
        assert_eq!(Limit::of(&entry("x", &[])).unwrap().source, Source::Free);
    }

    #[test]
    fn a_measured_box_is_a_hard_limit_and_the_german_width_a_soft_one() {
        let boxed = entry(
            "WEITER",
            &["max: 60 px | about 10 characters | font flow | measured: button"],
        );
        assert!(errors(&boxed, "AVANTI").is_empty());
        assert!(errors(&boxed, "").is_empty());
        assert_eq!(errors(&boxed, "CONTINUARE!")[0].0, Severity::Error);
        let soft = entry(
            "WEITER",
            &[
                "max: 36 px | about 6 characters | font flow | derived: width of the German text | screen edge at 60 px",
            ],
        );
        assert_eq!(
            errors(&soft, "AVANTI!"),
            [(
                Severity::Warning,
                "42 px in flow, room is 36 px: 6 px too wide".to_string()
            )]
        );
        // Beyond the screen edge the text is cut: an error.
        assert_eq!(errors(&soft, "CONTINUARE!")[0].0, Severity::Error);
        // A letter the port drew a glyph for is one letter wide.
        assert_eq!(errors(&soft, "PERCHÈ"), []);
        // Any other accented letter is drawn with the fallback, which is what is measured.
        assert_eq!(
            errors(&soft, "PERCHÊ"),
            [(
                Severity::Warning,
                "42 px in flow, room is 36 px: 6 px too wide".to_string()
            )]
        );
    }

    #[test]
    fn blanks_slots_and_lines_must_stay() {
        let part = entry(
            " Spieltag",
            &["max: 54 px | about 9 characters | font micro4 | derived: width of the German text"],
        );
        assert!(errors(&part, " giornata").is_empty());
        assert!(
            errors(&part, "giornata")[0]
                .1
                .starts_with("blanks at the ends differ")
        );
        let template = entry(
            "$ bietet an,^von # auf #^Jahre",
            &[
                "slots: $ = a name",
                "max: 72 px | about 12 characters | font flow | derived: x",
            ],
        );
        assert!(errors(&template, "$ offre^da # a #^anni").is_empty());
        let lost = errors(&template, "$ offre^da # anni");
        assert_eq!(lost.len(), 2, "{lost:?}");
        assert!(
            errors(
                &entry(
                    "EINS",
                    &["max: 60 px | about 10 characters | font flow | derived: x"]
                ),
                "UNO^DUE"
            )[0]
            .1
            .contains("lines")
        );
        let report = entry("{a} schlug {b}", &["max: free | running text"]);
        assert!(errors(&report, "{a} ha battuto {b}").is_empty());
        assert_eq!(
            errors(&report, "{a} ha battuto {c}")[0].1,
            "unknown slot {c}"
        );
    }

    #[test]
    fn what_no_font_can_draw_is_an_error() {
        let e = entry(
            "JA",
            &["max: 60 px | about 10 characters | font flow | derived: x"],
        );
        assert_eq!(errors(&e, "ДА")[0].1, "cannot be drawn: ДА");
        assert_eq!(errors(&e, "[SI]")[0].1, "cannot be drawn: []");
        let label = entry(
            "EINSATZ",
            &["max: 7 characters | derived: length of the German text"],
        );
        assert!(errors(&label, "IMPIEGO").is_empty());
        assert_eq!(errors(&label, "IMPIEGHI")[0].0, Severity::Warning);
    }
}
