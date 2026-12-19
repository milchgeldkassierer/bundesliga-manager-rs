//! Optional Mod 2026 club artwork. The slot is independent of league and rank.
use super::{Cell, sk, usvg};
use crate::display::{Block, blocks_of};
use bmp_formats::vga::VgaImage;
use bmp_game::mod2026;
use std::{io::Read, sync::OnceLock};

pub(super) const SHEET: u8 = 232;
const COUNT: usize = 200;
const SIDE: usize = 38;

struct Crest {
    bytes: Vec<u8>,
    classic: OnceLock<Option<Vec<Block>>>,
}

fn load(path: &std::path::Path) -> Option<Vec<Option<Crest>>> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(path).ok()?).ok()?;
    let mut read = |name: &str| {
        let file = zip.by_name(name).ok()?;
        let mut bytes = vec![];
        const MAX: u64 = 2 << 20;
        file.take(MAX + 1).read_to_end(&mut bytes).ok()?;
        (bytes.len() as u64 <= MAX).then_some(bytes)
    };
    let info: serde_json::Value = serde_json::from_slice(&read("info.json")?).ok()?;
    if info["format"] != "bmp-crests" || info["version"] != 1 {
        return None;
    }
    let mut slots: Vec<Option<Crest>> = (0..COUNT).map(|_| None).collect();
    let mut remaining = 32usize << 20;
    for entry in info["clubs"].as_array()? {
        let id = usize::try_from(entry["id"].as_u64()?).ok()?;
        let slot = slots.get_mut(id)?;
        let name = entry["file"].as_str()?;
        if slot.is_some()
            || !(name == format!("clubs/{id:03}.svg") || name == format!("clubs/{id:03}.png"))
        {
            return None;
        }
        if let Some(bytes) = read(name) {
            remaining = remaining.checked_sub(bytes.len())?;
            *slot = Some(Crest {
                bytes,
                classic: OnceLock::new(),
            });
        }
    }
    Some(slots)
}

fn crest(slot: usize) -> Option<&'static Crest> {
    static PACK: OnceLock<Option<Vec<Option<Crest>>>> = OnceLock::new();
    PACK.get_or_init(|| {
        #[cfg(test)]
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../HD");
        #[cfg(not(test))]
        let dir = crate::assets::folder(&std::env::current_exe().ok()?)?;
        load(&dir.join("Wappen.zip"))
    })
    .as_ref()?
    .get(slot)?
    .as_ref()
}

fn fit(w: f32, h: f32, side: f32) -> sk::Transform {
    let k = side / w.max(h);
    sk::Transform::from_row(k, 0., 0., k, (side - w * k) * 0.5, (side - h * k) * 0.5)
}

impl Crest {
    fn render(&self, scale: usize) -> Option<sk::Pixmap> {
        let side = (SIDE * scale) as u32;
        let mut out = sk::Pixmap::new(side, side)?;
        out.fill(sk::Color::WHITE);
        if self.bytes.starts_with(b"\x89PNG") {
            let png = sk::Pixmap::decode_png(&self.bytes).ok()?;
            let transform = fit(png.width() as f32, png.height() as f32, side as f32);
            let paint = sk::PixmapPaint {
                quality: sk::FilterQuality::Bicubic,
                ..Default::default()
            };
            out.draw_pixmap(0, 0, png.as_ref(), &paint, transform, None);
        } else {
            // No external files or network resources in club artwork.
            let mut opts = usvg::Options::default();
            opts.image_href_resolver.resolve_string = Box::new(|_, _| None);
            let tree = usvg::Tree::from_data(&self.bytes, &opts).ok()?;
            let size = tree.size();
            resvg::render(
                &tree,
                fit(size.width(), size.height(), side as f32),
                &mut out.as_mut(),
            );
        }
        out.pixels()
            .iter()
            .any(|p| p.red().min(p.green()).min(p.blue()) < 245)
            .then_some(out)
    }

    fn classic(&self, low: &VgaImage) -> Option<Vec<Block>> {
        let image = self.render(2)?;
        // The mod PNGs share 1.PAL colours (including white at 29)
        // and the extended crest palette. Index 0 is transparent in blits.
        let reader = png::Decoder::new(mod2026::CRESTS[0].1).read_info().ok()?;
        let palette = reader.info().palette.as_deref()?.get(..128 * 3)?;
        let colours: Vec<_> = (1..32)
            .chain(64..128)
            .map(|i| (i as u8, &palette[i * 3..i * 3 + 3]))
            .collect();
        let pixels = image
            .pixels()
            .iter()
            .map(|p| {
                let rgb = [p.red(), p.green(), p.blue()];
                let (index, _) = colours
                    .iter()
                    .min_by_key(|(_, col)| {
                        (0..3)
                            .map(|i| (rgb[i] as i32 - col[i] as i32).pow(2))
                            .sum::<i32>()
                    })
                    .unwrap();
                *index
            })
            .collect();
        Some(blocks_of(
            &VgaImage {
                width: 76,
                height: 76,
                pixels,
            },
            low,
        ))
    }
}

