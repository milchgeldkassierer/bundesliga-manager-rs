//! Final venues are pixel-art interpretations in the existing 1280-wide panorama.
//! All construction ends above the advertising boards and the original goal line.
use super::*;
use Competition::*;
const INK: Col = [15, 25, 46];
const LIGHT: Col = [211, 227, 234];
impl Venue {
    pub fn arena(self) -> Option<&'static str> {
        if !self.final_match || self.generic_stands {
            return None;
        }
        Some(match self.competition {
            Dfb => "F  Berlin · Olympiastadion",
            Champions => "F  London · Wembley",
            Europa => "F  Sevilla",
            Conference => "F  Prag",
            Liga => return None,
        })
    }
}
pub(super) fn seat(v: Venue) -> Option<Col> {
    v.arena()?;
    Some(match v.competition {
        Dfb => [75, 117, 166],
        Champions => [133, 51, 70],
        Europa => [179, 49, 49],
        Conference => [104, 55, 72],
        Liga => unreachable!(),
    })
}
fn lamps(d: &mut Canvas, x: i32, y: i32, w: i32, night: bool) {
    d.rect(x - 2, y - 2, w + 4, 10, INK);
    for j in (0..w).step_by(5) {
        for h in [0, 4] {
            d.rect(
                x + j,
                y + h,
                4,
                3,
                if night {
                    [247, 253, 255]
                } else {
                    [131, 155, 175]
                },
            );
        }
    }
}
pub(super) fn berlin(d: &mut Canvas, night: bool) {
    for x in (0..1280).step_by(64) {
        d.rect(x, 0, 62, 20, [131, 149, 165]);
        d.line((x, 0), (x + 18, 20), LIGHT);
        d.line((x + 1, 0), (x + 19, 20), LIGHT);
        d.rect(x + 27, 0, 3, 23, [54, 76, 103]);
        d.rect(x, 18, 64, 3, LIGHT);
        d.rect(x, 24, 64, 2, [116, 148, 174]);
        lamps(d, x + 6, 21, 45, night);
    }
    // Suspended pale blue fascia and the blue athletics track.
    d.rect(0, 51, 1280, 16, [42, 64, 93]);
    for x in (0..1280).step_by(32) {
        d.rect(x, 52, 30, 7, [121, 152, 179]);
        d.rect(x, 60, 30, 2, LIGHT);
        d.rect(x, 63, 30, 2, [68, 109, 166]);
    }
    d.rect(0, 126, 1280, 16, [29, 82, 168]);
    for x in 0i32..1280 {
        let lift = ((x - 640).abs() - 430).max(0).pow(2) / 6800;
        for y in [129, 134, 139, 144] {
            d.put(x, y - lift, [157, 205, 248]);
        }
        if (x + lift * 3) % 83 == 0 {
            d.rect(x, 130 - lift, 2, 4, LIGHT);
        }
    }
}
pub(super) fn wembley(d: &mut Canvas, night: bool) {
    let arc = |x: i32| 2 + (x - 640).pow(2) / 15100;
    for x in (0..1280).step_by(32) {
        d.line((x, arc(x) + 4), (x + 21, 31), [108, 138, 169]);
        d.line((x, arc(x) + 4), (x - 22, 31), [83, 111, 144]);
        d.line((x, arc(x) + 1), (x + 16, arc(x + 16) + 5), LIGHT);
        d.line((x + 16, arc(x + 16) + 5), (x + 32, arc(x + 32) + 1), LIGHT);
    }
    for x in 0..1280 {
        let y = arc(x);
        d.rect(x, y, 1, 2, [233, 240, 246]);
        d.rect(x, y + 5, 1, 2, [158, 188, 216]);
    }
    d.rect(0, 28, 1280, 5, [164, 191, 217]);
    for x in (0..1280).step_by(80) {
        lamps(d, x + 5, 28, 65, night);
    }
    // Royal boxes with lit windows and two sweeping LED ribbons.
    for x in (0..1280).step_by(16) {
        d.rect(x, 51, 15, 12, [41, 59, 94]);
        d.rect(x, 52, 14, 2, if night { [244, 193, 113] } else { LIGHT });
        d.line((x + 2, 59), (x + 6, 55), [106, 147, 178]);
        d.rect(x + 9, 57, 3, 5, INK);
    }
    for y in [64, 128] {
        d.rect(0, y, 1280, 7, [33, 54, 143]);
        for x in 0i32..1280 {
            let u = (x % 120 - 60).abs();
            d.put(x, y + u / 11, [120, 193, 252]);
            d.put(x, y + 5 - u / 11, [84, 125, 236]);
        }
        d.rect(0, y + 6, 1280, 1, [144, 210, 254]);
    }
}
pub(super) fn sevilla(d: &mut Canvas, night: bool) {
    // Sawtooth canopy, concrete rakers and red-and-white deck edges.
    for x in (0..1280).step_by(98) {
        for j in 0..98 {
            let h = 8 + (j - 49i32).abs() / 3;
            d.rect(x + j, 0, 1, h, [137, 39, 45]);
            d.rect(x + j, h, 1, 3, [230, 194, 163]);
        }
        d.rect(x - 2, 20, 5, 29, [136, 76, 72]);
        lamps(d, x + 25, 19, 45, night);
    }
    for y in [50, 127] {
        d.rect(0, y, 1280, 13, [155, 34, 41]);
        d.rect(0, y, 1280, 2, [255, 210, 171]);
        d.rect(0, y + 10, 1280, 2, [83, 25, 35]);
        for x in (0..1280).step_by(49) {
            for a in 0..3 {
                d.line((x + a, y + 9), (x + 9 + a, y + 2), [237, 204, 171]);
            }
            d.rect(x + 18, y + 3, 23, 2, [204, 66, 55]);
        }
    }
    for x in (52..1280).step_by(196) {
        for k in [-1, 1] {
            let a = x + k * 23;
            d.rect(a - 2, 62, 5, 15, [187, 55, 51]);
            d.line((a, 76), (x + k * 17, 122), [220, 168, 139]);
        }
    }
}
pub(super) fn prague(d: &mut Canvas, night: bool) {
    for x in (0..1280).step_by(56) {
        d.rect(x, 0, 55, 12, [57, 68, 80]);
        d.rect(x, 12, 56, 3, [154, 163, 160]);
        d.line((x, 14), (x + 28, 31), LIGHT);
        d.line((x + 28, 31), (x + 56, 14), LIGHT);
        d.rect(x, 30, 56, 2, [123, 146, 153]);
        if x % 112 == 0 {
            lamps(d, x + 13, 17, 30, night);
        }
    }
    for x in (0..1280).step_by(112) {
        d.rect(x, 51, 112, 15, [88, 45, 40]);
        for j in 0..7 {
            d.rect(x + j * 16, 52, 14, 10, [151, 83, 56]);
            d.rect(x + j * 16, 53, 14, 1, [207, 149, 96]);
        }
        d.rect(x, 64, 112, 2, [153, 188, 172]);
    }
    for x in (52..1280).step_by(196) {
        for k in [-1, 1] {
            d.rect(x + 20 * k - 2, 66, 4, 60, [48, 75, 78]);
            d.line((x + 20 * k, 91), (x + 43 * k, 66), [198, 187, 154]);
            d.line((x + 20 * k, 112), (x + 34 * k, 126), [118, 149, 145]);
        }
    }
    d.rect(0, 129, 1280, 11, [49, 79, 73]);
    for x in (0..1280).step_by(8) {
        d.rect(x, 130, 6, 9, [131, 81, 57]);
    }
    d.rect(0, 128, 1280, 2, [206, 173, 123]);
}
pub(super) fn paint(d: &mut Canvas, v: Venue) {
    let night = v.night();
    for y in 0..34 {
        d.rect(
            0,
            y,
            1280,
            1,
            if night {
                mix([6, 12, 33], [36, 61, 97], y * 2)
            } else {
                mix([85, 151, 202], LIGHT, y * 2)
            },
        );
    }
    if let Some(p) = v.profile() {
        p.paint(d, v)
    } else {
        match v.competition {
            Dfb => berlin(d, night),
            Champions => wembley(d, night),
            Europa => sevilla(d, night),
            Conference => prague(d, night),
            Liga => return,
        }
    }
    if night {
        for y in 0..180 {
            for x in 0..1280 {
                let i = ((y * 1280 + x) * 4) as usize;
                let c = [d.buf[i], d.buf[i + 1], d.buf[i + 2]];
                if c[0] > 225 && c[1] > 235 {
                    continue;
                }
                let dx = (x % 112) - 56;
                let glow = (29 - (dx * dx + (y - 25) * (y - 25)) / 80).max(0);
                d.put(
                    x,
                    y,
                    mix(
                        mix(c, [9, 15, 48], if y >= 144 { 11 } else { 25 }),
                        [169, 218, 255],
                        glow,
                    ),
                );
            }
        }
    }
}
// Confetti stays behind the touchline and uses only the two shirt palettes.
pub(super) fn paper(d: &mut Canvas, v: Venue, kits: &[Col; 12]) {
    if v.arena().is_none() || v.fill == 0 || !v.fans {
        return;
    }
    for i in 0..v.fill as u32 * 2 {
        let q = hash(i + 503);
        let x = (q % 1280) as i32;
        let y = 132 + (q / 1280 % 9) as i32;
        let c = if i % 3 == 0 {
            LIGHT
        } else {
            kits[if x < 640 { 0 } else { 3 }]
        };
        d.rect(x, y, 2, 2, c);
        if i % 13 == 0 {
            d.line((x, y), (x + 5, y - 3), c);
            d.line((x + 5, y - 3), (x + 9, y), c);
        }
    }
}
