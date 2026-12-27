//! BMP 2.0 asset I/O: `bmp-assets/2` manifests (HD & Classic ZIP), `Wappen.zip`,
//! manager portraits (`managers/05..30.webp`), atlas tile replacement, and safe ZIP saving.

use anyhow::{Context, Result, ensure};
use image::{
    DynamicImage, ImageFormat, Rgba, RgbaImage,
    imageops::{self, FilterType::Lanczos3},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};
use tiny_skia as sk;
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::FileOptions};

use crate::packages::Package;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AssetEntry {
    pub bytes: usize,
    pub crc32: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AssetManifest {
    pub format: String,
    pub version: u32,
    pub mode: String,
    pub files: BTreeMap<String, AssetEntry>,
}

pub fn crc32_hex(bytes: &[u8]) -> String {
    let mut h = crc32fast::Hasher::new();
    h.update(bytes);
    format!("{:08x}", h.finalize())
}

pub fn read_zip_entries(bytes: &[u8]) -> Result<BTreeMap<String, Vec<u8>>> {
    let mut zip = ZipArchive::new(Cursor::new(bytes))?;
    ensure!(zip.len() <= 2048, "zu viele ZIP-Einträge");
    let mut map = BTreeMap::new();
    for i in 0..zip.len() {
        let mut item = zip.by_index(i)?;
        ensure!(
            item.enclosed_name().is_some() && !item.name().contains('\\'),
            "ungültiger ZIP-Pfad: {}",
            item.name()
        );
        if item.is_dir() {
            continue;
        }
        let name = item.name().to_owned();
        let mut buf = Vec::new();
        item.read_to_end(&mut buf)?;
        ensure!(map.insert(name.clone(), buf).is_none(), "doppelter ZIP-Pfad: {name}");
    }
    Ok(map)
}

pub fn write_zip_bytes(entries: &BTreeMap<String, Vec<u8>>) -> Result<Vec<u8>> {
    let mut out = Cursor::new(Vec::new());
    {
        let mut writer = ZipWriter::new(&mut out);
        let opts = FileOptions::default().compression_method(CompressionMethod::Deflated);
        for (name, data) in entries {
            ensure!(!name.contains('\\'), "ungültiger ZIP-Pfad: {name}");
            writer.start_file(name, opts)?;
            writer.write_all(data)?;
        }
        writer.finish()?;
    }
    Ok(out.into_inner())
}

/// Safe transactional write of a standalone ZIP file on disk with conflict detection & `.bak`.
pub fn save_zip_file_checked(
    path: &Path,
    original_disk: &[u8],
    entries: &BTreeMap<String, Vec<u8>>,
) -> Result<Vec<u8>> {
    let on_disk = fs::read(path).with_context(|| path.display().to_string())?;
    ensure!(
        on_disk == original_disk,
        "Konflikt: {} wurde extern geändert",
        path.display()
    );
    let new_bytes = write_zip_bytes(entries)?;
    // Verify round-trip readability before overwriting
    let _ = read_zip_entries(&new_bytes)?;

    let parent = path.parent().context("Kein Zielordner")?;
    let stem = path.file_name().unwrap_or_default().to_string_lossy();
    let mut bak = tempfile::Builder::new()
        .prefix(&format!("{stem}."))
        .suffix(".bak")
        .tempfile_in(parent)?;
    bak.write_all(original_disk)?;
    bak.as_file().sync_all()?;
    bak.keep()?;

    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    tmp.write_all(&new_bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(new_bytes)
}

/// Render a club crest identically to BMP 2.0 (`crates/bmp/src/hd/crests.rs`):
/// pure white square canvas (`side x side`), centered with exact aspect ratio preserved (`side / max(w, h)`).
pub fn render_crest_like_game(ext_or_name: &str, bytes: &[u8], side: u32) -> Result<RgbaImage> {
    let side = side.max(16);
    let mut pix = sk::Pixmap::new(side, side).context("ungültige Wappengröße")?;
    pix.fill(sk::Color::WHITE);

    let is_svg = ext_or_name.to_ascii_lowercase().ends_with("svg")
        || bytes.starts_with(b"<svg")
        || bytes.starts_with(b"<?xml");

    if is_svg {
        let mut opts = resvg::usvg::Options::default();
        opts.image_href_resolver.resolve_string = Box::new(|_, _| None);
        let tree = resvg::usvg::Tree::from_data(bytes, &opts)?;
        let sz = tree.size();
        let w = sz.width().max(1.0);
        let h = sz.height().max(1.0);
        let k = (side as f32) / w.max(h);
        let tx = (side as f32 - w * k) * 0.5;
        let ty = (side as f32 - h * k) * 0.5;
        resvg::render(
            &tree,
            sk::Transform::from_row(k, 0.0, 0.0, k, tx, ty),
            &mut pix.as_mut(),
        );
    } else {
        let src = decode_image(ext_or_name, bytes)?;
        let (sw, sh) = (src.width().max(1) as f32, src.height().max(1) as f32);
        let k = (side as f32) / sw.max(sh);
        let nw = (sw * k).round().max(1.0) as u32;
        let nh = (sh * k).round().max(1.0) as u32;
        let resized = imageops::resize(&src, nw, nh, Lanczos3);
        let ox = (side.saturating_sub(nw)) / 2;
        let oy = (side.saturating_sub(nh)) / 2;
        let mut out = RgbaImage::from_pixel(side, side, Rgba([255, 255, 255, 255]));
        for y in 0..nh {
            for x in 0..nw {
                let p = resized.get_pixel(x, y);
                let a = p[3] as f32 / 255.0;
                let blend = |c: u8| ((c as f32) * a + 255.0 * (1.0 - a)).round().clamp(0.0, 255.0) as u8;
                out.put_pixel(ox + x, oy + y, Rgba([blend(p[0]), blend(p[1]), blend(p[2]), 255]));
            }
        }
        return Ok(out);
    }

    let mut out = RgbaImage::new(side, side);
    for (dst, src) in out.chunks_exact_mut(4).zip(pix.data().chunks_exact(4)) {
        dst.copy_from_slice(&[src[0], src[1], src[2], 255]);
    }
    Ok(out)
}

/// Render a club crest in BMP 2.0's Classic 38x38 palette-quantized look (`crates/bmp/src/hd/crests.rs::classic`).
pub fn render_crest_classic_like_game(ext_or_name: &str, bytes: &[u8]) -> Result<RgbaImage> {
    let hi = render_crest_like_game(ext_or_name, bytes, 38)?;
    let pal = default_crest_palette();
    let valid_indices: Vec<(u8, [u8; 3])> = (1..32u8)
        .chain(64..128u8)
        .map(|i| (i, pal[i as usize]))
        .collect();
    let mut out = RgbaImage::new(38, 38);
    for (x, y, p) in hi.enumerate_pixels() {
        let best = valid_indices
            .iter()
            .min_by_key(|(_, c)| {
                let dr = c[0] as i32 - p[0] as i32;
                let dg = c[1] as i32 - p[1] as i32;
                let db = c[2] as i32 - p[2] as i32;
                dr * dr + dg * dg + db * db
            })
            .map(|(_, c)| *c)
            .unwrap_or([255, 255, 255]);
        out.put_pixel(x, y, Rgba([best[0], best[1], best[2], 255]));
    }
    Ok(out)
}

/// Decode SVG, PNG, WebP, or JPEG bytes to `RgbaImage`.
pub fn decode_image(name_or_ext: &str, bytes: &[u8]) -> Result<RgbaImage> {
    let lower = name_or_ext.to_ascii_lowercase();
    if lower.ends_with(".svg") || lower == "svg" {
        let tree = resvg::usvg::Tree::from_data(bytes, &Default::default())
            .context("SVG konnte nicht gelesen werden")?;
        let s = tree.size();
        let max_dim = s.width().max(s.height()).max(1.0);
        let scale = (512.0 / max_dim).min(6.0);
        let w = (s.width() * scale).ceil().max(1.0) as u32;
        let h = (s.height() * scale).ceil().max(1.0) as u32;
        let mut pix = sk::Pixmap::new(w, h).context("SVG Pixmap")?;
        resvg::render(&tree, sk::Transform::from_scale(scale, scale), &mut pix.as_mut());
        return Ok(RgbaImage::from_fn(pix.width(), pix.height(), |x, y| {
            let p = pix.pixel(x, y).unwrap().demultiply();
            Rgba([p.red(), p.green(), p.blue(), p.alpha()])
        }));
    }
    Ok(image::load_from_memory(bytes)?.into_rgba8())
}

pub fn encode_webp(img: &RgbaImage) -> Result<Vec<u8>> {
    let mut cur = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(img.clone()).write_to(&mut cur, ImageFormat::WebP)?;
    Ok(cur.into_inner())
}

pub fn encode_png(img: &RgbaImage) -> Result<Vec<u8>> {
    let mut cur = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(img.clone()).write_to(&mut cur, ImageFormat::Png)?;
    Ok(cur.into_inner())
}

/// Replace a rectangular tile inside an atlas image without touching surrounding tiles.
pub fn replace_atlas_tile(
    atlas: &RgbaImage,
    replacement: &RgbaImage,
    rect: [u32; 4],
    crop_to_fill: bool,
) -> Result<RgbaImage> {
    let [x, y, w, h] = rect;
    ensure!(
        x + w <= atlas.width() && y + h <= atlas.height() && w > 0 && h > 0,
        "Ungültiger Ausschnitt [{x},{y},{w},{h}]"
    );
    let fitted = fit_image(replacement, w, h, crop_to_fill);
    let mut out = atlas.clone();
    imageops::replace(&mut out, &fitted, x as i64, y as i64);
    Ok(out)
}

pub fn fit_image(src: &RgbaImage, w: u32, h: u32, crop_to_fill: bool) -> RgbaImage {
    if src.width() == w && src.height() == h {
        return src.clone();
    }
    if crop_to_fill {
        let scale = (w as f32 / src.width() as f32).max(h as f32 / src.height() as f32);
        let rw = (src.width() as f32 * scale).round().max(w as f32) as u32;
        let rh = (src.height() as f32 * scale).round().max(h as f32) as u32;
        let resized = imageops::resize(src, rw, rh, Lanczos3);
        let cx = (rw.saturating_sub(w)) / 2;
        let cy = (rh.saturating_sub(h)) / 2;
        imageops::crop_imm(&resized, cx, cy, w, h).to_image()
    } else {
        imageops::resize(src, w, h, Lanczos3)
    }
}

/// Encode an RGBA image into an 8-bit indexed PNG using an EXACT existing 256-entry RGB palette
/// without reordering or merging palette entries (BMP 2.0 `bmp-assets/2` Classic contract).
pub fn encode_classic_indexed_png(
    src: &RgbaImage,
    palette_rgb: &[[u8; 3]],
    transparent_index: Option<u8>,
) -> Result<Vec<u8>> {
    ensure!(!palette_rgb.is_empty() && palette_rgb.len() <= 256, "Ungültige Palette");
    let mut indices = Vec::with_capacity((src.width() * src.height()) as usize);
    for p in src.pixels() {
        if let Some(ti) = transparent_index {
            if p[3] < 100 {
                indices.push(ti);
                continue;
            }
        }
        let best = palette_rgb
            .iter()
            .enumerate()
            .min_by_key(|(_, rgb)| {
                let dr = rgb[0] as i32 - p[0] as i32;
                let dg = rgb[1] as i32 - p[1] as i32;
                let db = rgb[2] as i32 - p[2] as i32;
                dr * dr + dg * dg + db * db
            })
            .map(|(i, _)| i as u8)
            .unwrap_or(0);
        indices.push(best);
    }
    let mut flat_pal = Vec::with_capacity(palette_rgb.len() * 3);
    for rgb in palette_rgb {
        flat_pal.extend_from_slice(rgb);
    }
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, src.width(), src.height());
        enc.set_color(png::ColorType::Indexed);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_palette(flat_pal);
        enc.write_header()?.write_image_data(&indices)?;
    }
    Ok(out)
}

