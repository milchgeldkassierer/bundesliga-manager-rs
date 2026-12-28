use super::*;
use crate::{
    assets_io::{
        AssetManifest, crc32_hex, decode_image, decode_indexed_png_palette,
        encode_classic_indexed_png, encode_png, package_portraits, read_package_crest,
        read_zip_entries, remove_package_portrait, replace_atlas_tile, replace_package_crest,
        set_package_portrait, write_hd_asset_and_manifest,
    },
    packages::{
        Package, age_from_birth_date, birth_date_for_age, discover_all, market_value_to_skill,
        set_package_enabled, valid_id,
    },
    stadium_editor::{StadiumArchive, render_stadium_preview},
};
use image::{Rgba, RgbaImage};
use serde_json::json;
use std::{fs, path::Path, process::Command};



#[test]
fn trilingual_keys_have_three_languages() {
    for k in i18n::TABS.iter().chain(i18n::ALL_KEYS.iter()) {
        assert_eq!(k.split('|').count(), 3, "Missing language in: {k}");
    }
}

#[test]
fn age_and_foot_helpers_work() {
    assert_eq!(age_from_birth_date("2000-06-15", 2026), Some(26));
    assert_eq!(age_from_birth_date("2000-07-02", 2026), Some(25));
    let bd = birth_date_for_age(22, Some("1999-03-10"), 2026);
    assert_eq!(bd, "2004-03-10");
    assert_eq!(age_from_birth_date(&bd, 2026), Some(22));
    assert!(market_value_to_skill(100_000_000) >= 90);
    assert!(valid_id("premier-league-26"));
    assert!(!valid_id("Bad_ID!"));
}

#[test]
fn atlas_tile_replace_and_classic_palette_preserve_indices() -> anyhow::Result<()> {
    // 1. Atlas tile replacement preserves untouched region
    let mut atlas = RgbaImage::from_pixel(40, 20, Rgba([10, 20, 30, 255]));
    let repl = RgbaImage::from_pixel(20, 20, Rgba([200, 100, 50, 255]));
    let out = replace_atlas_tile(&atlas, &repl, [20, 0, 20, 20], false)?;
    assert_eq!(*out.get_pixel(5, 5), Rgba([10, 20, 30, 255]));
    assert_eq!(*out.get_pixel(25, 5), Rgba([200, 100, 50, 255]));

    // 2. Classic 8-bit indexed PNG preserves exact palette order
    let pal: Vec<[u8; 3]> = (0..256).map(|i| [i as u8, (255 - i) as u8, (i / 2) as u8]).collect();
    atlas.put_pixel(0, 0, Rgba([12, 243, 6, 255]));
    let indexed_png = encode_classic_indexed_png(&atlas, &pal, None)?;
    let (decoded_img, decoded_pal) = decode_indexed_png_palette(&indexed_png)?;
    assert_eq!(decoded_pal, pal);
    assert_eq!(*decoded_img.get_pixel(0, 0), Rgba([12, 243, 6, 255]));

    // 3. HD manifest CRC32 update
    let tmp = tempfile::tempdir()?;
    fs::create_dir_all(tmp.path().join("assets/HD"))?;
    let png = encode_png(&repl)?;
    write_hd_asset_and_manifest(tmp.path(), "interface/test.png", &png)?;
    let m: AssetManifest = serde_json::from_slice(&fs::read(tmp.path().join("assets/HD/manifest.json"))?)?;
    assert_eq!(m.format, "bmp-assets");
    assert_eq!(m.version, 2);
    let entry = m.files.get("interface/test.png").unwrap();
    assert_eq!(entry.bytes, png.len());
    assert_eq!(entry.crc32, crc32_hex(&png));
    Ok(())
}

