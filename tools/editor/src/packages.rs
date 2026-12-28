//! BMP 2.0 `.bmpdata` package loader, validator, Format-1->2 migrator and transactional saver.

use anyhow::{Context, Result, ensure};
use bmp_formats::font::{decode_cp437, encode_cp437};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::FileOptions};

pub const MAX_ENTRIES: usize = 2048;
pub const ENTRY_LIMIT: u64 = 32 * 1024 * 1024;
pub const TOTAL_LIMIT: usize = 96 * 1024 * 1024;

#[derive(Clone, Debug)]
pub struct PackageSummary {
    pub path: PathBuf,
    pub id: String,
    pub name: String,
    pub version: Option<u64>,
    pub enabled: bool,
    pub disabled_by_manifest: bool,
    pub disabled_by_file: bool,
    pub has_careers: bool,
    pub error: Option<String>,
}

#[derive(Clone)]
pub struct Package {
    pub path: PathBuf,
    pub entries: BTreeMap<String, Vec<u8>>,
    pub manifest: Value,
    pub original_version: u64,
    pub dirty: bool,
    pub structural_change: bool,
    original_disk: Vec<u8>,
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 40
        && id
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

pub fn valid_name(name: &str) -> bool {
    let trimmed = name.trim();
    !trimmed.is_empty()
        && trimmed.chars().count() <= 64
        && !trimmed.chars().any(char::is_control)
}

pub fn valid_bmp_text(s: &str, max_bytes: usize) -> bool {
    let enc = encode_cp437(s);
    decode_cp437(&enc) == s && enc.len() <= max_bytes && !enc.contains(&0)
}

pub fn valid_hex_rgb(s: &str) -> bool {
    s.len() == 6 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn disabled_sidecar(path: &Path) -> PathBuf {
    path.with_extension("disabled")
}

pub fn has_careers(game_root: &Path, id: &str) -> bool {
    let dir = game_root.join("saves").join(id);
    if !dir.is_dir() {
        return false;
    }
    fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .any(|e| {
            let p = e.path();
            p.extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("man"))
                || p.file_name().is_some_and(|n| n == "Ligaprofil.json")
        })
}

pub fn discover_all(game_root: &Path) -> Result<Vec<PackageSummary>> {
    let pkg_dir = game_root.join("data/packages");
    if !pkg_dir.try_exists()? && game_root.join("data/texts").is_dir() && game_root.join("assets/HD").is_dir(){
        return Ok(Vec::new());
    }
    ensure!(pkg_dir.is_dir(), "data/packages nicht gefunden / not found");
    let mut paths = Vec::new();
    for entry in fs::read_dir(&pkg_dir)? {
        let path = entry?.path();
        if path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("bmpdata"))
        {
            paths.push(path);
        }
    }
    paths.sort();

    let mut out = Vec::new();
    for path in paths {
        let stem = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let disabled_file = disabled_sidecar(&path).exists();
        match Package::open(&path) {
            Ok(pkg) => {
                let id = pkg.id().to_owned();
                let name = pkg.name().to_owned();
                let disabled_manifest = !pkg.manifest["enabled"].as_bool().unwrap_or(true);
                let enabled = !disabled_manifest && !disabled_file;
                let err = pkg.validate().err().map(|e| format!("{e:#}"));
                out.push(PackageSummary {
                    has_careers: has_careers(game_root, &id),
                    path,
                    id,
                    name,
                    version: Some(pkg.original_version),
                    enabled,
                    disabled_by_manifest: disabled_manifest,
                    disabled_by_file: disabled_file,
                    error: err,
                });
            }
            Err(err) => {
                out.push(PackageSummary {
                    has_careers: has_careers(game_root, &stem),
                    path,
                    id: stem.clone(),
                    name: stem,
                    version: None,
                    enabled: false,
                    disabled_by_manifest: false,
                    disabled_by_file: disabled_file,
                    error: Some(format!("{err:#}")),
                });
            }
        }
    }
    Ok(out)
}