/// Decode an 8-bit indexed PNG and also return its exact original palette bytes so edits
/// can round-trip without modifying palette indices.
pub fn decode_indexed_png_palette(bytes: &[u8]) -> Result<(RgbaImage, Vec<[u8; 3]>)> {
    let decoder = png::Decoder::new(Cursor::new(bytes));
    let reader = decoder.read_info()?;
    let pal_raw = reader
        .info()
        .palette
        .as_deref()
        .context("PNG besitzt keine indizierte Palette")?
        .to_vec();
    let palette: Vec<[u8; 3]> = pal_raw
        .chunks_exact(3)
        .map(|c| [c[0], c[1], c[2]])
        .collect();
    let rgba = image::load_from_memory(bytes)?.into_rgba8();
    Ok((rgba, palette))
}

/// Update an HD file under `assets/HD/<rel>` and keep `assets/HD/manifest.json` (`bmp-assets/2`)
/// synchronized with exact byte length and CRC32 (with `.bak` backup).
pub fn write_hd_asset_and_manifest(game_root: &Path, rel_path: &str, new_bytes: &[u8]) -> Result<()> {
    let rel = rel_path.replace('\\', "/");
    let hd_dir = game_root.join("assets/HD");
    let manifest_path = hd_dir.join("manifest.json");
    let target = hd_dir.join(&rel);
    ensure!(target.starts_with(&hd_dir), "Ungültiger HD-Pfad");

    // Backup existing file if present
    if target.is_file() {
        let old = fs::read(&target)?;
        let stem = target.file_name().unwrap_or_default().to_string_lossy();
        let mut bak = tempfile::Builder::new()
            .prefix(&format!("{stem}."))
            .suffix(".bak")
            .tempfile_in(target.parent().unwrap())?;
        bak.write_all(&old)?;
        bak.as_file().sync_all()?;
        bak.keep()?;
    } else if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }

    let mut tmp = tempfile::NamedTempFile::new_in(target.parent().unwrap())?;
    tmp.write_all(new_bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist(&target)?;

    // Update assets/HD/manifest.json if present (or rebuild cleanly)
    let mut manifest = if manifest_path.is_file() {
        serde_json::from_slice::<AssetManifest>(&fs::read(&manifest_path)?)?
    } else {
        AssetManifest {
            format: "bmp-assets".into(),
            version: 2,
            mode: "HD".into(),
            files: BTreeMap::new(),
        }
    };
    manifest.files.insert(
        rel,
        AssetEntry {
            bytes: new_bytes.len(),
            crc32: crc32_hex(new_bytes),
        },
    );
    let m_bytes = serde_json::to_vec_pretty(&manifest)?;
    let mut m_tmp = tempfile::NamedTempFile::new_in(&hd_dir)?;
    m_tmp.write_all(&m_bytes)?;
    m_tmp.as_file().sync_all()?;
    m_tmp.persist(&manifest_path)?;
    Ok(())
}

