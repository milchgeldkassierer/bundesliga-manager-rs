fn ui(s: &'static str) -> &'static str {
    bmp_i18n::tr_str("bmp.package", s)
}

use super::{archive::*, import, valid_id};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[cfg(windows)]
fn ask(question: &str) -> bool {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(owner: usize, text: *const u16, title: *const u16, flags: u32) -> i32;
    }
    let message = question.encode_utf16().chain([0]).collect::<Vec<_>>();
    let title = format!("BMP · {}\0", ui("Datenpakete"))
        .encode_utf16()
        .collect::<Vec<_>>();
    // SAFETY: Both NUL-terminated strings stay alive until the modal dialog returns.
    unsafe { MessageBoxW(0, message.as_ptr(), title.as_ptr(), 0x24) == 6 }
}
#[cfg(not(windows))]
fn ask(_: &str) -> bool {
    false
}

#[cfg(windows)]
fn pick() -> Result<Option<PathBuf>> {
    use std::os::windows::process::CommandExt;
    // No filename is interpolated into the command. The selected program is never launched.
    let shell = PathBuf::from(std::env::var_os("SystemRoot").ok_or("SystemRoot")?)
        .join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let out=std::process::Command::new(shell).creation_flags(0x08000000).env("BMP_PICK",ui("BMP-Originalinstallation auswählen")).args(["-NoProfile","-STA","-Command",r#"
 $ErrorActionPreference='Stop'
 Add-Type -AssemblyName System.Windows.Forms
 $dlg=New-Object System.Windows.Forms.OpenFileDialog
 $dlg.Title=$env:BMP_PICK
 $dlg.Filter='BMP|BMP.EXE;BMMAIN.EXE;BMP.BAT'
 if ($dlg.ShowDialog() -eq 'OK') { [Console]::OutputEncoding=[Text.Encoding]::UTF8; [Console]::Write($dlg.FileName) }
 "#]).output()?;
    if !out.status.success() {
        return Err(ui("Dateiauswahl fehlgeschlagen").into());
    }
    let file = String::from_utf8(out.stdout)?
        .trim_start_matches(char::from_u32(0xfeff).unwrap())
        .to_owned();
    Ok((!file.is_empty()).then(|| PathBuf::from(file)))
}
#[cfg(not(windows))]
fn pick() -> Result<Option<PathBuf>> {
    Ok(None)
}

pub(super) fn notify(message: &str, failed: bool) {
    use sdl2::messagebox::{MessageBoxFlag, show_simple_message_box};
    let _ = show_simple_message_box(
        if failed {
            MessageBoxFlag::WARNING
        } else {
            MessageBoxFlag::INFORMATION
        },
        ui("Classic-Verwaltung"),
        message,
        None,
    );
}

fn enter(root: &Path, mode: Option<import::Mode>) -> Result<()> {
    let Some(path) = pick()? else {
        return Ok(());
    };
    let mode=mode.unwrap_or_else(|| if ask(ui("Zusätzlich Vereine, Spieler und Wappen als eigenes Datenpaket übernehmen?\n\nDie Ligastruktur folgt dem Basispaket. Spielstände werden nicht importiert.")){import::Mode::Both}else{import::Mode::Art});
    import::convert(root, &path, mode, false)?;
    if mode != import::Mode::Clubs {
        let available = super::library::current(root)?.contains_key("scenes/ANZAHL");
        let classic = available
            && ask(ui(
                "Auch die importierten Spielszenen verwenden? Mit Nein bleiben die HD-Szenendaten aktiv.",
            ));
        super::library::action(
            root,
            if classic {
                "classic-scenes"
            } else {
                "hd-scenes"
            },
            "",
        )?;
    }
    notify(
        if mode == import::Mode::Clubs {
            ui("Vereinsdaten sind in der Paketauswahl verfügbar.")
        } else {
            ui("Classic ist aktiv. Mit Tab kannst du die Ansicht wechseln.")
        },
        false,
    );
    Ok(())
}

#[cfg(windows)]
pub fn manage(root: &Path) -> Result<()> {
    use std::os::windows::process::CommandExt;
    let shell = PathBuf::from(std::env::var_os("SystemRoot").ok_or("SystemRoot")?)
        .join("System32/WindowsPowerShell/v1.0/powershell.exe");
    loop {
        let mut state = super::library::inventory(root)?;
        let labels = [
            "Classic verwalten",
            "Classic-Archive",
            "Nur HD",
            "Aktiv",
            "Classic, falls vorhanden",
            "Szenendaten",
            "Bilder",
            "Szenen",
            "Prüfung fehlgeschlagen",
            "altes Format",
            "Aktivieren",
            "Prüfen",
            "Konvertieren",
            "Nur HD verwenden",
            "Import aus deiner BMP-Installation",
            "Grafiken und Szenen",
            "Nur Vereinsdaten",
            "Beides importieren",
            "HD prüfen",
            "Schließen",
            "Änderungen gelten ab dem nächsten Spielstart. Alte Archive und Spielstände bleiben erhalten. Mit Tab wechselst du im Spiel die Darstellung.",
            "Noch kein Classic-Archiv vorhanden.",
        ];
        state["labels"] = serde_json::json!(labels.map(ui));
        let out = std::process::Command::new(&shell)
            .creation_flags(0x08000000)
            .env("BMP_ARCHIVES", state.to_string())
            .args([
                "-NoProfile",
                "-STA",
                "-Command",
                include_str!("library.ps1"),
            ])
            .output()?;
        if !out.status.success() {
            notify(&String::from_utf8_lossy(&out.stderr), true);
            return Err(ui("Classic-Verwaltung konnte nicht geöffnet werden").into());
        }
        let output = String::from_utf8(out.stdout)?;
        let (op, name) = output
            .trim_end()
            .split_once(' ')
            .unwrap_or((output.trim_end(), ""));
        let result = match op {
            "" | "exit" => return Ok(()),
            "de" | "en" | "it" => crate::lang::choose(op).map_err(Into::into),
            "art" => enter(root, Some(import::Mode::Art)),
            "clubs" => enter(root, Some(import::Mode::Clubs)),
            "both" => enter(root, Some(import::Mode::Both)),
            "use" | "hd-check" | "check" | "disable" | "upgrade" | "hd-scenes"
            | "classic-scenes" => super::library::action(root, op, name),
            _ => return Err(ui("Unbekannte Auswahl").into()),
        };
        if let Err(e) = result {
            notify(&e.to_string(), true);
        } else if op == "hd-check" {
            notify(ui("HD-Dateien erfolgreich geprüft."), false);
        } else if op == "check" {
            notify(ui("Das Archiv wurde erfolgreich geprüft."), false);
        }
    }
}
#[cfg(not(windows))]
pub fn manage(_root: &Path) -> Result<()> {
    Err("Use poc-assets list, use, disable or upgrade".into())
}

pub fn choose(root: &Path) -> Result<String> {
    if super::Ini::read(root)?.get("Assets","classic").is_none() && !root.join("assets/Classic/classic.zip").is_file() {
        if ask(ui(
            "Classic-Grafiken aus einer eigenen BMP-Installation importieren?\n\nMit Nein startet das Spiel in HD. Über Classic verwalten kannst du später importieren.",
        )) {
            if let Err(e) = enter(root, None) {
                notify(
                    &format!("{e}\n{}", ui("Der HD-Start bleibt verfügbar.")),
                    true,
                );
            }
        } else {
            super::library::set(root, "off")?;
        }
    }
    if let Err(e) = super::library::current(root) {
        if ask(&format!(
            "{}\n{e}\n\n{}",
            ui("Classic konnte nicht geladen werden."),
            ui("Classic deaktivieren und in HD starten? Das Archiv bleibt erhalten.")
        )) {
            super::library::set(root, "off")?;
        } else {
            return Err(e);
        }
    }
    packages(root)?.into_iter().next()
        .map(|p| p.0)
        .ok_or_else(|| ui("Kein gültiges Datenpaket gefunden.").into())
}

// Only read the small manifest when listing packages. Full validation runs on activation.
pub(super) fn packages(root: &Path) -> Result<Vec<(String, String, bool)>> {
    use std::io::Read;
    let last = super::Ini::read(root)?.get("Start","paket").unwrap_or_default().to_owned();
    let mut choices = Vec::new();
    for f in fs::read_dir(root.join("data/packages"))? {
        let p = f?.path();
        let Some(id) = p
            .file_stem()
            .and_then(|v| v.to_str())
            .filter(|v| valid_id(v))
        else {
            continue;
        };
        if p.extension().is_none_or(|e| e != "bmpdata") {
            continue;
        }
        let id=super::package_id(id);
        if p!=super::file(root,id){continue;}
        let info = (|| -> Option<serde_json::Value> {
            let mut z = zip::ZipArchive::new(fs::File::open(&p).ok()?).ok()?;
            let file = z.by_name("manifest.json").ok()?;
            if file.size() > 65536 {
                return None;
            }
            serde_json::from_reader(file.take(65537)).ok()
        })();
        let Some(m) = info else {
            continue;
        };
        if m.get("enabled").is_some_and(|v| v != true)
            || p.with_extension("disabled").exists()
            || m["format"] != "bmp-data"
            || m["id"] != id
            || !matches!(m["version"].as_u64(), Some(1 | 2))
        {
            continue;
        }
        let name = m["name"]
            .as_str()
            .filter(|s| {
                !s.trim().is_empty() && s.chars().count() <= 64 && !s.chars().any(char::is_control)
            })
            .unwrap_or(id);
        choices.push((id.to_string(), name.to_string(), m["source"] == "classic"));
    }
    choices.sort_by_key(|(id, _, imported)| (id != super::package_id(last.trim()), id != "mod2026", *imported, id.clone()));
    Ok(choices)
}
