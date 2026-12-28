//! Build 009. All phases follow scene time, including slow motion and replay.
use super::*;

const INK: Col = [25, 29, 46];
const CREAM: Col = [240, 233, 209];

fn flag(d: &mut Canvas, (x, y): Pt, q: u32, phase: f32, colours: [Col; 2], big: bool) {
    let dir = if x < 640 { 1 } else { -1 };
    let w = if big { 36 } else { 27 } + (q % 5) as i32;
    let h = w / 2;
    let pole = x + dir * (phase.sin() * 4.).round() as i32;
    let top = y - h - 12;
    d.line((x + 1, y), (pole + 1, top), INK);
    d.line((x, y), (pole, top - 1), [195, 177, 142]);
    for i in 0..w {
        let t = i as f32 / w as f32;
        let fold = (phase - 7. * t).sin();
        let px = pole + dir * i;
        let py = top + (t * (2. + fold * 3.)).round() as i32;
        let shade = (15. + 13. * fold) as i32;
        let palette = colours.map(|c| mix(c, INK, shade));
        d.put(px, py - 1, mix(palette[0], CREAM, 33));
        for j in 0..h {
            let accent = match q % 5 {
                0 => (i * 6 / w + j * 3 / h) % 2 == 0,
                1 => (i * h - j * w).abs() < w * h / 6,
                2 => j * 3 / h == 1,
                3 => i * 5 / w % 2 == 1,
                _ => (i * 2 - w).abs() < h / 2 || (j * 2 - h).abs() < h / 4,
            };
            d.put(px, py + j, palette[accent as usize]);
        }
        d.put(px, py + h, mix(palette[0], INK, 50));
    }
}

pub(super) fn draw(
    d: &mut Canvas,
    seats: &seating::Seats,
    kits: &[Col; 12],
    time: f32,
    cheer: Option<f32>,
    venue: Venue,
) {
    let big = venue.derby || venue.final_match;
    let colours = [kits[0], kits[3]].map(|kit| {
        let trim = if kit[0] as u16 + 2 * kit[1] as u16 + kit[2] as u16 > 735 {
            INK
        } else {
            CREAM
        };
        [mix(kit, CREAM, 10), trim]
    });
    let cameras = venue.effects && (big || venue.night());
    // Work back to front. Every animated fan has a real, occupied seat.
    for &(x, y, q) in &seats.moving {
        if x < d.origin.0 - 10 || x > d.origin.0 + d.w + 10 || (x - 640).abs() < 8 {
            continue;
        }
        if cameras && (q % 127 + (time * 2.) as u32) % 127 == 0 {
            d.rect(x - 2, y - 4, 5, 1, [192, 210, 236]);
            d.rect(x, y - 6, 1, 5, CREAM);
            continue;
        }
        let home = x < 640;
        let [shirt, trim] = colours[(!home) as usize];
        let phase = time * 0.48 + (q % 53) as f32;
        let delay = x.min(1280 - x) as f32 / 155. + (q % 7) as f32 * 0.18;
        let age = cheer.unwrap_or(-1.) - delay;
        let reaction = if venue.scoring_home == Some(home) {
            (age * 0.8).clamp(0., 1.) * ((16. - age) * 0.25).clamp(0., 1.)
        } else {
            0.
        };
        if q % 4 != 0 && reaction == 0. {
            continue;
        }
        let jump = (reaction * (3. + 2. * (age * 1.35 + (q % 4) as f32).sin())).round() as i32;
        let y = y - jump;
        let skin = if q % 7 == 6 {
            [135, 88, 60]
        } else {
            [212, 157, 113]
        };
        d.rect(x - 2, y - 2, 5, 6, shirt);
        d.rect(x - 1, y - 6, 3, 4, skin);
        d.rect(x - 2, y - 7, 4, 2, if q % 3 == 0 { shirt } else { INK });
        let hands = y - 9 - (phase.sin() + 3. * reaction).round() as i32;
        for side in [-1, 1] {
            d.line((x + side * 2, y), (x + side * 5, hands), shirt);
            d.rect(x + side * 5 - 1, hands, 2, 2, skin);
        }
        if q % 4 == 0 || q % 3 == 1 {
            d.rect(x - 7, hands - 2, 15, 2, shirt);
            for offset in [-7, -3, 2, 6] {
                d.rect(x + offset, hands - 2, 2, 2, trim);
            }
            for side in [-1, 1] {
                d.rect(x + side * 7, hands, 1, 3, shirt);
            }
        }
    }
    // One anchor per sector, independent of camera or playback speed.
    for sector in 0..16 {
        let seed = hash(sector as u32 + 733);
        if !big && seed % 4 == 0 {
            continue;
        }
        let x = sector * 80 + if sector < 8 { 12 } else { 52 } + (seed % 3) as i32 * 8;
        if x < d.origin.0 - 46 || x > d.origin.0 + d.w + 46 {
            continue;
        }
        let dir = if sector < 8 { 1 } else { -1 };
        let count = |r| {
            (1..=5)
                .take_while(|i| seats.occupied(x + i * 8 * dir, r))
                .count()
        };
        let rows = (0..3).map(|i| 9 + (i + (seed >> 9) as i32) % 3);
        if let Some(row) = rows
            .into_iter()
            .find(|&r| seats.occupied(x, r) && count(r) >= 3)
        {
            flag(
                d,
                (x, 10 + row * 10),
                seed,
                time * 0.42 + (seed % 17) as f32,
                colours[(sector >= 8) as usize],
                big && seed % 3 != 0 && count(row) == 5,
            );
        }
    }
}
