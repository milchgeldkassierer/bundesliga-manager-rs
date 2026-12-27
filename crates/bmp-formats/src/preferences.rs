//! Shared portable package and settings conventions for BMP and Eddi.
use std::{collections::BTreeMap, fs, io, path::Path};
pub const BUNDESLIGA: &str = "bundesliga-26-27";
pub fn package_id(stem: &str) -> &str {
    if stem == BUNDESLIGA { "mod2026" } else { stem }
}
#[derive(Default)]
pub struct Ini(BTreeMap<String, BTreeMap<String, String>>);
impl Ini {
    pub fn parse(text: &str) -> Self {
        let mut ini = Self::default();
        let mut section = "";
        for l in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
            if l.starts_with([';', '#']) {
                continue;
            }
            if let Some(s) = l.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
                section = s.trim();
            } else if let Some((k, v)) = l.split_once('=') {
                if !section.is_empty() && !k.trim().is_empty() {
                    ini.set(section, k.trim(), v.trim());
                }
            }
        }
        ini
    }
    pub fn set(&mut self, s: &str, k: &str, v: &str) {
        self.0
            .entry(s.into())
            .or_default()
            .insert(k.into(), v.into());
    }
    pub fn get(&self, s: &str, k: &str) -> Option<&str> {
        self.0.get(s)?.get(k).map(String::as_str)
    }
    pub fn section(&self, s: &str) -> String {
        self.0
            .get(s)
            .into_iter()
            .flatten()
            .map(|(k, v)| format!("{k}={v}\n"))
            .collect()
    }
    pub fn encode(&self) -> String {
        self.0
            .keys()
            .map(|s| format!("[{s}]\n{}\n", self.section(s)))
            .collect()
    }
    pub fn read(root: &Path) -> io::Result<Self> {
        match fs::read_to_string(root.join("settings.ini")) {
            Ok(s) => return Ok(Self::parse(&s)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(e),
        }
        let mut ini = Self::default();
        for (f, s, k) in [
            ("Paket", "Start", "paket"),
            ("Classic", "Assets", "classic"),
            ("Szenen", "Assets", "szenen"),
            ("saves/Sprache", "Start", "sprache"),
            ("saves/Ansicht", "Grafik", "ansicht"),
            ("saves/Grafik", "Grafik", ""),
            ("saves/Pixel-HD", "Pixel-HD", ""),
        ] {
            let path = root.join(format!("{f}.ini"));
            let Ok(value) = fs::read_to_string(path) else {
                continue;
            };
            if k.is_empty() {
                for (key, val) in Self::parse(&format!("[{s}]\n{value}"))
                    .0
                    .remove(s)
                    .unwrap_or_default()
                {
                    ini.set(s, &key, &val);
                }
            } else if let Some(line) = value.trim_start_matches('\u{feff}').lines().next() {
                ini.set(s, k, line.trim());
            }
        }
        Ok(ini)
    }
}
#[test]
fn merge_keeps_other_sections() {
    let mut i = Ini::parse("\u{feff}[Start]\npaket=italien-2026\n[Grafik]\nratio = 16:9\n;test=a");
    i.set("Start", "sprache", "it");
    let i = Ini::parse(&i.encode());
    assert_eq!(i.get("Start", "paket"), Some("italien-2026"));
    assert_eq!(i.get("Grafik", "ratio"), Some("16:9"));
    assert_eq!(i.get("Grafik", ";test"), None);
}
