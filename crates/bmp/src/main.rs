#![cfg_attr(
    all(windows, feature = "windows-portable"),
    windows_subsystem = "windows"
)]

mod assets;
mod audio;
mod compare;
mod display;
mod game;
mod gfx;
mod hd;
mod host;
mod intro;
mod lang;
mod moddata;
mod package;
mod settings;
mod scene_tool;
mod teamed;
mod video;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use bmp_formats::{cp, pal, vga};
use game::edition::Edition;
use video::{Mode, Vga, Window};

const USAGE: &str = "usage: bmp [--data <dir>] [--lang <code>] [--lang-choice] [--version]
       bmp --import-classic <path> [--clubs | --clubs-only] [--classic-scenes]
       bmp [--data <dir>] show-pic <name> [--palette <0..2>] [--screenshot <out.png>]
       bmp [--data <dir>] show-scene <file> --out <out.png> [--every <n>] [--mirror]
                              [--kits <home>,<away>]
       bmp [--data <dir>] run [--script <file> --shots <dir>] [--time <seconds>] [--time2 <seconds>]
                              [--nosound] [--skip-intro] [--lowres] [--hires-fonts]
                              [--game original|mod2026] [--mod-data <dir>] [--select] [0]
       bmp [--data <dir>] teamed [--script <file> --shots <dir>] [--lowres] [--hires-fonts]
       bmp [--data <dir>] render-music <out.wav> [--tail <ms>] [--opl-log <out.txt>]
       bmp [--data <dir>] play-sound music|1..5
       bmp mod2026 build --from <dir> --out <dir>
       bmp compare <port.png> <reference.png> [--diff <out.png>] [--threshold <percent>]
  <name> is a file below PIC/, e.g. 47.CP or 120.VGA
  --lang (or BMP_LANG) selects the language of the game's texts: de (German, the default)
  or a language of translations/, e.g. it or en; a file translations/<code>.po in the
  working directory or beside the program is read instead of the built-in one. The
  translations are unreviewed drafts (docs/i18n/PLAN.md)
  the first screen of run shows the languages as buttons and remembers the chosen one in
  Sprache.ini beside the Mod 2026 data; --lang wins over it. --lang-choice (or
  BMP_LANG_CHOICE=1) is accepted and changes nothing while the buttons are on
  show-scene draws every n-th frame (default 4) of the goal scene <file> of TORE/, e.g.
  13.T, into one picture; --mirror shows it as for the away side; --kits dresses the two
  sides in the kits of the Mod 2026 clubs in the rows <home> and <away> of kits.json;
  made:<kind>:<goal|miss>:<seed> as <file> draws a scene the Mod 2026 makes itself
  run starts the game like BMP.BAT: the Software 2000 logo intro (BMINTRO, ended by
  any key; --skip-intro leaves it out), then the title; with --script it runs headless
  on a virtual clock
  (see host::parse_script); --time fixes the time of the first RNG seed and --time2
  that of the second one, read when a new game starts (default: --time when given,
  else the clock at that moment); --nosound or a trailing 0 (BMP.BAT's argument)
  disable sound like `bmmain 0` (no title music: the title is shown only briefly)
  teamed starts the team editor (TEAMED.EXE), which edits MANA.DAT in the data
  directory; with --script it runs headless like run
  --lowres (run, teamed) shows the original 320x240 frame instead of the Mod 2026 2x
  display; the 2x display is used only with Mod 2026 data in a window
  --hires-fonts (run, teamed) draws the text of the Mod 2026 2x display with the 2x fonts
  instead of the original fonts pixel-doubled
  run on the original's data first asks which game to play, the original or Mod 2026
  (with --script only when --select is given); --game answers the question. Mod 2026
  plays on a data directory of its own, <dir>-MOD2026 next to the original's or the
  one named by --mod-data, which is built when missing and rebuilt after a program
  update (saved games and high scores stay)
  render-music writes the title tune (SOUND/BM2TITLE.CMF) as rendered by the OPL2
  emulation to a 16-bit mono WAV file at 49716 Hz, plus <ms> (default 1000) of release;
  --opl-log lists the OPL register writes as \"<ms> <register> <value>\" lines (hex)
  play-sound plays the title tune or digitised voice 1..5 (1 crowd, 2 goal, 3 whistle,
  4 injury, 5 miss) on the default audio device
  mod2026 build writes the Mod 2026 data directory <out> (it must not exist or be empty;
  never <repo>/BMP or the --from directory): a copy of the data in <from> with the mod
  clubs in MANA.DAT and their crests in PIC/<n>.VGA, plus the marker MOD2026.DAT, which
  switches mod behaviour on
  compare exits 0 when at least <percent> (default 90) of the pixels match, 1 otherwise";

struct Args {
    data: Option<PathBuf>,
    lang: Option<String>,
    rest: Vec<String>,
}

fn parse_args() -> Result<Args, String> {
    let mut data = None;
    let mut lang = None;
    let mut rest = Vec::new();
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--data" => data = Some(PathBuf::from(it.next().ok_or("--data needs a value")?)),
            "--lang" => lang = Some(it.next().ok_or("--lang needs a value")?),
            "--lang-choice" => lang::offer_choice(),
            _ => rest.push(a),
        }
    }
    Ok(Args { data, lang, rest })
}

