use super::archive::*;
use bmp_formats::{
    font::{Font, FontId, FontSet, Glyph},
    pal::PalFile,
    tore,
    vga::{self, VgaImage},
};
use bmp_game::{mod2026 as m, scene_gen};
use resvg::tiny_skia as sk;
use std::path::Path;

pub fn generate(root: &Path) -> Result<()> {
    let mut files = Files::new();
    files.insert("ANZAHL".into(), b"43|5|2".to_vec());
    for (suffix, last) in [("", 43), ("E", 5), ("J", 2)] {
        for (tag, goal) in [("T", true), ("V", false)] {
            for n in 2..=last {
                let seed = 10007 * n + if goal { 1 } else { 0 } + suffix.len() as u32 * 100000;
                let kind = match suffix {
                    "E" => scene_gen::Kind::Solo,
                    "J" => scene_gen::Kind::KeeperError,
                    _ => scene_gen::KINDS[n as usize % 10],
                };
                let data = scene_gen::scene(kind, goal, seed).to_bytes();
                tore::parse_scene(&data)?;
                files.insert(format!("{n}.{tag}{suffix}"), data);
            }
        }
    }
    write(&root.join("assets/General/scenes.zip"), files)
}

pub fn fonts(classic: &Files) -> Result<FontSet> {
    let mut fonts = Vec::new();
    for (i, id) in FontId::ALL.into_iter().enumerate() {
        let height = [6, 8, 16][i];
        let mut glyphs = Vec::new();
        let mut descent = 1;
        if let Some(raw) = classic.get(id.name()) {
            let mut src = raw.iter().copied();
            descent = src
                .next()
                .filter(|v| *v < height)
                .ok_or("invalid descent")?;
            for _ in 0..95 {
                let width = src
                    .next()
                    .filter(|v| *v > 0 && *v <= 32)
                    .ok_or("invalid width")?;
                let len = usize::from(width.div_ceil(8) * height);
                let bits = src.by_ref().take(len).collect::<Vec<_>>();
                if bits.len() != len {
                    return Err("short glyph".into());
                }
                glyphs.push(Glyph { width, bits });
            }
        } else {
            // Use only advances from the port. Render the logical ink from Tektur.
            for (slot, g) in bmp_formats::hires_font::glyphs(id)
                .iter()
                .enumerate()
                .take(95)
            {
                let width = g.width / 2;
                let mut bits = vec![0; usize::from(width.div_ceil(8) * height)];
                // Number padding occupies a column but has no visible glyph.
                if slot != usize::from(bmp_game::rng::NUMBER_PAD_CHAR - 32)
                    && let Some(path) =
                        crate::hd::typeface::path(i * crate::hd::SLOTS as usize + slot)
                {
                    let mut surface =
                        sk::Pixmap::new(width.into(), height.into()).ok_or("invalid font cell")?;
                    surface.fill_path(
                        path,
                        &sk::Paint::default(),
                        sk::FillRule::Winding,
                        sk::Transform::from_scale(width as f32 / [5., 7., 14.][i], 1.),
                        None,
                    );
                    for (n, p) in surface.pixels().iter().enumerate() {
                        let x = n % width as usize;
                        if p.alpha() > 48 {
                            bits[n / width as usize * width.div_ceil(8) as usize + x / 8] |=
                                128 >> (x % 8);
                        }
                    }
                }
                glyphs.push(Glyph { width, bits });
            }
        }
        fonts.push(Font {
            name: id.name().into(),
            height: height.into(),
            descent: descent.into(),
            glyphs,
        });
    }
    Ok(FontSet::from_fonts(fonts.try_into().unwrap()))
}

pub fn palette(classic: &Files) -> Result<PalFile> {
    if let Some(raw) = classic.get("palette.rgb6") {
        return Ok(PalFile::parse(raw)?);
    }
    let mut p = bmp_formats::pal::Palette::black();
    // The mod crest PNG defines the shared colour indices for the UI.
    let png = png::Decoder::new(m::CRESTS[0].1).read_info()?;
    let colors = png.info().palette.as_deref().ok_or("missing mod colours")?;
    for (c, rgb) in p.entries[..64].iter_mut().zip(colors.chunks_exact(3)) {
        *c = [rgb[0] >> 2, rgb[1] >> 2, rgb[2] >> 2];
    }
    p.entries[64..128].copy_from_slice(&m::crest_colours()?);
    p.entries[128..176].copy_from_slice(&m::portrait_colours()?);
    Ok(PalFile {
        palettes: [p.clone(), p.clone(), p],
    })
}

