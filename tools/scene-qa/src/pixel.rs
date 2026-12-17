//! Pixel-HD sprites. Paint directly onto the 48 by 44 cell without smoothing.
//! The clothing uses the same three colour masks as the other HD sets.
use super::{Art, Col, Pt, mix, pose};
const EDGE: Col = [27, 22, 32];
const SKIN: Col = [230, 152, 93];
const LIGHT: Col = [255, 207, 144];
const TAN: Col = [157, 82, 52];
const WHITE: Col = [255, 246, 212];
const BOOT: Col = [29, 31, 42];
const SLATE: Col = [75, 81, 96];

struct Cell {
    pixels: [[Option<Col>; 48]; 44],
}
impl Cell {
    fn set(&mut self, x: i32, y: i32, c: Col) {
        if (0..48).contains(&x) && (0..44).contains(&y) {
            self.pixels[y as usize][x as usize] = Some(c)
        }
    }
    fn line(&mut self, a: Pt, b: Pt, size: i32, c: Col) {
        let (x, y) = (a.0.round() as i32, a.1.round() as i32);
        let (dx, dy) = (b.0.round() as i32 - x, b.1.round() as i32 - y);
        let n = dx.abs().max(dy.abs()).max(1);
        for i in 0..=n {
            let f = i as f32 / n as f32;
            let (u, v) = (
                x + (f * dx as f32).round() as i32,
                y + (f * dy as f32).round() as i32,
            );
            for j in 0..size {
                for k in 0..size {
                    if size >= 3 && (j == 0 || j == size - 1) && (k == 0 || k == size - 1) {
                        continue;
                    }
                    self.set(u + k - size / 2, v + j - size / 2, c)
                }
            }
        }
    }
    fn face(&mut self, center: Pt, side: Pt, dir: f32, back: bool) {
        let front = [
            "..ddddd...",
            ".dhlhhhd..",
            "dhhhhhhhd.",
            "dhddhddhh.",
            "dhsssllls.",
            "dhtsdslds.",
            "tsstssslss",
            ".ttsssss..",
            "..ttssrs..",
            "...ttts...",
        ];
        let rear = [
            "..ddddd...",
            ".dhllhhd..",
            "dhhhhhhhd.",
            "dhddhhhhh.",
            "dhhhhhddd.",
            "dddddhddd.",
            "sdddddddts",
            ".tddddddt.",
            "..tttttt..",
            "...tsss...",
        ];
        let map = if back { rear } else { front };
        // Inverse mapping keeps the face solid even during a diving pose.
        for j in -8..=8 {
            for i in -8..=8 {
                let u = ((i as f32 * side.0 + j as f32 * side.1) * dir + 4.5).round() as i32;
                let v = ((-i as f32 * side.1 + j as f32 * side.0) + 4.5).round() as i32;
                if !(0..10).contains(&u) || !(0..10).contains(&v) {
                    continue;
                }
                let c = match map[v as usize].as_bytes()[u as usize] {
                    b'd' => [48, 29, 25],
                    b'h' => [101, 55, 33],
                    b'l' if v < 3 => [157, 91, 47],
                    b'l' => LIGHT,
                    b't' => TAN,
                    b's' => SKIN,
                    b'r' => [117, 51, 43],
                    _ => continue,
                };
                self.set(center.0.round() as i32 + i, center.1.round() as i32 + j, c);
            }
        }
    }
    fn write(self, a: &mut Art, id: usize) {
        let stride = a.p.width() as usize;
        for (y, row) in self.pixels.iter().enumerate() {
            for (x, c) in row.iter().enumerate() {
                let border = || {
                    [(0, 1), (0, -1), (-1, 0), (1, 0)].iter().any(|&(i, j)| {
                        self.pixels
                            .get((y as i32 + j) as usize)
                            .and_then(|r| r.get((x as i32 + i) as usize))
                            .is_some_and(Option::is_some)
                    })
                };
                let color = match c {
                    Some(rgb) => *rgb,
                    None if border() => EDGE,
                    None => continue,
                };
                let p = 4 * ((id / 24 * 44 + y) * stride + id % 24 * 48 + x);
                a.p.data_mut()[p..p + 4].copy_from_slice(&[color[0], color[1], color[2], 255])
            }
        }
    }
}

