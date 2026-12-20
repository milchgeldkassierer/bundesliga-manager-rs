//! Full-screen competition artwork. The original bitmap and its timing stay intact.
use super::{
    Cell,
    facilities::{AREAS, cup_art, label},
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
    });
    host.hd.last = None;
    let screen = host.screen();
    host.g.hd_region(screen, [0, 0, 320, 240], |x, y| {
        Cell::asset(SHEET, x as usize, y as usize)
    });
}

impl Card {
    pub(super) fn image(&mut self, s: u32) -> &sk::Pixmap {
        if self.cache.as_ref().is_none_or(|img| img.width() != 320 * s) {
            self.cache = Some(self.draw(s));
        }
        self.cache.as_ref().unwrap()
    }
    fn draw(&self, s: u32) -> sk::Pixmap {
        let mut img = sk::Pixmap::new(320 * s, 240 * s).unwrap();
        let count = self.mask.count_ones();
        let (base, glow, accent) = match self.mask {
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
        for (i, p) in img.pixels_mut().iter_mut().enumerate() {
            let x = (i as u32 % (320 * s)) as f32 / sf;
            let y = (i as u32 / (320 * s)) as f32 / sf;
            let dx = x - 160.;
            let dy = y - cy as f32;
            let dist = dx * dx + dy * dy;
            let light = (1. - dist / 33000.).max(0.);
            let beam = ((dx.abs() - 0.67 * dy).rem_euclid(73.) / 73.).powi(3);
            let tint = if self.mask <= 1 {
                if y < 80. {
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
            *p = sk::PremultipliedColorU8::from_rgba(rgb[0], rgb[1], rgb[2], 255).unwrap();
        }
        if count == 0 {
            label(
                &mut img,
                &self.caption,
                [
                    160.,
                    120.,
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
        let art = cup_art();
        for (i, area) in AREAS
            .into_iter()
            .enumerate()
            .filter(|(k, _)| self.mask & (1 << k) != 0)
            .map(|(_, a)| a)
            .enumerate()
        {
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
            };
            let img = card.image(2);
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
            assert_eq!(card.image(1).width(), 320);
        }
    }
}
