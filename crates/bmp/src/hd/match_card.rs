//! Full-screen competition artwork. The original bitmap and its timing stay intact.
use super::{
    Cell,
    facilities::{label, trophy},
    office_art::paint,
    sk,
};
use crate::host::Host;
pub(super) const SHEET: u8 = 233;

pub(super) struct Card {
    mask: u8,
    caption: String,
    heading: Option<(String, String)>,
    cache: Option<sk::Pixmap>,
    sides: Option<sk::Pixmap>,
    width: u32,
}

pub(crate) fn show(host: &mut Host, mask: u8, caption: &[u8], heading: Option<(&[u8], &[u8])>) {
    if !host.mod2026 || !host.hd.available {
        return;
    }
    let decode = |s: &[u8]| bmp_formats::font::decode_cp437(s).to_uppercase();
    host.hd.card = Some(Card {
        mask,
        caption: decode(caption),
        heading: heading.map(|(club, wins)| (decode(club), decode(wins))),
        cache: None,
        sides: None,
        width: 0,
    });
    host.hd.last = None;
    let screen = host.screen();
    host.g.hd_region(screen, [0, 0, 320, 240], |x, y| {
        Cell::asset(SHEET, x as usize, y as usize)
    });
}

impl Card {
    pub(super) fn image(&mut self, s: u32, width: u32) -> &sk::Pixmap {
        if self.width != width || self.cache.as_ref().is_none_or(|img| img.width() != 320 * s) {
            self.width = width;
            self.sides = None;
            self.cache = Some(self.draw(s, None));
        }
        self.cache.as_ref().unwrap()
    }
    // Continue the light beams at their real angle beyond the original
    // picture. Cache only the two extra strips, keeping lettering unscaled.
    pub(super) fn sides(&mut self, s: u32, width: u32) -> &sk::Pixmap {
        if self.sides.as_ref().is_none_or(|img| img.width() != width) {
            self.sides = Some(self.draw(s, Some(width)));
        }
        self.sides.as_ref().unwrap()
    }
    fn draw(&self, s: u32, sides: Option<u32>) -> sk::Pixmap {
        let w = sides.unwrap_or(320 * s);
        let mut img = sk::Pixmap::new(w, 240 * s).unwrap();
        let count = self.mask.count_ones();
        let style = crate::package::style();
        let rgb = |[r, g, b]: [u8; 3]| u32::from_be_bytes([0, r, g, b]);
        let (base, glow, accent) = match self.mask {
            0 | 1 if style.is_some() => (
                style.unwrap().league_background.unwrap_or([16, 19, 30]),
                style.unwrap().league_glow.unwrap_or([160, 126, 78]),
                rgb(style.unwrap().league_accent),
            ),
            2 if style.is_some() => {
                let p = style.unwrap();
                (p.cup_background, p.cup_glow, rgb(p.cup_accent))
            }
            0 | 1 => ([16, 19, 30], [160, 126, 78], 0xffcf61),
            2 => ([1, 29, 25], [7, 124, 80], 0xffd77e),
            8 => ([2, 17, 17], [0, 142, 66], 0x40f77b),
            16 => ([18, 12, 16], [176, 61, 4], 0xff7926),
            _ => ([5, 12, 53], [28, 75, 212], 0x81dfff),
        };
        let sf = s as f32;
        let (cy, h) = if self.heading.is_some() {
            (120, 126)
        } else if count == 3 {
            (106, 122)
        } else {
            (100, 154)
        };
        let extend = style.is_some_and(|p| p.flag_extend_edges);
        let flag_width = if extend { 320 * s } else { self.width };
        let flag = if self.mask <= 1 {
            crate::package::flag(flag_width, 240 * s)
        } else {
            None
        };
        let left = if self.width > 320 * s {
            super::wide::side_width(s)
        } else {
            0
        };
        for (i, p) in img.pixels_mut().iter_mut().enumerate() {
            let col = i as u32 % w;
            let x = match sides {
                Some(_) if col < super::wide::side_width(s) => {
                    col as f32 - super::wide::side_width(s) as f32
                }
                Some(_) => (320 * s + col - super::wide::side_width(s)) as f32,
                None => col as f32,
            } / sf;
            let y = (i as u32 / w) as f32 / sf;
            let dx = x - 160.;
            let dy = y - cy as f32;
            let dist = dx * dx + dy * dy;
            let light = (1. - dist / 33000.).max(0.);
            let beam = ((dx.abs() - 0.67 * dy).rem_euclid(73.) / 73.).powi(3);
            let tint = if let Some(flag) = &flag {
                let x = match sides {
                    None => col + left,
                    Some(_) if col < left => col,
                    Some(_) => col + 320 * s,
                };
                // Keep coats of arms and crosses at their native aspect ratio.
                let x = if extend { x.saturating_sub(left).min(flag_width - 1) } else { x };
                let pixel = flag.pixels()[((i as u32 / w) * flag_width + x) as usize];
                let mix = |c: u8, b: u8| {
                    c.saturating_add(((255 - pixel.alpha() as u16) * b as u16 / 255) as u8)
                };
                [
                    mix(pixel.red(), base[0]),
                    mix(pixel.green(), base[1]),
                    mix(pixel.blue(), base[2]),
                ]
            } else if self.mask <= 1 {
                if let Some(p) = style {
                    p.stripes[(y as usize / 80).min(2)]
                } else if y < 80. {
                    [14, 17, 25]
                } else if y < 160. {
                    [151, 16, 30]
                } else {
                    [228, 156, 15]
                }
            } else {
                base
            };
            let shade = if count == 0 {
                0.0
            } else if y >= 190. {
                0.08
            } else {
                light * light * 0.88 + beam * 0.075
            };
            let mut rgb = [0; 3];
            for j in 0..3 {
                let b = if count > 0 && y >= 190. {
                    base[j]
                } else {
                    tint[j]
                };
                rgb[j] = (b as f32 * (1. - shade) + glow[j] as f32 * shade) as u8;
            }
            if flag.is_some() && self.heading.is_some() && y < 54. {
                let fade = ((54. - y) / 10.).clamp(0., 1.) * 0.83;
                for j in 0..3 {
                    rgb[j] = (rgb[j] as f32 * (1.-fade) + base[j] as f32 * fade) as u8;
                }
            }
            *p = sk::PremultipliedColorU8::from_rgba(rgb[0], rgb[1], rgb[2], 255).unwrap();
        }
        if sides.is_some() {
            if count != 0 {
                let mut line = sk::Paint::default();
                line.set_color_rgba8((accent >> 16) as u8, (accent >> 8) as u8, accent as u8, 255);
                img.fill_rect(
                    sk::Rect::from_xywh(0., 190. * sf, w as f32, sf).unwrap(),
                    &line,
                    Default::default(),
                    None,
                );
            }
            return img;
        }
        if count == 0 {
            let title_y = crate::package::league_title_y() as f32;
            if flag.is_some() {
                let mut band = sk::Paint::default();
                band.set_color_rgba8(base[0], base[1], base[2], 226);
                let width = (self.caption.chars().count() as f32 * 17. + 24.).min(314.);
                img.fill_rect(
                    sk::Rect::from_xywh(
                        (160. - width / 2.) * sf,
                        (title_y - 17.) * sf,
                        width * sf,
                        34. * sf,
                    )
                    .unwrap(),
                    &band,
                    Default::default(),
                    None,
                );
            }
            label(
                &mut img,
                &self.caption,
                [
                    160.,
                    title_y,
                    (self.caption.chars().count() as f32 * 17.).min(290.),
                    18.,
                ],
                0xffffff,
                s,
            );
            return img;
        }
        let mut line = sk::Paint::default();
        line.set_color_rgba8((accent >> 16) as u8, (accent >> 8) as u8, accent as u8, 255);
        for (y, width) in [(190., 320.), (233., 26.)] {
            img.fill_rect(
                sk::Rect::from_xywh((160. - width / 2.) * sf, y * sf, width * sf, sf).unwrap(),
                &line,
                Default::default(),
                None,
            );
        }
        for (i, index) in (0..5).filter(|k| self.mask & (1 << k) != 0).enumerate() {
            let art = trophy(index);
            let area = [0, 0, art.width(), art.height()];
            let w = (h * s * area[2] + area[3] / 2) / area[3];
            let cx = (2 * i as u32 + 1) * 160 * s / count;
            paint(
                &mut img,
                &art,
                area,
                [cx - w / 2, (cy - h / 2) * s, w, h * s],
            );
        }
        if let Some((club, wins)) = &self.heading {
            label(
                &mut img,
                club,
                [
                    160.,
                    21.,
                    (club.chars().count() as f32 * 13.).min(290.),
                    14.,
                ],
                0xffffff,
                s,
            );
            label(
                &mut img,
                wins,
                [160., 41., (wins.chars().count() as f32 * 8.).min(280.), 9.],
                accent,
                s,
            );
        }
        label(
            &mut img,
            &self.caption,
            [
                160.,
                211.,
                (self.caption.chars().count() as f32 * 14.).min(292.),
                15.,
            ],
            0xffffff,
            s,
        );
        img
    }
}