// Logical sheets carry the coordinate system of the original blits. The HD
// atlas supplies the visible art, even when no DOS pictures are installed.
pub fn layout(n: u16) -> Option<(u16, u16)> {
    Some(match n {
        0 => (163, 40),
        1 => (106, 165),
        2 => (37, 122),
        3 => (197, 191),
        4 => (320, 44),
        5 => (260, 156),
        6 => (153, 134),
        7 => (186, 82),
        8 => (188, 142),
        9..=20 => (139, 82),
        21 => (70, 39),
        23 => (320, 69),
        24 | 25 => (50, 41),
        26 => (320, 112),
        27 => (288, 77),
        28 => (55, 56),
        29 => (46, 20),
        30 => (193, 131),
        31 => (144, 79),
        32 => (198, 101),
        33 => (196, 19),
        34 => (309, 98),
        35 => (58, 135),
        36 => (21, 114),
        37 => (50, 95),
        38 => (153, 129),
        39 => (76, 76),
        40 => (153, 105),
        41 | 42 => (48, 57),
        43 => (78, 33),
        44 => (300, 30),
        47 => (283, 204),
        48 => (8, 9),
        49 => (43, 6),
        50..=54 => (88, 88),
        60 => (320, 86),
        61 => (163, 155),
        63 => (8, 155),
        64 => (320, 11),
        200..=229 => [
            (104, 105),
            (104, 105),
            (104, 105),
            (104, 105),
            (104, 105),
            (75, 105),
            (71, 105),
            (81, 105),
            (103, 105),
            (86, 105),
            (104, 79),
            (104, 85),
            (104, 79),
            (104, 105),
            (104, 105),
            (104, 86),
            (104, 105),
            (104, 73),
            (104, 96),
            (104, 78),
            (88, 105),
            (104, 86),
            (89, 105),
            (104, 86),
            (104, 93),
            (104, 85),
            (70, 105),
            (104, 85),
            (71, 105),
            (77, 105),
        ][n as usize - 200],
        _ => return None,
    })
}
// The two classic layouts use the same transparent source as the HD panels.
fn classic_cup(n: u16, classic: &Files) -> Result<VgaImage> {
    let (width,height,side,first,last) = if n == 36 {
        (21,113,21,0,4)
    } else {
        (88,88,78,n-50,n-50)
    };
    let mut dst = sk::Pixmap::new(width,height).unwrap();
    for i in first..=last {
        let src = super::trophy(i as usize);
        let w = ((src.width()*side + src.height()/2)/src.height()).max(1);
        let y = if n == 36 { u32::from(i)*23 } else { 5 };
        crate::hd::office_art::paint(&mut dst, &src, [0,0,src.width(),src.height()],
            [(width-w)/2, y, w, side]);
    }
    let pal = &palette(classic)?.palettes[0].entries;
    let pixels = dst.pixels().iter().map(|p| {
        if p.alpha() < 96 { return 1; }
        let c = p.demultiply();
        let rgb = [c.red(),c.green(),c.blue()];
        (0..176).min_by_key(|&i| (0..3).map(|j|
            (i32::from(pal[i][j])*4-i32::from(rgb[j])).pow(2)).sum::<i32>()).unwrap() as u8
    }).collect();
    Ok(VgaImage { width: width as u16, height: height as u16, pixels })
}

