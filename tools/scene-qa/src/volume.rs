//! Offline orthographic sprite baker for the fourth view. Coordinates are in the
//! original animation cell. Each limb has its own local axis and surface normal.
use super::{Art, Col, Pt, mix, noise, pose};

#[derive(Clone, Copy, PartialEq)]
enum Mat {
    Skin,
    Hair,
    Jersey,
    Side,
    Pants,
    Socks,
    Leather,
    Trim,
    Gold,
    Glove,
    Dark,
    Ball,
}
use Mat::*;
struct Body<'a> {
    sheet: &'a mut Art,
    id: usize,
    keeper: bool,
}
impl Body<'_> {
    // Red/green/blue primaries carry diffuse shirt, contrast and short masks.
    // The common luminance stores specular highlights even for dark kits.
    fn shade(&self, mat: Mat, normal: [f32; 3], uv: Pt, ambient: f32) -> Col {
        let [nx, ny, nz] = normal;
        let (u, v) = uv;
        let key = (-0.62 * nx - 0.64 * ny + 0.45 * nz).max(0.);
        let rim = (0.91 * nx - 0.27 * ny - 0.15 * nz).max(0.).powi(3);
        let half = (-0.38 * nx - 0.41 * ny + 0.83 * nz).max(0.);
        let cloth = matches!(mat, Jersey | Side | Pants | Socks);
        let mut light = (0.32 + key * 0.94 + 0.16 * nz + 0.15 * rim) * ambient;
        let mut shine =
            half.powi(if cloth { 9 } else { 17 }) * if cloth { 15. } else { 46. } + rim * 34.;
        if cloth {
            let fold = (v * 19. + u * 2. + 4. * u * u).sin();
            light *= 1. + (0.06 + 0.10 * u.abs()) * fold;
        }
        if mat == Skin {
            light = 0.36 + light * 0.79;
            shine *= 0.46;
        }
        if mat == Hair {
            light *= 1. + 0.19 * (u * 27. + v * 11.).sin();
            shine *= 0.69;
        }
        if cloth && self.id < 118 {
            let mut col = [shine.min(30.) as u8; 3];
            let j = match mat {
                Side => 1,
                Pants => 2,
                _ => 0,
            };
            col[j] = (light * 184. + shine) as u8;
            return col;
        }
        let base = match mat {
            Hair => {
                if self.keeper {
                    [100, 53, 24]
                } else {
                    [54, 32, 28]
                }
            }
            Skin => [226, 151, 98],
            Leather => [23, 30, 43],
            Dark => [32, 18, 18],
            Trim => [236, 237, 226],
            Glove => [235, 231, 184],
            Gold => [255, 171, 32],
            Ball => [255, 251, 231],
            _ => [37, 43, 56],
        };
        base.map(|c| (c as f32 * light + shine) as u8)
    }
    // Rounded taper with a cylindrical middle and ellipsoidal ends.
    fn part(&mut self, a: Pt, b: Pt, r: f32, end: f32, mat: Mat, occ: f32) {
        let s = self.sheet.s;
        let w = self.sheet.p.width() as usize;
        let dx = b.0 - a.0;
        let dy = b.1 - a.1;
        let len = dx.hypot(dy);
        let (tx, ty) = if len > 0.001 {
            (dx / len, dy / len)
        } else {
            (0., 1.)
        };
        let m = r.max(end);
        let offset = (self.id / 24 * 11 * w + self.id % 24 * 12) * s as usize;
        for j in (((a.1.min(b.1) - m) * s) as usize)
            ..(((a.1.max(b.1) + m) * s).ceil() as usize).min((11. * s) as usize)
        {
            for k in (((a.0.min(b.0) - m) * s) as usize)
                ..(((a.0.max(b.0) + m) * s).ceil() as usize).min((12. * s) as usize)
            {
                let x = (k as f32 + 0.5) / s - a.0;
                let y = (j as f32 + 0.5) / s - a.1;
                let along = x * tx + y * ty;
                let f = (along / len.max(0.001)).clamp(0., 1.);
                let radius = r + (end - r) * f;
                let nx = (x - dx * f) / radius;
                let ny = (y - dy * f) / radius;
                let z = 1. - nx * nx - ny * ny;
                if z <= 0. {
                    continue;
                }
                let u = (x * ty - y * tx) / radius;
                let c = self.shade(mat, [nx, ny, z.sqrt()], (u, f), occ);
                let idx = (offset + j * w + k) * 4;
                self.sheet.p.data_mut()[idx..idx + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
    }
    fn ball(&mut self, p: Pt, r: f32, mat: Mat) {
        self.part(p, p, r, r, mat, 1.)
    }
    fn seam(&mut self, a: Pt, b: Pt, r: f32, mat: Mat) {
        self.part(a, b, r, r, mat, 1.)
    }
    fn player(&mut self) {
        let id = self.id;
        let [head, waist, lh, rh, lk, rk, lf, rf] = pose(id);
        let n = id % 59;
        let refman = id >= 118;
        let back = if refman {
            matches!(id,118..=120|126..=128|137..=141)
        } else {
            matches!(n,0..=2|28..=30|56..=58)
        };
        let dir = if n > 33 || id >= 132 { -1. } else { 1. };
        let dx = head.0 - waist.0;
        let dy = head.1 - waist.1;
        let len = dx.hypot(dy).max(0.01);
        let (sx, sy) = (-dy / len, dx / len);

        // A mirrored pose reverses screen left and right. Pair each limb with
        // the nearer shoulder/hip in body space, including horizontal dives.
        let side = |p: Pt| sx * p.0 + sy * p.1;
        let (lh, rh) = if side(lh) > side(rh) {
            (rh, lh)
        } else {
            (lh, rh)
        };
        let (lk, rk, lf, rf) = if side(lk) + side(lf) > side(rk) + side(rf) {
            (rk, lk, rf, lf)
        } else {
            (lk, rk, lf, rf)
        };
        let shift = |p: Pt, x: f32, y: f32| (p.0 + sx * x - sy * y, p.1 + sy * x + sx * y);
        let on = |x: f32, t: f32| shift(mix(waist, head, t), x, 0.);
        let shoulder = mix(waist, head, 0.60);
        let near = if dir > 0. { 0 } else { 1 };
        let mut arms = [((0., 0.), (0., 0.), (0., 0.)); 2];
        for i in [1 - near, near] {
            let sign = i as f32 * 2. - 1.;
            let mut hand = [lh, rh][i];
            if dy < -4. && !self.keeper {
                let reach = (hand.0 - shoulder.0) * sign;
                if reach < 1.32 {
                    hand.0 = shoulder.0 + sign * 1.32;
                }
            }
            let arm = shift(shoulder, 1.26 * sign, 0.04);
            let elbow = shift(mix(arm, hand, 0.49), sign * 0.34, 0.09);
            arms[i] = (arm, elbow, hand);
            let hip = shift(waist, sign * 0.63, 0.);
            let mut knee = [lk, rk][i];
            let mut foot = [lf, rf][i];
            if (lf.0 - rf.0).abs() < 1.55 && (lf.1 - rf.1).abs() < 1.4 {
                foot.0 += sign * 0.26;
                knee.0 += sign * 0.18;
            }
            foot.1 = foot.1.min(10.49);
            let occlusion = if i == near { 1. } else { 0.78 };
            let ankle = mix(knee, foot, 0.85);
            self.part(hip, knee, 0.66, 0.46, Skin, occlusion);

            self.part(knee, ankle, 0.42, 0.31, Socks, occlusion);
            self.part(mix(knee, ankle, 0.27), ankle, 0.49, 0.34, Socks, occlusion);
            self.ball(knee, 0.38, Skin);
            let band = mix(knee, ankle, 0.38);
            let (dx, dy) = (ankle.0 - knee.0, ankle.1 - knee.1);
            let k = 0.38 / dx.hypot(dy).max(0.01);
            self.seam(
                (band.0 - dy * k, band.1 + dx * k),
                (band.0 + dy * k, band.1 - dx * k),
                0.085,
                Trim,
            );
            let toe = (
                foot.0 + if back { sign * 0.28 } else { dir * 0.60 },
                foot.1 + 0.05,
            );
            self.part(
                (foot.0, foot.1 + 0.14),
                (toe.0, toe.1 + 0.14),
                0.28,
                0.26,
                Dark,
                0.7,
            );
            self.part(ankle, toe, 0.40, 0.35, Leather, 1.15);
            self.seam(
                (foot.0 - 0.18, foot.1 - 0.13),
                (foot.0 + 0.19, foot.1 - 0.23),
                0.08,
                Trim,
            );
            self.ball((toe.0, toe.1 + 0.21), 0.09, Gold);
            let hem = mix(hip, knee, 0.29);
            self.part(shift(hip, 0., -0.57), hem, 0.82, 0.65, Pants, occlusion);
            self.seam(
                shift(hip, sign * 0.61, -0.52),
                shift(hem, sign * 0.56, 0.05),
                0.09,
                Trim,
            );
        }
        // Three overlapping volumes form a fitted waist, chest and shoulder line.
        self.part(on(0., 0.25), on(0., 0.54), 1.13, 1.47, Jersey, 1.);
        self.part(on(0., 0.17), on(0., 0.37), 1.09, 1.22, Jersey, 0.88);
        self.seam(on(-1., 0.10), on(1., 0.10), 0.095, Side);
        for i in [1 - near, near] {
            let sign = i as f32 * 2. - 1.;
            let (arm, elbow, hand) = arms[i];
            let occ = if i == near { 1. } else { 0.86 };
            self.part(arm, elbow, 0.52, 0.37, Skin, occ);
            self.part(
                elbow,
                hand,
                0.41,
                0.26,
                if self.keeper { Jersey } else { Skin },
                occ,
            );
            let cuff = mix(arm, elbow, if self.keeper { 0.94 } else { 0.52 });
            self.part(arm, cuff, 0.69, 0.53, Jersey, occ);
            self.seam(
                shift(arm, 0., -0.53),
                shift(cuff, sign * 0.43, -0.09),
                0.10,
                Trim,
            );
            self.seam(
                shift(cuff, 0., 0.38),
                shift(cuff, sign * 0.37, 0.17),
                0.12,
                Side,
            );
            self.ball(
                hand,
                if self.keeper { 0.48 } else { 0.31 },
                if self.keeper { Glove } else { Skin },
            );
            self.ball(
                shift(hand, -sign * 0.24, -0.04),
                0.16,
                if self.keeper { Glove } else { Skin },
            );
            if self.keeper {
                self.seam(shift(hand, -0.3, 0.), shift(hand, 0.3, 0.), 0.12, Gold);
            }
        }
        self.seam(on(-0.88, 0.17), on(-0.32, 0.21), 0.07, Side);
        self.seam(on(0.58, 0.31), on(1.02, 0.28), 0.09, Side);
        self.ball(on(0., 0.70), 0.57, Skin);
        if back {
            self.seam(on(-0.48, 0.65), on(0.48, 0.65), 0.11, Trim);
        } else {
            self.seam(on(-0.53, 0.69), on(0., 0.57), 0.12, Trim);
            self.seam(on(0., 0.57), on(0.53, 0.69), 0.12, Trim);
        }
        if back && !refman {
            self.seam(on(-0.66, 0.49), on(0.66, 0.49), 0.11, Side);
            self.seam(on(-0.64, 0.43), on(0.65, 0.43), 0.08, Trim);
        } else {
            self.ball(on(0.65, 0.52), 0.235, Dark);
            self.ball(on(0.65, 0.52), 0.17, Gold);
            self.seam(on(-0.82, 0.50), on(-0.49, 0.50), 0.09, Trim);
        }
        // Face and hair rotate with the dive rather than staying vertical.
        let skull = (head.0, head.1.clamp(1.46, 9.65));
        let h = |u: f32, v: f32| shift(skull, u * dir, v);
        self.part(h(0., -0.19), h(0.09, 0.44), 1.09, 0.82, Skin, 0.96);
        self.ball(h(-1., 0.17), 0.26, Skin);
        if back {
            self.part(h(0., -0.24), h(0., 0.12), 1.11, 0.92, Hair, 1.);
        } else {
            self.ball(h(0.92, 0.32), 0.23, Skin);
            for u in [-0.12, 0.73] {
                self.seam(h(u - 0.17, -0.05), h(u + 0.14, 0.01), 0.09, Hair);
                self.ball(h(u, 0.19), 0.145, Trim);
                self.ball(h(u + 0.06, 0.19), 0.12, Dark);
            }
            self.seam(h(0.26, 0.79), h(0.65, 0.75), 0.071, Dark);
            self.ball(h(0.40, 0.45), 0.18, Skin);
            self.part(h(-0.85, -0.44), h(-0.74, 0.04), 0.38, 0.25, Hair, 1.);
        }
        self.part(h(-0.36, -0.79), h(0.29, -0.89), 0.67, 0.56, Hair, 1.);
        for j in 0..6 {
            let x = j as f32 * 0.29 - 0.76;
            self.part(
                h(x, -0.60 + x * 0.11),
                h(x + 0.17, -0.98 + 0.25 * x * x + 0.14 * noise(j)),
                0.29,
                0.32,
                Hair,
                1.12,
            );
        }
    }
    fn football(&mut self) {
        self.ball((6.5, 4.5), 1.55, Ball);
        for k in 0..6 {
            let t = k as f32 * 1.257 + (self.id - 142) as f32 * 0.72;
            let r = if k == 5 { 0. } else { 1.14 };
            let p = (6.5 + r * t.cos(), 4.5 + r * t.sin());
            self.seam((6.5, 4.5), p, 0.05, Leather);
            self.ball(p, if k == 5 { 0.40 } else { 0.31 }, Leather);
        }
    }
}
pub(super) fn bake(sheet: &mut Art, id: usize, keeper: bool) {
    let mut body = Body { sheet, id, keeper };
    if id >= 142 {
        body.football()
    } else {
        body.player()
    }
}

// Bake projected silhouettes in a wider cell so the shadow can extend past a boot.
pub(super) fn shadows(sheet: &Art) {
    let mut a = Art::new(20 * 24, 15 * 6, 3);
    let s = a.s as usize;
    let stride = sheet.p.width() as usize;
    let dst = a.p.width() as usize;
    for id in 0..142 {
        let origin = (id / 24 * 11 * stride + id % 24 * 12) * s;
        let base = (id / 24 * 15 * dst + id % 24 * 20) * s;
        let mut mask = vec![0f32; 20 * 15 * s * s];
        for y in 0..11 * s {
            let height = (10.45 - y as f32 / s as f32).max(0.);
            let yy = ((10.33 + height * 0.285) * s as f32) as usize;
            for x in 0..12 * s {
                if sheet.p.pixels()[origin + y * stride + x].alpha() < 80 {
                    continue;
                }
                let xx = x + (height * 0.68 * s as f32) as usize;
                mask[yy * 20 * s + xx] = 133. - height * 4.;
                if y >= 9 * s {
                    for j in 10 * s..(10 * s + 7) {
                        mask[j * 20 * s + x] = 175.;
                    }
                }
            }
        }
        let mut blur = mask.clone();
        let pitch = 20 * s;
        for n in 3..mask.len() - 3 {
            blur[n] = mask[n - 3..=n + 3].iter().sum::<f32>() / 7.;
        }
        for y in 9 * s..14 * s {
            for x in 0..pitch {
                let val = (0..7).map(|k| blur[(y + k - 3) * pitch + x]).sum::<f32>() / 7.;
                let idx = (base + y * dst + x) * 4;
                a.p.data_mut()[idx..idx + 4].copy_from_slice(&[0, 0, 0, val as u8]);
            }
        }
    }
    a.save("Schatten");
}
