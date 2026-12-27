//! Console entry point for the portable Windows build. The GUI process owns
//! the converter and resolves the destination relative to its executable.
use std::{
    env, io,
    process::{Command, ExitCode},
};

const HELP: &str = "Classic-Import fuer Bundesliga Manager Professional
  bmh.exe [--import-classic] <Ordner oder EXE> [--clubs | --clubs-only] [--classic-scenes]

  Ohne Zusatz       Classic-Grafiken und Schriften importieren und aktivieren
  --clubs           Zusaetzlich Vereine, Spieler und Wappen als Datenpaket
  --clubs-only      Nur das Datenpaket erstellen, Classic-Auswahl beibehalten
  --classic-scenes  Importierte Torszenen aktivieren (optional)

Beispiel: bmh.exe --import-classic \"D:\\Spiele\\BMP\\BMMAIN.EXE\" --clubs
Keine Spielstaende. Rueckgabecode 0 bei Erfolg, sonst 2.";

fn run() -> io::Result<ExitCode> {
    let mut args = env::args_os().skip(1).peekable();
    match args.peek().and_then(|v| v.to_str()) {
        Some("--help" | "-h" | "/?") => {
            println!("{HELP}");
            return Ok(ExitCode::SUCCESS);
        }
        Some("--version") => {
            println!("bmh {}", env!("CARGO_PKG_VERSION"));
            return Ok(ExitCode::SUCCESS);
        }
        Some("--import-classic" | "--import" | "poc-import") => {
            args.next();
        }
        _ => {}
    }
    if args.peek().is_none() {
        eprintln!("{HELP}");
        return Ok(ExitCode::from(2));
    }
    let exe = env::current_exe()?.with_file_name("bmp.exe");
    // Pipes keep diagnostics available even when bmp.exe uses the GUI subsystem.
    let output = Command::new(exe)
        .arg("--import-classic")
        .args(args)
        .output()?;
    print!("{}", String::from_utf8_lossy(&output.stdout));
    eprint!("{}", String::from_utf8_lossy(&output.stderr));
    if output.status.success() && !output.stdout.is_empty() {
        return Ok(ExitCode::SUCCESS);
    }
    if output.stderr.is_empty() {
        eprintln!("Import fehlgeschlagen. Bitte bmp.exe und SDL2.dll neben bmh.exe pruefen.");
    }
    Ok(ExitCode::from(2))
}

fn main() -> ExitCode {
    run().unwrap_or_else(|e| {
        eprintln!("bmp.exe konnte nicht gestartet werden. {e}");
        ExitCode::from(2)
    })
}
