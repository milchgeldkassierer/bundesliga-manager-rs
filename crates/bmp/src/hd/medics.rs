//! Four poses on the existing ten-cell stretcher tile. Transparent
//! pixels sample the current pitch, including its wear and lighting.
pub(super) fn pixel(x: i32, y: i32, phase: u8) -> Option<[u8; 3]> {
    let ink = [24, 30, 44];
    let skin = [227, 162, 104];
    let white = [237, 244, 238];
    let red = [204, 42, 36];
    let step = [-2, 0, 2, 0][phase as usize];
    let v = y - i32::from(step == 0);
    for u in [x, 39 - x] {
        let dx = u - 6;
        if (dx - 1).pow(2) + (v - 12).pow(2) <= 8 {
            return Some(if v < 12 || dx < 0 { ink } else { skin });
        }
        if (15..=22).contains(&v) && dx.abs() <= 3 {
            return Some(if v >= 21 {
                ink
            } else if dx == 0 || (v == 18 && dx.abs() < 3) {
                red
            } else if dx < -1 {
                [145, 167, 184]
            } else {
                white
            });
        }
        if (22..=29).contains(&v) {
            for side in [-1, 1] {
                let leg = side * (1 + step * (v - 22) / 6);
                if (dx - leg).abs() <= 1 || (v == 29 && dx == leg + 2) {
                    return Some(ink);
                }
            }
        }
        if (18..21).contains(&v) && (3..=6).contains(&dx) {
            return Some(skin);
        }
    }
    if (x - 14).pow(2) + (v - 16).pow(2) < 8 {
        return Some(if v < 16 { ink } else { skin });
    }
    if (16..=18).contains(&v) && (17..=29).contains(&x) {
        return Some(if x < 24 { red } else { white });
    }
    if (19..=20).contains(&v) && (10..=29).contains(&x) {
        return Some(if v == 19 { [245, 192, 60] } else { ink });
    }
    None
}
