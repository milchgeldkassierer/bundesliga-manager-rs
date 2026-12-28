//! East and west stands are painted in pitch coordinates. Background colours
//! are deliberately compressed so shirts still read at match size.
use super::*;

const DARK: Col = [22, 31, 51];
const INK: Col = [28, 47, 83];
const WHITE: Col = [247, 245, 219];
const LINE: Col = [224, 233, 193];
const GILT: Col = [239, 180, 66];

fn glyph(c: char) -> [u8; 7] {
    match c {
        '-' => [0, 0, 0, 31, 0, 0, 0],
        'A' => [14, 17, 17, 31, 17, 17, 17],
        'B' => [30, 17, 17, 30, 17, 17, 30],
        'C' => [15, 16, 16, 16, 16, 16, 15],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        'E' => [31, 16, 16, 30, 16, 16, 31],
        'F' => [31, 16, 16, 30, 16, 16, 16],
        'G' => [15, 16, 16, 23, 17, 17, 15],
        'H' => [17, 17, 17, 31, 17, 17, 17],
        'I' => [14, 4, 4, 4, 4, 4, 14],
        'J' => [7, 2, 2, 2, 2, 18, 12],
        'K' => [17, 18, 20, 24, 20, 18, 17],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'N' => [17, 25, 25, 21, 19, 19, 17],
        'O' => [14, 17, 17, 17, 17, 17, 14],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'V' => [17, 17, 17, 17, 17, 10, 4],
        'W' => [17, 17, 17, 21, 21, 21, 10],
        'Z' => [31, 1, 2, 4, 8, 16, 31],
        '9' => [14, 17, 17, 15, 1, 1, 14],
        '0' => [14, 17, 19, 21, 25, 17, 14],
        '1' => [4, 12, 4, 4, 4, 4, 14],
        _ => [0; 7],
    }
}
fn logo(d: &mut Canvas, x: i32, y: i32, s: &str, size: i32, c: Col, slant: i32) {
    let x = x - ((s.chars().count() as i32 * 6 - 1) * size + slant) / 2;
    for (i, ch) in s.chars().enumerate() {
        for (j, b) in glyph(ch).iter().enumerate() {
            for k in 0..5 {
                if b & (16 >> k) != 0 {
                    d.rect(
                        x + (i as i32 * 6 + k) * size + slant * (6 - j as i32) / 6,
                        y + j as i32 * size,
                        size + (size >= 2) as i32,
                        size,
                        c,
                    )
                }
            }
        }
    }
}
fn boards(d: &mut Canvas) {
    d.rect(0, 142, 1280, 38, DARK);
    d.rect(0, 144, 1280, 2, [143, 160, 169]);
    for i in 0..10 {
        let x = 160 * i - 90;
        let (s, bg, fg, accent, slant) = match i % 6 {
            0 => ("LIGA", [143, 49, 54], WHITE, GILT, 5),
            1 => ("SPORT 91", [34, 56, 94], WHITE, [224, 93, 61], 5),
            2 => ("KRON", [116, 51, 37], [247, 212, 137], GILT, 0),
            3 => ("BALLSPORT", [193, 203, 191], INK, [172, 50, 53], 4),
            4 => ("BMP PRO", [32, 54, 94], [231, 226, 194], GILT, 3),
            _ => ("AMIGA", [202, 205, 192], [40, 58, 107], [188, 55, 43], 0),
        };
        d.rect(x, 147, 158, 29, bg);
        d.rect(x, 147, 158, 1, mix(bg, WHITE, 28));
        d.rect(x, 171, 158, 4, mix(bg, DARK, 22));
        d.rect(x + 3, 173, 152, 1, accent);
        d.rect(x, 175, 158, 1, [94, 109, 123]);
        let dx = if i % 6 == 2 { 11 } else { 0 };
        logo(d, x + 80 + dx, 155, s, 2, mix(bg, DARK, 52), slant);
        logo(d, x + 79 + dx, 154, s, 2, fg, slant);
        if dx != 0 {
            // Small gold crown and star on the maroon board.
            for j in -9i32..=9 {
                let h = 8 + (j.abs() - 5).abs();
                d.rect(x + 46 + j, 168 - h, 1, h, accent)
            }
            d.rect(x + 37, 169, 19, 1, accent);
            d.rect(x + 53, 150, 1, 6, fg);
            d.rect(x + 51, 153, 5, 1, fg);
        } else {
            for j in 0..3 {
                let dx = x + 6 + j * 5;
                d.line((dx, 166), (dx + 5, 155), accent);
                d.line((dx + 1, 166), (dx + 6, 155), accent);
            }
        }
    }
}
fn terraces(d: &mut Canvas, kits: &[Col; 12], venue: Venue, seats: &seating::Seats) {
    d.rect(0, 0, 1280, 144, DARK);
    let coat = [
        [81, 91, 117],
        [114, 120, 128],
        [173, 161, 136],
        [59, 77, 104],
        [112, 61, 64],
        [122, 100, 71],
        [41, 55, 82],
        [158, 141, 108],
    ];
    for j in 0..12 {
        let y = 10 + j * 10;
        let t = if j < 5 { 48 - j * 6 } else { 23 - j };
        d.rect(0, y - 3, 1280, 8, [25, 36, 55]);
        d.rect(0, y + 3, 1280, 1, [81, 89, 101]);
        for i in 0..160 {
            let seed = hash((i + 271 * j) as u32 + 18);
            let x = i * 8 + 3 + (seed % 3) as i32;
            let y = y + (seed >> 4 & 3) as i32;
            let club = if x < 640 { 0 } else { 3 };
            if !seats.occupied(x, j) {
                let sx = i * 8 + 4;
                let sy = 10 + j * 10;
                let base = venue
                    .profile()
                    .map(|p| p.stand.as_ref().map_or(p.seat, |g| g.seat(p.seat, seed)))
                    .or_else(|| finals::seat(venue))
                    .unwrap_or([49, 68, 95]);
                d.rect(sx - 3, sy - 3, 6, 5, base);
                d.rect(sx - 3, sy - 3, 6, 1, mix(base, WHITE, 19));
                d.rect(sx - 3, sy + 1, 6, 1, mix(base, DARK, 55));
                continue;
            }
            let colour = if seed % 11 < 5 {
                mix(kits[club], coat[(seed >> 6 & 7) as usize], 39)
            } else {
                coat[(seed >> 7 & 7) as usize]
            };
            let colour = venue
                .profile()
                .filter(|_| venue.club.is_some() && x < 640)
                .map_or(colour, |p| mix(colour, p.seat, 54));
            let c = mix(colour, DARK, t);
            let head = mix(
                if seed % 7 < 6 {
                    [211, 149, 100]
                } else {
                    [126, 79, 56]
                },
                DARK,
                t + 22,
            );
            d.rect(x - 3, y - 1, 7, 5, mix(c, DARK, 38));
            d.rect(x - 2, y - 2, 5, 6, c);
            d.rect(x - 2, y - 1, 2, 3, mix(c, WHITE, 15));
            d.rect(x - 1, y - 5, 3, 4, head);
            d.rect(
                x - 1,
                y - 6,
                3,
                2,
                if seed % 6 == 1 {
                    [114, 82, 57]
                } else {
                    [43, 36, 43]
                },
            );
            if seed % 8 == 0 {
                d.rect(x - 2, y - 2, 5, 1, mix(WHITE, DARK, t + 20))
            }
            if seed % 17 == 0 {
                d.line((x - 2, y), (x - 4, y - 6), c);
                d.line((x + 2, y), (x + 4, y - 6), c);
                d.rect(x - 5, y - 8, 11, 2, mix(kits[club], WHITE, 34));
                d.rect(x - 3, y - 8, 2, 2, [195, 185, 158]);
            }
        }
    }
    // A band of concrete splits the two terraces. Recessed tunnels, stair
    // edges and handrails break the repeated rhythm of the spectators.
    for y in [50, 127] {
        d.rect(0, y, 1280, 9, DARK);
        d.rect(0, y, 1280, 1, [142, 150, 148]);
        d.rect(0, y + 2, 1280, 3, [75, 83, 98]);
        d.rect(0, y + 5, 1280, 1, [48, 64, 78]);
        for x in (0..1280).step_by(24) {
            d.rect(x, y - 5, 2, 8, [93, 102, 111]);
        }
        d.rect(0, y - 5, 1280, 1, [118, 126, 133]);
    }
    let profile = venue.profile();
    let stand = profile.as_deref().and_then(|p| p.stand.as_ref());
    let spacing = stand.map_or(196, |g| g.aisle_spacing());
    let step = venue
        .profile()
        .filter(|_| stand.is_some())
        .map_or([115, 122, 128], |p| mix(p.seat, [190, 185, 173], 58));
    for i in 0..=(1280 - 52 + 18) / spacing {
        let x = 52 + i * spacing;
        d.rect(x - 19, 54, 40, 25, [18, 26, 42]);
        d.rect(x - 19, 53, 40, 2, [100, 106, 112]);
        d.rect(x - 19, 55, 3, 24, [67, 76, 92]);
        d.rect(x + 17, 55, 3, 24, [67, 76, 92]);
        d.rect(x - 6, 58, 13, 5, [61, 120, 96]);
        d.rect(x - 3, 60, 8, 1, [192, 204, 182]);
        for j in 0..13 {
            let w = 10 + j / 3;
            d.rect(x - w, 75 + j * 4, w * 2, 4, [56, 64, 78]);
            d.rect(x - w, 75 + j * 4, w * 2, 1, step);
        }
        for k in [-1, 1] {
            d.line((x + k * 10, 74), (x + k * 15, 126), [165, 150, 110]);
            d.rect(x + k * 10 - 1, 73, 3, 2, [193, 163, 122]);
        }
        // Only fabric and club colours in the stands. Lettering is
        // reserved for the advertising boards alongside the pitch.
        for j in 0..2 {
            let id = i * 2 + j;
            if id % 5 == 1 || !seats.occupied(x + 58 + 78 * j, 11) {
                continue;
            }
            let v = x + 34 + 78 * j + (id * 7) % 13;
            let club = if v < 640 { 0 } else { 3 };
            let c = mix(kits[club], DARK, 35);
            let ink = if c.iter().map(|&v| v as i32).sum::<i32>() > 300 {
                mix(c, DARK, 80)
            } else {
                mix(c, WHITE, 66)
            };
            let width = [55, 43, 60, 48][id as usize % 4];
            for dx in 0..width {
                let fold = dx.min(width - 1 - dx).min(10) / 5;
                let y = 123 + fold;
                d.rect(v + dx + 1, y + 1, 1, 15, DARK);
                for dy in 0i32..14 {
                    let stripe = match id % 4 {
                        0 => (3..=4).contains(&dy) || (9..=10).contains(&dy),
                        1 => (dx % 14 - 7).abs() + (dy - 7).abs() < 6,
                        2 => (dx / 6 + dy / 7) % 2 == 0,
                        _ => ((dx + dy) / 8) % 2 == 0,
                    };
                    let base = if stripe { ink } else { c };
                    let shade = match (dx % 13, dy) {
                        (_, 0) => mix(base, WHITE, 25),
                        (_, 13) | (2, _) => mix(base, DARK, 30),
                        (3, _) => mix(base, WHITE, 10),
                        _ => base,
                    };
                    d.put(v + dx, y + dy, shade);
                }
            }
        }
    }
    boards(d)
}
pub(super) fn crowd(
    d: &mut Canvas,
    seats: &seating::Seats,
    kits: &[Col; 12],
    time: f32,
    cheer: Option<f32>,
    venue: Venue,
) {
    if !venue.fans || venue.fill == 0 {
        return;
    }
    if venue.supporter_blocks {
        return supporters::draw(d, seats, kits, time, cheer, venue);
    }
    let beat = (time * 0.55) as i32;
    let big = venue.derby || venue.final_match;
    for &(x, y, q) in &seats.moving {
        if x < d.origin.0 - 25 || x > d.origin.0 + d.w + 25 {
            continue;
        }
        let i = q % 10007;
        let kit = kits[if x < 640 { 0 } else { 3 }];
        let roar = cheer.is_some_and(|s| s < 16.)
            && venue.scoring_home.is_none_or(|home| home == (x < 640));
        let dye = mix(kit, [91, 94, 123], 28);
        if (big || venue.night())
            && (q % 83 + (time * 2.) as u32) % if venue.arena().is_some() { 37 } else { 83 } == 0
        {
            d.rect(x - 3, y, 7, 1, [211, 229, 255]);
            d.rect(x, y - 3, 1, 7, [255; 3]);
            continue;
        }
        if roar && i % 3 != 0 {
            let lift = ((time * 1.2 + (q % 5) as f32).sin() * 2.) as i32;
            d.rect(x - 2, y - 5 + lift, 5, 7, dye);
            d.rect(x - 1, y - 8 + lift, 3, 3, [203, 155, 122]);
            d.rect(x - 2, y - 9 + lift, 4, 2, DARK);
        }
        let wave = (beat + i as i32).rem_euclid(5);
        if i % 10 == 0 || (big && i % 13 == 1) {
            d.line((x - 2, y + 5), (x, y - 15), [186, 174, 151]);
            for j in 0..18 {
                let v = y - 15 + ([0, 1, 2, 1, 0][((wave + j / 3) % 5) as usize]);
                d.rect(x + j, v, 1, 10, dye);
                d.rect(x + j, v + 4, 1, 3, [180, 177, 154]);
                if j % 6 == 0 {
                    d.rect(x + j, v, 1, 3, mix(dye, DARK, 20))
                }
            }
        } else if roar || i % 4 == 0 {
            let u = y - 5 - wave - if roar { 5 } else { 0 };
            d.line((x - 2, y), (x - 5, u), dye);
            d.line((x + 2, y), (x + 5, u), dye);
            d.rect(x - 6, u - 1, 13, 2, mix(kit, WHITE, 42));
            d.rect(x - 2, u - 1, 5, 2, [197, 192, 171]);
        }
    }
}