pub(crate) fn layers(n: u16, low: &VgaImage) -> Option<(Vec<Cell>, Vec<Block>)> {
    let slot = match n {
        80..=143 => n - 80,
        300..=435 => n - 300 + 64,
        _ => return None,
    } as usize;
    let asset = crest(slot)?;
    // Preserve edited pictures and legacy data, even if the picture number matches.
    mod2026::hires_crest(n, low)?;
    let blocks = asset.classic.get_or_init(|| asset.classic(low)).clone()?;
    let art = (0..SIDE * SIDE)
        .map(|i| Cell {
            width: slot as u16,
            ..Cell::asset(SHEET, i % SIDE, i / SIDE)
        })
        .collect();
    Some((art, blocks))
}

// One scale per atlas. Discard old entries in batches to bound 4K memory use.
#[derive(Default)]
pub(super) struct Cache(std::collections::HashMap<usize, sk::Pixmap>);
impl Cache {
    pub(super) fn get(&mut self, slot: usize, scale: usize) -> Option<&sk::Pixmap> {
        if self.0.len() >= 32 && !self.0.contains_key(&slot) {
            self.0.clear();
        }
        Some(match self.0.entry(slot) {
            std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::hash_map::Entry::Vacant(e) => e.insert(crest(slot)?.render(scale)?),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scales_and_centres_on_white() {
        let asset = Crest {
            bytes: br#"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="2"><rect width="1" height="2" fill="red"/></svg>"#.to_vec(),
            classic: OnceLock::new(),
        };
        for scale in [2, 5, 9] {
            let pix = asset.render(scale).unwrap();
            let side = (SIDE * scale) as u32;
            assert_eq!((pix.width(), pix.height()), (side, side));
            for x in [0, side - 1] {
                assert_eq!(pix.pixel(x, side / 2).unwrap().green(), 255);
            }
            assert_eq!(pix.pixel(side / 2, side / 2).unwrap().green(), 0);
        }
        let low = mod2026::decode_crest(mod2026::CRESTS[0].1).unwrap();
        let classic = asset.classic(&low).unwrap();
        assert_eq!(classic[0], [29; 4]);
        assert_ne!(classic[19], [29; 4]);
    }

    #[test]
    fn reads_optional_pack() {
        use std::io::Write;
        let path = std::env::temp_dir().join(format!("bmp-test-crests-{}.zip", std::process::id()));
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        zip.start_file("info.json", Default::default()).unwrap();
        zip.write_all(
            br#"{"format":"bmp-crests","version":1,"clubs":[{"id":147,"file":"clubs/147.png"}]}"#,
        )
        .unwrap();
        zip.start_file("clubs/147.png", Default::default()).unwrap();
        let mut png = sk::Pixmap::new(8, 8).unwrap();
        png.fill(sk::Color::BLACK);
        zip.write_all(&png.encode_png().unwrap()).unwrap();
        drop(zip.finish().unwrap());
        drop(zip);
        let slots = load(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert!(slots[0].is_none());
        assert!(slots[147].as_ref().unwrap().render(3).is_some());
        assert!(load(&path).is_none());
    }

    #[test]
    #[ignore = "requires a complete local HD/Wappen.zip"]
    fn all_clubs() {
        let mut sheet = sk::Pixmap::new(10 * 114, 20 * 114).unwrap();
        for i in 0..COUNT {
            let (n, png) = if i < 64 {
                (80 + i as u16, mod2026::CRESTS[i].1)
            } else {
                (300 + i as u16 - 64, mod2026::FOREIGN_CRESTS[i - 64].1)
            };
            let mut low = mod2026::decode_crest(png).unwrap();
            let (cells, blocks) = layers(n, &low).unwrap_or_else(|| panic!("club {i}"));
            assert_eq!(cells[0].width as usize, i);
            assert_eq!(blocks.len(), 38 * 38);
            assert!(
                blocks
                    .iter()
                    .flatten()
                    .all(|v| (1..32).contains(v) || (64..128).contains(v))
            );
            if i == 14 {
                // Werder Bremen is narrow. Both margins must stay white.
                for row in blocks.chunks_exact(38) {
                    assert_eq!(row[0], [29; 4]);
                    assert_eq!(row[37], [29; 4]);
                }
            }
            low.pixels[0] ^= 1;
            assert!(layers(n, &low).is_none());
            let image = crest(i).unwrap().render(3).unwrap();
            assert!(image.pixels().iter().all(|p| p.alpha() == 255));
            sheet.draw_pixmap(
                (i % 10 * 114) as i32,
                (i / 10 * 114) as i32,
                image.as_ref(),
                &Default::default(),
                sk::Transform::identity(),
                None,
            );
        }
        if let Some(path) = std::env::var_os("BMP_CREST_QA") {
            sheet.save_png(path).unwrap();
        }
    }
}
