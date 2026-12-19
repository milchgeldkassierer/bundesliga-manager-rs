//! Pixel sprites, 48 x 44. Front/back layering, cuffs and boot soles are
//! painted separately to keep the silhouette even where two limbs cross.
use super::*;
use motion::Ball;
const EDGE: Col = [22, 25, 42];
const LIGHT: Col = [255, 251, 227];
const BOOT: Col = [30, 33, 49];
const SOLE: Col = [13, 19, 31];

// Optional details for 3.1 only. A single profile travels with each track.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Profile {
    variant: usize,
    sleeves: bool,
    tape: bool,
    beard: bool,
}
impl Profile {
    pub(super) fn new(look: usize, role: usize) -> Self {
        let variant = if role == 4 {
            0
        } else {
            (look + if role == 1 || role == 3 { 4 } else { 0 }) % 13
        };
        Self {
            variant,
            sleeves: role < 2 && matches!(variant, 2 | 6 | 11),
            tape: role < 2 && matches!(variant, 1 | 4 | 8 | 11),
            beard: role != 4 && matches!(variant, 3 | 7 | 9),
        }
    }
    pub(super) fn offset(self) -> f32 {
        self.variant as f32 * 2.4
    }
    pub(super) fn height(self) -> f32 {
        match self.variant {
            1 | 4 | 9 => 0.9,
            3 | 6 | 12 => -1.,
            _ => 0.,
        }
    }
}
struct Paint {
    profile: Option<Profile>,
    kit: [Col; 4],
    accent: Col,
    pants: [Col; 3],
    skin: [Col; 3],
    hair: [Col; 3],
}
impl Paint {
    fn new(m: Man, kits: &[Col; 12]) -> Self {
        let [body, trim, shorts] = if m.role == 4 {
            [[40, 44, 58], [215, 210, 174], [26, 33, 44]]
        } else {
            let i = 3 * m.role;
            [kits[i], kits[i + 1], kits[i + 2]]
        };
        let skin = [
            [[131, 64, 45], [226, 143, 84], [255, 205, 136]],
            [[117, 54, 46], [213, 122, 79], [253, 184, 114]],
            [[91, 47, 44], [165, 91, 60], [223, 147, 90]],
            [[71, 39, 43], [127, 68, 46], [183, 109, 66]],
            [[158, 75, 58], [249, 157, 98], [255, 222, 158]],
        ][[0, 2, 4, 0, 1, 3, 1, 4, 0, 2, 1, 3, 0][m.look]];
        let hair = [
            [[42, 26, 32], [85, 44, 33], [143, 81, 46]],
            [[28, 23, 36], [44, 34, 41], [81, 58, 51]],
            [[104, 58, 30], [183, 111, 41], [246, 189, 76]],
            [[78, 35, 33], [145, 59, 24], [212, 106, 38]],
            [[26, 25, 37], [32, 33, 41], [63, 59, 62]],
        ][[0, 1, 2, 3, 0, 4, 1, 0, 2, 4, 1, 4, 0][m.look]];
        let contrast = trim
            .into_iter()
            .zip(body)
            .map(|(x, y)| x.abs_diff(y) as i32)
            .sum::<i32>();
        let accent = if contrast > 140 {
            trim
        } else if body.iter().map(|&x| x as i32).sum::<i32>() > 625 {
            [51, 58, 81]
        } else {
            [243, 239, 213]
        };
        Self {
            profile: None,
            kit: [
                mix(body, [20, 17, 50], 55),
                mix(body, [24, 26, 65], 28),
                body,
                mix(body, LIGHT, 36),
            ],
            pants: [
                mix(shorts, [16, 15, 34], 57),
                shorts,
                mix(shorts, LIGHT, 23),
            ],
            skin,
            hair,
            accent,
        }
    }
}