/// Toggle enabled state on disk for a package, keeping BOTH `manifest.enabled` and `.disabled`
/// sidecar in sync with BMP 2.0's loader semantics.
pub fn set_package_enabled(path: &Path, enable: bool) -> Result<()> {
    let sidecar = disabled_sidecar(path);
    let mut pkg = Package::open(path)?;
    let manifest_enabled = pkg.manifest["enabled"].as_bool().unwrap_or(true);
    if enable {
        if sidecar.exists() {
            fs::remove_file(&sidecar)?;
        }
        if !manifest_enabled {
            pkg.manifest["enabled"] = json!(true);
            pkg.sync_manifest_entry()?;
            pkg.save()?;
        }
    } else {
        if manifest_enabled {
            pkg.manifest["enabled"] = json!(false);
            pkg.sync_manifest_entry()?;
            pkg.save()?;
        }
        if !sidecar.exists() {
            fs::write(&sidecar, b"disabled by BMP2026Eddi\n")?;
        }
    }
    Ok(())
}

impl Package {
    pub fn start_year(&self) -> u16 {
        self.json("competitions.json").ok().and_then(|v|v["startYear"].as_u64())
            .and_then(|n|u16::try_from(n).ok()).unwrap_or(2026)
    }

    pub fn open(path: &Path) -> Result<Self> {
        Self::read_as(path,path)
    }
    pub fn read_as(source:&Path,path:&Path) -> Result<Self> {
        let original_disk = fs::read(source).with_context(|| path.display().to_string())?;
        Self::from_bytes(original_disk,path)
    }

    pub fn fictional() -> Result<Self> {
        let bytes = include_bytes!("../assets/fiktiv-2026.bmpdata");
        let mut package = Self::from_bytes(bytes.to_vec(), Path::new("fiktiv-2026.bmpdata"))?;
        package.prepare_format2()?;
        package.validate()?;
        Ok(package)
    }

    fn from_bytes(original_disk: Vec<u8>, path:&Path) -> Result<Self> {
        let mut zip = ZipArchive::new(Cursor::new(&original_disk))?;
        ensure!(zip.len() <= MAX_ENTRIES, "zu viele Archiveinträge (> 2048)");

        let manifest=crate::compat::header(&mut zip).map_err(anyhow::Error::msg)?;
        crate::compat::check(&manifest).map_err(anyhow::Error::msg)?;
        let mut entries = BTreeMap::new();
        let mut total = 0usize;
        for i in 0..zip.len() {
            let mut item = zip.by_index(i)?;
            ensure!(
                item.enclosed_name().is_some() && !item.name().contains('\\'),
                "ungültiger Archivpfad: {}",
                item.name()
            );
            if item.is_dir() {
                continue;
            }
            ensure!(item.size() <= ENTRY_LIMIT, "Eintrag zu groß (> 32 MiB): {}", item.name());
            let name = item.name().to_owned();
            let mut data = Vec::new();
            (&mut item).take(ENTRY_LIMIT + 1).read_to_end(&mut data)?;
            ensure!(data.len() as u64 <= ENTRY_LIMIT, "Eintrag zu groß (> 32 MiB): {name}");
            total = total.checked_add(data.len()).context("Größenüberlauf")?;
            ensure!(total <= TOTAL_LIMIT, "Archiv entpackt zu groß (> 96 MiB)");
            ensure!(entries.insert(name.clone(), data).is_none(), "doppelter Archivpfad: {name}");
        }
        drop(zip);

        let id = manifest["id"].as_str().context("manifest.id fehlt")?;
        ensure!(
            valid_id(id) && path.file_stem().and_then(|s| s.to_str()).map(bmp_formats::preferences::package_id) == Some(id),
            "ungültige Paket-ID oder abweichender Dateiname: {id}"
        );
        let original_version=manifest["version"].as_u64().context("manifest.version")?;
        ensure!(
            manifest.get("enabled").is_none_or(Value::is_boolean),
            "ungültiges enabled-Feld im Manifest"
        );

        Ok(Self {
            path: path.to_owned(),
            entries,
            manifest,
            original_version,
            dirty: false,
            structural_change: false,
            original_disk,
        })
    }

