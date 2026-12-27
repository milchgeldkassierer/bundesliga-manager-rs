//! Common on-disk inventory. Classic PNG indices are game data, including
//! duplicates in the colour table. Never reconstruct them by nearest colour.
use super::{archive::*, import, media};
use bmp_formats::{cp, font::FontId, pal::dac6_to_8, vga};
use serde_json::{Value, json};
use std::path::Path;

fn inventory<'a>(mode: &str, items: impl Iterator<Item = (&'a str, &'a [u8])>) -> Value {
    let files: serde_json::Map<String, Value> = items
        .filter(|(path, _)| *path != "manifest.json")
        .map(|(name, data)| {
            (
                name.into(),
                json!({"bytes":data.len(),"crc32":format!("{:08x}",crc32fast::hash(data))}),
            )
        })
        .collect();
    json!({"format":"bmp-assets","version":2,"mode":mode,"files":files})
}

pub fn hd(root: &Path) -> Result<Value> {
    let dir = root.join("assets/HD");
    let mut files = Files::new();
    for line in crate::assets::INDEX.lines() {
        let path = line.splitn(3, ' ').nth(2).ok_or("HD index")?;
        if path != "interface/trophies.webp" {
            files.insert(path.into(), std::fs::read(dir.join(path))?);
        }
    }
    Ok(manifest("HD", &files))
}
fn manifest(mode: &str, files: &Files) -> Value {
    inventory(mode, files.iter().map(|(k, v)| (k.as_str(), v.as_slice())))
}

pub fn png(w: u16, h: u16, pixels: &[u8], pal: &[u8]) -> Result<Vec<u8>> {
    if pal.len() < 768 || pixels.len() != w as usize * h as usize {
        return Err("invalid bitmap".into());
    }
    let mut data = Vec::new();
    let mut enc = png::Encoder::new(&mut data, w.into(), h.into());
    enc.set_color(png::ColorType::Indexed);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_palette(
        pal[..768]
            .iter()
            .copied()
            .map(dac6_to_8)
            .collect::<Vec<_>>(),
    );
    enc.write_header()?.write_image_data(pixels)?;
    Ok(data)
}
pub fn indices(data: &[u8], w: u16, h: u16) -> Result<Vec<u8>> {
    let mut reader = png::Decoder::new(data).read_info()?;
    let info = reader.info();
    if (info.width, info.height) != (w.into(), h.into())
        || info.color_type != png::ColorType::Indexed
        || info.bit_depth != png::BitDepth::Eight
    {
        return Err(format!("expected indexed PNG {w}x{h}").into());
    }
    let mut pixels = vec![0; w as usize * h as usize];
    reader.next_frame(&mut pixels)?;
    Ok(pixels)
}

fn picture_path(n: u16) -> String {
    let dir = match n {
        0 => "managers",
        3 | 24 | 25 | 37 => "icons",
        8 | 38 => "match",
        9..=20 | 40 => "stadium",
        144..=147 => "crests",
        44 | 200..=229 => "newspaper",
        _ => "interface",
    };
    format!("{dir}/{n:03}.png")
}

fn scenes(files: &Files) -> Files {
    files
        .iter()
        .filter_map(|(k, v)| Some((k.strip_prefix("scenes/")?.to_owned(), v.clone())))
        .collect()
}
fn check(logical: &Files) -> Result<()> {
    import::validate(logical)?;
    let data = scenes(logical);
    if !data.is_empty() {
        super::validate_scenes(&data)?;
    }
    Ok(())
}

