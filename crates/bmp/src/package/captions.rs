//! Repaint only the text rectangles of imported Classic sheets, in memory.
//! Positions are source pixels, before menu blits and display scaling.
use bmp_formats::font::{FontId, FontSet, encode_cp437, map_char};
use bmp_i18n::text_str;

pub(super) fn paint(n: u16, stride: usize, pixels: &mut [u8], fonts: &FontSet) {
    let mut label = |[x, y, w, h]: [usize; 4], text: &str, fg: u8, bg: u8| {
        if text.is_empty() || x + w > stride || (y + h) * stride > pixels.len() {
            return;
        }
        let font = fonts.get(if h <= 6 { FontId::Micro4 } else { FontId::Flow });
        let mut cols = Vec::new();
        for c in encode_cp437(text) {
            let g = &font.glyphs[map_char(c) as usize];
            for i in 0..g.width as usize {
                cols.push(
                    (0..font.height as usize)
                        .fold(0u16, |mask, j| mask | ((g.pixel(i, j) as u16) << j)),
                );
            }
        }
        let mask = cols.iter().fold(0u16, |a, b| a | *b);
        if mask == 0 {
            return;
        }
        let top = mask.trailing_zeros() as usize;
        let height = 16 - mask.leading_zeros() as usize - top;
        let width = (cols.len() * h / height).min(w).max(1);
        for j in 0..h {
            let row = &mut pixels[(y + j) * stride + x..][..w];
            row.fill(bg);
            for i in 0..width {
                let src = (2 * i + 1) * cols.len() / (2 * width);
                if cols[src] & (1 << (top + (2 * j + 1) * height / (2 * h))) != 0 {
                    row[(w - width) / 2 + i] = fg;
                }
            }
        }
    };
    match n {
        3 => {
            for (i, &key) in crate::hd::office_art::LABELS.iter().enumerate() {
                let shown = super::profile::icon(i)
                    .unwrap_or_else(|| bmp_i18n::tr_str("bmp::hd::office_art", key));
                if shown == key {
                    continue;
                }
                let x = i % 6 * 33;
                let y = i / 6 * 24;
                match i {
                    35 => {
                        for (line, s) in shown.lines().take(2).enumerate() {
                            label([x, y + 2 + 7 * line, 32, 6], s, 11, 8);
                        }
                    }
                    33 => label([x, y + 15, 32, 7], shown, 29, 8),
                    36 => label([x, y + 9, 32, 6], shown, 11, 8),
                    38 => label([x, y + 8, 14, 6], shown, 29, 8),
                    27..=30 | 43 => {
                        for (line, s) in shown.lines().take(2).enumerate() {
                            label([x, y + 12 + line * 5, 32, 5], s, 29, 8);
                        }
                    }
                    12..=20 | 42..=45 => {
                        label([x, y + 16, 32, 6], &shown.replace('\n', " "), 29, 8)
                    }
                    _ => {}
                }
            }
        }
        8 => {
            let foul = bmp_i18n::tr_str("match.image", "Foul!");
            if foul != "Foul!" {
                label([82, 102, 40, 15], foul, 18, 8);
            }
            label(
                [125, 104, 37, 35],
                bmp_i18n::tr_str("match.image", "TOR!"),
                1,
                0,
            );
        }
        31 => {
            for (x, y) in [(5, 67), (53, 51)] {
                label([x, y, 38, 8], text_str!("NEIN"), 11, 4);
            }
        }
        33 => {
            let (slow, fast) = match bmp_i18n::language() {
                "en" => ("S", "F"),
                "it" => ("L", "V"),
                _ => ("L", "S"),
            };
            label([3, 7, 6, 6], slow, 1, 6);
            label([91, 7, 7, 6], fast, 1, 6);
            for i in 0..4 {
                label(
                    [103 + i * 24, 5, 18, 8],
                    if i % 2 == 0 {
                        text_str!("AN")
                    } else {
                        text_str!("AUS")
                    },
                    if i < 2 { 3 } else { 19 },
                    6,
                );
            }
        }
        37 => {
            label([9, 8, 32, 5], text_str!("EINSATZ"), 29, 5);
            label([9, 62, 32, 5], text_str!("JUGEND"), 29, 5);
        }
        38 => {
            label([3, 84, 50, 6], text_str!("Zuschauer"), 1, 12);
            for (i, key) in [
                "Gelbe Karten",
                "Rote Karten",
                "Verletzt",
                "Spieler",
                "Chancen",
            ]
            .iter()
            .enumerate()
            {
                label(
                    [60, 78 + i * 7, 57, 6],
                    bmp_i18n::tr_str("bmp::hd::facilities", key),
                    1,
                    12,
                );
            }
        }
        44 => {
            label([57, 0, 180, 19], text_str!("Sportnachrichten"), 12, 15);
            label([57, 19, 180, 10], text_str!("Fu~ball"), 12, 15);
        }
        45 => {
            let key = "BUNDESLIGA MANAGER   /   HIGHSCORES";
            let title = bmp_i18n::tr_str("bmp::hd::facilities", key);
            if title != key {
                label([78, 15, 168, 8], title, 29, 4);
            }
        }
        46 => {
            for (y, key) in [(114, "EINNAHMEN"), (174, "AUSGABEN")] {
                label(
                    [175, y, 76, 9],
                    bmp_i18n::tr_str("bmp::hd::facilities", key),
                    11,
                    4,
                );
            }
            for (y, key) in [
                (128, "Trikotwerbung"),
                (142, "Bandenwerbung"),
                (156, "TV-]bertragung"),
                (186, "Werbeausgaben"),
                (211, "Summe"),
            ] {
                label(
                    [118, y, if y == 211 { 39 } else { 99 }, 9],
                    bmp_i18n::tr_str("bmp::hd::facilities", key),
                    11,
                    4,
                );
            }
        }
        _ => {}
    }
}
