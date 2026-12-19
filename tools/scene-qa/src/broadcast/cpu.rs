use super::*;
pub(super) const FLAT: usize = 250;
pub(super) const SHADOW: usize = 251;
pub(super) const SOFT: usize = 252;
pub(super) const NET: usize = 253;
pub(super) struct Tex {
    w: usize,
    h: usize,
    px: Vec<u32>,
    levels: Vec<Tex>,
}
pub(super) fn rgb(c: Col) -> u32 {
    u32::from_le_bytes([c[0], c[1], c[2], 255])
}
impl Tex {
    pub fn from(p: sk::Pixmap) -> Self {
        Self {
            levels: vec![],
            w: p.width() as usize,
            h: p.height() as usize,
            px: p
                .data()
                .chunks_exact(4)
                .map(|p| u32::from_le_bytes(p.try_into().unwrap()))
                .collect(),
        }
    }
    pub fn new(w: usize, h: usize, px: Vec<u32>) -> Self {
        Self {
            w,
            h,
            px,
            levels: vec![],
        }
    }
    pub fn mipmap(&mut self) {
        for _ in 0..4 {
            let p = self.levels.last().unwrap_or(self);
            let (w, h) = (p.w / 2, p.h / 2);
            let mut data = Vec::with_capacity(w * h);
            for y in 0..h {
                for x in 0..w {
                    let i = y * 2 * p.w + 2 * x;
                    let mut sum = [0u32; 3];
                    for j in [i, i + 1, i + p.w, i + p.w + 1] {
                        let c = p.px[j].to_le_bytes();
                        for k in 0..3 {
                            sum[k] += c[k] as u32;
                        }
                    }
                    data.push(rgb(sum.map(|v| ((v + 2) / 4) as u8)));
                }
            }
            self.levels.push(Self::new(w, h, data));
        }
    }
    fn lod(&self, q: V, dy: V) -> &Self {
        let rate = ((dy.2 - dy.0 * q.2 / q.0) / q.0).abs() * self.h as f32;
        if rate < 2.4 {
            return self;
        }
        &self.levels[if rate < 4.8 {
            0
        } else if rate < 9.6 {
            1
        } else if rate < 19.2 {
            2
        } else {
            3
        }]
    }
    #[inline(always)]
    fn get(&self, u: f32, v: f32) -> u32 {
        let x = (u * (self.w - 1) as f32 + 0.5) as usize;
        let y = (v * (self.h - 1) as f32 + 0.5) as usize;
        self.px[y.min(self.h - 1) * self.w + x.min(self.w - 1)]
    }
}
#[derive(Clone, Copy)]
pub(super) struct Face {
    pub p: [V; 3],
    pub uv: [[f32; 2]; 3],
    pub mat: usize,
    pub color: u32,
}
pub(super) struct Mesh {
    pub faces: Vec<Face>,
    pub light: V,
    pub night: usize,
    pub detail: usize,
}
impl Mesh {
    pub fn new(env: usize, detail: usize) -> Self {
        Self {
            faces: Vec::with_capacity(15000),
            light: [
                V(-0.52, 0.87, 0.34),
                V(-0.89, 0.37, -0.28),
                V(0.52, 0.9, 0.6),
            ][env]
                .unit(),
            night: env,
            detail,
        }
    }
    #[inline]
    pub fn tri(&mut self, a: V, b: V, c: V, color: Col) {
        self.faces.push(Face {
            p: [a, b, c],
            uv: [[0.; 2]; 3],
            mat: FLAT,
            color: rgb(color),
        });
    }
    pub fn quad(&mut self, a: V, b: V, c: V, d: V, color: Col) {
        self.tri(a, b, c, color);
        self.tri(a, c, d, color)
    }
    pub fn tex(&mut self, a: V, b: V, c: V, d: V, mat: usize) {
        let uv = [[0., 0.], [1., 0.], [1., 1.], [0., 1.]];
        for [i, j, k] in [[0, 1, 2], [0, 2, 3]] {
            let v = [a, b, c, d];
            self.faces.push(Face {
                p: [v[i], v[j], v[k]],
                uv: [uv[i], uv[j], uv[k]],
                mat,
                color: 0,
            });
        }
    }
    pub fn lit(&self, c: Col, n: V) -> Col {
        let v = 0.59 + 0.52 * n.dot(self.light).max(0.) + 0.13 * n.1;
        let mut c = tint(c, v);
        if self.night == 1 {
            c[2] = (c[2] as f32 * 0.81) as u8;
        }
        if self.night == 2 {
            c[0] = (c[0] as f32 * 0.88) as u8;
        }
        c
    }
    pub fn rod(&mut self, a: V, b: V, r: f32, s: f32, c: Col, count: usize) {
        let dir = (b - a).unit();
        if dir.dot(dir) < 0.1 {
            return;
        }
        let u = dir.cross(if dir.0.abs() < 0.9 { X } else { Z }).unit();
        let v = dir.cross(u);
        let mut last = u;
        for k in 1..=count {
            let (sin, cos) = (2. * PI * k as f32 / count as f32).sin_cos();
            let next = u * cos + v * sin;
            let normal = (last + next).unit();
            let col = self.lit(c, normal);
            self.quad(a + last * r, a + next * r, b + next * s, b + last * s, col);
            last = next;
        }
    }
    pub fn shade_from(&mut self, start: usize) {
        let end = self.faces.len();
        let light = self.light;
        let slope = light * (1. / light.1);
        for i in start..end {
            let f = self.faces[i];
            if f.mat != FLAT {
                continue;
            }
            self.faces.push(Face {
                p: f.p.map(|p| p - slope * p.1 + Y * 0.003),
                mat: SHADOW,
                ..f
            });
        }
    }
}
pub(super) struct Camera {
    pub eye: V,
    forward: V,
    right: V,
    up: V,
    focal: f32,
    w: f32,
    h: f32,
}
impl Camera {
    pub fn new(eye: V, aim: V, angle: f32, w: usize, h: usize) -> Self {
        let forward = (aim - eye).unit();
        let right = forward.cross(Y).unit();
        let up = right.cross(forward);
        Self {
            eye,
            forward,
            right,
            up,
            focal: w as f32 * 0.5 / (angle * PI / 360.).tan(),
            w: w as f32,
            h: h as f32,
        }
    }
    fn view(&self, p: V) -> V {
        let v = p - self.eye;
        V(v.dot(self.right), v.dot(self.up), v.dot(self.forward))
    }
    pub fn visible(&self, p: V, r: f32) -> bool {
        let v = self.view(p);
        v.2 > -r
            && (v.0.abs() - r) * self.focal < self.w * 0.5 * (v.2 + r)
            && (v.1.abs() - r) * self.focal < self.h * 0.5 * (v.2 + r)
    }
}
#[derive(Clone, Copy, Default)]
struct Screen {
    x: f32,
    y: f32,
    z: f32,
    u: f32,
    v: f32,
}
#[derive(Clone, Copy)]
struct Tri {
    p: [Screen; 3],
    mat: usize,
    col: u32,
    dx: V,
    dy: V,
}
fn project(cam: &Camera, faces: &[Face], out: &mut Vec<Tri>) {
    const NEAR: f32 = 0.24;
    for face in faces {
        let vs = face.p.map(|p| cam.view(p));
        if vs.iter().all(|v| v.2 < NEAR) {
            continue;
        }
        let mut verts = [Screen::default(); 4];
        let mut len = 0;
        let mut push = |v: V, u: f32, t: f32| {
            let z = 1. / v.2;
            verts[len] = Screen {
                x: cam.w * 0.5 + cam.focal * v.0 * z,
                y: cam.h * 0.5 - cam.focal * v.1 * z,
                z,
                u: u * z,
                v: t * z,
            };
            len += 1;
        };
        for i in 0..3 {
            let j = (i + 1) % 3;
            let a = vs[i];
            let b = vs[j];
            let [u, v] = face.uv[i];
            if a.2 >= NEAR {
                push(a, u, v)
            }
            if (a.2 >= NEAR) != (b.2 >= NEAR) {
                let f = (NEAR - a.2) / (b.2 - a.2);
                push(
                    a.lerp(b, f),
                    u + (face.uv[j][0] - u) * f,
                    v + (face.uv[j][1] - v) * f,
                );
            }
        }
        for j in 2..len {
            let mut p = [verts[0], verts[j - 1], verts[j]];
            if p.iter().all(|v| v.x < 0.) || p.iter().all(|v| v.x >= cam.w) {
                continue;
            }
            if p[0].y > p[1].y {
                p.swap(0, 1)
            }
            if p[1].y > p[2].y {
                p.swap(1, 2)
            }
            if p[0].y > p[1].y {
                p.swap(0, 1)
            }
            let [a, b, c] = p;
            if a.y >= cam.h || c.y < 0. {
                continue;
            }
            let (x1, y1, x2, y2) = (b.x - a.x, b.y - a.y, c.x - a.x, c.y - a.y);
            let area = x1 * y2 - x2 * y1;
            if area.abs() < 0.009 {
                continue;
            }
            let ab = V(b.z - a.z, b.u - a.u, b.v - a.v);
            let ac = V(c.z - a.z, c.u - a.u, c.v - a.v);
            let dx = (ab * y2 - ac * y1) * (1. / area);
            let dy = (ac * x1 - ab * x2) * (1. / area);
            out.push(Tri {
                p,
                mat: face.mat,
                col: face.color,
                dx,
                dy,
            });
        }
    }
}
#[inline]
fn dark(pixel: u32, f: u32) -> u32 {
    (((pixel & 0xff00ff) * f >> 8) & 0xff00ff) | (((pixel & 0xff00) * f >> 8) & 0xff00) | 0xff000000
}
fn band(
    pixels: &mut [u32],
    tris: &[Tri],
    images: &[Tex],
    y0: usize,
    w: usize,
    sky: &[u32],
    env: usize,
) {
    let h = pixels.len() / w;
    let mut depth = vec![0f32; pixels.len()];
    for (i, row) in pixels.chunks_exact_mut(w).enumerate() {
        row.fill(sky[y0 + i])
    }
    for tri in tris {
        let [a, b, c] = tri.p;
        let top = ((a.y - 0.5).ceil() as usize).max(y0);
        let bottom = ((c.y - 0.5).ceil() as usize).min(y0 + h);
        if top >= bottom {
            continue;
        }
        let across = |a: Screen, b: Screen, t: f32| a.x + (b.x - a.x) * ((t - a.y) / (b.y - a.y));
        for j in top..bottom {
            let y = j as f32 + 0.5;
            let l = across(a, c, y);
            let r = if y < b.y {
                across(a, b, y)
            } else {
                across(b, c, y)
            };
            let left = (l.min(r) - 0.5).ceil() as usize;
            let right = ((l.max(r) - 0.5).ceil() as usize).min(w);
            if left >= right {
                continue;
            }
            let mut attr =
                V(a.z, a.u, a.v) + tri.dx * (left as f32 + 0.5 - a.x) + tri.dy * (y - a.y);
            let texture = if tri.mat < 2 {
                images[tri.mat].lod(attr + tri.dx * ((right - left) as f32 * 0.5), tri.dy)
            } else {
                &images[0]
            };
            let offset = (j - y0) * w;
            let span = offset + left..offset + right;
            for (p, z) in pixels[span.clone()].iter_mut().zip(&mut depth[span]) {
                let q = attr;
                attr = attr + tri.dx;
                if q.0 <= *z {
                    continue;
                }
                let col = match tri.mat {
                    FLAT => tri.col,
                    SHADOW | SOFT => {
                        if *z <= 0. || (*z - q.0).abs() > q.0 * q.0 * 0.4 {
                            continue;
                        }
                        if *p >> 24 == 254 {
                            continue;
                        }
                        *p = dark(
                            *p,
                            if tri.mat == SOFT {
                                198
                            } else {
                                [161, 157, 191][env]
                            },
                        ) & 0xfeffffff;
                        continue;
                    }
                    NET => {
                        let u = (q.1 / q.0).fract();
                        let v = (q.2 / q.0).fract();
                        if u > 0.085 && v > 0.085 {
                            continue;
                        }
                        0xffe6eceb
                    }
                    0 | 1 => texture.get(q.1 / q.0, q.2 / q.0),
                    idx => images[idx].get(q.1 / q.0, q.2 / q.0),
                };
                if col >> 24 == 0 {
                    continue;
                }
                *z = q.0;
                *p = col;
            }
        }
    }
    for p in pixels {
        *p |= 0xff000000;
    }
}
pub(super) fn render(
    cam: &Camera,
    stadium: &Mesh,
    actors: &Mesh,
    images: &[Tex],
    threads: usize,
) -> (sk::Pixmap, usize) {
    let mut tris = Vec::with_capacity(stadium.faces.len() + actors.faces.len());
    project(cam, &stadium.faces, &mut tris);
    project(cam, &actors.faces, &mut tris);
    let (w, h) = (cam.w as usize, cam.h as usize);
    let mut pixels = vec![0u32; w * h];
    let env = actors.night;
    let sky: Vec<_> = (0..h)
        .map(|y| {
            rgb(mix(
                [[59, 147, 211], [118, 98, 153], [8, 14, 39]][env],
                [[217, 238, 245], [255, 182, 103], [41, 65, 112]][env],
                (y as f32 / h as f32 * 2.).min(1.),
            ))
        })
        .collect();
    let chunk = h.div_ceil(threads) * w;
    std::thread::scope(|scope| {
        for (j, part) in pixels.chunks_mut(chunk).enumerate() {
            let ts = &tris;
            let bg = &sky;
            scope.spawn(move || band(part, ts, images, j * chunk / w, w, bg, env));
        }
    });
    let mut out = sk::Pixmap::new(w as u32, h as u32).unwrap();
    for (dst, p) in out.data_mut().chunks_exact_mut(4).zip(pixels) {
        dst.copy_from_slice(&p.to_le_bytes());
    }
    (out, tris.len())
}