pub fn picture(n: u16) -> Result<VgaImage> {
    let active = super::ACTIVE.get().unwrap();
    if matches!(n,36 | 50..=54) && super::individual_trophies() {
        return classic_cup(n, &active.classic);
    }
    if n == 0 {
        return Ok(active.portraits.sheet.clone());
    }
    if active.profile.is_some()
        && active.data.contains_key("Wappen.zip")
        && matches!(n,80..=143|300..=435)
    {
        return crate::hd::crests::logical(n)
            .ok_or_else(|| format!("invalid crest for picture {n}").into());
    }
    if let Some(raw) = active
        .data
        .get(&format!("crests/{n}.vga"))
        .or_else(|| active.classic.get(&format!("images/{n}.vga")))
    {
        return Ok(vga::parse(raw)?);
    }
    let crest = match n {
        80..=143 => m::CRESTS.iter().find(|(id, _)| u16::from(*id) == n),
        300..=435 => m::FOREIGN_CRESTS
            .iter()
            .find(|(id, _)| m::foreign_crest_picture(*id) == Some(n)),
        _ => None,
    };
    if n >= 300 && active.data.contains_key("strength.json") {
        return Err("no matching foreign crest".into());
    }
    if let Some((_, png)) = crest {
        return Ok(m::decode_crest(png)?);
    }
    if (144..=147).contains(&n) {
        let mut pixels = vec![29; 38 * 38];
        for y in 4..34usize {
            let half = if y < 20 { 13 } else { 34 - y };
            for x in 19 - half..19 + half {
                pixels[y * 38 + x] = if x.abs_diff(19) < 3 || y.abs_diff(15) < 3 {
                    29
                } else {
                    9
                };
            }
        }
        return Ok(VgaImage {
            width: 38,
            height: 38,
            pixels,
        });
    }
    let (width, height) = layout(n).ok_or_else(|| format!("unknown sheet {n}"))?;
    let mut pixels = vec![8; usize::from(width) * usize::from(height)];
    // Transparent frame blits update only the bevel of an existing button.
    // In the HD-only package there is no DOS bitmap to provide this mask.
    if matches!(n, 24 | 25) {
        for row in pixels.chunks_exact_mut(width as usize).skip(9).take(23) {
            row[9..41].fill(0);
        }
    }
    Ok(VgaImage {
        width,
        height,
        pixels,
    })
}

pub(super) struct Portraits {
    pub paths: Vec<String>,
    pub sheet: VgaImage,
}

pub(super) fn portrait(raw: &[u8]) -> Result<sk::Pixmap> {
    let mut decoder = image_webp::WebPDecoder::new(std::io::Cursor::new(raw))?;
    let (w,h) = decoder.dimensions();
    if w != h || !(40..=621).contains(&w) || decoder.has_alpha() || decoder.is_animated() {
        return Err("expected square, opaque WebP portrait (40..621 px)".into());
    }
    let mut img = sk::Pixmap::new(w,h).unwrap();
    let size = (w*h) as usize;
    let pixels = img.data_mut();
    decoder.read_image(&mut pixels[..size*3])?;
    for i in (0..size).rev() {
        pixels.copy_within(3*i..3*i+3,4*i);
        pixels[4*i+3] = 255;
    }
    Ok(img)
}

impl Portraits {
    pub(super) fn load(manifest: &serde_json::Value, data: &Files, classic: &Files) -> Result<Self> {
        let paths: Vec<String> = match manifest.get("managerPortraits") {
            Some(list) => serde_json::from_value(list.clone())?,
            None => Vec::new(),
        };
        if paths.len() > 26 {
            return Err("at most 26 additional manager portraits".into());
        }
        let width = 163 + paths.len()*41;
        let mut pixels = vec![0; width*40];
        // Ignore the old Mod extension even when loading a legacy Classic import.
        if let Some(raw) = classic.get("images/0.vga") {
            let base = vga::parse(raw)?;
            for (dst,src) in pixels.chunks_exact_mut(width).zip(base.pixels.chunks_exact(base.width as usize)) {
                dst[..163].copy_from_slice(&src[..163]);
            }
        }
        let palette = m::portrait_colours()?;
        for (i,key) in paths.iter().enumerate() {
            if key != &format!("managers/{:02}.webp",i+5) {
                return Err(format!("invalid manager portrait slot {}: {key}",i+5).into());
            }
            let image = portrait(get(data,key)?)?;
            let mut tile = sk::Pixmap::new(40,40).unwrap();
            crate::hd::office_art::paint(&mut tile,&image,[0,0,image.width(),image.height()],[0,0,40,40]);
            // Quantize only once per package, using the reserved Classic DAC range.
            for (pos,p) in tile.pixels().iter().enumerate() {
                let rgb = [p.red(),p.green(),p.blue()];
                let nearest = palette.iter().enumerate().min_by_key(|(_,c)| {
                    (0..3).map(|k| (i32::from(rgb[k])-i32::from(c[k])*4).pow(2)).sum::<i32>()
                }).unwrap().0;
                pixels[(pos/40)*width + (i+4)*41 + pos%40] = 128 + nearest as u8;
            }
        }
        Ok(Self { paths, sheet: VgaImage { width: width as u16, height: 40, pixels } })
    }
}