    pub fn id(&self) -> &str {
        self.manifest["id"].as_str().unwrap_or("")
    }

    pub fn name(&self) -> &str {
        self.manifest["name"].as_str().unwrap_or("")
    }

    pub fn enabled(&self) -> bool {
        self.manifest["enabled"].as_bool().unwrap_or(true)
            && !disabled_sidecar(&self.path).exists()
    }

    pub fn json(&self, key: &str) -> Result<Value> {
        let bytes = self
            .entries
            .get(key)
            .with_context(|| format!("Fehlende Datei im Paket: {key}"))?;
        let s = std::str::from_utf8(bytes)?.trim_start_matches('\u{feff}');
        Ok(serde_json::from_str(s).with_context(|| format!("Ungültiges JSON: {key}"))?)
    }

    pub fn set_json(&mut self, key: &str, value: &Value) -> Result<()> {
        let bytes = serde_json::to_vec_pretty(value)?;
        self.entries.insert(key.to_owned(), bytes);
        self.dirty = true;
        Ok(())
    }

    pub fn sync_manifest_entry(&mut self) -> Result<()> {
        let bytes = serde_json::to_vec_pretty(&self.manifest)?;
        ensure!(bytes.len()<=65536,"manifest.json > 65536");
        self.entries.insert("manifest.json".to_owned(), bytes);
        Ok(())
    }

    /// Normalizes a Format 1 or Format 2 package into canonical `bmp-data` Format 2
    /// while preserving all unknown supported entries.
    pub fn prepare_format2(&mut self) -> Result<()> {
        crate::compat::stamp(&mut self.manifest);
        self.manifest["format"] = json!("bmp-data");
        self.manifest["version"] = json!(2);
        if self.manifest.get("enabled").is_none() {
            self.manifest["enabled"] = json!(true);
        }
        if let Ok(mut comp) = self.json("competitions.json") {
            if comp["formatVersion"].as_u64() != Some(2) {
                comp["formatVersion"] = json!(2);
                self.set_json("competitions.json", &comp)?;
            }
            if let Ok(mut clubs) = self.json("clubs.json") {
                if let Some(arr) = clubs.as_array_mut() {
                    let year = comp["startYear"].as_u64().unwrap_or(2026);
                    let old_key = format!("table_{}_{:02}", year.saturating_sub(1), year % 100);
                    let mut changed = false;
                    for club in arr.iter_mut() {
                        if let Some(obj) = club.as_object_mut() {
                            if obj.remove("league").is_some() {
                                changed = true;
                            }
                            if let Some(prev) = obj.remove(&old_key) {
                                if !obj.contains_key("previousTable") {
                                    obj.insert("previousTable".to_owned(), prev);
                                }
                                changed = true;
                            }
                        }
                    }
                    if changed {
                        self.set_json("clubs.json", &clubs)?;
                    }
                }
            }
        }
        self.sync_manifest_entry()?;
        Ok(())
    }