/// Render the same center and side strips for the editor's isolated preview.
pub(crate) fn preview(mask: u8, caption: String, wide: bool, path: &std::path::Path) -> std::io::Result<()> {
    let width = if wide {1280} else {960};
    let mut card = Card {mask, caption, heading: None, cache: None, sides: None, width: 0};
    let mut out = sk::Pixmap::new(width, 720).unwrap();
    let left = (width - 960) / 2;
    let center = card.image(3, width);
    for y in 0..720 {
        let i = (y * width + left) as usize;
        out.pixels_mut()[i..i + 960].copy_from_slice(
            &center.pixels()[y as usize * 960..(y as usize + 1) * 960],
        );
    }
    if left > 0 {
        let sides = card.sides(3, left * 2);
        for y in 0..720usize {
            for x in 0..320 {
                out.pixels_mut()[y * 1280 + x + if x >= 160 { 960 } else { 0 }] =
                    sides.pixels()[y * 320 + x];
            }
        }
    }
    let rgb: Vec<_> = out.data().chunks_exact(4).flat_map(|p| p[..3].iter().copied()).collect();
    crate::video::write_rgb_png(path,width,720,&rgb)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn competition_cards() {
        assert_ne!(SHEET, super::super::crests::SHEET);
        let mut unique = std::collections::HashSet::new();
        for (mask, caption) in [
            (0, "RELEGATION"),
            (0, "LIGASPIEL"),
            (1, "DEUTSCHE MEISTERSCHAFT"),
            (2, "DFB-POKAL"),
            (4, "EUROPAPOKAL"),
            (8, "EUROPAPOKAL"),
            (16, "EUROPAPOKAL"),
            (28, "EUROPAPOKAL"),
        ] {
            let mut card = Card {
                mask,
                caption: caption.into(),
                heading: None,
                cache: None,
                sides: None,
                width: 0,
            };
            let img = card.image(2, 640);
            assert!(unique.insert(img.data().to_vec()));
            if mask == 0 {
                for (y, row) in img.pixels().chunks_exact(640).enumerate() {
                    let bg = img.pixels()[(y / 160) * 160 * 640];
                    for (x, p) in row.iter().enumerate() {
                        if !(214..266).contains(&y) || !(120..520).contains(&x) {
                            assert_eq!(*p, bg);
                        }
                    }
                }
            }
            if let Some(dir) = std::env::var_os("BMP_CARD_EXPORT") {
                let rgb: Vec<_> = img
                    .data()
                    .chunks_exact(4)
                    .flat_map(|p| p[..3].iter().copied())
                    .collect();
                crate::video::write_rgb_png(
                    &std::path::Path::new(&dir).join(format!("cup{mask}-{caption}.png")),
                    640,
                    480,
                    &rgb,
                )
                .unwrap();
            }
            card.cache = None;
            card.heading = Some(("SV WERDER BREMEN".into(), "GEWINNT DIE".into()));
            assert_eq!(card.image(1, 320).width(), 320);
        }
    }

    // Run once per package in its own process. The package loader owns global resources.
    #[test]
    #[ignore]
    fn package_cards() {
        let root = std::path::PathBuf::from(std::env::var_os("BMP_CARD_ROOT").unwrap());
        let id = std::env::var("BMP_CARD_ID").unwrap();
        let dir = std::path::PathBuf::from(std::env::var_os("BMP_CARD_EXPORT").unwrap());
        crate::package::command(&root, "poc-check", std::slice::from_ref(&id)).unwrap();
        for n in [36, 50, 51, 52, 53, 54] {
            let image = crate::package::picture(n).unwrap();
            assert!(image.pixels.iter().any(|&p| p != image.pixels[0]));
        }
        let cup = bmp_formats::font::decode_cp437(crate::package::profile::cup(b"DFB-POKAL"));
        let league = bmp_formats::font::decode_cp437(
            &crate::package::profile::active().unwrap().leagues[0].name,
        );
        for (mask, lang, caption) in [
            (0, "", "LIGASPIEL"),
            (0, "-en", "LEAGUE MATCH"),
            (0, "-it", "PARTITA DI CAMPIONATO"),
            (1, "", league.as_str()),
            (2, "", cup.as_str()),
            (28, "", "EUROPAPOKAL"),
        ] {
            let mut card = Card {
                mask,
                caption: caption.to_uppercase(),
                heading: None,
                cache: None,
                sides: None,
                width: 0,
            };
            for width in [960, 1280] {
                let mut out = sk::Pixmap::new(width, 720).unwrap();
                let left = (width - 960) / 2;
                let center = card.image(3, width);
                for y in 0..720 {
                    let i = (y * width + left) as usize;
                    out.pixels_mut()[i..i + 960].copy_from_slice(
                        &center.pixels()[y as usize * 960..(y as usize + 1) * 960],
                    );
                }
                if left > 0 {
                    let sides = card.sides(3, left * 2);
                    for y in 0..720usize {
                        for x in 0..320 {
                            out.pixels_mut()[y * 1280 + x + if x >= 160 { 960 } else { 0 }] =
                                sides.pixels()[y * 320 + x];
                        }
                    }
                }
                if width == 1280 && mask == 0 && crate::package::style().unwrap().flag_extend_edges {
                    let normal = card.image(3, 960);
                    for y in 0..720 {
                        let row = &out.pixels()[y*1280..(y+1)*1280];
                        assert_eq!(&row[160..1120], &normal.pixels()[y*960..(y+1)*960]);
                        assert_eq!(row[159], row[160]);
                        assert_eq!(row[1119], row[1120]);
                    }
                }
                out.save_png(dir.join(format!("{id}-{mask}{lang}-{width}.png")))
                    .unwrap();
            }
        }
    }
}
