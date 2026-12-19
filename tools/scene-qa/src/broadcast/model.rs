use super::*;
const BOOT: Col = [31, 31, 43];
const WHITE: Col = [245, 244, 232];
fn oval(mesh: &mut Mesh, center: V, axes: [V; 3], col: Col, n: usize) {
    let [a, b, c] = axes;
    let mut last = center - b;
    let mut rad = 0.;
    let count = if n > 7 { 6 } else { 4 };
    for j in 1..=count {
        let angle = PI * (j as f32 / count as f32 - 0.5);
        let base = center + b * angle.sin();
        let r = angle.cos();
        let mut d = a;
        for i in 1..=n {
            let (sn, cs) = (2. * PI * i as f32 / n as f32).sin_cos();
            let e = a * cs + c * sn;
            let normal = ((d + e).unit() * (r + rad)
                + b.unit() * ((base + last - center * 2.).dot(b.unit()) / b.len().max(0.001)))
            .unit();
            let paint = mesh.lit(col, normal);
            if j == 1 {
                mesh.tri(last, base + d * r, base + e * r, paint)
            } else if j == count {
                mesh.tri(base, last + d * rad, last + e * rad, paint)
            } else {
                mesh.quad(
                    last + d * rad,
                    last + e * rad,
                    base + e * r,
                    base + d * r,
                    paint,
                )
            }
            d = e;
        }
        rad = r;
        last = base;
    }
}
fn point(mesh: &mut Mesh, p: V, r: f32, c: Col) {
    oval(mesh, p, [X * r, Y * r, Z * r], c, 5)
}
fn football(m: &mut Mesh, p: V, t: f32) {
    let rot = |v: V| {
        let (s, c) = (t * 0.93).sin_cos();
        let (a, b) = (t * 0.46).sin_cos();
        let x = v.0 * c - v.1 * s;
        V(x * b - v.2 * a, v.0 * s + v.1 * c, x * a + v.2 * b)
    };
    let n = if m.detail > 1 { 18 } else { 12 };
    let sample = |j: usize, i: usize| {
        let v = PI * (j as f32 / n as f32 - 0.5);
        let (sn, cs) = (PI * i as f32 / n as f32).sin_cos();
        V(cs * v.cos(), v.sin(), sn * v.cos())
    };
    for j in 0..n {
        for i in 0..2 * n {
            let q = [
                sample(j, i),
                sample(j + 1, i),
                sample(j + 1, i + 1),
                sample(j, i + 1),
            ];
            let v = (q[0] + q[1] + q[2] + q[3]).unit();
            let [a, b, c, d] = q.map(|v| p + rot(v) * 0.118);
            let patch = v.1.abs() > 0.93
                || ((v.1.abs() - 0.44).abs() < 0.27
                    && (v.2.atan2(v.0) * 5.).cos() * v.1.signum() > 0.23);
            let col = m.lit(if patch { [24, 35, 54] } else { [255, 254, 239] }, rot(v));
            m.quad(a, b, c, d, col);
        }
    }
}
pub(super) fn build(m: &mut Mesh, cam: &Camera, f: &Sample, kit: &[Col; 12], t: f32) {
    let start = m.faces.len();
    for man in &f.men {
        if (cam.eye - man.p).flat().len() < 2.3 || !cam.visible(man.p + Y, 2.1) {
            continue;
        }
        player(m, cam, man, f.ball, kit);
    }
    football(m, f.ball, t);
    m.shade_from(start);
}
fn player(m: &mut Mesh, cam: &Camera, a: &Man, ball: V, kit: &[Col; 12]) {
    let dist = (a.p - cam.eye).len();
    let high = m.detail >= 2 || dist < 17.;
    let n = if high {
        9
    } else if m.detail == 0 {
        5
    } else {
        7
    };
    let team = a.team.min(2);
    let side = if team == 0 { 1. } else { -1. };
    let index = (team + if a.gk { 2 } else { 0 }).min(3) * 3;
    let (shirt, trim, shorts) = if team == 2 {
        ([35, 42, 52], [249, 224, 69], [17, 23, 31])
    } else {
        (kit[index], kit[index + 1], kit[index + 2])
    };
    let seed = hash((a.num + team * 23) as u32);
    let skin = [
        [202, 131, 84],
        [129, 71, 44],
        [234, 170, 113],
        [181, 110, 70],
        [103, 58, 43],
    ][seed as usize % 5];
    let hair =
        [[51, 31, 21], [26, 21, 24], [107, 62, 33], [167, 121, 63]][(seed >> 11) as usize % 4];
    let speed = (a.v.len() * 1.25).min(1.);
    let phase = a.phase;
    let dive = a.fall.abs() > 0.01;
    let dir = a.heading;
    let scale = 0.977 + 0.067 * (seed % 97) as f32 / 97.;
    let tilt = a.fall.abs() * 1.55;
    let along = if a.gk { Z * a.fall.signum() } else { dir };
    let rise = if dive {
        0.60 * (PI * a.fall).sin().abs() + 0.20 * a.fall.abs()
    } else {
        a.lift
    };
    let up = Y * tilt.cos() + along * tilt.sin();
    let base = a.p - along * (0.78 * tilt.sin()) + Y * rise;
    let side_dir = if a.gk { X * side } else { Y.cross(along) };
    let aim = dir.lerp(side_dir, tilt.sin());
    let mut right = up.cross(aim).unit();
    if right.len() < 0.1 {
        right = Z;
    }
    let forward = right.cross(up).unit();
    let pt = |x: f32, y: f32, z: f32| base + (right * x + up * y + forward * z) * scale;
    let bend = if a.gk && !dive { 0.13 } else { 0.08 * speed };
    let bob = phase.sin().abs() * 0.044 * speed;
    let waist = 0.94 - bend + bob;
    let lean = if dive {
        0.
    } else {
        0.10 * speed + if a.gk { 0.14 } else { 0. }
    };
    for s in [-1., 1.] {
        let hip = pt(s * 0.103, waist, 0.);
        let stride = phase.sin() * s * speed;
        let mut toe = pt(
            s * (if a.gk { 0.27 } else { 0.136 }),
            0.09 + (-stride).max(0.) * 0.35,
            0.39 * stride,
        );
        if a.reach > 0. && s > 0. {
            let aim = (ball - a.p).flat();
            toe = toe.lerp(
                a.p + aim.unit() * aim.len().min(0.64) + Y * (ball.1 - 0.04).clamp(0.09, 0.49),
                a.reach,
            );
        }
        if dive {
            toe = toe.lerp(pt(s * 0.17, 0.12, s * 0.19), tilt.sin())
        }
        let mid = hip.lerp(toe, 0.5);
        let knee = mid
            + forward * (0.075 + 0.14 * speed + 0.09 * stride + if a.gk { 0.12 } else { 0. })
            + right * s * 0.024;
        let hem = hip.lerp(knee, 0.51);
        m.rod(hip + up * 0.065, hem, 0.137, 0.118, shorts, n);
        m.rod(hem, knee, 0.103, 0.078, skin, n);
        m.rod(knee, knee.lerp(toe, 0.25), 0.081, 0.078, skin, n);
        m.rod(
            knee.lerp(toe, 0.21),
            knee.lerp(toe, 0.55),
            0.085,
            0.083,
            shirt,
            n,
        );
        m.rod(knee.lerp(toe, 0.55), toe, 0.083, 0.047, shirt, n);
        m.rod(
            knee.lerp(toe, 0.23),
            knee.lerp(toe, 0.31),
            0.087,
            0.087,
            WHITE,
            n,
        );
        let cleat = if seed % 3 == 0 { [249, 126, 37] } else { BOOT };
        oval(
            m,
            toe + forward * 0.055 - up * 0.016,
            [right * 0.068, up * 0.071, forward * 0.145],
            cleat,
            6,
        );
        if high {
            m.rod(
                toe + forward * 0.02 + up * 0.042,
                toe + forward * 0.12 + up * 0.024,
                0.017,
                0.012,
                WHITE,
                4,
            );
        }
        let shoulder = pt(s * 0.20, waist + 0.48, lean);
        let (elbow, hand) = if a.gk {
            (
                pt(s * 0.38, waist + 0.24, lean + 0.06),
                pt(s * 0.48, waist + 0.04, lean + 0.27),
            )
        } else {
            (
                pt(
                    s * (0.28 + 0.075 * speed),
                    waist + 0.22,
                    lean - 0.20 * stride - 0.05,
                ),
                pt(
                    s * 0.30,
                    waist + 0.01 + speed * 0.11,
                    lean - 0.40 * stride + 0.06 + 0.14 * speed,
                ),
            )
        };
        let reach = a.cheer.max((tilt * 1.35).sin().abs()).clamp(0., 1.);
        let elbow = elbow.lerp(pt(s * 0.31, waist + 0.76, lean + 0.15), reach);
        let hand = hand.lerp(pt(s * 0.34, waist + 1.07, lean + 0.23), reach);
        let cuff = shoulder.lerp(elbow, 0.7);
        point(m, shoulder, 0.103, shirt);
        point(m, elbow, 0.068, if a.gk { trim } else { skin });
        point(m, knee, 0.08, skin);
        m.rod(shoulder, cuff, 0.104, 0.087, shirt, n);
        m.rod(cuff, cuff.lerp(elbow, 0.24), 0.09, 0.089, trim, n);
        let arm = if a.gk { trim } else { skin };
        m.rod(cuff.lerp(elbow, 0.24), elbow, 0.077, 0.066, arm, n);
        m.rod(elbow, hand, 0.069, 0.043, arm, n);
        oval(
            m,
            hand,
            [
                right * 0.059,
                up * if a.gk { 0.117 } else { 0.085 },
                forward * 0.061,
            ],
            if a.gk { [251, 219, 72] } else { skin },
            5,
        );
    }
    // Tapered shirt rings, with contrasting side panels and shoulder seams.
    let section = |u: f32, r: f32, h: f32, d: f32| {
        pt(r * u.cos(), waist + h, lean * (h / 0.48) + d * u.sin())
    };
    let ring = [
        (-0.09, 0.218, 0.138, shorts),
        (0.07, 0.194, 0.14, shirt),
        (0.28, 0.185, 0.128, shirt),
        (0.46, 0.246, 0.154, shirt),
        (0.54, 0.178, 0.114, shirt),
        (0.57, 0.078, 0.082, trim),
    ];
    for j in 0..12 {
        let u = j as f32 * PI / 6.;
        let v = u + PI / 6.;
        for k in 0..ring.len() - 1 {
            let (h, r, d, c) = ring[k];
            let (h2, r2, d2, _) = ring[k + 1];
            let normal = (right * ((u + v) * 0.5).cos()
                + forward * ((u + v) * 0.5).sin()
                + up * ((r - r2) / (h2 - h)))
                .unit();
            let paint = m.lit(
                if (k == 1 || k == 2) && j % 6 == 0 {
                    trim
                } else if k == 4 {
                    WHITE
                } else {
                    c
                },
                normal,
            );
            m.quad(
                section(u, r, h, d),
                section(v, r, h, d),
                section(v, r2, h2, d2),
                section(u, r2, h2, d2),
                paint,
            );
        }
    }
    if team != 2 {
        let back = |x: f32, h: f32| pt(x, waist + h, lean * h / 0.48 - 0.159);
        m.tex(
            back(0.128, 0.46),
            back(-0.128, 0.46),
            back(-0.128, 0.19),
            back(0.128, 0.19),
            3 + a.num.min(15),
        );
        point(
            m,
            pt(-0.094, waist + 0.41, lean + 0.126),
            0.032,
            [255, 213, 94],
        );
    }
    let neck = pt(0., waist + 0.52, lean);
    m.rod(neck, neck + up * 0.18, 0.078, 0.079, skin, n);
    let head = pt(0., waist + 0.737, lean + 0.041);
    oval(
        m,
        head,
        [right * 0.114, up * 0.152, forward * 0.124],
        skin,
        n,
    );
    oval(
        m,
        head + up * 0.083 - forward * 0.026,
        [
            right * 0.123,
            up * (0.085 + 0.012 * (seed % 3) as f32),
            forward * 0.133,
        ],
        hair,
        n,
    );
    if high {
        for s in [-1., 1.] {
            point(m, head + right * (s * 0.108), 0.026, skin);
            point(
                m,
                head + right * (s * 0.045) + up * 0.016 + forward * 0.113,
                0.013,
                BOOT,
            );
        }
        point(m, head + forward * 0.122 - up * 0.012, 0.023, skin);
        m.rod(
            head - right * 0.033 - up * 0.064 + forward * 0.108,
            head + right * 0.033 - up * 0.064 + forward * 0.108,
            0.007,
            0.007,
            [104, 50, 45],
            4,
        );
    }
}