const BLANK: Col = [0, 0, 0];
struct Cell([[Col; 48]; 44]);
impl Cell {
    fn put(&mut self, (x, y): Pt, c: Col) {
        if (0..48).contains(&x) && (0..44).contains(&y) {
            self.0[y as usize][x as usize] = c
        }
    }
    fn brush(&mut self, a: Pt, b: Pt, size: i32, c: Col) {
        let n = (b.0 - a.0).abs().max((b.1 - a.1).abs()).max(1);
        for i in 0..=n {
            let (x, y) = lerp(a, b, i as f32 / n as f32);
            for j in 0..size {
                let edge = if size >= 4 && (j == 0 || j == size - 1) {
                    1
                } else {
                    0
                };
                for k in edge..size - edge {
                    self.put((x + k - size / 2, y + j - size / 2), c)
                }
            }
        }
    }
    fn dot(&mut self, p: Pt, d: i32, c: Col) {
        self.brush(p, p, d, c)
    }
    fn stroke(&mut self, a: Pt, b: Pt, d: i32, ramp: [Col; 3], lit: bool) {
        self.brush(a, b, d, ramp[0]);
        self.brush(a, b, d - 1, ramp[1]);
        if lit {
            self.brush(
                add(a, (-1, -1)),
                add(lerp(a, b, 0.72), (-1, -1)),
                (d - 3).max(1),
                ramp[2],
            );
        }
    }
    fn finish(&self, out: &mut Canvas, p: Pt, flip: bool) {
        for y in 0..44 {
            for x in 0..48 {
                let c = self.0[y][x];
                let col = if c != BLANK {
                    c
                } else if x > 0 && self.0[y][x - 1] != BLANK
                    || x < 47 && self.0[y][x + 1] != BLANK
                    || y > 0 && self.0[y - 1][x] != BLANK
                    || y < 43 && self.0[y + 1][x] != BLANK
                {
                    EDGE
                } else {
                    continue;
                };
                out.put(
                    p.0 + if flip { 47 - x as i32 } else { x as i32 },
                    p.1 + y as i32,
                    col,
                );
            }
        }
    }
    fn face(&mut self, center: Pt, view: i32, p: &Paint, look: usize, low: bool) {
        // Profile, three-quarter, face-on, three-quarter rear, rear.
        const HEADS: [[&str; 8]; 5] = [
            [
                "..hllh..", ".dlhhhd.", "dhhddds.", "dhhtse..", "ddstfes.", ".dttffs.", "..dtsf..",
                "...ttt..",
            ],
            [
                "..hllh..", ".dlhhhd.", "dhhddhd.", "dhstsfs.", "ddtesee.", ".dtssff.", "..tssts.",
                "...ttt..",
            ],
            [
                "..hllh..", ".dlhhhd.", "dhhddhd.", "dhtssfd.", "tsefset.", ".tssfs..", "..tsts..",
                "...tt...",
            ],
            [
                "..hllh..", ".dlhhhd.", "dhhhhhd.", "dhhhhhd.", "ddhhdst.", ".ddhdts.", "..ddtt..",
                "...tt...",
            ],
            [
                "..hllh..", ".dlhhhd.", "dhhhhhd.", "dhhhhhd.", "tdhhhdt.", ".dddddd.", "..dttd..",
                "...tt...",
            ],
        ];
        let at = |x: i32, y: i32| {
            if low {
                (center.0 + 3 - y, center.1 + x - 3)
            } else {
                (center.0 + x - 3, center.1 + y - 3)
            }
        };
        for (y, row) in HEADS[view as usize].iter().enumerate() {
            for (x, b) in row.bytes().enumerate() {
                let c = match b {
                    b'l' => p.hair[2],
                    b'h' => p.hair[1],
                    b'd' => p.hair[0],
                    b't' => p.skin[0],
                    b's' => p.skin[1],
                    b'f' => p.skin[2],
                    b'e' => EDGE,
                    _ => continue,
                };
                self.put(at(x as i32, y as i32), c);
            }
        }
        if let Some(style) = p.profile {
            self.haircut(&at, view, style, p);
            return;
        }
        match look {
            0 | 3 | 9 => {
                self.put(at(1, 0), p.hair[1]);
                self.put(at(0, 2), p.hair[2]);
                self.put(at(1, 3), p.hair[1]);
            }
            1 | 6 | 11 => {
                self.put(at(3, 0), p.hair[1]);
                self.put(at(2, 2), p.hair[1]);
                if view < 3 {
                    self.put(at(4, 2), p.skin[1]);
                }
            }
            2 | 7 | 8 => {
                self.brush(at(1, 1), at(4, 0), 2, p.hair[2]);
                self.put(at(0, 5), p.hair[0]);
                self.put(at(0, 6), p.hair[1]);
            }
            5 => {
                self.brush(at(1, 1), at(5, 1), 3, p.hair[1]);
                self.put(at(0, 1), p.hair[2]);
            }
            _ => {}
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Pose {
    pub hip: Pt,
    pub neck: Pt,
    pub head: Pt,
    pub feet: [Pt; 2],
    pub knees: [Pt; 2],
    pub hands: [Pt; 2],
    pub elbows: [Pt; 2],
    pub prone: bool,
}
pub(super) fn flip(m: Man) -> bool {
    matches!(m.face, 3..=5)
}
fn view(m: Man) -> i32 {
    match m.face {
        3 => 1,
        4 => 0,
        5 => 7,
        n => n,
    }
}
fn local(m: Man) -> Pt {
    if flip(m) {
        (47 - m.aim.0, m.aim.1)
    } else {
        m.aim
    }
}
pub(super) fn pose(m: Man) -> Pose {
    let side = view(m);
    let forward = match side {
        0 => 1.,
        1 | 7 => 0.71,
        _ => 0.,
    };
    let depth = match side {
        1 => 0.65,
        7 => -0.65,
        2 => 1.,
        6 => -1.,
        _ => 0.,
    };
    let gait = if m.act == Action::Run {
        1.
    } else if m.moving && m.act == Action::Ready {
        0.44
    } else {
        0.
    };
    let wave = m.phase * std::f32::consts::FRAC_PI_4;
    let bob = ((wave * 2.).cos() * gait).round() as i32;
    let lean = (3. * forward * gait) as i32;
    let mut b = Pose {
        hip: (23, 23 + bob),
        neck: (23 + lean, 11 + bob),
        head: (23 + lean + forward as i32, 6 + bob),
        ..Default::default()
    };
    // Explicit stride keys. The planted foot moves backwards, then lifts at
    // the heel while the other knee swings forward.
    const CYCLE: [(Pt, Pt); 8] = [
        ((7, 8), (10, 16)),
        ((3, 8), (4, 17)),
        ((0, 8), (-3, 17)),
        ((-4, 7), (-10, 14)),
        ((-4, 6), (-13, 10)),
        ((0, 7), (-9, 6)),
        ((7, 4), (0, 10)),
        ((9, 4), (8, 12)),
    ];
    for k in 0..2 {
        let sign = 2 * k as i32 - 1;
        let phase = (m.phase + 4. * k as f32).rem_euclid(8.);
        let j = phase as usize;
        let (ka, fa) = CYCLE[j];
        let (kb, fb) = CYCLE[(j + 1) % 8];
        let a = lerp(ka, kb, phase.fract());
        let f = lerp(fa, fb, phase.fract());
        let stance = if side == 0 { 2 } else { 4 };
        let run = |d: Pt, gap: i32, st: i32| {
            let x = (forward * d.0 as f32).round() as i32;
            let y = (depth * d.0 as f32 * 0.28).round() as i32;
            add(b.hip, (x + gap * sign, (d.1 + y).min(st - bob)))
        };
        b.knees[k] = lerp((23 + sign * stance, 31), run(a, stance - 1, 10), gait);
        b.feet[k] = lerp((23 + sign * (stance + 1), 40), run(f, stance - 1, 17), gait);
        let swing = (phase * std::f32::consts::FRAC_PI_4 + 0.45).cos();
        let stride = if side == 0 { 2 } else { 5 };
        let sx = sign * stride;
        b.elbows[k] = lerp(
            add(b.neck, (sx + sign, 7)),
            add(b.neck, (sx + (-swing * forward * 6.) as i32 - 1, 7)),
            gait,
        );
        b.hands[k] = lerp(
            add(b.neck, (sx + sign * 2, 13)),
            add(
                b.neck,
                (
                    sx + (-swing * 6. * forward + 4. * forward) as i32,
                    7 + (swing * 5. + swing * depth * 2.) as i32,
                ),
            ),
            gait,
        );
    }
    match m.act {
        Action::Kick => {
            let r = m.age.clamp(-1., 1.);
            let aim = local(m);
            let wind = (-r).max(0.);
            let follow = r.max(0.);
            let reach = ((aim.0 - 23).abs() / 3).clamp(0, 4);
            let toe = (aim.0.clamp(12, 40) - 3, (aim.1 - 2).clamp(25, 40));
            let swing = if r <= 0. {
                lerp(toe, (8, 26), wind)
            } else {
                lerp(toe, (39, 24), follow)
            };
            b.hip = (23, 23);
            b.neck = (21 - (reach / 2) + (follow * 5.) as i32, 11);
            b.head = add(b.neck, (2, -5));
            b.knees = [(23, 31), lerp((29, 28), (17, 30), wind)];
            b.feet = [(19, 40), swing];
            if r > 0. {
                b.knees[1] = lerp((29, 28), (31, 25), follow)
            }
            b.elbows = [(28, 17), (13, 13)];
            b.hands = [
                lerp((34, 14), (33, 19), follow),
                lerp((8, 16), (11, 20), wind),
            ];
        }
        Action::Header => {
            let t = 1. - m.age.abs().min(1.);
            b.hip = (21, 23 - (4. * t) as i32);
            let aim = local(m);
            let top = lerp(
                (22, 7),
                ((aim.0 - 4).clamp(18, 34), (aim.1 + 3).clamp(4, 12)),
                t,
            );
            b.neck = add(top, (-3, 5));
            b.head = top;
            b.elbows = [(12, 17), (31, 17)];
            b.hands = [(9, 12), (37, 14)];
            b.knees = [(16, 30), (29, 27)];
            b.feet = [(10, 36), (25, 36)];
        }
        Action::Wall => {
            let lift = (m.age * 6.) as i32;
            for a in [&mut b.hip, &mut b.neck, &mut b.head] {
                a.1 -= lift.min(2)
            }
            b.hands = [(23, 21), (25, 21)];
            b.elbows = [(18, 18), (28, 18)];
            b.feet = [(21, 40 - lift), (26, 40 - lift)];
            b.knees = [(21, 31 - lift), (26, 31 - lift)];
        }
        Action::Ready => {
            b.hip = (23, 25);
            b.neck = (26, 14);
            b.head = (28, 9);
            b.elbows = [(19, 20), (31, 20)];
            b.hands = [(24, 22), (37, 20)];
            if m.age > 0.5 {
                b.elbows = [(17, 11), (33, 11)];
                b.hands = [(13, 5), (38, 5)];
            }
            b.knees = [(19, 31), (32, 30)];
            b.feet = [(14, 40), (31, 40)];
        }
        Action::Cheer | Action::Arms => {
            b.elbows = [(13, 11), (33, 11)];
            b.hands = [(7, 11), (39, 11)];
            if m.act == Action::Cheer {
                b.elbows = [(15, 9), (31, 9)];
                b.hands = [(12, 3), (34, 3)];
            }
        }
        Action::Dive | Action::Slide => {
            // A keeper reaches towards the actual ball only within arm's
            // length. Outfield slides lead with the boot.
            let drop = (m.age * 0.5).clamp(0., 1.);
            let crouch = (-m.age).clamp(0., 1.);
            let at = |a, b, c| lerp(lerp(a, b, drop), c, crouch);
            b.hip = at((17, 24), (18, 37), (20, 26));
            b.neck = at((27, 17), (30, 35), (24, 15));
            b.head = at((31, 14), (35, 33), (26, 10));
            b.prone = m.age > 0.65;
            b.knees = [
                at((11, 28), (10, 36), (15, 32)),
                at((13, 32), (10, 39), (28, 32)),
            ];
            b.feet = [
                at((4, 26), (4, 31), (10, 40)),
                at((7, 38), (3, 39), (27, 40)),
            ];
            let mut hand = at((42, 8), (43, 35), (36, 14));
            let target = local(m);
            if (target.0 - hand.0).abs() < 15 && (target.1 - hand.1).abs() < 16 {
                hand = (
                    target.0.clamp(34, 44),
                    target
                        .1
                        .clamp((b.neck.1 - 14).max(4), (b.neck.1 + 10).min(40)),
                );
            }
            b.hands = [add(hand, (-2, -3)), add(hand, (-1, 4))];
            b.elbows = [
                lerp(add(b.neck, (-4, -4)), hand, 0.53),
                lerp(add(b.neck, (0, 7)), hand, 0.53),
            ];
            if !m.keeper() {
                b.hip = at((24, 26), (23, 37), (20, 25));
                b.neck = at((16, 18), (12, 33), (22, 15));
                b.head = at((14, 13), (9, 29), (24, 9));
                b.prone = false;
                b.hands = [(5, 33), (26, 21)];
                b.elbows = [(8, 26), (22, 22)];
                b.feet = [(40, 39), (35, 37)];
                b.knees = [(32, 32), (26, 31)];
            }
        }
        _ => {}
    }
    b
}

fn arm(c: &mut Cell, p: &Paint, m: Man, b: &Pose, k: usize, shoulder: Pt) {
    let hand = b.hands[k];
    let elbow = b.elbows[k];
    let cuff = lerp(shoulder, elbow, 0.64);
    let far = k == 0;
    let shirt = if far {
        [p.kit[0], p.kit[1], p.kit[2]]
    } else {
        [p.kit[0], p.kit[2], p.kit[3]]
    };
    let sleeve = if m.keeper() || p.profile.is_some_and(|s| s.sleeves) {
        shirt
    } else {
        p.skin
    };
    c.stroke(shoulder, elbow, 4, sleeve, !far);
    c.stroke(elbow, hand, if m.keeper() { 4 } else { 3 }, sleeve, !far);
    c.stroke(shoulder, cuff, 5, shirt, !far);
    c.brush(add(cuff, (-1, 0)), add(cuff, (1, 0)), 1, p.accent);
    if let Some(style) = p.profile {
        let wrist = lerp(elbow, hand, 0.65);
        if style.sleeves {
            c.dot(wrist, 3, p.kit[1]);
        }
        if style.tape && !far {
            c.dot(wrist, 3, [175, 182, 183]);
            c.put(add(wrist, (-1, -1)), [242, 239, 213]);
        }
    }
    if m.keeper() {
        c.dot(hand, 5, [33, 39, 57]);
        c.dot(hand, 4, [184, 175, 135]);
        c.dot(add(hand, (0, -1)), 3, LIGHT);
    } else {
        c.dot(hand, 3, p.skin[1]);
        c.put(add(hand, (0, -1)), p.skin[2]);
    }
}
fn leg(c: &mut Cell, p: &Paint, m: Man, b: &Pose, k: usize) {
    let sign = 2 * k as i32 - 1;
    let leg = add(
        b.hip,
        if b.prone {
            (0, sign * 2)
        } else {
            (sign * 2, 0)
        },
    );
    let knee = b.knees[k];
    let foot = b.feet[k];
    let sock = lerp(knee, foot, 0.27);
    c.stroke(leg, knee, 5, p.skin, k == 1);
    c.stroke(leg, lerp(leg, knee, 0.47), 6, p.pants, k == 1);
    c.stroke(knee, foot, 4, p.skin, k == 1);
    let shade = if k == 0 { p.kit[1] } else { p.kit[2] };
    c.stroke(sock, foot, 4, [p.kit[0], shade, p.kit[3]], k == 1);
    let (a, t) = if (foot.0 - knee.0).abs() > (foot.1 - knee.1).abs() {
        ((0, 1), (0, -1))
    } else {
        ((1, 0), (-1, 0))
    };
    c.brush(add(sock, a), add(sock, t), 1, p.accent);
    let toe = add(
        foot,
        if m.act == Action::Run && foot.0 < knee.0 - 4 && foot.1 < 36 {
            (-1, 3)
        } else if m.act == Action::Dive {
            (-1, -2)
        } else if matches!(m.act, Action::Kick | Action::Slide) && k == 1 {
            (3, 0)
        } else if matches!(view(m), 2 | 6) {
            (sign, 0)
        } else {
            (3, 0)
        },
    );
    c.brush(foot, toe, 3, BOOT);
    c.brush(add(foot, (0, 1)), add(toe, (1, 1)), 1, SOLE);
    c.put(add(foot, (1, -1)), [193, 195, 186]);
    c.put(add(foot, (0, -1)), [110, 124, 151]);
    if let Some(s) = p.profile {
        match s.variant {
            0 | 3 | 10 => c.brush(add(foot, (0, -1)), add(foot, (1, -1)), 1, [212, 207, 181]),
            2 | 6 | 8 => c.put(add(foot, (0, -1)), [174, 128, 64]),
            _ => {}
        }
        if matches!(s.variant, 2 | 5 | 9) {
            let lace = lerp(sock, foot, 0.74);
            c.brush(add(lace, a), add(lace, t), 1, [193, 198, 185]);
        }
    }
}

fn body(c: &mut Cell, p: &Paint, b: &Pose, side: i32) {
    let horizontal = b.prone;
    let back = side == 7 || side == 6;
    let half = if side == 0 { 4 } else { 5 };
    let point = |i: i32, j: i32| {
        let axis = lerp(b.neck, b.hip, j as f32 / 12.);
        if horizontal {
            add(axis, (0, i))
        } else if (b.neck.0 - b.hip.0).abs() >= 7 {
            add(
                axis,
                (
                    i,
                    if b.neck.0 > b.hip.0 {
                        i * 2 / 3
                    } else {
                        -i * 2 / 3
                    },
                ),
            )
        } else {
            add(axis, (i, 0))
        }
    };
    c.brush(point(-3, 12), point(3, 12), 5, p.pants[0]);
    c.brush(point(-3, 12), point(2, 12), 3, p.pants[1]);
    c.brush(point(-3, 12), point(-3, 14), 1, p.accent);
    for j in 0..=11 {
        let r = half
            - match j {
                0 | 10 => 1,
                7..=9 => 1,
                _ => 0,
            };
        for i in -r..=r {
            let col = match (i, j) {
                (_, 11) => p.kit[0],
                (x, _) if x == -r || x == r => p.kit[0],
                (x, _) if x == r - 1 || (j == 9 && i > 0) => p.kit[1],
                (x, 1..=4) if x <= 2 - r => p.kit[3],
                _ => p.kit[2],
            };
            c.dot(point(i, j), 2, col)
        }
    }
    for i in -3i32..=3 {
        c.put(point(i, 1 + (3 - i.abs()) / 2), p.accent);
        if i.abs() >= 2 {
            c.put(point(i, 0), p.kit[3]);
        }
    }
    c.brush(point(-1, -1), point(1, -1), 3, p.skin[0]);
    c.brush(point(-1, 9), point(1, 8), 1, p.kit[1]);
    c.brush(point(-3, 10), point(-1, 10), 1, p.kit[3]);
    if back {
        c.brush(point(-2, 3), point(2, 3), 1, p.accent);
        c.brush(point(-1, 5), point(1, 5), 1, p.kit[3]);
    } else {
        let cx = if side == 0 { 2 } else { -2 };
        c.dot(point(cx, 4), 2, p.kit[0]);
        c.put(point(cx, 4), [255, 211, 96]);
        c.brush(point(0, 6), point(2, 6), 1, p.accent);
    }
}
pub(super) fn draw(dst: &mut Canvas, origin: Pt, m: Man, kits: &[Col; 12]) {
    draw_pose(dst, origin, m, kits, pose(m))
}
pub(super) fn draw_pose(dst: &mut Canvas, origin: Pt, m: Man, kits: &[Col; 12], b: Pose) {
    paint_person(dst, origin, m, kits, b, None)
}
pub(super) fn paint_person(
    dst: &mut Canvas,
    origin: Pt,
    m: Man,
    kits: &[Col; 12],
    b: Pose,
    profile: Option<Profile>,
) {
    let mut p = Paint::new(m, kits);
    p.profile = profile;
    let mut c = Cell([[BLANK; 48]; 44]);
    let side = view(m);
    let across = if side == 0 { 2 } else { 4 };
    let shoulder = |sign| {
        add(
            b.neck,
            if b.prone {
                (0, sign * 3)
            } else {
                (sign * across, 2)
            },
        )
    };
    arm(&mut c, &p, m, &b, 0, shoulder(-1));
    leg(&mut c, &p, m, &b, 0);
    leg(&mut c, &p, m, &b, 1);
    body(&mut c, &p, &b, side);
    arm(&mut c, &p, m, &b, 1, shoulder(1));
    c.face(
        b.head,
        match side {
            0 => 0,
            1 => 1,
            2 => 2,
            7 => 3,
            _ => 4,
        },
        &p,
        m.look,
        b.prone,
    );
    c.finish(dst, origin, flip(m));
}

fn shade(d: &mut Canvas, center: Pt, w: i32, h: i32, alpha: u8) {
    for y in -h..=h {
        let r = if y.abs() == h { w * 2 / 3 } else { w };
        for x in -r..=r {
            d.shade(
                center.0 + x,
                center.1 + y,
                if y.abs() == h { alpha / 2 } else { alpha },
            )
        }
    }
}
pub(super) fn shadow(d: &mut Canvas, o: Pt, m: Man) {
    shadow_pose(d, o, m, pose(m))
}
pub(super) fn shadow_pose(d: &mut Canvas, o: Pt, m: Man, b: Pose) {
    let at = |x: i32| if flip(m) { 47 - x } else { x };
    let (w, a) = match m.act {
        Action::Dive | Action::Slide => (19, (58. + m.age * 20.) as u8),
        Action::Header | Action::Wall => (10, 44),
        Action::Run => (11, 73),
        _ => (9, 84),
    };
    shade(d, add(o, (at(b.hip.0) + 3, 41)), w, 2, a);
    for foot in b.feet {
        if foot.1 >= 37 {
            shade(d, add(o, (at(foot.0) + 1, 41)), 4, 1, 112)
        }
    }
    if !b.prone {
        let x = at(b.hip.0) + 6;
        for j in 0..5 {
            shade(d, add(o, (x + 2 * j, 42 + j)), 4, 0, 81)
        }
        shade(d, add(o, (x + 10, 47)), 2, 1, 50)
    }
}
pub(super) fn ball_shadow(d: &mut Canvas, b: Ball) {
    let h = (b.ground.1 - b.p.1 - 8).clamp(0, 40);
    shade(d, b.ground, 6 - h / 15, 2, (154 - 2 * h) as u8)
}
pub(super) fn match_ball(d: &mut Canvas, b: Ball, venue: Venue) {
    let (x, y) = b.p;
    let angle = if venue.effects {
        b.spin * std::f32::consts::TAU / 12.
    } else {
        0.
    };
    let (sn, cs) = angle.sin_cos();
    for j in -6..=6 {
        for i in -6..=6 {
            let r = i * i + j * j;
            if r > 40 {
                continue;
            }
            let u = (cs * i as f32 - sn * j as f32).round() as i32;
            let v = (sn * i as f32 + cs * j as f32).round() as i32;
            let dark = if r <= 4 {
                true
            } else if r >= 15 {
                [(0, -5), (-5, -1), (5, -1), (-3, 4), (3, 4)]
                    .iter()
                    .any(|&(a, b)| (u - a) * (u - a) + (v - b) * (v - b) <= 3)
            } else {
                false
            };
            let c = if r >= 30 {
                [14, 23, 37]
            } else if dark {
                [30, 34, 53]
            } else if venue.weather == Weather::Snow {
                if i + j > 2 {
                    [205, 63, 12]
                } else if i + j < -3 {
                    [255, 187, 78]
                } else {
                    [255, 104, 12]
                }
            } else if j > 3 || i + j > 5 {
                [141, 161, 178]
            } else if i + j > 2 {
                [206, 221, 222]
            } else {
                [255, 255, 249]
            };
            d.put(x + i, y + j, c)
        }
    }
    d.put(x - 2, y - 3, [255, 255, 255]);
}

// Small silhouette changes survive at normal game scale. Coordinates are
// relative to the head, so hair and beard rotate with diving goalkeepers.
impl Cell {
    fn haircut(&mut self, at: &impl Fn(i32, i32) -> Pt, view: i32, s: Profile, p: &Paint) {
        let [dark, mid, high] = p.hair;
        let [shade, skin, lit] = p.skin;
        let back = view >= 3;
        let side = view == 0 || view == 3;
        match s.variant {
            0 | 8 => {
                // side part
                self.brush(at(1, 1), at(4, 0), 2, mid);
                self.put(at(2, 0), high);
                self.put(at(3, 0), high);
                self.put(at(5, 1), dark);
                if s.variant == 8 {
                    self.put(at(0, 4), mid);
                    self.put(at(0, 5), dark);
                }
            }
            1 | 11 => {
                // tight crop
                self.brush(at(2, 0), at(5, 0), 1, dark);
                self.brush(at(2, 1), at(5, 1), 1, mid);
                self.put(at(3, 1), high);
                if !back {
                    self.put(at(5, 2), skin);
                    self.put(at(4, 2), shade);
                }
                if side {
                    self.put(at(1, 4), skin);
                }
            }
            2 | 6 => {
                // swept fringe and a short nape
                self.brush(at(1, 1), at(4, 0), 2, mid);
                self.brush(at(2, 0), at(5, 0), 1, high);
                self.put(at(5, -1), mid);
                self.put(at(6, 1), mid);
                self.put(at(0, 5), dark);
                self.put(at(0, 6), mid);
                if s.variant == 6 {
                    self.put(at(1, 6), dark);
                    self.put(at(1, 7), mid);
                }
                if back {
                    self.brush(at(1, 5), at(5, 5), 1, mid);
                }
            }
            3 | 10 => {
                // receding hairline
                self.brush(at(2, 0), at(5, 0), 1, skin);
                self.brush(at(3, 0), at(4, 0), 1, lit);
                if !back {
                    self.brush(at(3, 1), at(5, 1), 1, skin);
                    self.brush(at(4, 2), at(5, 2), 1, lit);
                }
                self.put(at(1, 2), mid);
            }
            4 | 9 => {
                // small curls
                self.brush(at(1, 1), at(5, 1), 3, mid);
                for (u, v) in [(1, 0), (3, -1), (5, 0), (6, 1), (0, 2)] {
                    self.put(at(u, v), mid);
                    self.put(at(u + 1, v + 1), dark);
                }
                self.put(at(2, 0), high);
                self.put(at(4, 1), high);
                self.put(at(0, 4), dark);
            }
            5 => {
                // close shave
                self.brush(at(2, 0), at(5, 0), 1, skin);
                self.brush(at(1, 1), at(5, 1), 1, skin);
                self.brush(at(2, 1), at(3, 0), 1, lit);
                self.brush(at(0, 2), at(5, 2), 1, shade);
                self.brush(at(2, 2), at(5, 2), 1, skin);
                if back {
                    self.brush(at(1, 3), at(5, 3), 1, shade);
                }
            }
            _ => {
                self.brush(at(1, 0), at(4, 0), 2, mid);
                self.brush(at(1, 0), at(3, 0), 1, high);
                self.put(at(1, 4), dark);
                if !back {
                    self.put(at(4, 2), mid);
                    self.put(at(5, 2), dark);
                }
            }
        }
        if s.beard && !back {
            let beard = mix(shade, dark, 68);
            self.brush(at(2, 5), at(3, 6), 1, beard);
            self.brush(at(3, 6), at(5, 6), 1, beard);
            if view == 2 {
                self.put(at(5, 5), beard)
            }
            if s.variant == 7 {
                self.brush(at(4, 5), at(5, 5), 1, dark)
            }
        }
        if side && !back {
            self.put(at(2, 4), skin);
        }
    }
}