    /// Validates all required BMP 2.0 package JSON schemas & invariants.
    pub fn validate(&self) -> Result<()> {
        crate::compat::check(&self.manifest).map_err(anyhow::Error::msg)?;
        let id = self.id();
        ensure!(valid_id(id), "Ungültige Paket-ID: {id}");
        ensure!(valid_name(self.name()), "Ungültiger Paketname");

        let comp = self.json("competitions.json")?;
        ensure!(comp["startYear"].as_u64().and_then(|n|u16::try_from(n).ok()).is_some_and(|n|bmp_game::mod2026::PACKAGE_YEARS.contains(&n)), "competitions.startYear 2026–2099");
        ensure!(comp["ruleset"].as_str() == Some("mod2026"), "competitions.ruleset muss mod2026 sein");
        let leagues = comp["leagues"].as_array().context("competitions.leagues fehlt")?;
        ensure!(leagues.len() == 3, "Genau 3 Ligen erforderlich");
        let mut total_league_teams = 0usize;
        for (idx, lg) in leagues.iter().enumerate() {
            let tc = lg["teamCount"].as_u64().unwrap_or(0) as usize;
            ensure!(tc == 18 || tc == 20, "Liga {}: teamCount muss 18 oder 20 sein", idx + 1);
            let dr = lg["directRelegation"].as_u64().unwrap_or(99);
            ensure!(dr <= 4, "Liga {}: directRelegation muss 0..=4 sein", idx + 1);
            if idx == 2 {
                ensure!(
                    lg["relegationPlayoff"].as_bool() == Some(false),
                    "Liga 3: relegationPlayoff muss false sein"
                );
            }
            total_league_teams += tc;
        }
        ensure!(
            (54..=60).contains(&total_league_teams),
            "Poolgröße außerhalb von 4..10 Vereinen (Summe Ligen = {total_league_teams})"
        );

        let clubs = self.json("clubs.json")?;
        let clubs_arr = clubs.as_array().context("clubs.json muss ein Array sein")?;
        ensure!(clubs_arr.len() == 64, "clubs.json benötigt genau 64 Vereine");
        for (i, c) in clubs_arr.iter().enumerate() {
            ensure!(c["slot"].as_u64() == Some(i as u64), "clubs[{i}].slot ungültig");
            ensure!(c["crest"].as_u64() == Some(80 + i as u64), "clubs[{i}].crest muss {} sein", 80 + i);
            let name = c["name"].as_str().unwrap_or("");
            ensure!(!name.trim().is_empty(), "clubs[{i}].name leer");
        }

        let squads = self.json("squads.json")?;
        let squads_arr = squads.as_array().context("squads.json muss ein Array sein")?;
        ensure!(squads_arr.len() == 64, "squads.json benötigt genau 64 Kader");
        for (i, sq) in squads_arr.iter().enumerate() {
            ensure!(sq["slot"].as_u64() == Some(i as u64), "squads[{i}].slot ungültig");
            let players = sq["players"].as_array().context("squads[].players fehlt")?;
            ensure!(players.len() <= 20, "squads[{i}] hat mehr als 20 Spieler");
            for p in players {
                if let Some(bd) = p["birth_date"].as_str().filter(|s| !s.is_empty()) {
                    ensure!(valid_iso_date(bd), "Ungültiges Geburtsdatum: {bd}");
                }
                if let Some(foot) = p["foot"].as_str().filter(|s| !s.is_empty()) {
                    ensure!(matches!(foot, "L" | "R" | "L+R"), "Ungültiger Spielfuß: {foot}");
                }
            }
        }

        let foreign = self.json("foreign.json")?;
        let foreign_arr = foreign.as_array().context("foreign.json muss ein Array sein")?;
        ensure!(foreign_arr.len() == 136, "foreign.json benötigt genau 136 Vereine");
        for (i, f) in foreign_arr.iter().enumerate() {
            let slot = 64 + i;
            ensure!(f["slot"].as_u64() == Some(slot as u64), "foreign[{i}].slot ungültig");
            let name = f["name"].as_str().unwrap_or("");
            ensure!(
                !name.trim().is_empty() && encode_cp437(name).len() <= 19,
                "foreign[{slot}].name zu lang (> 19 Zeichen) oder leer: {name}"
            );
        }

        let kits = self.json("kits.json")?;
        let kits_arr = kits.as_array().context("kits.json muss ein Array sein")?;
        ensure!(kits_arr.len() == 200, "kits.json benötigt genau 200 Einträge");
        for (i, k) in kits_arr.iter().enumerate() {
            for side in ["home", "away"] {
                for part in ["shirt", "shorts"] {
                    let hex = k[side][part].as_str().unwrap_or("");
                    ensure!(valid_hex_rgb(hex), "kits[{i}].{side}.{part} ungültiger Hex-Wert: {hex}");
                }
            }
        }

        let coeffs = self.json("coefficients.json")?;
        let coeffs_arr = coeffs.as_array().context("coefficients.json muss ein Array sein")?;
        ensure!(coeffs_arr.len() == 40, "coefficients.json benötigt genau 40 Verbände");
        let assoc = comp["association"].as_str().unwrap_or("");
        ensure!(
            coeffs_arr[0]["code"].as_str() == Some(assoc),
            "Erster Verband in coefficients.json muss {assoc} sein"
        );
        for (i, co) in coeffs_arr.iter().enumerate() {
            let seasons = co["seasons"].as_array().context("coefficients.seasons fehlt")?;
            ensure!(seasons.len() == 5, "coefficients[{i}].seasons benötigt 5 Werte");
            for v in seasons {
                let x = v.as_f64().context("coefficients.seasons Zahl erwartet")?;
                ensure!((0.0..=31.875).contains(&x), "coefficients[{i}] außerhalb 0..=31.875: {x}");
            }
        }

        if let Some(pres) = self.manifest["presentation"].as_str() {
            let style = self.json(pres)?;
            if let Some(offset) = style.get("leagueTitleOffsetY") {
                ensure!(offset.as_i64().is_some_and(|v|(-100..=100).contains(&v)), "leagueTitleOffsetY -100..100");
            }
            if let Some(flag) = style.get("flagSvg") {
                ensure!(flag=="presentation/flag.svg" && self.entries.contains_key("presentation/flag.svg"), "presentation/flag.svg fehlt");
            }
            if style["version"] == 2 {
                for key in ["league","cup","champions","conference","europa"] {
                    let path=format!("presentation/trophies/{key}.webp");
                    ensure!(self.entries.contains_key(&path), "Fehlende Datei {path}");
                }
            }
        }
        if let Some(crests) = self.manifest["crests"].as_str() {
            let ok = if crests.ends_with('/') {
                self.entries.keys().any(|k| k.starts_with(crests))
            } else {
                self.entries.contains_key(crests)
            };
            ensure!(ok, "Fehlendes Wappenarchiv: {crests}");
        }
        if let Some(portraits) = self.manifest["managerPortraits"].as_array() {
            ensure!(portraits.len() <= 26, "Maximal 26 zusätzliche Managerporträts erlaubt");
            for p in portraits {
                let key = p.as_str().context("managerPortraits Eintrag ungültig")?;
                ensure!(self.entries.contains_key(key), "Fehlendes Porträt im Archiv: {key}");
            }
        }

        Ok(())
    }