#[test]
fn real_packages_roundtrip_copy_enable_disable_portraits_crests_and_poc_check() -> anyhow::Result<()> {
    let Some(dir)=std::env::var_os("BMP_EDITOR_TEST_ROOT") else{return Ok(())};
    let poc = Path::new(&dir);
    if !poc.join("data/packages").is_dir() {
        return Ok(());
    }
    let summaries = discover_all(poc)?;
    assert!(summaries.len() >= 3, "Expected at least 3 test packages");

    // Work strictly in an isolated temp copy of packages!
    let tmp = tempfile::tempdir()?;
    let pkg_dir = tmp.path().join("data/packages");
    fs::create_dir_all(&pkg_dir)?;

    // Also test broken archive detection without crashing discovery
    fs::write(pkg_dir.join("broken.bmpdata"), b"not a zip")?;

    for s in &summaries {
        if s.error.is_some() {
            continue;
        }
        let dst = pkg_dir.join(s.path.file_name().unwrap());
        fs::copy(&s.path, &dst)?;

        // 1. Open, validate, save unchanged (+ .bak created)
        let mut pkg = Package::open(&dst)?;
        pkg.validate()?;
        let before_entries = pkg.entries.len();
        pkg.save()?;
        let reopened = Package::open(&dst)?;
        assert_eq!(reopened.entries.len(), before_entries);
        assert_eq!(reopened.manifest["version"], 2);

        // 2. External modification conflict guard must refuse overwrite!
        let mut stale = Package::open(&dst)?;
        fs::write(&dst, b"externally modified")?;
        assert!(stale.save().is_err());
        assert_eq!(fs::read(&dst)?, b"externally modified");

        // Restore clean copy for further tests
        fs::copy(&s.path, &dst)?;

        // 3. Toggle disabled/enabled via both .disabled and manifest.enabled
        set_package_enabled(&dst, false)?;
        assert!(!Package::open(&dst)?.enabled());
        assert!(dst.with_extension("disabled").exists());
        set_package_enabled(&dst, true)?;
        assert!(Package::open(&dst)?.enabled());
        assert!(!dst.with_extension("disabled").exists());

        // 4. Copy with new ID + player foot/age + portrait + crest + stadium preview
        let mut edit_pkg = Package::open(&dst)?;
        let mut sq = edit_pkg.json("squads.json")?;
        sq[0]["players"][0]["foot"] = json!("L+R");
        sq[0]["players"][0]["birth_date"] = json!(birth_date_for_age(24, None, 2026));
        edit_pkg.set_json("squads.json", &sq)?;

        let sample_portrait = RgbaImage::from_pixel(64, 64, Rgba([40, 90, 160, 255]));
        let pkey = set_package_portrait(&mut edit_pkg, 5, &sample_portrait)?;
        assert!(package_portraits(&edit_pkg).contains(&pkey));

        let (crest_name, crest_bytes) = read_package_crest(&edit_pkg, 0)?;
        let _ = decode_image(&crest_name, &crest_bytes)?;
        let test_svg = b"<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 64 64\"><circle cx=\"32\" cy=\"32\" r=\"28\" fill=\"#cc0000\"/></svg>".to_vec();
        replace_package_crest(&mut edit_pkg, 0, "svg", test_svg)?;

        if let Some(mut st) = StadiumArchive::from_package(&edit_pkg)? {
            st.validate()?;
            if let Some(first) = st.info.clubs.first() {
                let mut v=crate::hd::pixel2::Venue::default();
                v.club=Some(first.club_id as u8);
                let preview = render_stadium_preview(&edit_pkg,v)?;
                assert_eq!(preview.dimensions(), (1280, 448));
            }
            st.write_to_package(&mut edit_pkg)?;
        }

        let copy_id = format!("test-{}", edit_pkg.id());
        let copy_path = pkg_dir.join(format!("{copy_id}.bmpdata"));
        edit_pkg.write_copy(&copy_path, &copy_id, "Test Copy")?;
        let copied = Package::open(&copy_path)?;
        copied.validate()?;
        assert_eq!(copied.json("squads.json")?[0]["players"][0]["foot"], "L+R");

        remove_package_portrait(&mut edit_pkg, &pkey)?;
    }

    let discovered = discover_all(tmp.path())?;
    assert!(discovered.iter().any(|d| d.id == "broken" && d.error.is_some()));

    // Verify scenes.zip roundtrip if present
    let scenes_zip = poc.join("assets/General/scenes.zip");
    if scenes_zip.is_file() {
        let entries = read_zip_entries(&fs::read(&scenes_zip)?)?;
        assert!(entries.contains_key("ANZAHL"));
        let first_scene = entries
            .iter()
            .find(|(k, _)| k.ends_with(".T"))
            .map(|(_, v)| v)
            .unwrap();
        let parsed = bmp_formats::tore::parse_scene(first_scene)?;
        assert_eq!(parsed.to_bytes(), *first_scene);
    }

    // Run real bmp2026.exe poc-check on mod2026 in POC_ROOT (read-only!)
    let bmp_exe = poc.join("bmp2026.exe");
    if bmp_exe.is_file() {
        let status = Command::new(&bmp_exe)
            .current_dir(poc)
            .args(["poc-check", "mod2026"])
            .status()?;
        assert!(status.success(), "bmp2026.exe poc-check mod2026 failed");
    }

    Ok(())
}

#[test]
fn classic_selection_never_falls_back_to_unrelated_archives() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let folder = root.join("assets/Classic");
    fs::create_dir_all(&folder)?;
    let file = folder.join("classic-12345678.zip");
    fs::write(&file,b"")?;
    let selection = root.join("Classic.ini");
    assert!(assets_io::active_classic_archive(root).is_none());
    fs::write(&selection,"classic-12345678.zip")?;
    assert_eq!(assets_io::active_classic_archive(root), Some(file));
    for name in ["classic-98765432.zip", "off", "../Classic/classic-12345678.zip"] {
        fs::write(&selection,name)?;
        assert!(assets_io::active_classic_archive(root).is_none());
    }
    Ok(())
}

#[test]
#[ignore]
fn imported_classic_crest_roundtrip() -> anyhow::Result<()> {
    let root = std::path::PathBuf::from(std::env::var_os("BMP_EDITOR_IMPORT_TEST").unwrap());
    let path=discover_all(&root)?.into_iter().find(|p|p.id.starts_with("bmp-")).unwrap().path;
    let tmp=tempfile::tempdir()?;
    let copy=tmp.path().join(path.file_name().unwrap());
    fs::copy(&path,&copy)?;
    let mut pkg=Package::open(&copy)?;
    pkg.validate()?;
    let old = decode_indexed_png_palette(&pkg.entries["crests/80.png"])?.1;
    let sample=RgbaImage::from_pixel(100,100,Rgba([255,0,0,255]));
    replace_package_crest(&mut pkg,0,"png",encode_png(&sample)?)?;
    pkg.save()?;
    let pkg=Package::open(&copy)?;
    let (img,pal)=decode_indexed_png_palette(&pkg.entries["crests/80.png"])?;
    assert_eq!(img.dimensions(),(38,38));
    assert_eq!(old,pal);
    Ok(())
}