/// Update an entry inside a Classic `bmp-assets/2` ZIP archive and refresh its `manifest.json` CRC32.
pub fn update_classic_archive_entry(
    archive_path: &Path,
    rel_path: &str,
    new_bytes: Vec<u8>,
) -> Result<()> {
    let original = fs::read(archive_path)?;
    let mut entries = read_zip_entries(&original)?;
    let rel = rel_path.replace('\\', "/");
    entries.insert(rel.clone(), new_bytes.clone());

    if let Some(m_raw) = entries.get("manifest.json") {
        if let Ok(mut manifest) = serde_json::from_slice::<AssetManifest>(m_raw) {
            manifest.files.insert(
                rel,
                AssetEntry {
                    bytes: new_bytes.len(),
                    crc32: crc32_hex(&new_bytes),
                },
            );
            entries.insert("manifest.json".into(), serde_json::to_vec_pretty(&manifest)?);
        }
    }
    let _ = save_zip_file_checked(archive_path, &original, &entries)?;
    Ok(())
}

/// Follow the game selection. Never edit a different archive as a fallback.
pub fn active_classic_archive(game_root: &Path) -> Option<PathBuf> {
    let dir = game_root.join("assets/Classic");
    let ini = bmp_formats::preferences::Ini::read(game_root).ok()?;
    let selection = ini.get("Assets","classic").unwrap_or("classic.zip");
    let name = selection.trim();
    if name != "classic.zip" {
        let hash = name.strip_prefix("classic-")?.strip_suffix(".zip")?;
        let (hash, suffix) = hash.split_once('-').unwrap_or((hash, "1"));
        if hash.len()!=8 || !hash.bytes().all(|c|c.is_ascii_hexdigit()) ||
            !(1..=2).contains(&suffix.len()) || suffix.starts_with('0') || !suffix.bytes().all(|c|c.is_ascii_digit()) {
            return None;
        }
    }
    let file = dir.join(name);
    file.is_file().then_some(file)
}