pub(super) fn player(a: &mut Art, id: usize, keeper: bool) {
    let mut cell = Cell {
        pixels: [[None; 48]; 44],
    };
    let [mut head, hip, lh, rh, lk, rk, lf, rf] =
        pose(id).map(|p| (4. * p.0 - 0.5, 4. * p.1 - 0.5));
    let n = id % 59;
    let referee = id >= 118;
    let back = if referee {
        matches!(id,118..=120|126..=128|137..=141)
    } else {
        matches!(n,0..=2|28..=30|56..=58)
    };
    let dir = if n > 33 || id >= 132 { -1. } else { 1. };
    let len = (head.0 - hip.0).hypot(head.1 - hip.1).max(1.);
    let (sx, sy) = ((hip.1 - head.1) / len, (head.0 - hip.0) / len);
    let across = |p: Pt| p.0 * sx + p.1 * sy;
    let offset = |p: Pt, x: f32, y: f32| (p.0 + sx * x - sy * y, p.1 + sy * x + sx * y);
    let at = |x: f32, t: f32| offset(mix(hip, head, t), x, 0.);
    let (shirt, shine, dark, trim, pants, pants_dark) = if referee {
        ([54, 54, 67], [92, 99, 114], [35, 33, 41], SLATE, BOOT, EDGE)
    } else {
        (
            [192, 0, 0],
            [254, 29, 29],
            [98, 0, 0],
            [0, 161, 0],
            [0, 0, 206],
            [0, 0, 112],
        )
    };
    let hands = if across(lh) > across(rh) {
        [rh, lh]
    } else {
        [lh, rh]
    };
    let legs = if across(lk) + across(lf) > across(rk) + across(rf) {
        [(rk, rf), (lk, lf)]
    } else {
        [(lk, lf), (rk, rf)]
    };
    for i in 0..2 {
        let sign = 2. * i as f32 - 1.;
        let (mut knee, mut foot) = legs[i];
        if (lf.0 - rf.0).abs() < 6. && (lf.1 - rf.1).abs() < 5. {
            foot.0 += sign * 1.35;
            knee.0 += sign;
        }
        foot.1 = foot.1.min(41.);
        let thigh = at(sign * 2.7, 0.);
        cell.line(thigh, knee, 4, TAN);
        cell.line(thigh, knee, 2, SKIN);
        let sock = mix(knee, foot, 0.22);
        cell.line(sock, foot, 4, dark);
        cell.line(sock, foot, 2, shirt);
        cell.line(offset(sock, -1.5, 0.), offset(sock, 1., 0.), 1, WHITE);
        cell.line(thigh, mix(thigh, knee, 0.26), 5, pants_dark);
        cell.line(
            offset(thigh, -0.6, 0.),
            offset(mix(thigh, knee, 0.22), -0.6, 0.),
            3,
            pants,
        );
        let toe = (
            foot.0 + if back { sign * 1.5 } else { dir * 2.4 },
            foot.1 + 0.3,
        );
        cell.line(foot, toe, 4, BOOT);
        cell.line(
            (foot.0 - 0.6, foot.1 - 1.),
            (foot.0 + 0.8, foot.1 - 1.),
            1,
            WHITE,
        );
        cell.line((foot.0, foot.1 + 1.), (toe.0, toe.1 + 1.), 1, EDGE);
    }
    // Short, stepped colour ramps stay legible in the original match window.
    cell.line(at(-4., 0.07), at(4., 0.07), 4, pants_dark);
    for i in -5..=5 {
        let c = match i {
            -5 | 4 | 5 => dark,
            -4 | -3 => shine,
            3 => trim,
            _ => shirt,
        };
        cell.line(at(i as f32, 0.15), at(i as f32, 0.64), 2, c);
    }
    cell.line(at(-4., 0.12), at(4., 0.12), 1, dark);
    cell.line(at(1., 0.19), at(4., 0.27), 1, dark);
    cell.line(at(-3., 0.2), at(-1., 0.24), 1, shine);
    cell.line(at(-2., 0.64), at(2., 0.64), 2, WHITE);
    if back {
        cell.line(at(-2., 0.48), at(2., 0.48), 1, trim);
        cell.line(
            at(-1., 0.42),
            at(1., 0.42),
            1,
            if referee { SLATE } else { WHITE },
        );
    } else {
        cell.line(at(2., 0.51), at(2., 0.44), 2, EDGE);
        cell.line(at(2., 0.51), at(2., 0.51), 1, [255, 210, 65]);
        cell.line(at(-3., 0.48), at(-2., 0.48), 1, WHITE);
    }
    for i in 0..2 {
        let sign = 2. * i as f32 - 1.;
        let shoulder = at(sign * 5., 0.60);
        let mut hand = hands[i];
        if sy.abs() < 0.45 && !keeper && sign * (hand.0 - hip.0) < 5. {
            hand.0 = hip.0 + sign * 5.;
        }
        let elbow = offset(mix(shoulder, hand, 0.5), sign * 1.3, 0.);
        cell.line(shoulder, elbow, 4, TAN);
        cell.line(elbow, hand, 4, if keeper { dark } else { TAN });
        cell.line(elbow, hand, 2, if keeper { shirt } else { SKIN });
        let cuff = mix(shoulder, elbow, if keeper { 0.95 } else { 0.57 });
        cell.line(shoulder, cuff, 5, dark);
        cell.line(shoulder, cuff, 3, shirt);
        cell.line(
            offset(shoulder, 0., -2.),
            offset(cuff, sign * 1.4, -1.),
            1,
            shine,
        );
        cell.line(
            offset(cuff, 0., 1.4),
            offset(cuff, sign * 1.6, 0.9),
            1,
            WHITE,
        );
        if keeper {
            cell.line(hand, hand, 4, WHITE);
            cell.line(
                offset(hand, -1., 1.),
                offset(hand, 1., 1.),
                1,
                [219, 161, 53],
            );
        } else {
            cell.line(hand, hand, 2, LIGHT);
        }
    }
    head.1 = head.1.clamp(5., 38.);
    cell.face(head, (sx, sy), dir, back);
    cell.write(a, id);
}