pub fn encode(logical: &Files) -> Result<Files> {
    check(logical)?;
    let mut out = Files::new();
    let pal = get(logical, "palette.rgb6")?;
    let palettes = pal
        .chunks_exact(768)
        .map(|p| p.chunks_exact(3).collect::<Vec<_>>())
        .collect::<Vec<_>>();
    out.insert("palettes.json".into(), serde_json::to_vec(&palettes)?);
    for (name, data) in logical {
        if let Some(raw) = name
            .strip_prefix("images/")
            .and_then(|s| s.strip_suffix(".vga"))
        {
            let n = raw.parse::<u16>()?;
            let img = vga::parse(data)?;
            out.insert(
                picture_path(n),
                png(img.width, img.height, &img.pixels, pal)?,
            );
        } else if let Some(raw) = name
            .strip_prefix("screens/")
            .and_then(|s| s.strip_suffix(".idx"))
        {
            out.insert(
                format!("backgrounds/{:03}.png", raw.parse::<u16>()?),
                png(320, 240, data, pal)?,
            );
        } else if name.starts_with("scenes/") {
            out.insert(name.clone(), data.clone());
        }
    }
    let fonts = media::fonts(logical)?;
    for id in FontId::ALL {
        let f = fonts.get(id);
        let mut widths = Vec::new();
        // Keep storage padding too, for a bit-exact round trip.
        let mut mask = vec![0; 32 * 95 * f.height as usize];
        for (i, g) in f.glyphs.iter().enumerate() {
            widths.push(g.width);
            for (j, &bits) in g.bits.iter().enumerate() {
                for bit in 0..8 {
                    mask[(j / g.row_bytes() * 95 + i) * 32 + j % g.row_bytes() * 8 + bit] =
                        (bits >> (7 - bit)) & 1;
                }
            }
        }
        let mut mono = [0u8; 768];
        mono[3..6].fill(63);
        out.insert(
            format!("fonts/{}.png", id.name()),
            png(95 * 32, f.height, &mask, &mono)?,
        );
        out.insert(
            format!("fonts/{}.json", id.name()),
            serde_json::to_vec(&json!({"descent":f.descent,"widths":widths}))?,
        );
    }
    out.insert(
        "manifest.json".into(),
        serde_json::to_vec_pretty(&manifest("Classic", &out))?,
    );
    if decode(&out)? != *logical {
        return Err("Classic round trip mismatch".into());
    }
    Ok(out)
}

pub fn decode(files: &Files) -> Result<Files> {
    if !files.contains_key("manifest.json") {
        check(files)?;
        return Ok(files.clone());
    }
    let info: Value = serde_json::from_slice(get(files, "manifest.json")?)?;
    if info != manifest("Classic", files) {
        return Err("Classic: ungültiges Manifest oder Prüfsummenfehler".into());
    }
    let mut out = Files::new();
    out.insert("format".into(), b"bmp-classic/1".to_vec());
    let palettes: Vec<Vec<[u8; 3]>> = serde_json::from_slice(get(files, "palettes.json")?)?;
    if palettes.len() != 3 || palettes.iter().any(|p| p.len() != 256) {
        return Err("invalid palettes".into());
    }
    out.insert(
        "palette.rgb6".into(),
        palettes.into_iter().flatten().flatten().collect(),
    );
    for n in 0..230 {
        let dims = if (144..=147).contains(&n) {
            Some((38, 38))
        } else {
            media::layout(n)
        };
        if let Some((width, height)) = dims {
            let raw = get(files, &picture_path(n))?;
            // Older Classic imports appended the Mod 2026 sheet to the four DOS faces.
            let width = if n == 0 && png::Decoder::new(raw).read_info()?.info().width == 1229 {
                1229
            } else { width };
            let pixels = indices(raw, width, height)?;
            out.insert(
                format!("images/{n}.vga"),
                vga::encode(&vga::VgaImage {
                    width,
                    height,
                    pixels,
                }),
            );
        }
    }
    for (n, _) in cp::CP_PICTURES {
        out.insert(
            format!("screens/{n}.idx"),
            indices(get(files, &format!("backgrounds/{n:03}.png"))?, 320, 240)?,
        );
    }
    for (id, h) in FontId::ALL.into_iter().zip([6u16, 8, 16]) {
        let base = format!("fonts/{}", id.name());
        let meta: Value = serde_json::from_slice(get(files, &format!("{base}.json"))?)?;
        let widths: Vec<u8> = serde_json::from_value(meta["widths"].clone())?;
        if widths.len() != 95 || widths.iter().any(|w| !(1..=32).contains(w)) {
            return Err("invalid font widths".into());
        }
        let mask = indices(get(files, &format!("{base}.png"))?, 95 * 32, h)?;
        if mask.iter().any(|v| *v > 1) {
            return Err("invalid glyph mask".into());
        }
        let mut bytes = vec![serde_json::from_value::<u8>(meta["descent"].clone())?];
        for (i, w) in widths.into_iter().enumerate() {
            bytes.push(w);
            for y in 0..h as usize {
                let x = (y * 95 + i) * 32;
                for chunk in mask[x..x + w.div_ceil(8) as usize * 8].chunks_exact(8) {
                    bytes.push(chunk.iter().fold(0u8, |a, b| (a << 1) | b));
                }
            }
        }
        out.insert(id.name().into(), bytes);
    }
    for (k, v) in files {
        if k.starts_with("scenes/") {
            out.insert(k.clone(), v.clone());
        }
    }
    check(&out)?;
    Ok(out)
}

#[test]
fn same_colour_distinct_indices() {
    let pixels = [0, 5, 255, 1, 7, 3];
    let encoded = png(3, 2, &pixels, &[0; 768]).unwrap();
    assert_eq!(indices(&encoded, 3, 2).unwrap(), pixels);
    assert!(indices(&encoded, 2, 3).is_err());
}
