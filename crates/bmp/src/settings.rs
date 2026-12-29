//! Only interactive portable sessions own the player's settings.
use bmp_formats::preferences::Ini;
use bmp_game::{
    mod_mail::{ModSwitches, News},
    state::GameState,
};
use std::{
    path::{Path, PathBuf},
    sync::OnceLock,
};
static ROOT: OnceLock<PathBuf> = OnceLock::new();
pub fn init(p: &Path) {
    let _ = ROOT.set(p.to_owned());
}
pub fn current() -> Option<Ini> {
    ROOT.get().map(|root| Ini::read(root).unwrap_or_default())
}
pub fn begin(root: &Path, id: &str) -> Result<(), Box<dyn std::error::Error>> {
    let mut ini = Ini::read(root)?;
    ini.set("Start", "paket", id);
    for (s, k, v) in [
        ("Start", "sprache", "de"),
        ("Grafik", "ansicht", "Modern"),
        ("Grafik", "ratio", "4:3"),
        ("Grafik", "vollbild", "0"),
        ("Grafik", "scanlines", "0"),
        ("Grafik", "crt", "0"),
        ("Grafik", "szenen", "HD"),
        ("Grafik", "stadion", "1"),
        ("Grafik", "zwischenbilder", "1"),
        ("Assets", "szenen", "HD"),
        ("Pixel-HD", "build", "9"),
        ("Pixel-HD", "ki_los", "auto"),
        ("Pixel-HD", "licht", "auto"),
        ("Pixel-HD", "wetter", "auto"),
        ("Pixel-HD", "jubel", "1"),
        ("Pixel-HD", "titel", "1"),
        ("Pixel-HD", "fans", "1"),
        ("Pixel-HD", "personal", "1"),
        ("Pixel-HD", "banden", "1"),
        ("Pixel-HD", "effekte", "1"),
    ] {
        if ini.get(s, k).is_none() {
            ini.set(s, k, v);
        }
    }
    write(root, &ini)
}
pub fn update(root: &Path, s: &str, k: &str, v: &str) -> Result<(), Box<dyn std::error::Error>> {
    let mut ini = Ini::read(root)?;
    ini.set(s, k, v);
    write(root, &ini)
}
fn write(root: &Path, ini: &Ini) -> Result<(), Box<dyn std::error::Error>> {
    let text = ini.encode();
    if std::fs::read_to_string(root.join("settings.ini"))
        .as_deref()
        .ok()
        != Some(&text)
    {
        crate::package::library::save(root, "settings.ini", &text)?;
    }
    Ok(())
}
pub fn change(f: impl FnOnce(&mut Ini)) -> bool {
    let Some(root) = ROOT.get() else { return false };
    if let Err(e) = Ini::read(root)
        .map_err(Box::<dyn std::error::Error>::from)
        .and_then(|mut ini| {
            f(&mut ini);
            write(root, &ini)
        })
    {
        eprintln!("settings.ini: {e}");
    }
    true
}
const KEYS: [&str; 15] = [
    "halbzeit1",
    "ergebnisse1",
    "tabelle1",
    "halbzeit2",
    "ergebnisse2",
    "tabelle2",
    "halbzeit3",
    "ergebnisse3",
    "tabelle3",
    "torszenen",
    "pokal",
    "europa",
    "nachholspiele",
    "zeitung",
    "blenden",
];
const NEWS: [&str; 3] = ["sponsoren", "transfers", "rekorde"];
fn apply(i: &Ini, state: &mut GameState, m: &mut ModSwitches) {
    let flag = |k: &str| match i.get("Spiel", k) {
        Some("1") => Some(true),
        Some("0") => Some(false),
        _ => None,
    };
    for (key, slot) in KEYS.into_iter().zip(&mut state.options) {
        if let Some(b) = flag(key) {
            *slot = b as u8;
        }
    }
    if let Some(speed) = i
        .get("Spiel", "tempo")
        .and_then(|v| v.parse::<u16>().ok())
        .filter(|v| *v <= 70)
    {
        state.match_options = speed;
    }
    for (key, n) in NEWS.into_iter().zip(News::ALL) {
        if let Some(b) = flag(key) {
            m.set(n, b);
        }
    }
    if let Some(b) = flag("negativzins") {
        m.set_wealth_charge(b);
    }
}
pub fn load(state: &mut GameState, m: &mut ModSwitches) {
    if let Some(i) = current() {
        apply(&i, state, m);
        store(state, *m);
    }
}
fn capture(i: &mut Ini, state: &GameState, m: ModSwitches) {
    for (k, v) in KEYS.into_iter().zip(state.options) {
        i.set("Spiel", k, if v == 0 { "0" } else { "1" });
    }
    if state.match_options <= 70 {
        i.set("Spiel", "tempo", &state.match_options.to_string());
    }
    for (k, n) in NEWS.into_iter().zip(News::ALL) {
        i.set("Spiel", k, if m.on(n) { "1" } else { "0" });
    }
    i.set(
        "Spiel",
        "negativzins",
        if m.wealth_charge() { "1" } else { "0" },
    );
}
pub fn store(state: &GameState, m: ModSwitches) {
    change(|i| capture(i, state, m));
}
#[test]
fn round_trip() {
    let mut state = GameState::program_start();
    let mut m = ModSwitches::default();
    state.options = [0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0];
    state.match_options = 69;
    m.set(News::Transfers, false);
    m.set_wealth_charge(false);
    let mut i = Ini::default();
    capture(&mut i, &state, m);
    let mut copy = GameState::program_start();
    let mut other = ModSwitches::default();
    apply(&Ini::parse(&i.encode()), &mut copy, &mut other);
    assert_eq!(copy.options, state.options);
    assert_eq!(copy.match_options, 69);
    assert!(!other.on(News::Transfers));
    assert!(!other.wealth_charge());
    i.set("Spiel", "tempo", "71");
    apply(&i, &mut copy, &mut other);
    assert_eq!(copy.match_options, 69);
}

pub fn interactive() -> bool {
    ROOT.get().is_some()
}

#[test]
fn legacy_import_and_package_priority() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!(
        "bmp-settings-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    fs::create_dir(dir.join("saves")).unwrap();
    fs::write(dir.join("saves/Grafik.ini"), "scanlines=1\nratio=16:9\n").unwrap();
    fs::write(dir.join("saves/Sprache.ini"), "it").unwrap();
    fs::write(dir.join("Classic.ini"), "off").unwrap();
    begin(&dir, "italien-2026").unwrap();
    fs::write(dir.join("saves/Sprache.ini"), "de").unwrap();
    update(&dir, "Assets", "szenen", "Classic").unwrap();
    let i = Ini::read(&dir).unwrap();
    for (s, k, v) in [
        ("Start", "sprache", "it"),
        ("Start", "paket", "italien-2026"),
        ("Grafik", "ratio", "16:9"),
        ("Grafik", "scanlines", "1"),
        ("Grafik", "crt", "0"),
        ("Grafik", "vollbild", "0"),
        ("Assets", "classic", "off"),
        ("Assets", "szenen", "Classic"),
    ] {
        assert_eq!(i.get(s, k), Some(v));
    }
    update(&dir, "Grafik", "crt", "1").unwrap();
    let saved = Ini::read(&dir).unwrap();
    assert_eq!(saved.get("Grafik","crt"), Some("1"));
    assert_eq!(saved.get("Grafik","scanlines"), Some("1"));
    fs::remove_dir_all(&dir).unwrap();
}
