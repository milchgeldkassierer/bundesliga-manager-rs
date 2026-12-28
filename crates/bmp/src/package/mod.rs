//! Portable packages. Keep each menu choice and its caches isolated.
mod archive;
mod bundle;
mod captions;
mod compat;
mod dialogs;
mod import;
pub(crate) mod library;
use bmp_formats::preferences::{Ini,package_id,BUNDESLIGA};
mod media;
pub(crate) mod profile;
use archive::*;
use bmp_formats::{font::FontSet, mana::ManaDat, pal::PalFile};
use bmp_game::mod2026 as m;
use serde::Deserialize;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::OnceLock,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Presentation {
    version: u8,
    #[serde(default)]
    atlas: String,
    #[serde(default)]
    pub trophies: Trophies,
    pub flag_svg: Option<String>,
    #[serde(default)]
    pub flag_extend_edges: bool,
    pub league_background: Option<[u8; 3]>,
    pub league_glow: Option<[u8; 3]>,
    #[serde(default)]
    pub league_title_offset_y: i16,
    pub stripes: [[u8; 3]; 3],
    pub league_accent: [u8; 3],
    pub cup_background: [u8; 3],
    pub cup_glow: [u8; 3],
    pub cup_accent: [u8; 3],
}
#[derive(Default, Deserialize)]
pub struct Trophies {
    pub league: [u32; 4],
    pub cup: [u32; 4],
}
struct Active {
    data: Files,
    portraits: media::Portraits,
    classic: Files,
    scenes: Files,
    classic_scenes: bool,
    mana: ManaDat,
    style: Presentation,
    flag: Option<resvg::usvg::Tree>,
    profile: Option<profile::Profile>,
    root: PathBuf,
}
static ACTIVE: m::PerPackage<Active> = m::PerPackage::new();
type Choice = (String, String, bool);
static CHOICES: OnceLock<Vec<Choice>> = OnceLock::new();
static READY: m::PerPackage<std::result::Result<PathBuf, String>> = m::PerPackage::new();

fn open(root: &Path, index: usize) -> std::result::Result<PathBuf, String> {
    let choices = CHOICES.get().unwrap();
    m::select_package(index, choices.len());
    READY.get_or_init(|| activate(root, &choices[index].0, false).map_err(|e| e.to_string())).clone()
}

pub struct Summary {
    pub name: String,
    description: serde_json::Value,
}
impl Summary {
    pub fn description(&self, lang: &str) -> &str {
        [lang, "en"].into_iter().find_map(|k| {
            self.description.get(k)?.as_str().map(str::trim)
                .filter(|v| !v.is_empty() && !v.chars().any(char::is_control))
        }).unwrap_or("")
    }
}

// Read only menu metadata. Activating a row still runs the full package checks.
pub fn summaries() -> Vec<Summary> {
    use std::io::Read;
    let Some(active) = ACTIVE.get() else {
        return vec![];
    };
    CHOICES
        .get()
        .into_iter()
        .flatten()
        .map(|(id, name, _)| {
            let mut zip = fs::File::open(file(&active.root, id))
                .ok()
                .and_then(|f| zip::ZipArchive::new(f).ok());
            let mut json = |path: &str| -> Option<serde_json::Value> {
                let entry = zip.as_mut()?.by_name(path).ok()?;
                if entry.size() > 262144 {
                    return None;
                }
                serde_json::from_reader(entry.take(262145)).ok()
            };
            let mut manifest = json("manifest.json").unwrap_or_default();
            Summary {
                name: name.clone(),
                description: manifest["description"].take(),
            }
        })
        .collect()
}

// Keep the previous package active if validation of the clicked row fails.
pub fn select(index: usize) -> Option<PathBuf> {
    let root = &ACTIVE.get()?.root;
    let choices = CHOICES.get()?;
    let id = &choices.get(index)?.0;
    let old = m::package_index();
    match open(root, index) {
        Ok(dir) => {
            if crate::settings::interactive() && let Err(e) = crate::settings::update(root,"Start","paket",id) {
                dialogs::notify(&format!("settings.ini: {e}"), true);
            }
            Some(dir)
        }
        Err(e) => {
            m::select_package(old, choices.len());
            dialogs::notify(&format!("{id}: {e}"), true);
            None
        }
    }
}

