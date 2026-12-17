use super::*;
#[path = "pixel.rs"]
mod pixel;
#[path = "volume.rs"]
mod volume;
type Pt = (f32, f32);
fn tint(c: Col, v: f32) -> Col {
    c.map(|x| (x as f32 * v).round() as u8)
}
fn mix(a: Pt, b: Pt, t: f32) -> Pt {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}
struct Art {
    p: sk::Pixmap,
    s: f32,
    style: usize,
}
impl Art {
    fn new(w: u32, h: u32, style: usize) -> Self {
        let s = SCALES[style];
        Self {
            p: sk::Pixmap::new(w * s, h * s).unwrap(),
            s: s as f32,
            style,
        }
    }
    fn save(&self, name: &str) {
        let dir = path(self.style);
        fs::create_dir_all(&dir).unwrap();
        let mut data = self.p.data().to_vec();
        for pix in data.chunks_exact_mut(4) {
            if pix[3] != 0 && pix[3] != 255 {
                let a = pix[3] as f32;
                for c in &mut pix[..3] {
                    *c = (*c as f32 * 255. / a).round() as u8
                }
            }
        }
        image_webp::WebPEncoder::new(std::io::BufWriter::new(
            fs::File::create(dir.join(format!("{name}.webp"))).unwrap(),
        ))
        .encode(
            &data,
            self.p.width(),
            self.p.height(),
            image_webp::ColorType::Rgba8,
        )
        .unwrap();
    }
    fn brush(&self, c: Col, a: u8) -> sk::Paint<'static> {
        let mut paint = sk::Paint::default();
        paint.set_color_rgba8(c[0], c[1], c[2], a);
        paint.anti_alias = self.style != 1;
        paint
    }
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Col) {
        let s = self.s;
        self.p.fill_rect(
            sk::Rect::from_xywh(x * s, y * s, w * s, h * s).unwrap(),
            &self.brush(c, 255),
            sk::Transform::identity(),
            None,
        );
    }
    fn dot(&mut self, (x, y): Pt, w: f32, h: f32, c: Col, a: u8) {
        let s = self.s;
        let r = sk::Rect::from_xywh((x - w) * s, (y - h) * s, w * s * 2., h * s * 2.).unwrap();
        self.p.fill_path(
            &sk::PathBuilder::from_oval(r).unwrap(),
            &self.brush(c, a),
            sk::FillRule::Winding,
            sk::Transform::identity(),
            None,
        );
    }
    fn line(&mut self, a: Pt, b: Pt, w: f32, c: Col) {
        let s = self.s;
        let mut pb = sk::PathBuilder::new();
        pb.move_to(a.0 * s, a.1 * s);
        pb.line_to(b.0 * s, b.1 * s);
        self.p.stroke_path(
            &pb.finish().unwrap(),
            &self.brush(c, 255),
            &sk::Stroke {
                width: w * s,
                line_cap: sk::LineCap::Round,
                ..Default::default()
            },
            sk::Transform::identity(),
            None,
        );
    }
    fn chain(&mut self, pts: &[Pt], w: f32, c: Col) {
        for p in pts.windows(2) {
            self.line(p[0], p[1], w, c)
        }
    }
    fn pipe(&mut self, a: Pt, b: Pt, w: f32, c: Col) {
        let relief = self.style == 3;
        self.line(a, b, w + if relief { 0.10 } else { 0.30 }, [21, 23, 32]);
        if !relief {
            self.line(a, b, w, c);
            self.line(
                (a.0 + w * 0.25, a.1),
                (b.0 + w * 0.25, b.1),
                w * 0.28,
                tint(c, 0.68),
            );
            return;
        }
        for i in 0..7 {
            let f = i as f32 / 7.;
            let off = -w * f * 0.37;
            self.line(
                (a.0 + off, a.1 + off * 0.48),
                (b.0 + off, b.1 + off * 0.48),
                w * (1. - f * 0.9),
                tint(c, [0.44, 0.62, 0.8, 0.95, 1.05, 1.15, 1.22][i]),
            );
        }
    }
}
fn noise(mut n: u32) -> f32 {
    n ^= n >> 16;
    n = n.wrapping_mul(0x7feb352d);
    n ^= n >> 15;
    n = n.wrapping_mul(0x846ca68b);
    ((n ^ (n >> 16)) & 65535) as f32 / 65535.
}
fn stadium(style: usize, face: &ttf_parser::Face) {
    let mut a = Art::new(320, 112, style);
    let s = a.s;
    let w = a.p.width();
    let grass = [[0; 3], [94, 119, 38], [98, 146, 61], [42, 119, 65]][style];
    for (n, px) in a.p.data_mut().chunks_exact_mut(4).enumerate() {
        let x = (n as u32 % w) as f32 / s;
        let y = (n as u32 / w) as f32 / s;
        let t = (y - 45.) / 67.;
        let u = (x - 159.5) / (100. + 110. * t);
        let stripe = if ((u * 8.).floor() as i32) & 1 == 0 {
            1.08
        } else {
            0.94
        };
        let d = noise(n as u32) - 0.5;
        let grain = noise((x * 1.6) as u32 + 800 * (y * 2.7) as u32) - 0.5;
        let light = match style {
            1 => 1. + d * 0.17 + grain * 0.19,
            2 => 0.93 + 0.12 * t + d * 0.08 + grain * 0.06,
            _ => {
                0.88 + t * 0.22 + 0.19 * ((x - 170.) / 60.).cos() + d * 0.18 + grain * 0.09
                    - 0.32 * (-t * 12.).exp()
                    - if y < 50. + (x * 0.075).cos() * 1.8 {
                        0.14
                    } else {
                        0.
                    }
            }
        };
        let c = if y < 45. {
            [38, 35, 46]
        } else {
            tint(grass, stripe * light)
        };
        px[..3].copy_from_slice(&c);
        px[3] = 255;
    }
    let crowd = [
        [196, 65, 41],
        [251, 193, 85],
        [130, 68, 35],
        [71, 82, 130],
        [212, 198, 154],
        [67, 51, 48],
        [184, 119, 68],
        [147, 45, 33],
        [215, 210, 198],
        [54, 95, 108],
    ];
    for j in 0..19 {
        let y = j as f32 * 1.98 - 1.;
        let band = if j % 6 == 0 { 0.66 } else { 1. };
        a.rect(0., y - 1.2, 320., 0.4, [74, 64, 61]);
        for k in 0..180 {
            let n = j * 4000 + k * 12;
            let x = k as f32 * 1.83 + noise(n) * 0.63 + if j % 2 == 0 { 0.7 } else { 0. };
            let y = y + noise(n + 1) * 0.54;
            let h = if style == 3 { 0.5 + y * 0.015 } else { 0.93 };
            let c = tint(
                crowd[(noise(n + 3) * 9.99) as usize],
                (0.55 + noise(n + 4) * 0.61) * band * h,
            );
            if (x % 73. - 33.).abs() < 1.45 {
                a.rect(x - 1., y, 2., 0.6, [108, 99, 94]);
                continue;
            }
            if style == 1 {
                a.rect(x - 0.8, y, 1.6, 1.4, c);
                a.rect(x - 0.35, y - 0.85, 0.8, 0.85, [186, 147, 94]);
                continue;
            }
            a.dot((x, y + 0.94), 0.94, 1.14, c, 255);
            a.dot(
                (x, y - 0.19),
                0.55,
                0.68,
                tint([210, 154, 107], h * (0.6 + noise(n + 6) * 0.43)),
                255,
            );
            a.dot(
                (x, y - 0.57),
                0.59,
                0.41,
                tint([72, 49, 38], 0.5 + noise(n + 7) * 1.6),
                255,
            );
            if noise(n + 8) > 0.88 {
                a.line((x - 0.62, y + 0.75), (x - 1.11, y - 0.7), 0.33, c);
                a.line((x + 0.62, y + 0.75), (x + 1.11, y - 0.7), 0.33, c)
            }
            if style == 3 {
                a.dot((x - 0.33, y + 0.68), 0.41, 0.27, [255, 224, 175], 75)
            }
        }
    }
    a.rect(0., 34.5, 320., 10.5, [32, 38, 53]);
    a.rect(0., 35., 320., 0.54, [177, 172, 174]);
    a.rect(0., 36., 320., 0.26, [123, 127, 131]);
    for i in 0..9 {
        let x = i as f32 * 46. - 24.;
        let (label, bg, fg) = match i % 5 {
            0 => ("SPORT  91", [59, 65, 108], [249, 243, 216]),
            1 => ("KRON", [179, 93, 26], [255, 240, 172]),
            2 => ("BALLSPORT", [242, 235, 201], [36, 54, 104]),
            3 => ("BMP  PRO", [25, 24, 106], [255, 244, 218]),
            _ => ("AMIGA", [236, 231, 207], [45, 62, 132]),
        };
        a.rect(x, 37., 45.6, 7.8, [199, 190, 160]);
        a.rect(x + 0.33, 37.35, 44.9, 7.1, bg);
        a.rect(x + 0.33, 43.72, 44.9, 0.7, [180, 42, 37]);
        text(
            &mut a.p,
            face,
            label,
            ((x + 22.9) * s) as i32,
            (40.24 * s) as i32,
            (7.7 * s) as u32,
            fg,
            true,
        );
    }
    if style == 2 {
        for j in 0..29 {
            let x = j as f32 * 11.4 + noise(j + 44) * 5.;
            let y = 5. + noise(j + 33) * 23.;
            let c = crowd[(noise(j + 18) * 9.) as usize];
            a.line((x, y), (x, y + 3.4), 0.18, [246, 220, 192]);
            a.chain(&[(x, y + 0.6), (x + 1.6, y), (x + 3.8, y + 0.6)], 1.2, c);
            a.chain(
                &[(x, y + 1.3), (x + 1.6, y + 0.7), (x + 3.8, y + 1.3)],
                0.4,
                [240, 228, 193],
            );
        }
    }
    if style == 3 {
        for j in 0..3 {
            let y = 9. + j as f32 * 11.;
            a.rect(0., y, 320., 1.4, [40, 42, 49]);
            a.rect(0., y, 320., 0.24, [184, 175, 145]);
            for k in 0..26 {
                a.rect(k as f32 * 12.7, y - 1.6, 0.24, 2.4, [162, 155, 128]);
            }
        }
    }
    let ink = if style == 1 {
        [213, 193, 152]
    } else {
        [231, 232, 199]
    };
    a.line((159.5, 45.), (159.5, 111.), 0.66, ink);
    a.line((0., 111.5), (319.9, 111.5), 0.72, ink);
    for i in 0..2 {
        let m = |x: f32, y| (if i == 0 { x } else { 319. - x }, y);
        a.line(m(60., 45.), m(-5.7, 80.), 0.65, ink);
        a.chain(
            &[m(41.23, 55.), m(77.5, 55.), m(31., 91.), m(-2., 91.)],
            0.63,
            ink,
        );
        a.chain(
            &[m(26.2, 63.), m(39., 63.), m(22., 74.5), m(4.62, 74.5)],
            0.57,
            ink,
        );
        a.dot(m(44., 70.), 0.71, 0.44, ink, 255);
        let arc: Vec<_> = (0..=32)
            .map(|k| {
                let v = k as f32 / 32.;
                m(
                    62. - 8. * v + 8.8 * (std::f32::consts::PI * v).sin(),
                    67. + 6.2 * v - 0.8 * (std::f32::consts::TAU * v).sin(),
                )
            })
            .collect();
        a.chain(&arc, 0.49, ink);
        goal(&mut a, i == 1, false);
    }
    let mut ring = vec![];
    for k in 0..=60 {
        let f = k as f32 * std::f32::consts::TAU / 60.;
        ring.push((159.5 + 6.5 * f.cos(), 73. + 2.6 * f.sin()))
    }
    a.chain(&ring, 0.53, ink);
    a.dot((159.5, 73.), 0.58, 0.44, ink, 255);
    a.save("Stadion");
}
fn pose(id: usize) -> [Pt; 8] {
    // Head, waist, two hands, knees and boots. Reuse the mirrored animation cycles.
    // The referee has a shorter, independent run cycle.
    let n = if id >= 118 {
        [
            0, 1, 2, 3, 4, 5, 6, 7, 28, 29, 30, 31, 32, 33, 51, 52, 53, 54, 55, 56, 57, 58, 28, 28,
        ][id - 118]
    } else {
        id % 59
    };
    let (i, flip) = if n >= 34 { (58 - n, true) } else { (n, false) };
    let mut pts = match i {
        10 => [
            (9., 4.),
            (5., 6.6),
            (8.3, 1.3),
            (10.7, 5.5),
            (3., 7.5),
            (6.6, 8.2),
            (0.7, 7.4),
            (9., 9.6),
        ],
        11 => [
            (6., 4.),
            (5.8, 7.3),
            (3.4, 1.4),
            (5.5, 7.5),
            (4., 7.7),
            (7., 8.7),
            (1.6, 7.4),
            (10., 9.7),
        ],
        12 => [
            (9., 4.),
            (6., 7.),
            (7.5, 2.4),
            (10.5, 5.4),
            (4.5, 8.),
            (6., 8.3),
            (2.6, 10.),
            (6.6, 9.3),
        ],
        13 => [
            (10., 6.5),
            (5.4, 7.),
            (9.5, 2.4),
            (11., 7.6),
            (3.8, 7.),
            (3.6, 8.4),
            (1.4, 7.6),
            (2.5, 9.4),
        ],
        14 => [
            (10.7, 9.),
            (5., 8.9),
            (7.7, 7.6),
            (8.5, 10.),
            (3.7, 8.4),
            (3.6, 9.5),
            (1.5, 7.6),
            (1.6, 9.5),
        ],
        22 => [
            (9.7, 3.),
            (6.3, 6.6),
            (6.5, 3.3),
            (9.5, 7.3),
            (4.7, 8.),
            (6., 8.),
            (3., 9.),
            (7.5, 9.),
        ],
        23 => [
            (10.7, 6.),
            (5.4, 6.9),
            (8.5, 3.3),
            (9.6, 8.4),
            (5.4, 4.4),
            (3.2, 6.6),
            (4.3, 2.4),
            (1.5, 6.5),
        ],
        24 => [
            (10.7, 8.8),
            (5., 8.9),
            (10.6, 7.5),
            (7.6, 7.5),
            (3., 8.3),
            (3.9, 9.6),
            (1.3, 8.3),
            (3., 10.),
        ],
        _ => {
            let (l, r, k, j, f, g) = match i {
                1 | 9 => (
                    (3.3, 5.5),
                    (9.4, 5.4),
                    (4.7, 8.),
                    (7.5, 7.7),
                    (3.5, 10.),
                    (if i == 9 { 8.8 } else { 6.5 }, 9.4),
                ),
                2 | 8 => (
                    (4.4, 4.7),
                    (6.8, 6.4),
                    (5.6, 8.6),
                    (7.2, 7.4),
                    (4.6, 10.),
                    (8.7, 8.6),
                ),
                3 => (
                    (5.5, 5.7),
                    (6.6, 5.4),
                    (5.7, 8.),
                    (6.4, 8.),
                    (5.3, 10.),
                    (6.2, 9.2),
                ),
                4 => (
                    (5.3, 5.7),
                    (6.6, 5.4),
                    (5.2, 8.),
                    (7.4, 7.6),
                    (4.3, 10.),
                    (8.6, 9.1),
                ),
                5 => (
                    (4.2, 5.5),
                    (8.6, 5.5),
                    (5.3, 7.7),
                    (6.5, 8.),
                    (3.3, 9.6),
                    (7.6, 10.),
                ),
                7 => (
                    (3.4, 5.3),
                    (9.3, 5.4),
                    (4.7, 7.7),
                    (7.5, 7.6),
                    (3.6, 9.5),
                    (6.5, 9.4),
                ),
                16 => (
                    (3.4, 5.4),
                    (9.5, 5.4),
                    (4.3, 8.3),
                    (6.5, 8.2),
                    (6., 9.1),
                    (5.6, 10.),
                ),
                17 => (
                    (3.4, 4.7),
                    (6.6, 5.3),
                    (4.6, 8.),
                    (6.3, 7.4),
                    (3.4, 10.),
                    (8.5, 9.4),
                ),
                18 => (
                    (4.5, 6.6),
                    (8.5, 6.6),
                    (5.4, 8.),
                    (7.4, 8.6),
                    (4.3, 9.6),
                    (6.5, 10.),
                ),
                19 | 20 => (
                    (3.4, 3.4),
                    (8.6, 5.5),
                    (5.4, 8.),
                    (6.8, 8.2),
                    (4.3, 9.3),
                    (6.4, if i == 19 { 8.9 } else { 9.5 }),
                ),
                26 => (
                    (2.3, 3.5),
                    (9.6, 3.5),
                    (5.5, 8.),
                    (6.6, 8.),
                    (5.4, 10.),
                    (6.6, 10.),
                ),
                27 => (
                    (2.5, 0.6),
                    (9.5, 0.6),
                    (5.5, 8.),
                    (6.6, 8.),
                    (5.4, 10.),
                    (6.6, 10.),
                ),
                _ => (
                    (4.3, if i == 6 { 6.6 } else { 5.5 }),
                    (7.7, if i == 6 { 5.4 } else { 6.4 }),
                    (5.4, 8.),
                    (6.6, 8.),
                    (5.4, if i == 29 || i == 32 { 9.3 } else { 10. }),
                    (6.7, if i == 30 || i == 33 { 9.3 } else { 10. }),
                ),
            };
            [
                (
                    match i {
                        17 => 5.,
                        19 | 20 => 7.,
                        _ => 6.,
                    },
                    if i == 18 { 2.1 } else { 1.1 },
                ),
                (
                    if i == 17 { 5.2 } else { 6. },
                    if i == 18 { 6.9 } else { 6.1 },
                ),
                l,
                r,
                k,
                j,
                f,
                g,
            ]
        }
    };
    if flip {
        for p in &mut pts {
            p.0 = 12. - p.0
        }
    }
    pts
}
fn figure(a: &mut Art, id: usize) {
    let s = a.style;
    let off = ((id % 24 * 12) as f32, (id / 24 * 11) as f32);
    let mut p = pose(id);
    for t in &mut p {
        t.0 += off.0;
        t.1 += off.1;
    }
    let [head, waist, _, _, _, _, _, _] = p;
    let d = (head.0 - waist.0, head.1 - waist.1);
    let len = d.0.hypot(d.1);
    let side = (-d.1 / len, d.0 / len);
    let shift = |p: Pt, k: f32| (p.0 + k * side.0, p.1 + k * side.1);
    let shoulder = mix(waist, head, 0.63);
    let skin = if s == 3 {
        [209, 151, 108]
    } else {
        [233, 169, 112]
    };
    let kit = if id < 118 { [195, 0, 0] } else { [42, 47, 51] };
    let shorts = if id < 118 { [0, 0, 194] } else { [25, 26, 34] };
    let shade = if id < 118 { [0, 178, 0] } else { [36, 40, 44] };
    let black = [22, 19, 28];
    for k in 0..2 {
        let sign = k as f32 * 2. - 1.;
        let leg = shift(waist, sign * 0.49);
        let knee = p[k + 4];
        let foot = p[k + 6];
        a.pipe(leg, knee, 0.8, skin);
        a.pipe(knee, foot, 0.68, kit);
        a.line(knee, mix(knee, foot, 0.21), 0.69, [246, 231, 201]);
        let dx = if id % 59 > 33 || id >= 132 {
            -0.45
        } else {
            0.45
        };
        a.pipe(
            (foot.0 - 0.18 * dx, foot.1),
            (foot.0 + dx, foot.1 + 0.07),
            0.59,
            black,
        );
        a.line(
            (foot.0, foot.1 - 0.12),
            (foot.0 + dx * 0.65, foot.1 - 0.1),
            0.11,
            [204, 202, 192],
        );
        a.pipe(mix(leg, shoulder, 0.28), mix(leg, knee, 0.31), 1.02, shorts);
        let sh = shift(shoulder, sign * 1.03);
        let hand = p[2 + k];
        let elbow = shift(mix(sh, hand, 0.55), sign * 0.19);
        a.pipe(sh, elbow, 0.69, skin);
        a.pipe(elbow, hand, 0.52, skin);
        a.dot(hand, 0.34, 0.35, skin, 255);
        a.pipe(sh, mix(sh, elbow, 0.67), 0.93, kit);
    }
    a.pipe(mix(waist, head, 0.28), shoulder, 2.1, kit);
    a.line(
        shift(mix(waist, head, 0.22), 0.77),
        shift(shoulder, 0.85),
        0.36,
        shade,
    );
    a.line(
        shift(mix(waist, head, 0.17), -0.88),
        shift(mix(waist, head, 0.17), 0.88),
        0.12,
        [226, 223, 212],
    );
    a.dot(shoulder, 0.59, 0.36, [237, 218, 191], 255);
    let back = if id >= 118 {
        matches!(id,118..=120|126..=128|137..=141)
    } else {
        matches!(id%59,0..=2|28..=30|56..=58)
    };
    let dir = if id % 59 > 33 || id >= 132 { -1. } else { 1. };
    if s == 2 {
        a.dot(head, 1.21, 1.15, black, 255);
    } else {
        a.dot(head, 1.04, 1.1, black, 255);
    }
    if !back {
        a.dot(
            (head.0 + 0.09 * dir, head.1 + 0.08),
            0.86,
            0.92,
            tint(skin, 0.8),
            255,
        );
        a.dot((head.0 + dir * 0.3, head.1 + 0.05), 0.67, 0.78, skin, 255);
        a.dot((head.0 + dir * 0.61, head.1 + 0.09), 0.13, 0.14, black, 255);
        a.dot((head.0 + dir * 0.94, head.1 + 0.31), 0.18, 0.12, skin, 255);
    } else {
        a.line(
            (shoulder.0, shoulder.1 + 0.59),
            (shoulder.0, shoulder.1 + 1.34),
            0.2,
            [242, 240, 230],
        );
    }
    a.dot(
        (head.0 - 0.07 * dir, head.1 - 0.49),
        0.93,
        0.58,
        [70, 40, 25],
        255,
    );
    a.dot(
        (head.0 - 0.39, head.1 - 0.75),
        0.39,
        0.16,
        [133, 85, 51],
        225,
    );
}
fn cast(style: usize) {
    let mut a = Art::new(288, 77, style);

    for id in 0..146 {
        let x = (id % 24) * 12;
        let y = (id / 24) * 11;
        if id == 145 {
            a.dot(
                (x as f32 + 6.5, y as f32 + 5.5),
                1.46,
                0.64,
                [16, 18, 19],
                184,
            );
            continue;
        }
        if style == 3 {
            volume::bake(&mut a, id, false);
            continue;
        }
        if id >= 142 {
            let center = (x as f32 + 6.5, y as f32 + 4.5);
            a.dot(center, 1.54, 1.54, [19, 22, 32], 255);
            a.dot(center, 1.36, 1.36, [173, 178, 172], 255);
            a.dot(
                (center.0 - 0.16, center.1 - 0.18),
                1.14,
                1.13,
                [255, 251, 232],
                255,
            );
            for k in 0..6 {
                let angle = (id as f32) * 0.46 + k as f32 * 1.257;
                let r = if k == 5 { 0. } else { 1.14 };
                a.dot(
                    (center.0 + angle.cos() * r, center.1 + angle.sin() * r),
                    0.36,
                    0.36,
                    [24, 26, 33],
                    255,
                )
            }
            continue;
        }
        if style != 1 {
            figure(&mut a, id);
            continue;
        }
        pixel::player(&mut a, id, false);
    }
    if style == 1 {
        let mut keeper = Art::new(288, 55, 1);
        for id in 0..118 {
            pixel::player(&mut keeper, id, true)
        }
        keeper.save("Torwart");
    }
    if style == 3 {
        volume::shadows(&a);
        let mut keeper = Art::new(288, 55, 3);
        for id in 0..118 {
            volume::bake(&mut keeper, id, true)
        }
        keeper.save("Torwart");
    }
    a.save("Figuren");
    let mut g = Art::new(47, 20, style);
    for right in [false, true] {
        goal(&mut g, right, true);
    }
    g.save("Tore");
}
pub fn generate(face: &ttf_parser::Face) {
    for i in 1..=3 {
        stadium(i, face);
        cast(i)
    }
}
// Coordinates are in pitch space. The near post and side net use the
// original foreground cells. The far post and rear net stay behind the actors.
fn goal(a: &mut Art, right: bool, front: bool) {
    let m = |p: Pt| {
        let span = if front { 47. } else { 319. };
        (
            if right { span - p.0 } else { p.0 },
            p.1 - if front { 54. } else { 0. },
        )
    };
    let near = (6.50, 73.50);
    let far = (25.40, 63.44);
    let low = (6.50, 62.66);
    let high = (25.40, 53.35);
    let back = (0.60, 73.24);
    let rear = (19.92, 63.17);
    let roof = (2.84, 62.54);
    let peak = (21.98, 53.24);
    let pixel = a.style == 1;
    let spatial = a.style == 3;
    let thread = if pixel { 0.23 } else { 0.13 };
    let twine = if pixel {
        [201, 195, 154]
    } else {
        [215, 219, 201]
    };
    let steel = [149, 158, 149];
    let white = if pixel {
        [251, 239, 205]
    } else {
        [255, 255, 248]
    };
    let bar = |a: &mut Art, p: Pt, q: Pt| {
        let (x, y) = (m(p), m(q));
        let offset = |v: Pt, h: f32| (v.0 + h * 0.52, v.1 + h);
        a.line(offset(x, 0.12), offset(y, 0.12), 1.12, [61, 72, 65]);
        a.line(x, y, 1.02, if spatial { [167, 182, 193] } else { white });
        if spatial {
            a.line(offset(x, -0.13), offset(y, -0.13), 0.66, white);
        }
    };
    let net = |a: &mut Art, p: Pt, q: Pt, r: Pt, s: Pt, n: usize, k: usize, c: Col| {
        // p-q on top, r-s at the ground. Keep all four corners attached.
        let at = |u: f32, v: f32| {
            let (x, y) = mix(mix(p, q, u), mix(r, s, u), v);
            let slack = 4. * u * (1. - u);
            m((x - 0.44 * slack * v * (1. - v), y + 0.54 * slack * (1. - v)))
        };
        for j in 0..=k {
            let v = j as f32 / k as f32;
            for i in 0..n {
                a.line(
                    at(i as f32 / n as f32, v),
                    at((i + 1) as f32 / n as f32, v),
                    thread,
                    c,
                );
            }
        }
        for i in 0..=n {
            let u = i as f32 / n as f32;
            a.line(at(u, 0.), at(u, 1.), thread, c);
        }
    };
    if !front {
        // Ground shadow and rear support rails. The goal mouth stays open.
        if spatial {
            a.line(m(back), m(rear), 0.92, [38, 72, 43]);
            a.line(m(near), m((11.8, 75.6)), 0.56, [36, 75, 49]);
            a.line(m((11.8, 75.6)), m((30.7, 65.6)), 0.56, [36, 75, 49]);
            a.line(m(far), m((30.7, 65.6)), 0.56, [36, 75, 49]);
        }
        net(
            a,
            roof,
            peak,
            back,
            rear,
            if pixel { 13 } else { 18 },
            if pixel { 7 } else { 10 },
            if spatial {
                [161, 183, 161]
            } else {
                [191, 192, 161]
            },
        );
        net(a, peak, high, rear, far, 4, 8, twine);
        net(a, roof, peak, low, high, 16, 3, twine);
        a.chain(&[m(near), m(back), m(rear), m(far)], 0.34, steel);
        a.chain(&[m(back), m(roof), m(peak), m(rear)], 0.28, steel);
        a.line(m(peak), m(high), 0.36, twine);
        bar(a, high, far);
        bar(a, low, high);
    } else {
        net(a, roof, low, back, near, 4, 8, twine);
        a.chain(&[m(back), m(roof), m(low)], 0.38, twine);
        a.line(m(back), m(near), 0.38, twine);
        bar(a, low, near);
        // Keep this wholly inside each sprite cell, even at 4x.
        bar(a, low, mix(low, high, 0.83));
        // Continue the lit edge across the junction with the stationary far end.
        let (p, q) = (m(mix(low, high, 0.78)), m(mix(low, high, 0.864)));
        if spatial {
            a.line(
                (p.0 - 0.068, p.1 - 0.13),
                (q.0 - 0.068, q.1 - 0.13),
                0.66,
                white,
            );
        } else {
            a.line(p, q, 0.96, white);
        }
    }
}