fn chalk(d: &mut Canvas, a: Pt, b: Pt) {
    for s in 0..3 {
        let off = if (b.0 - a.0).abs() > (b.1 - a.1).abs() {
            (0, s)
        } else {
            (s, 0)
        };
        d.line(
            add(a, off),
            add(b, off),
            if s == 2 { [156, 195, 145] } else { LINE },
        );
    }
}
pub(super) fn pitch(kits: &[Col; 12], venue: Venue, seats: &seating::Seats) -> sk::Pixmap {
    let mut img = sk::Pixmap::new(1280, 448).unwrap();
    let mut d = Canvas::new(&mut img, (0, 0));
    terraces(&mut d, kits, venue, seats);
    venue.finish(&mut d, kits);
    let pattern = venue.profile().map_or(0, |p| p.turf);
    for y in 180i32..448 {
        let depth = y - 180;
        let width = 72 + depth * 47 / 267;
        for x in 0..1280 {
            let stripe = (x - 638 + width / 2).div_euclid(width).rem_euclid(2);
            let stripe = match pattern {
                1 => stripe ^ (depth / 34 % 2),
                2 => depth / 34 % 2,
                3 => (x + depth).div_euclid(width) % 2,
                _ => stripe,
            };
            let c = if stripe == 0 {
                [56, 133, 78]
            } else {
                [49, 123, 73]
            };
            let mut c = mix(c, [122, 177, 71], (depth / 17) * 2);
            let v = hash((x / 2 + y * 641) as u32);
            let patch = hash((x / 5 + y / 4 * 270) as u32);
            let change = (v % 7) as i32 - 3 + (patch % 5) as i32 - 2;
            for k in &mut c {
                *k = (*k as i32 + change) as u8
            }
            if depth < 12 {
                c = mix(c, [20, 53, 52], (12 - depth) * 4)
            }
            if v % 161 == 0 {
                c = mix(c, WHITE, 11);
            }
            d.put(x, y, venue.turf(venue.surface(x, y, c), x, y))
        }
    }
    for i in [false, true] {
        let m = |x, y| (if i { 1276 - x } else { x }, y);
        for (a, b) in [
            ((240, 180), (-23, 320)),
            ((165, 220), (310, 220)),
            ((310, 220), (124, 364)),
            ((124, 364), (-8, 364)),
            ((105, 252), (156, 252)),
            ((156, 252), (88, 298)),
            ((88, 298), (18, 298)),
        ] {
            chalk(&mut d, m(a.0, a.1), m(b.0, b.1))
        }
        let (x, y) = m(176, 280);
        d.rect(x - 3, y - 1, 7, 3, LINE);
        d.rect(x - 2, y - 2, 5, 5, LINE);
        let mut prev = m(248, 268);
        for j in 1..=42 {
            let v = j as f32 / 42.;
            let dist = (std::f32::consts::PI * v).sin();
            let next = m(
                (248. - 32. * v + 35. * dist).round() as i32,
                (268. + 25. * v - 5. * (std::f32::consts::TAU * v).sin()).round() as i32,
            );
            chalk(&mut d, prev, next);
            prev = next
        }
        // Corner pole and little triangular pennant.
        let (x, y) = m(240, 180);
        let pole = if venue.night() { 13 } else { 17 };
        d.rect(x, y - pole, 2, pole, WHITE);
        for j in 0..9 {
            d.rect(x + 1 + j, y - pole, 1, 7 - j * 2 / 3, [235, 152, 47]);
        }
        // Net and post shadows on the turf.
        for j in 0..6 {
            for k in 0..79 {
                d.shade(
                    m(30 + k, 0).0,
                    296 - k * 40 / 76 + j,
                    if j < 3 { 51 } else { 33 },
                );
            }
        }
    }
    chalk(&mut d, (638, 181), (638, 447));
    chalk(&mut d, (0, 445), (1279, 445));
    let mut a = (744, 292);
    for i in 1..=180 {
        let ang = std::f32::consts::TAU * i as f32 / 180.;
        let b = (
            638 + (106. * ang.cos()).round() as i32,
            292 + (46. * ang.sin()).round() as i32,
        );
        chalk(&mut d, a, b);
        a = b;
    }
    d.rect(635, 291, 7, 4, LINE);
    if venue.final_match && venue.branding {
        for x in (0..1280).step_by(2) {
            let t = (x / 10) % 3;
            d.rect(
                x,
                141,
                2,
                3,
                match t {
                    0 => GILT,
                    1 => WHITE,
                    _ => [178, 128, 47],
                },
            );
        }
    }
    finals::paper(&mut d, venue, kits);
    venue.sideline(&mut d);
    img
}