/// List manager portraits (`managers/05.webp`..`30.webp`) stored in a package.
pub fn package_portraits(pkg: &Package) -> Vec<String> {
    if let Some(arr) = pkg.manifest["managerPortraits"].as_array() {
        return arr
            .iter()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect();
    }
    pkg.entries
        .keys()
        .filter(|k| k.starts_with("managers/") && k.ends_with(".webp"))
        .cloned()
        .collect()
}

/// Import or replace a square `621x621` WebP manager portrait at slot `5..=30` inside a package.
pub fn set_package_portrait(pkg: &mut Package, slot: u8, img: &RgbaImage) -> Result<String> {
    ensure!((5..=30).contains(&slot), "Porträt-Slot muss zwischen 5 und 30 liegen");
    let squared = fit_image(img, 621, 621, true);
    let webp = encode_webp(&squared)?;
    let key = format!("managers/{slot:02}.webp");
    pkg.entries.insert(key.clone(), webp);
    let mut list = package_portraits(pkg);
    if !list.contains(&key) {
        list.push(key.clone());
        list.sort();
    }
    pkg.manifest["managerPortraits"] = json!(list);
    pkg.sync_manifest_entry()?;
    pkg.dirty = true;
    Ok(key)
}

/// Remove a manager portrait slot from a package and update `manifest.managerPortraits`.
pub fn remove_package_portrait(pkg: &mut Package, key: &str) -> Result<()> {
    pkg.entries.remove(key);
    let mut list = package_portraits(pkg);
    list.retain(|k| k != key);
    if list.is_empty() {
        if let Some(obj) = pkg.manifest.as_object_mut() {
            obj.remove("managerPortraits");
        }
    } else {
        pkg.manifest["managerPortraits"] = json!(list);
    }
    pkg.sync_manifest_entry()?;
    pkg.dirty = true;
    Ok(())
}