fn data_dir(args: &Args) -> Result<PathBuf, String> {
    args.data
        .clone()
        .or_else(bmp_formats::data_dir)
        .ok_or_else(|| "no game data directory: pass --data <dir> or set BMP_DATA".to_string())
}

/// Takes the value following `flag` out of `rest`, if present.
fn take_opt(rest: &mut Vec<String>, flag: &str) -> Result<Option<String>, String> {
    match rest.iter().position(|a| a == flag) {
        Some(i) if i + 1 < rest.len() => {
            let v = rest.remove(i + 1);
            rest.remove(i);
            Ok(Some(v))
        }
        Some(_) => Err(format!("{flag} needs a value")),
        None => Ok(None),
    }
}

/// Loads `PIC/<name>` into the framebuffer: `.CP` files are full 320x240 mode X
/// screens, `.VGA` sprites are drawn at the top-left corner of a mode 13h screen.
fn load_picture(vga_out: &mut Vga, dir: &Path, name: &str, palette: usize) -> Result<(), String> {
    let path = dir.join("PIC").join(name);
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let pals = pal::PalFile::load(dir).map_err(|e| e.to_string())?;
    vga_out.dac = pals.vram_palette(palette).entries;
    if name.to_ascii_uppercase().ends_with(".CP") {
        let img = cp::decode(&bytes).map_err(|e| e.to_string())?;
        vga_out.set_mode(Mode::ModeX);
        vga_out.pixels[..img.pixels.len()].copy_from_slice(&img.pixels);
    } else {
        let img = vga::parse(&bytes).map_err(|e| e.to_string())?;
        vga_out.set_mode(Mode::Mode13h);
        let w = usize::from(img.width).min(video::WIDTH);
        let h = usize::from(img.height).min(vga_out.height());
        for y in 0..h {
            let src = &img.pixels[y * usize::from(img.width)..][..w];
            vga_out.pixels[y * video::WIDTH..][..w].copy_from_slice(src);
        }
    }
    Ok(())
}

fn show_pic(args: &Args) -> Result<(), String> {
    let mut rest = args.rest[1..].to_vec();
    let palette = take_opt(&mut rest, "--palette")?
        .map(|p| p.parse::<usize>().map_err(|e| e.to_string()))
        .transpose()?
        .unwrap_or(0);
    if palette > 2 {
        return Err("--palette must be 0, 1 or 2".into());
    }
    let shot = take_opt(&mut rest, "--screenshot")?;
    let name = rest.first().ok_or(USAGE)?;
    let mut vga_out = Vga::new();
    load_picture(&mut vga_out, &data_dir(args)?, name, palette)?;
    if let Some(out) = shot {
        return vga_out.save_png(Path::new(&out)).map_err(|e| e.to_string());
    }
    let mut win = Window::open(3)?;
    loop {
        for ev in win.events.poll_iter() {
            use sdl2::event::Event;
            use sdl2::keyboard::Keycode;
            match ev {
                Event::Quit { .. }
                | Event::KeyDown {
                    keycode: Some(Keycode::Escape),
                    ..
                } => return Ok(()),
                _ => {}
            }
        }
        win.present(&vga_out)?;
    }
}