#[test]
fn localized_package_description() {
    let item = Summary {
        name: String::new(),
        description: serde_json::json!({"de":"Liga", "en":"League","it":"  "}),
    };
    assert_eq!(item.description("de"), "Liga");
    assert_eq!(item.description("it"), "League");
    assert_eq!(item.description("fr"), "League");
    assert_eq!(
        Summary {
            description: serde_json::Value::Null,
            ..item
        }
        .description("it"),
        ""
    );
}

pub fn active() -> bool {
    ACTIVE.get().is_some()
}
pub fn hd_only() -> bool {
    ACTIVE.get().is_some_and(|p| p.classic.is_empty())
}
pub fn style() -> Option<&'static Presentation> {
    Some(&ACTIVE.get()?.style)
}
const TROPHY_FILES: [&str; 5] = [
    "presentation/trophies/league.webp",
    "presentation/trophies/cup.webp",
    "presentation/trophies/champions.webp",
    "presentation/trophies/conference.webp",
    "presentation/trophies/europa.webp",
];
pub fn league_title_y() -> i16 {
    120 + style().map_or(0, |p| p.league_title_offset_y)
}

pub fn individual_trophies() -> bool {
    style().is_some_and(|p| p.version == 2)
}
pub fn trophy(i: usize) -> resvg::tiny_skia::Pixmap {
    crate::assets::decode_image(asset(TROPHY_FILES[i]).expect("validated trophy"))
}

pub fn flag(width: u32, height: u32) -> Option<resvg::tiny_skia::Pixmap> {
    let tree = ACTIVE.get()?.flag.as_ref()?;
    let size = tree.size();
    let mut image = resvg::tiny_skia::Pixmap::new(width, height)?;
    let transform = resvg::tiny_skia::Transform::from_scale(
        width as f32 / size.width(), height as f32 / size.height(),
    );
    resvg::render(tree, transform, &mut image.as_mut());
    Some(image)
}

fn parse_flag(bytes: &[u8]) -> Result<resvg::usvg::Tree> {
    if bytes.len() > 512 * 1024 || bytes.starts_with(&[0x1f, 0x8b]) {
        return Err("expected uncompressed SVG up to 512 KiB".into());
    }
    let mut opts = resvg::usvg::Options::default();
    opts.image_href_resolver.resolve_string = Box::new(|_, _| None);
    opts.image_href_resolver.resolve_data = Box::new(|_, _, _| None);
    Ok(resvg::usvg::Tree::from_data(bytes, &opts)?)
}

pub fn asset(name: &str) -> Option<&'static [u8]> {
    Some(ACTIVE.get()?.data.get(name)?.as_slice())
}
pub fn mana() -> Option<ManaDat> {
    Some(ACTIVE.get()?.mana.clone())
}
pub fn sound() -> Option<PathBuf> {
    Some(ACTIVE.get()?.root.join("assets/General/sound"))
}
pub fn fonts() -> std::result::Result<FontSet, String> {
    media::fonts(&ACTIVE.get().unwrap().classic).map_err(|e| e.to_string())
}
pub fn palette() -> std::result::Result<PalFile, String> {
    media::palette(&ACTIVE.get().unwrap().classic).map_err(|e| e.to_string())
}
pub fn picture(n: u16) -> std::result::Result<bmp_formats::vga::VgaImage, String> {
    let mut image = media::picture(n).map_err(|e| e.to_string())?;
    if !hd_only()
        && (bmp_i18n::translated() || (n == 3 && profile::active().is_some()))
        && matches!(n, 3 | 8 | 31 | 33 | 37 | 38 | 44)
    {
        captions::paint(n, image.width as usize, &mut image.pixels, &fonts()?);
    }
    Ok(image)
}
pub fn screen(n: u16) -> Vec<u8> {
    let mut pixels = ACTIVE
        .get()
        .and_then(|a| a.classic.get(&format!("screens/{n}.idx")))
        .cloned()
        .unwrap_or_else(|| vec![8; 320 * 240]);
    if matches!(n, 45 | 46)
        && !hd_only()
        && bmp_i18n::translated()
        && let Ok(fonts) = fonts()
    {
        captions::paint(n, 320, &mut pixels, &fonts);
    }
    pixels
}
pub fn classic_scenes() -> bool {
    ACTIVE.get().is_some_and(|a| a.classic_scenes)
}