    pub fn save(&mut self) -> Result<()> {
        let on_disk = fs::read(&self.path).with_context(|| self.path.display().to_string())?;
        ensure!(
            on_disk == self.original_disk,
            "Konflikt: Paket wurde extern geändert – Speichern abgebrochen"
        );
        self.prepare_format2()?;
        self.validate()?;

        let parent = self.path.parent().context("Kein Zielordner")?;
        let id = self.id().to_owned();
        let name = self.name().to_owned();

        // Build validated archive in temp dir first
        let tmp_dir = tempfile::Builder::new().prefix("bmp-edit-").tempdir_in(parent)?;
        let staged = tmp_dir.path().join(format!("{id}.bmpdata"));
        self.write_copy(&staged, &id, &name)?;
        // Re-open & validate written archive before touching the original!
        let verified = Package::open(&staged)?;
        verified.validate()?;

        // Create backup (.bak) of original
        let mut backup = tempfile::Builder::new()
            .prefix(&format!("{id}."))
            .suffix(".bmpdata.bak")
            .tempfile_in(parent)?;
        backup.write_all(&self.original_disk)?;
        backup.as_file().sync_all()?;
        backup.keep()?;

        // Atomic replace
        let mut out = tempfile::NamedTempFile::new_in(parent)?;
        let bytes = fs::read(&staged)?;
        out.write_all(&bytes)?;
        out.as_file().sync_all()?;
        out.persist(&self.path)?;

        self.original_disk = bytes;
        self.original_version = 2;
        self.dirty = false;
        self.structural_change = false;
        Ok(())
    }

