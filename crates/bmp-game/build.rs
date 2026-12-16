//! Embeds the Mod 2026 crest pictures into the program: `docs/mod2026/crests/<n>.png` as
//! `$OUT_DIR/mod2026_crests.rs` and their 2x versions `docs/mod2026/crests/hires/<n>.png` as
//! `$OUT_DIR/mod2026_hires_crests.rs`, each a sorted array of `(n, include_bytes!(<n>.png))`.
//! The crests of the foreign clubs `docs/mod2026/crests/foreign/<slot>.png` and their 2x
//! versions become `mod2026_foreign_crests.rs` and `mod2026_foreign_hires_crests.rs` alike.
//! The newspaper photos `docs/mod2026/photos/<mood>/<n>.png` become `mod2026_photos_<mood>.rs`.
//! Also records the checkout's common git directory as `BMP_GIT_COMMON_DIR` (empty without
//! git metadata), from which the Mod 2026 build guard derives the owner's play directory.

use std::fmt::Write;
use std::path::Path;

fn main() {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let crests = Path::new(&manifest).join("../../docs/mod2026/crests");
    embed(&crests, "mod2026_crests.rs");
    embed(&crests.join("hires"), "mod2026_hires_crests.rs");
    let foreign = crests.join("foreign");
    embed(&foreign, "mod2026_foreign_crests.rs");
    embed(&foreign.join("hires"), "mod2026_foreign_hires_crests.rs");
    for mood in ["play", "joy", "grief"] {
        let photos = Path::new(&manifest)
            .join("../../docs/mod2026/photos")
            .join(mood);
        embed(&photos, &format!("mod2026_photos_{mood}.rs"));
    }
    println!(
        "cargo:rustc-env=BMP_GIT_COMMON_DIR={}",
        git_common_dir(Path::new(&manifest)).unwrap_or_default()
    );
}

/// `git rev-parse --path-format=absolute --git-common-dir` run in `dir` (as in
/// `tools/check.sh`), or `None` when git or the git metadata is missing.
fn git_common_dir(dir: &Path) -> Option<String> {
    let output = std::process::Command::new("git")
        .args(["rev-parse", "--path-format=absolute", "--git-common-dir"])
        .current_dir(dir)
        .output()
        .ok()?;
    let path = String::from_utf8(output.stdout).ok()?;
    let path = path.trim();
    (output.status.success() && !path.is_empty()).then(|| path.to_owned())
}

/// Writes `$OUT_DIR/<out_file>` with every `<n>.png` directly in `dir`.
fn embed(dir: &Path, out_file: &str) {
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut crests: Vec<(u8, String)> = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let Some(stem) = path
            .extension()
            .filter(|ext| *ext == "png")
            .and_then(|_| path.file_stem())
            .and_then(|stem| stem.to_str())
        else {
            continue;
        };
        let n: u8 = stem
            .parse()
            .unwrap_or_else(|_| panic!("{}: not a picture number", path.display()));
        println!("cargo:rerun-if-changed={}", path.display());
        let absolute = std::fs::canonicalize(&path).unwrap();
        crests.push((n, absolute.to_str().unwrap().to_owned()));
    }
    crests.sort();
    let mut code = String::from("&[\n");
    for (n, path) in &crests {
        writeln!(code, "    ({n}, include_bytes!({path:?})),").unwrap();
    }
    code.push(']');
    let out = Path::new(&std::env::var("OUT_DIR").unwrap()).join(out_file);
    std::fs::write(out, code).unwrap();
}