/// Update or replace a club crest (`0..200`) inside a package's `Wappen.zip`.
pub fn replace_package_crest(
    pkg: &mut Package,
    slot: usize,
    ext_lower: &str,
    raw_bytes: Vec<u8>,
) -> Result<()> {
    ensure!(slot < 200, "Ungültiger Wappen-Slot: {slot}");
    ensure!(
        matches!(ext_lower, "svg" | "png" | "webp"),
        "Erlaubte Wappenformate: SVG, PNG, WebP"
    );
    // Validate decodability before modifying archive
    let decoded = decode_image(ext_lower, &raw_bytes)?;

    let wappen_key = pkg.manifest["crests"]
        .as_str()
        .unwrap_or("Wappen.zip")
        .to_owned();
    let pad = format!("{slot:03}");
    if wappen_key.ends_with('/') {
        let pic_num = if slot < 64 { 80 + slot } else { 300 + (slot - 64) };
        let indexed_key = format!("{wappen_key}{pic_num}.png");
        if pkg.manifest["source"] == "classic" && slot < 64 {
            if let Some(old) = pkg.entries.get(&indexed_key) {
                let (_, palette) = decode_indexed_png_palette(old)?;
                let fitted = fit_image(&decoded, 38, 38, false);
                let mut crest = image::RgbaImage::from_pixel(38,38,image::Rgba([255,255,255,255]));
                imageops::overlay(&mut crest, &fitted, 0, 0);
                let bytes = encode_classic_indexed_png(&crest, &palette, None)?;
                pkg.entries.insert(indexed_key, bytes);
                pkg.dirty = true;
                return Ok(());
            }
        }
        let vga_key = format!("{wappen_key}{pic_num}.vga");
        if pkg.entries.contains_key(&vga_key) {
            let img = decode_image(ext_lower, &raw_bytes)?;
            let fitted = fit_image(&img, 38, 38, false);
            let pal = default_crest_palette();
            let pixels: Vec<u8> = fitted
                .pixels()
                .map(|p| nearest_palette_index([p[0], p[1], p[2]], &pal))
                .collect();
            let vga_bytes = bmp_formats::vga::encode(&bmp_formats::vga::VgaImage {
                width: 38,
                height: 38,
                pixels,
            });
            pkg.entries.insert(vga_key, vga_bytes);
            pkg.dirty = true;
            return Ok(());
        }
        // Check existing png/svg/webp under crests/ using pic_num or pad
        for candidate in [
            format!("{wappen_key}hires/{pic_num}"),
            format!("{wappen_key}{pic_num}"),
            format!("{wappen_key}clubs/{pad}"),
            format!("{wappen_key}{pad}"),
        ] {
            for old_ext in ["svg", "png", "webp"] {
                let k = format!("{candidate}.{old_ext}");
                if pkg.entries.remove(&k).is_some() {
                    pkg.entries.insert(format!("{candidate}.{ext_lower}"), raw_bytes);
                    pkg.dirty = true;
                    return Ok(());
                }
            }
        }
        pkg.entries.insert(format!("{wappen_key}{pad}.{ext_lower}"), raw_bytes);
        pkg.dirty = true;
        return Ok(());
    }
    let wappen_raw = pkg
        .entries
        .get(&wappen_key)
        .context("Wappen.zip fehlt im Paket")?;
    let mut entries = read_zip_entries(wappen_raw)?;

    // Remove previous extension for this slot
    for old_ext in ["svg", "png", "webp"] {
        entries.remove(&format!("clubs/{pad}.{old_ext}"));
    }
    let rel_file = format!("clubs/{pad}.{ext_lower}");
    entries.insert(rel_file.clone(), raw_bytes);

    if let Some(info_raw) = entries.get("info.json") {
        if let Ok(mut info) = serde_json::from_slice::<Value>(info_raw) {
            if let Some(clubs) = info["clubs"].as_array_mut() {
                if let Some(c) = clubs.iter_mut().find(|c| c["id"].as_u64() == Some(slot as u64)) {
                    c["file"] = json!(rel_file);
                }
            }
            entries.insert("info.json".into(), serde_json::to_vec_pretty(&info)?);
        }
    }

    let new_zip = write_zip_bytes(&entries)?;
    pkg.entries.insert(wappen_key, new_zip);
    pkg.dirty = true;
    Ok(())
}

