//! Immutable local imports. Only selection files change when switching editions.
use super::{archive::*, bundle};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

const OFF: &str = "off";
fn dir(root: &Path) -> PathBuf {
    root.join("assets/Classic")
}
fn valid(name: &str) -> bool {
    name == "classic.zip"
        || name
            .strip_prefix("classic-")
            .and_then(|v| v.strip_suffix(".zip"))
            .is_some_and(|s| {
                let (hash, suffix) = s.split_once('-').unwrap_or((s, "1"));
                hash.len() == 8
                    && hash.bytes().all(|c| c.is_ascii_hexdigit())
                    && matches!(suffix.len(), 1..=2)
                    && !suffix.starts_with('0')
                    && suffix.bytes().all(|c| c.is_ascii_digit())
            })
}
pub fn selected(root: &Path) -> Result<String> {
    match super::Ini::read(root)?.get("Assets","classic") {
        Some(v) if v.trim() == OFF || valid(v.trim()) => Ok(v.trim().into()),
        Some(_) => Err("Ungültige Auswahl in settings.ini".into()),
        None => {
            Ok(if dir(root).join("classic.zip").is_file() {
                "classic.zip"
            } else {
                OFF
            }
            .into())
        }

    }
}
pub fn open(root: &Path, name: &str) -> Result<Files> {
    if !valid(name) {
        return Err("Ungültiger Archivname".into());
    }
    bundle::decode(&read(&dir(root).join(name))?)
}
pub fn current(root: &Path) -> Result<Files> {
    let name = selected(root)?;
    if name == OFF {
        return Ok(Files::new());
    }
    open(root, &name)
}
pub fn set(root: &Path, name: &str) -> Result<()> {
    if name != OFF {
        open(root, name)?;
    }
    crate::settings::update(root,"Assets","classic",name)
}
pub fn save(root: &Path, key: &str, value: &str) -> Result<()> {
    use std::io::Write;
    let tmp = root.join(format!("{key}.{}.tmp", std::process::id()));
    let mut f = fs::File::create_new(&tmp)?;
    f.write_all(value.as_bytes())?;
    f.sync_all()?;
    drop(f);
    fs::rename(tmp, root.join(key))?;
    Ok(())
}
pub fn put(root: &Path, logical: &Files) -> Result<String> {
    let encoded = bundle::encode(logical)?;
    let hash = crc32fast::hash(get(&encoded, "manifest.json")?);
    for i in 0..=99 {
        let suffix = if i == 0 {
            String::new()
        } else {
            format!("-{i}")
        };
        let name = format!("classic-{hash:08x}{suffix}.zip");
        let path = dir(root).join(&name);
        if path.try_exists()? {
            if open(root, &name).is_ok_and(|files| files == *logical) {
                return Ok(name);
            }
            continue;
        }
        write(&path, encoded)?;
        if open(root, &name)? != *logical {
            return Err("Abweichende Daten im Zielarchiv".into());
        }
        return Ok(name);
    }
    Err("Keine freie Archivnummer für diesen Import".into())
}
pub fn inventory(root: &Path) -> Result<Value> {
    let mut archives = Vec::new();
    if dir(root).exists() {
        for e in fs::read_dir(dir(root))? {
            let path = e?.path();
            let Some(name) = path
                .file_name()
                .and_then(|n| n.to_str())
                .filter(|n| valid(n))
            else {
                continue;
            };
            let entry = match open(root, name) {
                Ok(files) => json!({"name":name,"legacy":name=="classic.zip","valid":true,
                "pictures":files.keys().filter(|n|n.starts_with("images/")||n.starts_with("screens/")).count(),
                "scenes":files.keys().filter(|n|n.starts_with("scenes/")&&*n!="scenes/ANZAHL").count()}),
                Err(e) => json!({"name":name,"valid":false,"error":e.to_string()}),
            };
            archives.push(entry);
        }
    }
    archives.sort_by_key(|a| a["name"].to_string());
    let active = selected(root).unwrap_or_default();
    let classic = super::Ini::read(root)?.get("Assets","szenen")
        .unwrap_or_default()
        .trim()
        == "Classic";
    Ok(json!({"active":active,"classicScenes":classic,"archives":archives}))
}
pub fn action(root: &Path, op: &str, name: &str) -> Result<()> {
    match op {
        "disable" => set(root, OFF),
        "use" => set(root, name),
        "check" => {
            open(root, name)?;
            Ok(())
        }
        "upgrade" => {
            let active = put(root, &open(root, name)?)?;
            set(root, &active)
        }
        "classic-scenes" => {
            if !current(root)?.contains_key("scenes/ANZAHL") {
                return Err(bmp_i18n::tr_str(
                    "bmp.package",
                    "Keine Classic-Szenen im aktiven Archiv",
                )
                .into());
            }
            crate::settings::update(root,"Assets","szenen", "Classic")
        }
        "hd-scenes" => crate::settings::update(root,"Assets","szenen", "HD"),
        "list" => {
            println!("{}", inventory(root)?);
            Ok(())
        }
        "hd-index" => {
            let info = bundle::hd(root)?;
            save(
                &root.join("assets/HD"),
                "manifest.json",
                &serde_json::to_string_pretty(&info)?,
            )
        }
        "hd-check" => {
            let expected: Value =
                serde_json::from_slice(&fs::read(root.join("assets/HD/manifest.json"))?)?;
            if bundle::hd(root)? != expected {
                return Err(
                    bmp_i18n::tr_str("bmp.package", "HD-Prüfsummen stimmen nicht überein").into(),
                );
            }
            Ok(())
        }
        _ => Err("Unknown poc-assets operation".into()),
    }
}
#[test]
fn only_local_archives() {
    for bad in [
        "../classic.zip",
        "Classic.ini",
        "classic-abcdefgh.zip",
        "C:/classic.zip",
        "classic-1.zip",
        "classic-0123abcd-0.zip",
        "classic-0123abcd-../a.zip",
        "classic-0123abcd-100.zip",
    ] {
        assert!(!valid(bad));
    }
    assert!(
        valid("classic-0123abcd-1.zip") && valid("classic.zip") && valid("classic-0123abcd.zip")
    );
}