// Two passes respect the original foreground object at either goal. The rear
// strings move locally around the impact while both posts remain fixed.
pub(super) fn net(d: &mut Canvas, right: bool, front: bool, impact: Option<(f32, Pt)>) {
    if (right && d.origin.0 + d.w < 1160) || (!right && d.origin.0 > 115) {
        return;
    }
    let world = |(x, y): Pt| (if right { 1276 - x } else { x }, y);
    let wave = |(x, y): Pt| {
        let Some((age, p)) = impact else {
            return (x, y);
        };
        if age >= 6. {
            return (x, y);
        }
        let center = world(p);
        let distance = (((x - center.0).pow(2) + (y - center.1).pow(2)) as f32).sqrt();
        let phase = (age + 0.65 - distance / 30.).max(0.);
        let offset = (phase * 1.6).sin() * (6. - age) * 1.7 * (1. - distance / 74.).max(0.);
        (
            (x - offset.round() as i32).max(0),
            y - (offset * 0.45) as i32,
        )
    };
    let mut mesh = |a: Pt, b: Pt, c: Pt, e: Pt, u: i32, v: i32, back: bool, ink: Col| {
        let point = |i, j| {
            let f = i as f32 / u as f32;
            let p = lerp(lerp(a, b, f), lerp(c, e, f), j as f32 / v as f32);
            world(if back { wave(p) } else { p })
        };
        for j in 0..=v {
            for i in 0..=u {
                let p = point(i, j);
                if i < u {
                    d.line(p, point(i + 1, j), ink)
                }
                if j < v {
                    d.line(p, point(i, j + 1), ink)
                }
            }
        }
    };
    let (a, b, c, e) = ((26, 250), (102, 213), (26, 294), (102, 254));
    let (p, q, r, s) = ((10, 249), (86, 212), (2, 293), (79, 253));
    if front {
        mesh(p, a, r, c, 4, 8, false, [202, 212, 182]);
    } else {
        mesh(p, q, r, s, 14, 8, true, [148, 183, 148]);
        mesh(q, b, s, e, 4, 8, false, [172, 200, 167]);
        mesh(p, q, a, b, 14, 3, false, [193, 210, 177]);
    }
    let mut bar = |a: Pt, b: Pt, thick: bool| {
        let a = world(a);
        let b = world(b);
        let off = if a.0 == b.0 { (1, 0) } else { (0, 1) };
        d.line(add(a, off), add(b, off), [109, 131, 129]);
        if thick {
            d.line(
                add(a, (off.0 * 2, off.1 * 2)),
                add(b, (off.0 * 2, off.1 * 2)),
                [68, 97, 96],
            );
            d.line(
                add(a, (-off.0, -off.1)),
                add(b, (-off.0, -off.1)),
                [255, 255, 247],
            );
        }
        d.line(
            a,
            b,
            if thick {
                [248, 249, 230]
            } else {
                [188, 203, 187]
            },
        );
    };
    if front {
        bar(p, r, false);
        bar(a, p, false);
        bar(c, r, false);
        bar(a, c, true);
        bar(a, b, true);
    } else {
        bar(r, s, false);
        bar(q, s, false);
        bar(p, q, false);
        bar(b, e, true);
    }
}

