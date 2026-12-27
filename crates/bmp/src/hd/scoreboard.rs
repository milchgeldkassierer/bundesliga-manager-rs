//! PIC 38. All geometry uses logical coordinates, including the two padding
//! columns read by the DOS panel blit. The score blits read 11x15 at stride 14.
use super::sk;

const DIM: u32 = 0x303050;
const LIGHT: u32 = 0x8181a1;
const LIT: u32 = 0xa1a1c2;
const CORNER: u32 = 0x616181;

// Six lamps per row, most significant bit on the left.
const DIGITS: [[u8; 8]; 10] = [
    [30, 51, 51, 51, 51, 51, 51, 30],
    [12, 28, 12, 12, 12, 12, 12, 12],
    [30, 51, 3, 30, 48, 48, 48, 63],
    [30, 51, 3, 14, 3, 3, 51, 30],
    [48, 48, 54, 54, 54, 63, 6, 6],
    [63, 48, 48, 62, 3, 3, 51, 30],
    [30, 51, 48, 62, 51, 51, 51, 30],
    [63, 3, 3, 3, 6, 12, 24, 48],
    [30, 51, 51, 30, 51, 51, 51, 30],
    [30, 51, 51, 31, 3, 3, 51, 30],
];

pub(super) fn render(scale: u32) -> sk::Pixmap {
    let mut image = sk::Pixmap::new(155 * scale, 129 * scale).unwrap();
    image.fill(sk::Color::BLACK);
    let transform = sk::Transform::from_scale(scale as f32, scale as f32);
    let mut paint = sk::Paint {
        anti_alias: false,
        ..Default::default()
    };
    let mut rect = |x: u32, y: u32, w: u32, h: u32, rgb: u32| {
        paint.set_color_rgba8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255);
        image.fill_rect(
            sk::Rect::from_xywh(x as f32, y as f32, w as f32, h as f32).unwrap(),
            &paint,
            transform,
            None,
        );
    };
    for (x, y, w, h, fill) in [
        (0, 0, 153, 76, 0),
        (0, 76, 55, 38, 0x506110),
        (55, 76, 98, 38, 0x506110),
        (18, 34, 40, 40, 0),
        (97, 34, 40, 40, 0),
        (5, 92, 45, 10, 0),
    ] {
        let (top, bottom, tl, br) = match y {
            34 => (LIGHT, 0x505071, LIT, 0x505071),
            92 => (0x404061, LIGHT, DIM, LIT),
            _ => (LIGHT, DIM, if x == 55 { LIGHT } else { LIT }, DIM),
        };
        rect(x, y, w, h, bottom);
        rect(x, y, w - 1, h - 1, top);
        rect(x + 1, y + 1, w - 2, h - 2, fill);
        rect(x, y, 1, 1, tl);
        rect(x + w - 1, y, 1, 1, CORNER);
        rect(x, y + h - 1, 1, 1, CORNER);
        rect(x + w - 1, y + h - 1, 1, 1, br);
    }
    for y in (2..75).step_by(2) {
        for x in (1..152).step_by(2) {
            if (34..74).contains(&y) && ((18..58).contains(&x) || (97..137).contains(&x)) {
                continue;
            }
            // The column beside the home crest is offset by one row.
            let offset = u32::from(x == 17 && y >= 34);
            if y + offset >= 75 {
                continue;
            }
            let on = matches!((x, y), (75 | 77 | 79, 10) | (77, 20 | 24));
            rect(x, y + offset, 1, 1, if on { LIT } else { DIM });
        }
    }
    for (digit, rows) in DIGITS.iter().enumerate() {
        for (row, bits) in rows.iter().enumerate() {
            for col in 0..6 {
                let on = bits & (32 >> col) != 0;
                rect(
                    digit as u32 * 14 + col * 2,
                    114 + row as u32 * 2,
                    1,
                    1,
                    if on { LIT } else { DIM },
                );
            }
        }
    }
    image
}

#[test]
fn matches_reference_board() {
    // CRC of the unpadded RGBA reference, including every score glyph.
    for scale in [1, 5, 9] {
        let image = render(scale);
        let mut crc = crc32fast::Hasher::new();
        for row in image
            .data()
            .chunks_exact(155 * scale as usize * 4)
            .step_by(scale as usize)
        {
            for pixel in row.chunks_exact(4).step_by(scale as usize).take(153) {
                crc.update(pixel);
            }
        }
        assert_eq!(crc.finalize(), 0x9371f23e);
    }
}