fn nearest_palette_index(rgb: [u8; 3], palette: &[[u8; 3]]) -> u8 {
    palette
        .iter()
        .enumerate()
        .min_by_key(|(_, c)| {
            let dr = c[0] as i32 - rgb[0] as i32;
            let dg = c[1] as i32 - rgb[1] as i32;
            let db = c[2] as i32 - rgb[2] as i32;
            dr * dr + dg * dg + db * db
        })
        .map(|(i, _)| i as u8)
        .unwrap_or(0)
}

fn default_crest_palette() -> Vec<[u8; 3]> {
    let mut pal = vec![[0u8; 3]; 256];
    if let Ok(reader) = png::Decoder::new(bmp_game::mod2026::CRESTS[0].1).read_info() {
        if let Some(colors) = reader.info().palette.as_deref() {
            for (dst, src) in pal.iter_mut().zip(colors.chunks_exact(3)) {
                *dst = [src[0], src[1], src[2]];
            }
        }
    }
    if let Ok(extra) = bmp_game::mod2026::crest_colours() {
        for (dst, src) in pal[64..128].iter_mut().zip(extra.iter()) {
            *dst = [(src[0] << 2) | (src[0] >> 4), (src[1] << 2) | (src[1] >> 4), (src[2] << 2) | (src[2] >> 4)];
        }
    }
    pal
}