// Repeat in world space. A 728-pixel camera always contains a whole
// 352-pixel panel, including both emblems and the full competition name.
const PANEL_WIDTH: i32 = 352;
pub(super) fn european_boards(d: &mut Canvas, cup: Competition) {
    let (navy, accent) = match cup {
        Competition::Champions => ([22, 35, 92], [91, 145, 246]),
        Competition::Europa => ([28, 23, 32], [255, 109, 13]),
        Competition::Conference => ([11, 32, 31], [10, 214, 78]),
        Competition::Dfb => ([8, 79, 56], [139, 204, 86]),
        Competition::Liga => return,
    };
    let white = [247, 248, 255];
    let title = if cup == Competition::Dfb {
        bmp_formats::font::decode_cp437(crate::package::profile::short_cup(b"DFB-POKAL"))
    } else {
        cup.title().to_ascii_uppercase()
    };
    let dx = title.len() as i32 * 6 + 19;
    for tile in -2..=2 {
        let x = 640 + tile * PANEL_WIDTH;
        let l = x - PANEL_WIDTH / 2;
        for y in 0..30 {
            d.rect(
                l,
                146 + y,
                PANEL_WIDTH,
                1,
                mix(
                    navy,
                    accent,
                    if y == 0 || y == 29 { 58 } else { (29 - y) / 5 },
                ),
            );
            for sign in [-1, 1] {
                let u = match cup {
                    Competition::Champions => (y - 15) / 3,
                    Competition::Europa => (y - 15).abs() / 2,
                    _ => (y - 15) * (y - 15) / 30,
                };
                for k in 0..(159 - dx) {
                    let pos = x + sign * (175 - k);
                    if k + u < 8 {
                        d.put(pos, y + 146, accent)
                    } else if k + u < 13 {
                        d.put(pos, y + 146, mix(navy, accent, 46))
                    }
                }
            }
        }
        logo(d, x, 153, &title, 2, white, 0);
        for center in [x - dx, x + dx] {
            if cup == Competition::Dfb {
                for y in 0..22 {
                    let w = if y < 5 {
                        8
                    } else if y > 17 {
                        6
                    } else {
                        (7 - y / 3).max(3)
                    };
                    d.rect(center - w, 150 + y, 2 * w, 1, GILT);
                    d.rect(center - w + 2, 150 + y, 2, 1, [255, 231, 141]);
                    if y == 5 || y == 17 {
                        d.rect(center - w, 150 + y, 2 * w, 1, [134, 84, 29]);
                    }
                }
            } else if cup == Competition::Champions {
                // Five-pointed stars on the surface of a ball.
                for v in -12..=12 {
                    for u in -12..=12 {
                        let rr = u * u + v * v;
                        if (127..=144).contains(&rr) {
                            d.put(center + u, 160 + v, white);
                        }
                    }
                }
                for (cx, cy, r) in [
                    (0, 0, 6),
                    (-1, -9, 4),
                    (-9, -3, 4),
                    (9, -3, 4),
                    (-6, 7, 5),
                    (6, 7, 5),
                ] {
                    for j in -r..=r {
                        let w: i32 = match j + r {
                            n if n < r * 2 / 3 => n / 3,
                            n if n <= r => r - (n - r * 2 / 3),
                            n => r / 2 + (n - r) / 4,
                        };
                        for i in -w..=w {
                            if j > r / 3 && i.abs() < (j - r / 3) {
                                continue;
                            }
                            let (u, v) = (cx + i, cy + j);
                            if u * u + v * v <= 144 {
                                d.put(center + u, 160 + v, white)
                            }
                        }
                    }
                }
            } else {
                let europa = cup == Competition::Europa;
                for y in -10i32..=10 {
                    let edge = if europa {
                        12 - (y.abs() - 4).max(0)
                    } else {
                        12 - (y * y * 6 / 100)
                    };
                    for s in [-1, 1] {
                        d.rect(center + s * edge - 1, 160 + y, 3, 1, accent);
                    }
                }
                for y in 0..23 {
                    let w = if europa {
                        (6 - y / 3).max(1)
                    } else {
                        (5 - y / 5).max(2)
                    };
                    let w = if y >= 20 { 4 } else { w };
                    d.rect(center - w, 149 + y, 2 * w + 1, 1, white);
                    if y < 20 {
                        d.rect(center - w, 149 + y, 1, 1, [155, 174, 187]);
                        if y % 2 == 0 || !europa {
                            d.put(center + w / 2, 149 + y, [138, 148, 165]);
                        }
                        if europa {
                            d.put(center - w / 2, 149 + y, [92, 108, 124]);
                        }
                    }
                }
            }
        }
    }
}
