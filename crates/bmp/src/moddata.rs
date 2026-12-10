//! MOD2026 (PRD R25): the Mod 2026 data directory the start screen's choice plays on. It is
//! built from the original's data when it is missing and brought up to date when the
//! program has changed since it was built.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use bmp_game::mod2026;

/// File of a mod data directory that names the program that built it ([`stamp`]).
pub const STAMP_FILE: &str = "MOD2026.VER";
/// Suffix of the directory next to the original's data that holds the mod's.
const DIR_SUFFIX: &str = "-MOD2026";
/// Suffix of the directory a rebuild writes before its files are taken over; the process
/// number follows, so the directory never exists before.
const BUILD_SUFFIX: &str = ".rebuild-";

/// The default mod data directory of the original data directory `original`: its sibling
/// `<name>-MOD2026`.
pub fn default_dir(original: &Path) -> Result<PathBuf, String> {
    let original =
        fs::canonicalize(original).map_err(|e| format!("{}: {e}", original.display()))?;
    let name = original
        .file_name()
        .ok_or_else(|| format!("{}: no directory name", original.display()))?;
    let mut name = name.to_os_string();
    name.push(DIR_SUFFIX);
    Ok(original.with_file_name(name))
}

/// What identifies the running program: its version, size and modification time. A data
/// directory built by another program is rebuilt, because the generator may write other
/// files now.
pub fn stamp() -> String {
    let file = std::env::current_exe().and_then(fs::metadata);
    let (len, modified) = match &file {
        Ok(meta) => (
            meta.len(),
            meta.modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_secs()),
        ),
        Err(_) => (0, 0),
    };
    format!("{} {len} {modified}\n", env!("CARGO_PKG_VERSION"))
}

/// Suffix of the copy a rebuild keeps of a file that was changed after the last build.
const KEPT_SUFFIX: &str = ".OLD";

/// Whether the game writes file `name` of a data directory itself: saved games and the
/// high score lists. A rebuild keeps them.
fn written_by_the_game(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    upper.ends_with(".MAN") || upper.starts_with("HIGH.")
}