pub fn scene(path: &Path, name: &str) -> std::io::Result<Vec<u8>> {
    if let Some(a) = ACTIVE.get() {
        return a
            .scenes
            .get(name)
            .cloned()
            .ok_or_else(|| std::io::ErrorKind::NotFound.into());
    }
    fs::read(path.join(name))
}
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 40
        && id
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}
fn file(root: &Path, id: &str) -> PathBuf {
    let dir=root.join("data/packages");
    let new=dir.join(format!("{BUNDESLIGA}.bmpdata"));
    if id=="mod2026" && new.is_file(){return new;}
    dir.join(format!("{id}.bmpdata"))
}
fn activate(root: &Path, id: &str, check_only: bool) -> Result<PathBuf> {
    if !valid_id(id) {
        return Err("invalid package id".into());
    }
    let mut data = read(&file(root, id))?;
    let manifest: serde_json::Value = serde_json::from_slice(get(&data, "manifest.json")?)?;
    if manifest["id"] != id {
        return Err("invalid package manifest".into());
    }
    if manifest.get("enabled").is_some_and(|v| !v.is_boolean()) {
        return Err("enabled must be a boolean".into());
    }
    let v2 = manifest["version"] == 2;
    let profile = if v2 {
        if !manifest["name"].as_str().is_some_and(|s| {
            !s.trim().is_empty() && s.chars().count() <= 64 && !s.chars().any(char::is_control)
        }) || manifest["kits"] != "kits.json"
            || manifest["coefficients"] != "coefficients.json"
            || !(manifest["source"] == "classic" || manifest["source"] == "dataset")
            || (manifest["source"] == "classic" && manifest["crests"] != "crests/")
        {
            return Err("invalid v2 package metadata".into());
        }
        if manifest["stadiums"] == "Stadien.zip" {
            if !crate::hd::pixel2::clubs::validate(get(&data, "Stadien.zip")?) {
                return Err("invalid Stadien.zip".into());
            }
        } else if !manifest["stadiums"].is_null() || data.contains_key("Stadien.zip") {
            return Err("invalid stadium archive declaration".into());
        }
        Some(profile::Profile::parse(&data)?)
    } else {
        None
    };
    for (key, path) in [
        ("competitions", "competitions.json"),
        ("clubs", "clubs.json"),
        ("foreign", "foreign.json"),
        ("squads", "squads.json"),
        ("presentation", "presentation/pre-match.json"),
    ] {
        if manifest[key] != path {
            return Err(format!("invalid manifest: {key}").into());
        }
    }
    if manifest["source"] != "classic" {
        if manifest["crests"] != "Wappen.zip" {
            return Err("invalid crest archive name".into());
        }
        let crests = get(&data, "Wappen.zip")?;
        if v2 {
            crate::hd::crests::validate(crests, check_only)?;
        }
    }
    let style: Presentation = serde_json::from_slice(get(&data, "presentation/pre-match.json")?)?;
    if !(-100..=100).contains(&style.league_title_offset_y) {
        return Err("leagueTitleOffsetY must be -100..100".into());
    }
    let flag = match &style.flag_svg {
        None => None,
        Some(path) if path == "presentation/flag.svg" => Some(parse_flag(get(&data, path)?)?),
        Some(_) => return Err("flagSvg must be presentation/flag.svg".into()),
    };
    match style.version {
        1 if style.atlas == "presentation/trophies.webp" => {
            let raw = get(&data, &style.atlas)?;
            let mut decoder = image_webp::WebPDecoder::new(std::io::Cursor::new(raw))?;
            let (w, h) = decoder.dimensions();
            if w < 2131 || h < 658 || w > 4096 || h > 2048 {
                return Err("invalid trophy atlas".into());
            }
            let channels = if decoder.has_alpha() { 4 } else { 3 };
            decoder.read_image(&mut vec![0; w as usize * h as usize * channels])?;
            for [x, y, a, b] in [style.trophies.league, style.trophies.cup] {
                if a == 0 || b == 0 || a > b || x.saturating_add(a) > w || y.saturating_add(b) > h {
                    return Err("invalid trophy bounds".into());
                }
            }
        }
        2 => {
            for path in TROPHY_FILES {
                let mut decoder = image_webp::WebPDecoder::new(std::io::Cursor::new(get(&data, path)?))?;
                let (w,h) = decoder.dimensions();
                if w == 0 || w > h || h > 2048 || !decoder.has_alpha() || decoder.is_animated() {
                    return Err(format!("invalid trophy {path}, expected static transparent portrait WebP").into());
                }
                let mut pixels = vec![0; w as usize * h as usize * 4];
                decoder.read_image(&mut pixels)?;
                if !pixels.chunks_exact(4).any(|p| p[3] != 0) {
                    return Err(format!("empty trophy {path}").into());
                }
            }
        }
        _ => return Err("invalid presentation".into()),
    }
    let classic = library::current(root)?;
    let portraits = media::Portraits::load(&manifest, &data, &classic)?;
    let classic_scenes = Ini::read(root)?.get("Assets","szenen")
        .unwrap_or_default()
        .trim()
        == "Classic"
        && classic.contains_key("scenes/ANZAHL");
    let scenes = if classic_scenes {
        classic
            .iter()
            .filter_map(|(k, v)| Some((k.strip_prefix("scenes/")?.to_owned(), v.clone())))
            .collect()
    } else {
        read(&root.join("assets/General/scenes.zip"))?
    };
    validate_scenes(&scenes)?;
    let spec: serde_json::Value = serde_json::from_slice(get(&data, "competitions.json")?)?;
    let extra = if v2 {
        Some((
            text(&data, "kits.json")?,
            text(&data, "coefficients.json")?,
            spec["association"].as_str().ok_or("missing association")?,
        ))
    } else {
        None
    };
    let mana = m::activate_dataset(
        text(&data, "competitions.json")?,
        text(&data, "clubs.json")?,
        text(&data, "squads.json")?,
        text(&data, "foreign.json")?,
        extra,
    )?;
    let mana = if manifest["source"] == "classic" {
        let mut original = mana;
        let strength: Vec<[u8; 3]> = serde_json::from_slice(get(&data, "strength.json")?)?;
        original.strength = strength.try_into().map_err(|_| "invalid strengths")?;
        for n in 80..144 {
            let key = format!("crests/{n}.vga");
            if let Some(raw) = data.remove(&format!("crests/{n}.png")) {
                if data.contains_key(&key) {
                    return Err("duplicate imported crest".into());
                }
                let pixels = bundle::indices(&raw, 38, 38)?;
                data.insert(
                    key.clone(),
                    bmp_formats::vga::encode(&bmp_formats::vga::VgaImage {
                        width: 38,
                        height: 38,
                        pixels,
                    }),
                );
            }
            let pic = bmp_formats::vga::parse(get(&data, &key)?)?;
            if (pic.width, pic.height) != (38, 38) {
                return Err("invalid imported crest".into());
            }
        }
        original
    } else {
        mana
    };
    ACTIVE
        .set(Active {
            root: root.into(),
            data,
            portraits,
            classic,
            mana,
            style,
            flag,
            profile,
            scenes,
            classic_scenes,
        })
        .map_err(|_| "package already selected")?;
    if !crate::assets::loaded() {
        return Err("HD-Ressourcen fehlen oder sind beschädigt.".into());
    }
    fonts()?;
    palette()?;
    let dir = root.join("saves").join(id);
    if check_only {
        return Ok(dir);
    }
    fs::create_dir_all(&dir)?;
    // MAN files store table rows but no direct movement or play-off settings.
    let layout = m::package_layout();
    let rules = |l: &bmp_game::league_layout::LeagueLayout| serde_json::json!({
        "teamCount":l.team_count,"directRelegation":l.relegated_directly,
        "relegationPlayoff":l.relegation_playoff
    });
    let marker = dir.join("Ligaprofil.json");
    let active = rules(layout);
    let previous = if marker.exists() {
        serde_json::from_slice(&fs::read(&marker)?)?
    } else {
        rules(&bmp_game::league_layout::MOD2026)
    };
    if previous != active {
        for entry in fs::read_dir(&dir)? {
            if entry?.path().extension().is_some_and(|e|e.eq_ignore_ascii_case("MAN")) {
                return Err("Ligastruktur geändert. Für bestehende Karrieren die bisherigen Regeln beibehalten oder eine neue Paket-ID verwenden.".into());
            }
        }
    }
    if !marker.exists() || previous != active {
        fs::write(marker,serde_json::to_vec_pretty(&active)?)?;
    }
    fs::write(
        dir.join(m::MARKER),
        if v2 { b"bmp-data v2" } else { b"bmp-data v1" },
    )?;
    Ok(dir)
}
pub fn start(
    root: &Path,
    chosen: Option<&str>,
    args: Vec<String>,
) -> std::result::Result<(), String> {
    if chosen.is_none() {
        crate::settings::init(root);
        crate::lang::select(None)?;
        crate::lang::recall(root.join("saves/Sprache.ini"));
    }
    let id = match chosen {
        Some(s) => package_id(s).to_owned(),
        None => dialogs::choose(root).map_err(|e| e.to_string())?,
    };
    let mut choices = dialogs::packages(root).map_err(|e| e.to_string())?;
    choices.sort_by(|a,b| a.0.cmp(&b.0));
    let index = choices.iter().position(|p| p.0 == id).ok_or_else(|| format!("Unknown package: {id}"))?;
    CHOICES.set(choices).map_err(|_| "Package list already initialized")?;
    let dir = open(root, index)?;
    if chosen.is_none() {
        crate::settings::begin(root,&id).map_err(|e| e.to_string())?;
    }
    let mut rest = vec!["run".to_string()];
    rest.extend(args);
    crate::run_game(&crate::Args {
        data: Some(dir),
        lang: None,
        rest,
    })
}
pub fn command(root: &Path, cmd: &str, args: &[String]) -> std::result::Result<(), String> {
    if cmd == "poc-scenes" {
        return media::generate(root).map_err(|e| e.to_string());
    }
    if cmd == "poc-assets" {
        return if let Some(op) = args.first() {
            library::action(root, op, args.get(1).map_or("", String::as_str))
        } else {
            dialogs::manage(root)
        }
        .map_err(|e| e.to_string());
    }
    let value = args.first().ok_or("missing id or path")?;
    match cmd {
        "poc-import" => {
            if value.is_empty() || value.starts_with("--") {
                return Err("Erwartet einen BMP-Ordner oder eine EXE als Quelle".into());
            }
            let mut mode = import::Mode::Art;
            let mut scenes = false;
            for flag in &args[1..] {
                match flag.as_str() {
                    "--clubs" if mode == import::Mode::Art => mode = import::Mode::Both,
                    "--clubs-only" if mode == import::Mode::Art => mode = import::Mode::Clubs,
                    "--classic-scenes" if !scenes => scenes = true,
                    _ => return Err(format!("Ungueltige Importoption: {flag}")),
                }
            }
            let imported = import::convert(root, Path::new(value), mode, scenes)
                .map_err(|e| format!("Import von {value} fehlgeschlagen: {e}"))?;
            println!("{}", serde_json::json!({
                "classic": imported.classic.map(|name| root.join("assets/Classic").join(name)),
                "package": imported.package,
                "classicScenesRequested": scenes,
            }));
            Ok(())
        }
        "poc-check" => {
            activate(root, package_id(value), true).map_err(|e| e.to_string())?;
            if args.get(1).map(String::as_str)==Some("--card") {
                let mask = args.get(2).and_then(|v|v.parse::<u8>().ok()).filter(|m| matches!(m,0|1|2|4|8|16|28)).ok_or("card mask")?;
                let title = args.get(3).filter(|s|s.chars().count()<=40).ok_or("card title")?;
                let dest=root.join("editor-card.png");
                if dest.exists(){return Err("editor-card.png already exists".into())}
                crate::hd::match_card::preview(mask,title.to_uppercase(),args.get(4).is_some_and(|s|s=="wide"),&dest).map_err(|e|e.to_string())?;
            }
            if let Some(p) = profile::active() {
                use bmp_formats::font::decode_cp437 as decode;
                println!(
                    "{}",
                    serde_json::json!({"id":value,"format":2,
                    "dataFormatVersion":compat::FORMAT,
                    "minBmpVersion":asset("manifest.json").and_then(|raw|serde_json::from_slice::<serde_json::Value>(raw).ok()).and_then(|m|m.get("minBmpVersion").cloned()).unwrap_or_else(||serde_json::json!(compat::BASE)),
                    "startYear":m::package_start_year(),
                    "age0":m::real_age(0,0),
                    "portraitCount":portrait_count(),
                    "teams":m::package_layout().team_count,
                    "rounds":m::package_layout().round_count,
                    "directRelegation":m::package_layout().relegated_directly,
                    "playoffs":m::package_layout().relegation_playoff,
                    "leagues":p.leagues.each_ref().map(|l|decode(&l.name)),"cup":decode(&p.cup.name),
                    "association":decode(bmp_game::euro_coeff::country_name(0)),
                    "shirt0":bmp_game::scene_kits::row_colours(0,1).map(|c|c[0]),
                    "stadiums":asset("Stadien.zip").is_some()})
                );
            }
            Ok(())
        }
        _ => start(root, Some(value), args[1..].to_vec()),
    }
}

