//! The newspaper chooses the same PIC as Classic. Decode just the current
//! photograph at display size instead of keeping 30 full-size buffers alive.
use super::{Cell, office_art::paint, sk::Pixmap};

const SOURCES: [&str; 8] = [
    "press-0.webp",
    "press-1.webp",
    "press-2.webp",
    "press-3.webp",
    "press-4.webp",
    "press-5.webp",
    "press-6.webp",
    "press-7.webp",
];

// Original PIC 200..229 have different aspect ratios. Assign portraits,
// landscapes and square photos by subject and framing, in PIC order.
const MOTIFS: [usize; 30] = [
    0, 1, 2, 3, 6, 9, 12, 10, 5, 13, 16, 17, 19, 28, 7, 21, 29, 18, 30, 22, 15, 23, 4, 24, 27, 25,
    8, 20, 14, 11,
];

pub(super) struct Photo {
    id: u16,
    image: Pixmap,
}

pub(super) fn photo(cache: &mut Option<Photo>, cell: Cell, scale: u32) -> &Pixmap {
    let w = u32::from(cell.width) * scale;
    let h = u32::from(cell.height) * scale;
    let id = if cell.sheet == super::MOD_PHOTO {
        1000 + u16::from(cell.background)
    } else {
        u16::from(cell.sheet)
    };
    if cache
        .as_ref()
        .is_none_or(|p| p.id != id || p.image.width() != w || p.image.height() != h)
    {
        if let Some(photo) = bmp_game::news_photos::own_photo(id) {
            let (sw, sh) = (u32::from(photo.width), u32::from(photo.height));
            let mut src = Pixmap::new(sw, sh).unwrap();
            for (p, &index) in src
                .data_mut()
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(&photo.pixels)
            {
                let grey = (index.reverse_bits() >> 4) * 17;
                p.copy_from_slice(&[grey, grey, grey, 255]);
            }
            let mut image = Pixmap::new(w, h).unwrap();
            paint(&mut image, &src, [0, 0, sw, sh], [0, 0, w, h]);
            return &cache.insert(Photo { id, image }).image;
        }
        let motif = MOTIFS[usize::from(cell.sheet - 200)];
        let source = crate::assets::image(SOURCES[motif / 4]);
        let (sw, sh) = (source.width() / 2, source.height() / 2);
        // Keep clear of the seam. Fit by cropping, never by stretching.
        let (cw, ch) = (sw - 8, sh - 8);
        let (cw, ch) = (cw.min(ch * w / h), ch.min(cw * h / w));
        let x = motif as u32 % 2 * sw + (sw - cw) / 2;
        let margin = match motif {
            11 | 12 => 4, // Raised hands and throw-in
            _ => (sh - ch) / 2,
        };
        let y = motif as u32 / 2 % 2 * sh + margin;
        let mut image = Pixmap::new(w, h).unwrap();
        paint(&mut image, &source, [x, y, cw, ch], [0, 0, w, h]);
        for p in image.data_mut().as_chunks_mut::<4>().0 {
            let grey = ((77 * u32::from(p[0]) + 150 * u32::from(p[1]) + 29 * u32::from(p[2]) + 128)
                >> 8) as u8;
            p[..3].fill(grey);
        }
        *cache = Some(Photo { id, image });
    }
    &cache.as_ref().unwrap().image
}

#[test]
fn release_photos_preserve_the_news_palette() {
    let mut cache = None;
    for id in 1001..=1190 {
        let src = bmp_game::news_photos::own_photo(id).unwrap();
        let cell = Cell::press_photo(id, 0, 0, src.width as i16, src.height as i16);
        let img = photo(&mut cache, cell, 3);
        assert_eq!(
            (img.width(), img.height()),
            (src.width as u32 * 3, src.height as u32 * 3)
        );
        assert!(
            img.pixels()
                .iter()
                .all(|p| p.red() == p.green() && p.red() == p.blue() && p.alpha() == 255)
        );
        assert_eq!(cache.as_ref().unwrap().id, id);
    }
}

#[test]
fn all_news_photos() {
    use std::{collections::HashSet, path::PathBuf};
    let Some(data) = bmp_formats::data_dir() else {
        return;
    };
    let dir = std::env::var_os("BMP_EXPORT_NEWS").map(PathBuf::from);
    if let Some(path) = &dir {
        std::fs::create_dir_all(path).unwrap();
    }
    let mut ids = HashSet::new();
    let mut cache = None;
    let mut gallery = Pixmap::new(6 * 215, 5 * 216).unwrap();
    gallery.fill(super::sk::Color::from_rgba8(240, 240, 240, 255));
    for n in 200..=229 {
        let pic =
            bmp_formats::vga::parse(&std::fs::read(data.join(format!("PIC/{n}.VGA"))).unwrap())
                .unwrap();
        let cells = super::sprite(n, pic.width, pic.height);
        let i = u32::from(n - 200);
        assert!(ids.insert(MOTIFS[i as usize]));
        assert!(cells.iter().all(|c| u16::from(c.sheet) == n));
        let image = photo(&mut cache, cells[0], 6);
        assert_eq!(
            (image.width(), image.height()),
            (u32::from(pic.width) * 6, u32::from(pic.height) * 6)
        );
        assert!(
            image
                .pixels()
                .iter()
                .all(|p| p.red() == p.green() && p.red() == p.blue() && p.alpha() == 255)
        );
        if let Some(path) = &dir {
            image.save_png(path.join(format!("{n}.png"))).unwrap();
            let (w, h) = (image.width() / 3, image.height() / 3);
            paint(
                &mut gallery,
                image,
                [0, 0, image.width(), image.height()],
                [
                    i % 6 * 215 + (215 - w) / 2,
                    i / 6 * 216 + (216 - h) / 2,
                    w,
                    h,
                ],
            );
        }
    }
    if let Some(path) = &dir {
        gallery.save_png(path.join("Uebersicht.png")).unwrap();
    }
}
