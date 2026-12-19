use super::*;
fn fill(p: &mut sk::Pixmap, x: f32, y: f32, w: f32, h: f32, c: Col) {
    let mut paint = sk::Paint::default();
    paint.set_color_rgba8(c[0], c[1], c[2], 255);
    p.fill_rect(
        sk::Rect::from_xywh(x, y, w, h).unwrap(),
        &paint,
        sk::Transform::identity(),
        None,
    );
}
fn paint_pitch(env: usize) -> Tex {
    let mut p = sk::Pixmap::new(3000, 2160).unwrap();
    let col = [[74, 150, 62], [116, 144, 61], [39, 123, 72]][env];
    for (i, v) in p.data_mut().chunks_exact_mut(4).enumerate() {
        let x = (i % 3000) as f32 / 24. - 62.5;
        let z = (i / 3000) as f32 / 24. - 45.;
        let cut = if ((x + 52.5) / 5.5).floor() as i32 & 1 == 0 {
            1.
        } else {
            0.87
        };
        let n = hash(i as u32);
        let noise = (n & 255) as f32 / 255. - 0.5;
        let wear = ((-((x.abs() - 52.).powi(2) * 0.43 + z * z * 0.095)).exp()
            + 0.24 * (-((x.abs() - 41.5).powi(2) + z * z) * 0.7).exp())
            * 0.65;
        let shade = match env {
            0 => {
                if z < -27. + x * 0.055 || x < -49. - z * 0.2 {
                    0.58
                } else {
                    1.
                }
            }
            1 => {
                if z < -25. + x * 0.29 {
                    0.54
                } else {
                    1.
                }
            }
            _ => 0.92 + 0.12 * (x * 0.11).cos() + 0.07 * (z * 0.19).cos(),
        };
        let tone =
            (cut + noise * 0.19 + 0.023 * (z * 1.12).sin() + 0.021 * (x * 0.26 + z * 0.33).sin())
                * shade;
        let c = tint(mix(col, [179, 143, 82], wear * (0.8 + noise * 0.4)), tone);
        v.copy_from_slice(&[c[0], c[1], c[2], 255]);
    }
    let mut pen = sk::PathBuilder::new();
    let mut path = |pts: &[(f32, f32)]| {
        for (k, &(x, z)) in pts.iter().enumerate() {
            let (u, v) = (1500. + x * 24., 1080. + z * 24.);
            if k == 0 {
                pen.move_to(u, v)
            } else {
                pen.line_to(u, v)
            }
        }
    };
    path(&[
        (-52.5, -34.),
        (52.5, -34.),
        (52.5, 34.),
        (-52.5, 34.),
        (-52.5, -34.),
    ]);
    path(&[(0., -34.), (0., 34.)]);
    let arc = |x: f32, z: f32, r: f32, start: f32, end: f32| -> Vec<_> {
        (0..=96)
            .map(|k| {
                let a = start + (end - start) * k as f32 / 96.;
                (x + r * a.cos(), z + r * a.sin())
            })
            .collect()
    };
    path(&arc(0., 0., 9.15, 0., 2. * PI));
    for side in [-1., 1.] {
        let x = side * 52.5;
        for (d, b) in [(16.5, 20.16), (5.5, 9.16)] {
            path(&[(x, -b), (x - side * d, -b), (x - side * d, b), (x, b)]);
        }
        let a = if side > 0. { PI } else { 0. };
        path(&arc(x - side * 11., 0., 9.15, a - 0.925, a + 0.925));
        for z in [-34f32, 34.] {
            let angle = (-z as f32).atan2(-side * 34.);
            path(&arc(x, z, 1., angle - PI / 4., angle + PI / 4.));
        }
    }
    let mut paint = sk::Paint::default();
    paint.set_color_rgba8(241, 246, 219, 238);
    p.stroke_path(
        &pen.finish().unwrap(),
        &paint,
        &sk::Stroke {
            width: 3.55,
            ..Default::default()
        },
        sk::Transform::identity(),
        None,
    );
    for x in [-41.5, 0., 41.5] {
        p.fill_path(
            &sk::PathBuilder::from_circle(1500. + x * 24., 1080., 4.7).unwrap(),
            &paint,
            sk::FillRule::Winding,
            sk::Transform::identity(),
            None,
        );
    }
    Tex::from(p)
}
fn crowd(env: usize) -> Tex {
    let w = 1536;
    let h = 576;
    let mut data = vec![rgb([29, 38, 53]); w * h];
    let palette = [
        [221, 50, 54],
        [174, 30, 51],
        [231, 226, 214],
        [52, 82, 133],
        [237, 176, 53],
        [60, 66, 74],
        [35, 43, 72],
        [243, 231, 205],
    ];
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let row = y / 24;
            let xx = (x + row % 2 * 6) % w;
            let n = hash((row * 121 + xx / 13) as u32);
            let u = (xx % 13) as i32 - 6;
            let v = (y % 24) as i32 - (n % 4) as i32;
            let mut c = [44, 48, 59];
            if x % 384 < 28 {
                c = if y % 8 < 2 {
                    [139, 146, 153]
                } else {
                    [73, 81, 91]
                }
            } else if n % 23 != 0 {
                let team = if x / 384 % 2 == 0 { 0 } else { 2 };
                let shirt = palette[if n % 4 < 2 {
                    team
                } else {
                    (n >> 8) as usize % 8
                }];
                if u * u + (v - 6) * (v - 6) < 18 {
                    c = if v < 5 { [39, 26, 22] } else { [207, 151, 108] }
                } else if v > 9 && u.abs() <= 5 {
                    c = if u.abs() == 5 && v > 14 {
                        [194, 136, 97]
                    } else {
                        shirt
                    }
                } else if n % 7 == 0 && u.abs() == 5 {
                    c = [227, 176, 120]
                }
                if n % 9 == 0 && v < 3 {
                    c = if x % 5 < 3 { [235, 228, 203] } else { shirt }
                }
            }
            let lum = 0.57 + 0.37 * (n % 77) as f32 / 77. - 0.18 * (1. - y as f32 / h as f32);
            data[i] = rgb(tint(c, lum * [1., 0.87, 0.64][env]));
        }
    }
    Tex::new(w, h, data)
}
pub(super) fn build(env: usize, face: &ttf_parser::Face) -> (Mesh, Vec<Tex>) {
    let mut tex = vec![paint_pitch(env), crowd(env)];
    let mut ad = sk::Pixmap::new(2048, 80).unwrap();
    for (i, (s, bg, fg)) in [
        ("BMP   //   SPORT", [7, 28, 63], [85, 235, 202]),
        ("FUSSBALL  26", [236, 190, 49], [18, 30, 54]),
        ("SPIELTAG", [15, 58, 136], [245, 245, 242]),
        ("STADION  LIVE", [182, 31, 56], [255, 243, 216]),
    ]
    .iter()
    .enumerate()
    {
        fill(&mut ad, i as f32 * 512., 0., 512., 80., *bg);
        text(&mut ad, face, s, i as i32 * 512 + 256, 39, 62, *fg, true);
    }
    tex.push(Tex::from(ad));
    let mut ribbon = sk::Pixmap::new(1536, 80).unwrap();
    fill(&mut ribbon, 0., 0., 1536., 80., [15, 32, 55]);
    text(
        &mut ribbon,
        face,
        "★    HEIMSPIEL     /     BUNDESLIGA MANAGER    ★",
        768,
        40,
        52,
        [242, 238, 218],
        true,
    );
    tex.push(Tex::from(ribbon));
    for number in 1..=15 {
        let mut p = sk::Pixmap::new(48, 48).unwrap();
        text(
            &mut p,
            face,
            &number.to_string(),
            24,
            23,
            46,
            [249, 248, 238],
            true,
        );
        for px in p.data_mut().chunks_exact_mut(4) {
            if px[3] < 100 {
                px.fill(0)
            } else {
                px.copy_from_slice(&[249, 248, 236, 255])
            }
        }
        tex.push(Tex::from(p));
    }
    let mut mesh = Mesh::new(env, 1);
    mesh.tex(
        V(-62.5, 0., -45.),
        V(62.5, 0., -45.),
        V(62.5, 0., 45.),
        V(-62.5, 0., 45.),
        0,
    );
    for side in [-1., 1.] {
        for (normal, axis, dist, len) in [
            (Z * side, X * (-side), 42., 60.),
            (X * side, Z * side, 60., 42.),
        ] {
            let p = |x: f32, h: f32, d: f32| {
                axis * (x * (1. + d.max(0.) / len)) + Y * h + normal * (dist + d)
            };
            let face = |m: &mut Mesh, x: f32, r: f32, y: f32, z: f32, t: f32, d: f32, id: usize| {
                m.tex(p(x, t, d), p(r, t, d), p(r, y, z), p(x, y, z), id)
            };
            for i in 0..6 {
                let lo = -len + len * i as f32 / 3.;
                let hi = lo + len / 3.;
                face(&mut mesh, lo, hi, 0., -3., 1.04, -3., 2);
                face(&mut mesh, lo, hi, 1.3, 0., 9.4, 11., 1);
                face(&mut mesh, lo, hi, 11.3, 10., 22., 23., 1);
                face(&mut mesh, lo, hi, 9.6, 9.6, 10.96, 9.6, 3);
                mesh.quad(
                    p(lo, 0., -3.1),
                    p(hi, 0., -3.1),
                    p(hi, 0., 0.),
                    p(lo, 0., 0.),
                    [40, 66, 76],
                );
                mesh.quad(
                    p(lo, 0., 0.),
                    p(hi, 0., 0.),
                    p(hi, 1.4, 0.),
                    p(lo, 1.4, 0.),
                    [48, 65, 84],
                );
                mesh.quad(
                    p(lo, 9.3, 11.),
                    p(hi, 9.3, 11.),
                    p(hi, 11.4, 10.1),
                    p(lo, 11.4, 10.1),
                    [112, 120, 121],
                );
                mesh.quad(
                    p(lo, 21.8, 23.),
                    p(hi, 21.8, 23.),
                    p(hi, 26., 23.),
                    p(lo, 26., 23.),
                    [25, 35, 49],
                );
                mesh.quad(
                    p(lo, 26., 24.),
                    p(hi, 26., 24.),
                    p(hi, 23., -2.),
                    p(lo, 23., -2.),
                    [31, 43, 58],
                );
                for j in 0..4 {
                    let x = lo + (hi - lo) * j as f32 / 4.;
                    mesh.rod(
                        p(x, 22.9, -2.),
                        p(x, 25.9, 24.),
                        0.15,
                        0.15,
                        [124, 135, 143],
                        4,
                    );
                    mesh.rod(
                        p(x, 9.6, 9.4),
                        p(x, 11.5, 9.4),
                        0.05,
                        0.05,
                        [168, 177, 177],
                        4,
                    );
                }
                let steel = [156, 170, 174];
                mesh.rod(p(lo, 23., -2.), p(hi, 23., -2.), 0.16, 0.16, steel, 4);
                mesh.rod(p(lo, 21., -2.), p(hi, 21., -2.), 0.12, 0.12, steel, 4);
                for j in 0..10 {
                    let x = lo + (hi - lo) * j as f32 / 10.;
                    let x2 = x + (hi - lo) / 10.;
                    mesh.rod(
                        p(x, if j % 2 == 0 { 21. } else { 23. }, -2.),
                        p(x2, if j % 2 == 0 { 23. } else { 21. }, -2.),
                        0.07,
                        0.07,
                        steel,
                        4,
                    );
                    if j % 2 == 0 || env == 2 {
                        mesh.quad(
                            p(x, 21.6, -2.1),
                            p(x2 - 0.12, 21.6, -2.1),
                            p(x2 - 0.12, 22.3, -2.1),
                            p(x, 22.3, -2.1),
                            if env == 2 {
                                [255, 255, 255]
                            } else {
                                [202, 221, 226]
                            },
                        );
                    }
                }
            }
        }
        for z in [-34., 34.] {
            let v = V(side * 52.5, 0., z);
            mesh.rod(v, v + Y * 1.6, 0.025, 0.025, [252, 241, 192], 5);
            mesh.tri(
                v + Y * 1.6,
                v + Y * 1.21,
                v + Y * 1.33 + X * 0.57,
                [254, 112, 37],
            );
        }
    }
    for t in &mut tex[..2] {
        t.mipmap();
    }
    (mesh, tex)
}
fn lattice(m: &mut Mesh, a: V, b: V, c: V, d: V, n: f32, k: f32) {
    let uv = [[0., 0.], [n, 0.], [n, k], [0., k]];
    let v = [a, b, c, d];
    for [i, j, l] in [[0, 1, 2], [0, 2, 3]] {
        m.faces.push(Face {
            p: [v[i], v[j], v[l]],
            uv: [uv[i], uv[j], uv[l]],
            mat: NET,
            color: 0,
        });
    }
}
pub(super) fn goals(m: &mut Mesh, f: &Sample) {
    for sign in [-1., 1.] {
        let p = |z: f32, y: f32, d: f32| V(sign * (52.5 + d), y, z);
        let start = m.faces.len();
        let c = [248, 248, 240];
        for z in [-3.66, 3.66] {
            m.rod(p(z, 0., 0.), p(z, 2.49, 0.), 0.063, 0.063, c, 9);
            m.rod(p(z, 0.04, 0.), p(z, 0.04, 2.), 0.034, 0.034, c, 5);
            m.rod(p(z, 0., 2.), p(z, 2.44, 1.46), 0.021, 0.021, c, 5);
            lattice(
                m,
                p(z, 0., 0.),
                p(z, 0., 2.),
                p(z, 2.44, 1.46),
                p(z, 2.44, 0.),
                13.,
                17.,
            );
        }
        m.rod(p(-3.71, 2.44, 0.), p(3.71, 2.44, 0.), 0.065, 0.065, c, 9);
        m.rod(p(-3.66, 0.03, 2.), p(3.66, 0.03, 2.), 0.044, 0.044, c, 6);
        m.shade_from(start);
        lattice(
            m,
            p(-3.66, 2.44, 0.),
            p(3.66, 2.44, 0.),
            p(3.66, 2.44, 1.46),
            p(-3.66, 2.44, 1.46),
            48.,
            10.,
        );
        let net = |i: usize, j: usize| {
            let z = 7.32 * i as f32 / 12. - 3.66;
            let h = j as f32 / 4.;
            let tension = if sign * f.ball.0 > 52.5 {
                (0.35 + 0.46 * f.net) * (-0.45 * (z - f.ball.2).powi(2)).exp()
            } else {
                0.
            };
            p(
                z,
                2.44 * h,
                2. - 0.54 * h + (0.10 + tension) * (PI * h).sin() * (PI * i as f32 / 12.).sin(),
            )
        };
        for i in 0..12 {
            for j in 0..4 {
                lattice(
                    m,
                    net(i, j),
                    net(i + 1, j),
                    net(i + 1, j + 1),
                    net(i, j + 1),
                    4.,
                    4.,
                )
            }
        }
    }
}