/// Makes `dir` a Mod 2026 data directory of `original` built by the program `stamp` names.
///
/// - A missing or empty `dir` is built ([`mod2026::build`]).
/// - Mod data with another stamp is rebuilt: the data is built into a new directory next
///   to `dir` and its files replace those of `dir`, except the saved games and high score
///   lists `dir` already has. A file changed after the last build (the team editor writes
///   `MANA.DAT` and crest pictures) is replaced too, since the data must fit the program,
///   but stays next to the new one as `<name>.OLD`. No other file is deleted.
/// - Any other directory with files is refused: it is not this program's to overwrite.
///
/// Returns `None` when nothing was written, else the `.OLD` copies the rebuild kept.
pub fn prepare(original: &Path, dir: &Path, stamp: &str) -> Result<Option<Vec<PathBuf>>, String> {
    let io = |path: &Path, e: std::io::Error| format!("{}: {e}", path.display());
    let empty = match fs::read_dir(dir) {
        Ok(mut entries) => entries.next().is_none(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => true,
        Err(e) => return Err(io(dir, e)),
    };
    if empty {
        mod2026::build(original, dir)?;
        fs::write(dir.join(STAMP_FILE), stamp).map_err(|e| io(dir, e))?;
        return Ok(Some(Vec::new()));
    }
    if !mod2026::is_active(dir) {
        return Err(format!(
            "{} has files but is no Mod 2026 data directory; pass another --mod-data",
            dir.display()
        ));
    }
    if fs::read_to_string(dir.join(STAMP_FILE)).is_ok_and(|have| have == stamp) {
        return Ok(None);
    }
    // The generator writes its marker last, a rebuild the stamp file.
    let built = [mod2026::MARKER, STAMP_FILE]
        .iter()
        .filter_map(|name| fs::metadata(dir.join(name)).and_then(|m| m.modified()).ok())
        .max();
    let mut name = dir
        .file_name()
        .ok_or_else(|| format!("{}: no directory name", dir.display()))?
        .to_os_string();
    name.push(format!("{BUILD_SUFFIX}{}", std::process::id()));
    let fresh = dir.with_file_name(name);
    mod2026::build(original, &fresh)?;
    let mut kept = Vec::new();
    take_over(&fresh, dir, Path::new(""), built, &mut kept)?;
    fs::remove_dir_all(&fresh).map_err(|e| io(&fresh, e))?;
    fs::write(dir.join(STAMP_FILE), stamp).map_err(|e| io(dir, e))?;
    Ok(Some(kept))
}

/// Copies the files of `fresh/sub` over those of `dir/sub`, leaving the game's own files
/// `dir` already has. A file of `dir` that was changed after `built` and differs from the
/// new one is copied to `<name>.OLD` first; `kept` receives these copies.
fn take_over(
    fresh: &Path,
    dir: &Path,
    sub: &Path,
    built: Option<SystemTime>,
    kept: &mut Vec<PathBuf>,
) -> Result<(), String> {
    let io = |path: &Path, e: std::io::Error| format!("{}: {e}", path.display());
    let from = fresh.join(sub);
    for entry in fs::read_dir(&from).map_err(|e| io(&from, e))? {
        let entry = entry.map_err(|e| io(&from, e))?;
        let rel = sub.join(entry.file_name());
        let (source, target) = (fresh.join(&rel), dir.join(&rel));
        if source.is_dir() {
            fs::create_dir_all(&target).map_err(|e| io(&target, e))?;
            take_over(fresh, dir, &rel, built, kept)?;
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if sub.as_os_str().is_empty() && written_by_the_game(&name) && target.exists() {
            continue;
        }
        let changed = fs::metadata(&target)
            .and_then(|m| m.modified())
            .is_ok_and(|at| built.is_some_and(|built| at > built));
        if changed && fs::read(&target).ok() != fs::read(&source).ok() {
            let mut old = target.clone().into_os_string();
            old.push(KEPT_SUFFIX);
            let old = PathBuf::from(old);
            fs::copy(&target, &old).map_err(|e| io(&old, e))?;
            kept.push(old);
        }
        fs::copy(&source, &target).map_err(|e| io(&target, e))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("bmp-moddata-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_default_directory_is_a_sibling() {
        let dir = temp("sibling");
        let original = dir.join("BMP");
        fs::create_dir_all(&original).unwrap();
        let want = fs::canonicalize(&dir).unwrap().join("BMP-MOD2026");
        assert_eq!(default_dir(&original).unwrap(), want);
        assert!(default_dir(&dir.join("missing")).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn saves_and_high_scores_are_the_games_files() {
        for name in ["BAYERN.MAN", "autosave.man", "HIGH.00", "high.02"] {
            assert!(written_by_the_game(name), "{name}");
        }
        for name in ["MANA.DAT", "MOD2026.DAT", "BMMAIN.EXE", "BMP.BAT", "HIGHER"] {
            assert!(!written_by_the_game(name), "{name}");
        }
    }

    /// The first start builds the data; the same program leaves it alone; another program
    /// rebuilds it and keeps the saved games; a foreign directory is refused.
    #[test]
    fn prepare_builds_once_and_rebuilds_for_another_program() {
        let Some(original) = bmp_formats::data_dir() else {
            eprintln!("skipped: BMP_DATA is not set");
            return;
        };
        let dir = temp("prepare");
        let mod_dir = dir.join("mod");
        assert_eq!(prepare(&original, &mod_dir, "one\n"), Ok(Some(Vec::new())));
        assert!(mod2026::is_active(&mod_dir));
        assert_eq!(
            fs::read_to_string(mod_dir.join(STAMP_FILE)).unwrap(),
            "one\n"
        );
        assert_eq!(prepare(&original, &mod_dir, "one\n"), Ok(None));

        // A saved game, a file changed after the build (as the team editor does), a file
        // an older generator wrote otherwise and a file it did not write yet.
        let stamp_file = fs::File::open(mod_dir.join(STAMP_FILE)).unwrap();
        let built = stamp_file.metadata().unwrap().modified().unwrap();
        let minute = std::time::Duration::from_secs(60);
        let write_at = |name: &str, bytes: &[u8], at: SystemTime| {
            fs::write(mod_dir.join(name), bytes).unwrap();
            let file = fs::File::options()
                .write(true)
                .open(mod_dir.join(name))
                .unwrap();
            file.set_modified(at).unwrap();
        };
        fs::write(mod_dir.join("MEIN.MAN"), b"save").unwrap();
        let mana = fs::read(mod_dir.join("MANA.DAT")).unwrap();
        write_at("MANA.DAT", b"edited", built + minute);
        let texts = fs::read(mod_dir.join("BMP.BAT")).unwrap();
        write_at("BMP.BAT", b"older generator", built - minute);
        let crest = mod_dir.join(mod2026::picture_file(300));
        fs::remove_file(&crest).unwrap();
        let kept = vec![mod_dir.join("MANA.DAT.OLD")];
        assert_eq!(prepare(&original, &mod_dir, "two\n"), Ok(Some(kept)));
        assert_eq!(fs::read(mod_dir.join("MEIN.MAN")).unwrap(), b"save");
        assert_eq!(fs::read(mod_dir.join("MANA.DAT")).unwrap(), mana);
        assert_eq!(fs::read(mod_dir.join("MANA.DAT.OLD")).unwrap(), b"edited");
        assert_eq!(fs::read(mod_dir.join("BMP.BAT")).unwrap(), texts);
        assert!(!mod_dir.join("BMP.BAT.OLD").exists());
        assert!(crest.is_file());
        assert_eq!(
            fs::read_to_string(mod_dir.join(STAMP_FILE)).unwrap(),
            "two\n"
        );
        let left: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(left, ["mod"], "the rebuild directory is gone");

        let other = dir.join("other");
        fs::create_dir_all(&other).unwrap();
        fs::write(other.join("NOTES.TXT"), b"mine").unwrap();
        assert!(prepare(&original, &other, "one\n").is_err());
        assert_eq!(fs::read(other.join("NOTES.TXT")).unwrap(), b"mine");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_stamp_names_the_version() {
        assert!(stamp().starts_with(env!("CARGO_PKG_VERSION")));
        assert_eq!(stamp(), stamp());
    }
}