/// Prints the match share of a port frame against a reference frame and
/// fails the comparison (exit 1) below the threshold or on a size mismatch.
fn compare_frames(args: &Args) -> Result<ExitCode, String> {
    let mut rest = args.rest[1..].to_vec();
    let diff = take_opt(&mut rest, "--diff")?;
    let threshold = take_opt(&mut rest, "--threshold")?
        .map(|t| t.parse::<f64>().map_err(|e| format!("--threshold: {e}")))
        .transpose()?
        .unwrap_or(compare::DEFAULT_THRESHOLD);
    let [port, reference] = rest.as_slice() else {
        return Err(USAGE.to_string());
    };
    let port = compare::RgbImage::load_png(Path::new(port))?;
    let reference = compare::RgbImage::load_png(Path::new(reference))?;
    let result = match compare::compare(&port, &reference) {
        Ok(result) => result,
        Err(mismatch) => {
            println!("{mismatch}");
            return Ok(ExitCode::FAILURE);
        }
    };
    println!("{result}");
    if let Some(out) = diff {
        result
            .diff_image(&reference)
            .save_png(Path::new(&out))
            .map_err(|e| format!("{out}: {e}"))?;
    }
    Ok(if result.passes(threshold) {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// `mod2026 build --from <dir> --out <dir>`: writes the Mod 2026 data directory.
fn mod2026(args: &Args) -> Result<(), String> {
    let mut rest = args.rest[1..].to_vec();
    let from = take_opt(&mut rest, "--from")?;
    let out = take_opt(&mut rest, "--out")?;
    let (Some(from), Some(out)) = (from, out) else {
        return Err(USAGE.to_string());
    };
    if rest != ["build"] {
        return Err(USAGE.to_string());
    }
    bmp_game::mod2026::build(Path::new(&from), Path::new(&out))
}

/// Starts the game in a window, or headless driven by an input script.
fn run_game(args: &Args) -> Result<(), String> {
    let mut rest = args.rest[1..].to_vec();
    let script = take_opt(&mut rest, "--script")?;
    let shots = take_opt(&mut rest, "--shots")?.unwrap_or_else(|| ".".into());
    let parse = |flag: &str, v: Option<String>| -> Result<Option<i32>, String> {
        v.map(|t| t.parse::<i32>().map_err(|e| format!("{flag}: {e}")))
            .transpose()
    };
    let time = parse("--time", take_opt(&mut rest, "--time")?)?;
    let time2 = parse("--time2", take_opt(&mut rest, "--time2")?)?.or(time);
    let time = time.unwrap_or_else(game::time_now);
    let skip_intro = take_flag(&mut rest, "--skip-intro");
    let lowres = take_flag(&mut rest, "--lowres");
    let hires_fonts = take_flag(&mut rest, "--hires-fonts");
    let select = take_flag(&mut rest, "--select");
    let game = match take_opt(&mut rest, "--game")?.as_deref() {
        None => None,
        Some("original") => Some(Edition::Original),
        Some("mod2026") => Some(Edition::Mod2026),
        Some(other) => return Err(format!("--game {other}: not original or mod2026")),
    };
    let mod_data = take_opt(&mut rest, "--mod-data")?.map(PathBuf::from);
    let sound = sound_enabled(&mut rest);
    if let Some(extra) = rest.first() {
        return Err(format!("unexpected argument '{extra}'\n{USAGE}"));
    }
    let dir = data_dir(args)?;
    let mut steps = match &script {
        Some(path) => {
            let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
            std::fs::create_dir_all(&shots).map_err(|e| format!("{shots}: {e}"))?;
            Some(host::parse_script(&text)?)
        }
        None => None,
    };
    let open = |dir: &Path, steps: Option<Vec<host::ScriptStep>>, sound: bool| match steps {
        Some(steps) => host::Host::with_script(dir, steps, Path::new(&shots), sound),
        None => host::Host::with_window(dir, 3, sound, lowres, hires_fonts),
    };
    // MOD2026 (PRD R25): a run on the original's data asks which game to play: in a window
    // always, with a script on request. Mod data passed as --data is played as it is.
    let is_mod = bmp_game::mod2026::is_active(&dir);
    if is_mod && game == Some(Edition::Original) {
        return Err("--game original needs the original's data directory as --data".into());
    }
    let ask = !is_mod && game.is_none() && (steps.is_none() || select);
    // Languages: the language chosen on the first screen the last time, kept where the
    // look is kept. A run from a script that does not show that screen stays in the
    // language it was started in, so that what a player clicked changes no test.
    let kept = match (&mod_data, is_mod) {
        (Some(dir), _) => Some(dir.clone()),
        (None, true) => Some(dir.clone()),
        (None, false) => moddata::default_dir(&dir).ok(),
    };
    if let Some(dir) = kept
        && (steps.is_none() || select)
    {
        lang::recall(lang::settings_file(&dir));
    }
    let mut edition = game;
    // MOD2026 (PRD R49): the look chosen on the same screen.
    let mut look = None;
    if ask {
        let remembered = match &mod_data {
            Some(dir) => Some(dir.clone()),
            None => moddata::default_dir(&dir).ok(),
        }
        .is_some_and(|dir| hd::remembered(&hd::settings_file(&dir)) == Some(true));
        let mut host = open(&dir, steps.take(), false)?;
        let available = !lowres && assets::available(script.is_none());
        match game::edition::choose(&mut host, remembered, available)? {
            Ok(chosen) => {
                edition = Some(chosen.edition);
                look = (available && chosen.hd != remembered).then_some(chosen.hd);
            }
            Err(host::Quit) => return Ok(()),
        }
        steps = host.take_script();
    }
    let dir = if !is_mod && edition == Some(Edition::Mod2026) {
        let mod_dir = match mod_data {
            Some(dir) => dir,
            None => moddata::default_dir(&dir)?,
        };
        if let Some(kept) = moddata::prepare(&dir, &mod_dir, &moddata::stamp())? {
            eprintln!("Mod 2026 data written to {}", mod_dir.display());
            for old in kept {
                eprintln!("a changed file was replaced, its copy is {}", old.display());
            }
        }
        if let Some(modern) = look {
            hd::remember(&hd::settings_file(&mod_dir), modern);
        }
        mod_dir
    } else {
        dir
    };
    let mut host = open(&dir, steps, sound)?;
    // BMP.BAT: `bmintro`, then `bmmain %1`.
    if !skip_intro && intro::run(&mut host)?.is_err() {
        return Ok(());
    }
    match game::run(&mut host, time, time2)? {
        Ok(game::Exit::GameOver) => {}
        // `fatal_error_exit` ends the original with `exit(0)` after its error screen.
        Ok(game::Exit::Fatal) => {}
        Err(host::Quit) => {}
    }
    Ok(())
}

/// Starts the team editor in a window, or headless driven by an input script.
fn run_teamed(args: &Args) -> Result<(), String> {
    let mut rest = args.rest[1..].to_vec();
    let script = take_opt(&mut rest, "--script")?;
    let shots = take_opt(&mut rest, "--shots")?.unwrap_or_else(|| ".".into());
    let lowres = take_flag(&mut rest, "--lowres");
    let hires_fonts = take_flag(&mut rest, "--hires-fonts");
    if let Some(extra) = rest.first() {
        return Err(format!("unexpected argument '{extra}'\n{USAGE}"));
    }
    let dir = data_dir(args)?;
    // TEAMED has no sound.
    let mut host = match script {
        Some(path) => {
            let text = std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
            std::fs::create_dir_all(&shots).map_err(|e| format!("{shots}: {e}"))?;
            host::Host::with_script(&dir, host::parse_script(&text)?, Path::new(&shots), false)?
        }
        None => host::Host::with_window(&dir, 3, false, lowres, hires_fonts)?,
    };
    match teamed::run(&mut host)? {
        Ok(teamed::Exit::Ended | teamed::Exit::Fatal) | Err(host::Quit) => Ok(()),
    }
}

/// Takes `flag` out of `rest`; whether it was present.
fn take_flag(rest: &mut Vec<String>, flag: &str) -> bool {
    let found = rest.iter().position(|a| a == flag);
    if let Some(i) = found {
        rest.remove(i);
    }
    found.is_some()
}

/// Takes the sound switches out of the arguments after the command: `--nosound`, and
/// the program argument that `BMP.BAT` passes through to `bmmain`; `main`
/// (18bc:0418) clears the sound flag `DS:018c` when it is `0`.
fn sound_enabled(rest: &mut Vec<String>) -> bool {
    let mut sound = true;
    if take_flag(rest, "--nosound") {
        sound = false;
    }
    if let Some(i) = rest.iter().position(|a| !a.starts_with("--")) {
        sound &= rest.remove(i) != "0";
    }
    sound
}

fn load_title_music(dir: &Path) -> Result<bmp_formats::cmf::Cmf, String> {
    let path = dir.join("SOUND").join("BM2TITLE.CMF");
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    bmp_formats::cmf::Cmf::parse(&bytes).map_err(|e| e.to_string())
}

/// Renders the title tune offline to a WAV file at the OPL2's native rate.
fn render_music(args: &Args) -> Result<(), String> {
    let mut rest = args.rest[1..].to_vec();
    let tail_ms = take_opt(&mut rest, "--tail")?
        .map(|t| t.parse::<u64>().map_err(|e| format!("--tail: {e}")))
        .transpose()?
        .unwrap_or(1000);
    let log = take_opt(&mut rest, "--opl-log")?;
    let [out] = rest.as_slice() else {
        return Err(USAGE.to_string());
    };
    let cmf = load_title_music(&data_dir(args)?)?;
    let rate = bmp_sound::opl::NATIVE_RATE;
    let (samples, writes) = bmp_sound::music::Music::render_all(
        &cmf,
        (tail_ms as f64 * rate / 1000.0) as usize,
        log.is_some(),
    );
    if let Some(path) = log {
        let text: String = writes
            .iter()
            .map(|(n, r, v)| format!("{:.3} {r:02x} {v:02x}\n", *n as f64 * 1000.0 / rate))
            .collect();
        std::fs::write(&path, text).map_err(|e| format!("{path}: {e}"))?;
    }
    audio::write_wav(Path::new(out), rate.round() as u32, &samples)
        .map_err(|e| format!("{out}: {e}"))?;
    println!(
        "{out}: {:.3} s ({} samples at {rate:.1} Hz, {tail_ms} ms release included)",
        samples.len() as f64 / rate,
        samples.len()
    );
    Ok(())
}

/// Plays the title tune or one digitised voice on the default audio device.
fn play_sound(args: &Args) -> Result<(), String> {
    let what = args.rest.get(1).ok_or(USAGE)?;
    let dir = data_dir(args)?;
    let sdl = sdl2::init()?;
    let card = audio::SoundCard::open(&sdl.audio()?)?;
    if what == "music" {
        card.mixer().music = Some(bmp_sound::music::Music::start(&load_title_music(&dir)?));
    } else {
        let n: u8 = what.parse().map_err(|_| USAGE.to_string())?;
        if !(1..=5).contains(&n) {
            return Err(USAGE.to_string());
        }
        let path = dir.join("SOUND").join("DIGI.VOC");
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut voices = bmp_sound::voice::Voices::from_digi(&bytes).map_err(|e| e.to_string())?;
        voices.play(n);
        card.mixer().voices = Some(voices);
    }
    let start = std::time::Instant::now();
    loop {
        std::thread::sleep(std::time::Duration::from_millis(50));
        let mut m = card.mixer();
        let music = m.music.as_mut().is_some_and(|m| m.poll_status() != 0);
        let voice = m.voices.as_ref().is_some_and(|v| v.busy());
        // The crowd loops for hours; stop it after one pass.
        if !music && (!voice || (what == "1" && start.elapsed().as_secs_f64() > 2.904)) {
            return Ok(());
        }
    }
}

#[cfg(all(windows, feature = "windows-portable"))]
fn run_portable() -> Result<(), String> {
    let exe = std::env::current_exe()
        .map_err(|error| format!("Der Spielordner konnte nicht ermittelt werden. {error}"))?;
    if let Some(root) = exe.parent().filter(|r| r.join("data/packages").is_dir()) {
        return package::start(root, None, vec![]);
    }
    let data = exe
        .parent()
        .ok_or("Der Spielordner konnte nicht ermittelt werden.")?
        .join("data");
    if !bmp_game::mod2026::is_active(&data) {
        return Err(format!(
            "Die Daten für Mod 2026 fehlen in {}.",
            data.display()
        ));
    }
    lang::select(None)?;
    run_game(&Args {
        data: Some(data),
        lang: None,
        rest: vec!["run".into()],
    })
}

fn run() -> Result<ExitCode, String> {
    #[cfg(all(windows, feature = "windows-portable"))]
    if std::env::args_os().nth(1).is_none() {
        return run_portable().map(|()| ExitCode::SUCCESS);
    }
    #[cfg(all(windows, feature = "windows-portable"))]
    if matches!(std::env::args().nth(1).as_deref(), Some("--help" | "-h" | "/?")) {
        println!("bmp2026.exe                    Spiel starten
bmp2026.exe --import-classic <Ordner oder EXE> [--clubs | --clubs-only] [--classic-scenes]
  Ohne Zusatz       Classic-Grafiken und Schriften importieren
  --clubs           Zusaetzlich Vereine, Spieler und Wappen
  --clubs-only      Nur Vereinsdaten und Wappen
  --classic-scenes  Importierte Torszenen aktivieren
Keine Spielstaende. JSON bei Erfolg (0), Fehler auf stderr (2).");
        return Ok(ExitCode::SUCCESS);
    }
    // A shell import never opens the language picker or the game window.
    if matches!(std::env::args_os().nth(1).as_deref().and_then(|v| v.to_str()),
        Some("--import-classic" | "--import")) {
        let root = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name("");
        let args = std::env::args().skip(2).collect::<Vec<_>>();
        package::command(&root, "poc-import", &args)?;
        return Ok(ExitCode::SUCCESS);
    }
    let args = parse_args()?;
    if let Some(cmd @ ("poc-run" | "poc-import" | "poc-scenes" | "poc-check" | "poc-assets")) =
        args.rest.first().map(String::as_str)
    {
        let root = std::env::current_exe()
            .map_err(|e| e.to_string())?
            .with_file_name("");
        lang::select(args.lang.as_deref())?;
        if cmd == "poc-assets" && args.rest.len() == 1 {
            std::fs::create_dir_all(root.join("saves")).map_err(|e| e.to_string())?;
            settings::init(&root);
            lang::recall(root.join("saves/Sprache.ini"));
        }
        package::command(&root, cmd, &args.rest[1..])?;
        return Ok(ExitCode::SUCCESS);
    }
    if args.rest.iter().any(|a| a == "--version") {
        println!("bmp {}", env!("CARGO_PKG_VERSION"));
        return Ok(ExitCode::SUCCESS);
    }
    lang::select(args.lang.as_deref())?;
    match args.rest.first().map(String::as_str) {
        Some("show-pic") => show_pic(&args).map(|()| ExitCode::SUCCESS),
        Some("show-scene") => data_dir(&args)
            .and_then(|data| scene_tool::show_scene(&data, args.rest[1..].to_vec()))
            .map(|()| ExitCode::SUCCESS),
        Some("compare") => compare_frames(&args),
        Some("run") => run_game(&args).map(|()| ExitCode::SUCCESS),
        Some("teamed") => run_teamed(&args).map(|()| ExitCode::SUCCESS),
        Some("mod2026") => mod2026(&args).map(|()| ExitCode::SUCCESS),
        Some("render-music") => render_music(&args).map(|()| ExitCode::SUCCESS),
        Some("play-sound") => play_sound(&args).map(|()| ExitCode::SUCCESS),
        Some("--help") | Some("-h") => {
            println!("{USAGE}");
            Ok(ExitCode::SUCCESS)
        }
        Some(other) => Err(format!("unknown command '{other}'\n{USAGE}")),
        None => Err(USAGE.to_string()),
    }
}

// Portable builds remain GUI applications on double-click. For CLI calls
// inherit the shell's console only if the caller did not supply output pipes.
#[cfg(all(windows, feature = "windows-portable"))]
fn attach_shell() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetStdHandle(kind: u32) -> *mut std::ffi::c_void;
        fn AttachConsole(pid: u32) -> i32;
    }
    // SAFETY: documented STD_OUTPUT_HANDLE / STD_ERROR_HANDLE constants.
    // No returned handles are dereferenced or closed here.
    unsafe {
        if GetStdHandle(-11i32 as u32).is_null() && GetStdHandle(-12i32 as u32).is_null() {
            AttachConsole(u32::MAX);
        }
    }
}

fn main() -> ExitCode {
    #[cfg(all(windows, feature = "windows-portable"))]
    if std::env::args_os().nth(1).is_some() {
        attach_shell();
    }
    match run() {
        Ok(code) => code,
        Err(e) => {
            eprintln!("{e}");
            #[cfg(all(windows, feature = "windows-portable"))]
            if std::env::args_os().nth(1).is_none() {
                let _ = sdl2::messagebox::show_simple_message_box(
                    sdl2::messagebox::MessageBoxFlag::ERROR,
                    "Bundesliga Manager Professional – Mod 2026",
                    &e,
                    None,
                );
            }
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use compare::RgbImage;

    #[test]
    fn sound_switches() {
        let v = |a: &[&str]| {
            let mut rest: Vec<String> = a.iter().map(|s| s.to_string()).collect();
            (sound_enabled(&mut rest), rest)
        };
        let none: Vec<String> = Vec::new();
        assert_eq!(v(&[]), (true, none.clone()));
        assert_eq!(v(&["0"]), (false, none.clone()));
        assert_eq!(v(&["--nosound"]), (false, none.clone()));
        assert_eq!(v(&["1"]), (true, none));
    }

    fn compare_args(rest: &[&str]) -> Args {
        Args {
            data: None,
            lang: None,
            rest: std::iter::once("compare")
                .chain(rest.iter().copied())
                .map(String::from)
                .collect(),
        }
    }

    #[test]
    fn compare_frames_maps_results_to_exit_codes() {
        let dir = std::env::temp_dir().join(format!("bmp-compare-exit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let save = |name: &str, width: u32, pixels: Vec<[u8; 3]>| {
            let path = dir.join(name);
            let height = pixels.len() as u32 / width;
            RgbImage {
                width,
                height,
                pixels,
            }
            .save_png(&path)
            .unwrap();
            path.to_str().unwrap().to_string()
        };
        let reference = save("ref.png", 2, vec![[100; 3]; 4]);
        let one_off = save("one-off.png", 2, vec![[100; 3], [100; 3], [100; 3], [0; 3]]);
        let wide = save("wide.png", 4, vec![[100; 3]; 4]);
        let diff = dir.join("diff.png").to_str().unwrap().to_string();
        let missing = dir.join("missing.png").to_str().unwrap().to_string();
        let run = |rest: &[&str]| compare_frames(&compare_args(rest));

        assert_eq!(run(&[&reference, &reference]), Ok(ExitCode::SUCCESS));
        assert_eq!(run(&[&one_off, &reference]), Ok(ExitCode::FAILURE));
        assert_eq!(
            run(&[&one_off, &reference, "--threshold", "75"]),
            Ok(ExitCode::SUCCESS)
        );
        assert_eq!(run(&[&wide, &reference]), Ok(ExitCode::FAILURE));
        assert!(run(&[&missing, &reference]).is_err());
        assert!(run(&[&reference]).is_err());
        assert!(run(&[&reference, &reference, "--threshold", "x"]).is_err());

        assert_eq!(
            run(&[&one_off, &reference, "--diff", &diff]),
            Ok(ExitCode::FAILURE)
        );
        let diff = RgbImage::load_png(Path::new(&diff)).unwrap();
        assert_eq!(diff.pixels, [[33; 3], [33; 3], [33; 3], [255, 0, 255]]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