    pub fn write_copy(&self, target: &Path, id: &str, name: &str) -> Result<()> {
        ensure!(
            valid_id(id) && target.file_stem().and_then(|s| s.to_str()).map(bmp_formats::preferences::package_id) == Some(id),
            "Ungültige Paket-ID: {id} (erlaubt: a-z, 0-9, -, max. 40 Zeichen)"
        );
        ensure!(valid_name(name), "Ungültiger Anzeigename (1–64 Zeichen)");
        ensure!(!target.exists(), "Zieldatei existiert bereits: {}", target.display());

        let mut copy = self.clone();
        copy.manifest["id"] = json!(id);
        copy.manifest["name"] = json!(name.trim());
        copy.prepare_format2()?;
        copy.validate()?;

        let parent = target.parent().context("Kein Zielordner")?;
        fs::create_dir_all(parent)?;
        let file = tempfile::NamedTempFile::new_in(parent)?;
        let mut writer = ZipWriter::new(file);
        let opts = FileOptions::default().compression_method(CompressionMethod::Deflated);
        for (key, bytes) in &copy.entries {
            writer.start_file(key, opts)?;
            writer.write_all(bytes)?;
        }
        let file = writer.finish()?;
        file.as_file().sync_all()?;
        file.persist_noclobber(target)?;
        Ok(())
    }
}

pub fn valid_iso_date(s: &str) -> bool {
    let parts: Vec<u32> = s.split('-').filter_map(|p| p.parse().ok()).collect();
    if s.len() != 10 || parts.len() != 3 {
        return false;
    }
    let (y, m, d) = (parts[0], parts[1], parts[2]);
    if !(1950..=2099).contains(&y) || !(1..=12).contains(&m) {
        return false;
    }
    let max_d = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 {
                29
            } else {
                28
            }
        }
        _ => return false,
    };
    (1..=max_d).contains(&d)
}

pub fn age_from_birth_date(birth_date: &str, year:u16) -> Option<u8> {
    if !valid_iso_date(birth_date) {
        return None;
    }
    let mut parts = birth_date.split('-');
    let y: u16 = parts.next()?.parse().ok()?;
    let m: u8 = parts.next()?.parse().ok()?;
    let d: u8 = parts.next()?.parse().ok()?;
    let before = (7u8, 1u8) < (m, d);
    let age = year.checked_sub(y)?.checked_sub(u16::from(before))?;
    u8::try_from(age).ok()
}

pub fn birth_date_for_age(age: u8, existing: Option<&str>, start:u16) -> String {
    let (m, d) = existing
        .filter(|s| valid_iso_date(s))
        .and_then(|s| {
            let mut it = s.split('-');
            let _y = it.next()?;
            let m: u8 = it.next()?.parse().ok()?;
            let d: u8 = it.next()?.parse().ok()?;
            Some((m, d))
        })
        .unwrap_or((6, 15));
    let before = (7u8, 1u8) < (m, d);
    let year = start.saturating_sub(u16::from(age) + u16::from(before));
    let d=if m==2 && d==29 && year%4!=0 {28}else{d};
    format!("{year:04}-{m:02}-{d:02}")
}

pub fn market_value_to_skill(value: u32) -> u8 {
    const TABLE: [(u32, u8); 13] = [
        (25_000, 30),
        (50_000, 36),
        (100_000, 41),
        (250_000, 48),
        (500_000, 53),
        (1_000_000, 58),
        (2_500_000, 65),
        (5_000_000, 70),
        (10_000_000, 75),
        (25_000_000, 82),
        (50_000_000, 87),
        (100_000_000, 92),
        (200_000_000, 97),
    ];
    if value <= TABLE[0].0 {
        return TABLE[0].1;
    }
    for w in TABLE.windows(2) {
        let ((v0, s0), (v1, s1)) = (w[0], w[1]);
        if value < v1 {
            let part = u64::from(value - v0) * u64::from(s1 - s0) / u64::from(v1 - v0);
            return s0 + part as u8;
        }
    }
    TABLE[TABLE.len() - 1].1
}
