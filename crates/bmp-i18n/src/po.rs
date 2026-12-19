//! Reader of the PO files in `translations/` (the gettext format, which translation
//! editors such as Poedit read and write). Only what those files use is understood:
//! `msgctxt`, `msgid` and `msgstr` with continuation lines, the comments `#.` and `#,`,
//! and obsolete entries (`#~`).

/// One entry of a PO file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    /// The module the text stands in, e.g. `bmp::game::office`.
    pub ctxt: String,
    /// The German text in Unicode.
    pub msgid: String,
    /// The translation; empty when there is none yet.
    pub msgstr: String,
    /// The `#.` lines written by `tools/i18n.py extract`, without the prefix.
    pub comments: Vec<String>,
    /// The `#,` flags; `fuzzy` marks a draft nobody has reviewed.
    pub flags: Vec<String>,
    /// Kept by `tools/i18n.py update` after the German text has gone (`#~`).
    pub obsolete: bool,
}

impl Entry {
    /// Whether the translation is a draft that waits for its review.
    pub fn fuzzy(&self) -> bool {
        self.flags.iter().any(|f| f == "fuzzy")
    }

    /// The value of the comment line `name: value`.
    pub fn field(&self, name: &str) -> Option<&str> {
        self.comments.iter().find_map(|c| {
            c.strip_prefix(name)
                .and_then(|rest| rest.strip_prefix(':'))
                .map(str::trim)
        })
    }
}

fn unquote(text: &str, line: usize) -> Result<String, String> {
    let inner = text
        .strip_prefix('"')
        .and_then(|t| t.strip_suffix('"'))
        .ok_or_else(|| format!("line {line}: a quoted text was expected"))?;
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some(other) => out.push(other),
            None => return Err(format!("line {line}: a lone backslash")),
        }
    }
    Ok(out)
}

/// The value of the field `name` in the header of the PO file `text` (the lines
/// `"Name: value\n"` of its first entry, the one with the empty `msgid`).
pub fn header_field(text: &str, name: &str) -> Option<String> {
    let mut lines = text
        .lines()
        .map(str::trim)
        .skip_while(|l| *l != "msgid \"\"");
    lines.next()?;
    lines
        .take_while(|l| l.starts_with('"') || l.starts_with("msgstr"))
        .filter_map(|l| unquote(l.strip_prefix("msgstr ").unwrap_or(l), 0).ok())
        .find_map(|l| {
            let value = l.strip_prefix(name)?.strip_prefix(':')?;
            Some(value.trim().to_string())
        })
}

/// The entries of the PO file `text`; the header entry (empty `msgid` without `msgctxt`)
/// is left out.
pub fn parse(text: &str) -> Result<Vec<Entry>, String> {
    #[derive(Clone, Copy)]
    enum Field {
        Ctxt,
        Id,
        Str,
    }
    let mut entries = Vec::new();
    let mut cur = Entry::default();
    let mut started = false;
    let mut target = None;
    let mut flush = |cur: &mut Entry, started: &mut bool| {
        let entry = std::mem::take(cur);
        if *started && !(entry.msgid.is_empty() && entry.ctxt.is_empty()) {
            entries.push(entry);
        }
        *started = false;
    };
    for (n, raw) in text.lines().enumerate() {
        let n = n + 1;
        let mut line = raw.trim();
        if let Some(rest) = line.strip_prefix("#~") {
            cur.obsolete = true;
            line = rest.trim();
        }
        if line.is_empty() {
            flush(&mut cur, &mut started);
            target = None;
        } else if let Some(c) = line.strip_prefix("#.") {
            cur.comments.push(c.trim().to_string());
        } else if let Some(f) = line.strip_prefix("#,") {
            cur.flags.extend(f.split(',').map(|f| f.trim().to_string()));
        } else if line.starts_with('#') {
            // Translator comments and source references.
        } else if line.starts_with('"') {
            let more = unquote(line, n)?;
            let field = match target {
                Some(Field::Ctxt) => &mut cur.ctxt,
                Some(Field::Id) => &mut cur.msgid,
                Some(Field::Str) => &mut cur.msgstr,
                None => return Err(format!("line {n}: a text without msgid or msgstr")),
            };
            field.push_str(&more);
        } else {
            let (keyword, rest) = line.split_once(' ').unwrap_or((line, ""));
            let value = unquote(rest.trim(), n)?;
            started = true;
            match keyword {
                "msgctxt" => (cur.ctxt, target) = (value, Some(Field::Ctxt)),
                "msgid" => (cur.msgid, target) = (value, Some(Field::Id)),
                "msgstr" => (cur.msgstr, target) = (value, Some(Field::Str)),
                other => return Err(format!("line {n}: unknown keyword {other}")),
            }
        }
    }
    flush(&mut cur, &mut started);
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_with_comments_flags_and_continuation_lines() {
        let entries = parse(
            "# head\nmsgid \"\"\nmsgstr \"\"\n\"Language: it\\n\"\n\n\
             #. id: 1234abcd · original game · Office\n#. max: 118 px | about 16 characters | font flow | measured: box\n\
             #: crates/bmp/src/game/office.rs:500\n#, fuzzy\nmsgctxt \"bmp::game::office\"\n\
             msgid \"\"\n\"Zeile \\\"eins\\\"\\n\"\n\"zwei\"\nmsgstr \"riga\"\n\n\
             #~ msgctxt \"m\"\n#~ msgid \"alt\"\n#~ msgstr \"vecchio\"\n",
        )
        .unwrap();
        assert_eq!(entries.len(), 2);
        let e = &entries[0];
        assert_eq!(e.ctxt, "bmp::game::office");
        assert_eq!(e.msgid, "Zeile \"eins\"\nzwei");
        assert_eq!(e.msgstr, "riga");
        assert!(e.fuzzy() && !e.obsolete);
        assert_eq!(e.field("id"), Some("1234abcd · original game · Office"));
        assert!(e.field("max").unwrap().starts_with("118 px"));
        assert_eq!(e.field("note"), None);
        assert!(entries[1].obsolete && !entries[1].fuzzy());
    }

    #[test]
    fn broken_files_are_refused() {
        assert!(parse("msgid unquoted\n").is_err());
        assert!(parse("\"text\"\n").is_err());
        assert!(parse("msgfoo \"x\"\n").is_err());
    }
}