/// Extract a club crest's `(filename, bytes)` from `Wappen.zip` or a `crests/` folder inside the package.
pub fn read_package_crest(pkg: &Package, slot: usize) -> Result<(String, Vec<u8>)> {
    let wappen_key = pkg.manifest["crests"].as_str().unwrap_or("Wappen.zip");
    let pad = format!("{slot:03}");
    if wappen_key.ends_with('/') {
        let pic_num = if slot < 64 { 80 + slot } else { 300 + (slot - 64) };
        let alt_num = slot + 1;
        for stem in [
            format!("{wappen_key}clubs/{pad}"),
            format!("{wappen_key}{pad}"),
            format!("{wappen_key}{alt_num:03}"),
            format!("{wappen_key}hires/{pic_num}"),
            format!("{wappen_key}{pic_num}"),
            format!("{wappen_key}{slot}"),
            format!("{wappen_key}foreign/{slot}"),
            format!("{wappen_key}foreign/hires/{slot}"),
        ] {
            for ext in ["svg", "png", "webp"] {
                let key = format!("{stem}.{ext}");
                if let Some(b) = pkg.entries.get(&key) {
                    return Ok((key, b.clone()));
                }
            }
        }
        let vga_key = format!("{wappen_key}{pic_num}.vga");
        if let Some(raw) = pkg.entries.get(&vga_key) {
            let vga_img = bmp_formats::vga::parse(raw)
                .map_err(|e| anyhow::anyhow!("VGA-Wappen {vga_key}: {e}"))?;
            let pal = default_crest_palette();
            let mut rgba = RgbaImage::new(u32::from(vga_img.width), u32::from(vga_img.height));
            for (i, &idx) in vga_img.pixels.iter().enumerate() {
                let x = (i % usize::from(vga_img.width)) as u32;
                let y = (i / usize::from(vga_img.width)) as u32;
                let c = pal[idx as usize];
                let a = if idx == 0 { 0 } else { 255 };
                rgba.put_pixel(x, y, Rgba([c[0], c[1], c[2], a]));
            }
            return Ok((format!("{wappen_key}{pic_num}.png"), encode_png(&rgba)?));
        }
        // Fallback: classic source package may rely on embedded mod2026 crests when crests/ only overrides a subset
        if let Some((_, png)) = bmp_game::mod2026::CRESTS.iter().find(|(id, _)| usize::from(*id) == pic_num) {
            return Ok((format!("{wappen_key}{pic_num}.png"), png.to_vec()));
        }
        anyhow::bail!("Wappen für Slot {slot:03} nicht gefunden")
    }
    let wappen_raw = pkg.entries.get(wappen_key).context("Wappen.zip fehlt")?;
    let entries = read_zip_entries(wappen_raw)?;
    for ext in ["svg", "png", "webp"] {
        let key = format!("clubs/{pad}.{ext}");
        if let Some(b) = entries.get(&key) {
            return Ok((key, b.clone()));
        }
    }
    anyhow::bail!("Wappen für Slot {slot:03} nicht gefunden")
}