pub fn portrait_count() -> u16 {
    ACTIVE.get().map_or(4, |a| m::portrait_count(a.portraits.sheet.width))
}

pub fn portrait(n: u32) -> Option<resvg::tiny_skia::Pixmap> {
    let active = ACTIVE.get()?;
    let key = active.portraits.paths.get(n.checked_sub(5)? as usize)?;
    media::portrait(active.data.get(key)?).ok()
}

fn validate_scenes(files: &Files) -> Result<()> {
    let count = bmp_formats::tore::parse_anzahl(get(files, "ANZAHL")?)?;
    for (suffix, last) in [
        ("", i32::from(count.max_scene)),
        ("E", count.e_count),
        ("J", count.j_count),
    ] {
        if !(0..=127).contains(&last) {
            return Err("invalid scene count".into());
        }
        for n in 2..=last {
            for tag in ["T", "V"] {
                let name = format!("{n}.{tag}{suffix}");
                bmp_formats::tore::parse_scene(get(files, &name)?)?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn package_ids_are_single_path_components() {
        for name in ["", "..", "a/b", "a.b", "A", "../mod2026", "a:", "a\\b"] {
            assert!(!valid_id(name));
        }
        assert!(valid_id("mod2026"));
        assert!(valid_id("bmp-d2c0"));
    }
    #[test]
    fn missing_motion_file_is_reported() {
        let files = Files::from([("ANZAHL".into(), b"43|5|2".to_vec())]);
        assert!(
            validate_scenes(&files)
                .unwrap_err()
                .to_string()
                .contains("2.T")
        );
    }
    #[test]
    fn hd_fonts_have_all_slots() {
        let fonts = media::fonts(&Files::new()).unwrap();
        for id in bmp_formats::font::FontId::ALL {
            let f = fonts.get(id);
            assert_eq!(f.glyphs.len(), 95);
            let pad = &f.glyphs[usize::from(bmp_game::rng::NUMBER_PAD_CHAR - 32)];
            assert!(pad.width > 0 && pad.bits.iter().all(|&b| b == 0));
            for g in &f.glyphs {
                assert_eq!(g.bits.len(), g.row_bytes() * f.height as usize);
            }
        }
    }
}
