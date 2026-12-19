use super::*;
use std::ops::{Add, Mul, Neg, Sub};
mod cpu;
mod ground;
mod model;
use cpu::*;
use std::time::Instant;

#[derive(Clone, Copy, Debug, Default)]
struct V(f32, f32, f32);
impl Add for V {
    type Output = Self;
    fn add(self, b: Self) -> Self {
        V(self.0 + b.0, self.1 + b.1, self.2 + b.2)
    }
}
impl Sub for V {
    type Output = Self;
    fn sub(self, b: Self) -> Self {
        V(self.0 - b.0, self.1 - b.1, self.2 - b.2)
    }
}
impl Mul<f32> for V {
    type Output = Self;
    fn mul(self, v: f32) -> Self {
        V(self.0 * v, self.1 * v, self.2 * v)
    }
}
impl Neg for V {
    type Output = Self;
    fn neg(self) -> Self {
        self * (-1.)
    }
}
impl V {
    fn dot(self, b: V) -> f32 {
        self.0 * b.0 + self.1 * b.1 + self.2 * b.2
    }
    fn cross(self, b: V) -> V {
        V(
            self.1 * b.2 - self.2 * b.1,
            self.2 * b.0 - self.0 * b.2,
            self.0 * b.1 - self.1 * b.0,
        )
    }
    fn len(self) -> f32 {
        self.dot(self).sqrt()
    }
    fn unit(self) -> V {
        self * (1. / self.len().max(0.00001))
    }
    fn lerp(self, b: V, t: f32) -> V {
        self + (b - self) * t
    }
    fn flat(self) -> V {
        V(self.0, 0., self.2)
    }
}
const X: V = V(1., 0., 0.);
const Y: V = V(0., 1., 0.);
const Z: V = V(0., 0., 1.);
fn hash(mut k: u32) -> u32 {
    k ^= k >> 16;
    k = k.wrapping_mul(0x7feb352d);
    k ^= k >> 15;
    k = k.wrapping_mul(0x846ca68b);
    k ^ (k >> 16)
}
fn tint(c: Col, v: f32) -> Col {
    c.map(|b| (b as f32 * v) as u8)
}
fn mix(a: Col, b: Col, t: f32) -> Col {
    std::array::from_fn(|i| (a[i] as f32 * (1. - t) + b[i] as f32 * t) as u8)
}
const PI: f32 = std::f32::consts::PI;
fn world(x: f32, y: f32) -> V {
    let d = y - 33.;
    let width = (144. + d * 2.).max(96.);
    V(
        ((x - 160.) * 52.5 / width).clamp(-56., 56.),
        0.,
        if d < -5. {
            -3.66 + (d + 5.) * 1.52
        } else if d > 5. {
            3.66 + (d - 5.) * 0.84
        } else {
            d * 0.732
        },
    )
}
#[derive(Clone, Copy, Default)]
struct Man {
    p: V,
    v: V,
    pose: u16,
    team: usize,
    gk: bool,
    num: usize,
    phase: f32,
    heading: V,
    fall: f32,
    lift: f32,
    cheer: f32,
    reach: f32,
}
#[derive(Default)]
struct Sample {
    men: Vec<Man>,
    ball: V,
    focus: V,
    cut: bool,
    net: f32,
}
pub struct Motion {
    frames: Vec<Sample>,
}
impl Motion {
    pub fn from(clip: &Clip, goal: bool) -> Self {
        let mut frames = Vec::<Sample>::new();
        for (i, f) in clip.scene.frames.iter().enumerate() {
            let mut cur = Sample::default();
            let ball = f.objects.iter().find(|o| (142..=144).contains(&o.sprite));
            let shadow = f.objects.iter().find(|o| o.sprite == 145);
            if let Some(b) = ball {
                let s = shadow.unwrap_or(b);
                cur.ball = world(b.x as f32 + 2., s.y as f32 + 5.)
                    + Y * (0.115 + (s.y as f32 - b.y as f32 - 1.).max(0.) * 0.247);
            } else if let Some(prev) = frames.last() {
                cur.ball = prev.ball
            }
            for (k, o) in f.objects.iter().enumerate() {
                if o.sprite >= 142 {
                    continue;
                }
                let team = o.sprite as usize / 59;
                let gk = clip.keepers[i].contains(&Some(k));
                let mut p = world(o.x as f32 + 6., o.y as f32 + 10.);
                p.0 = p.0.clamp(-53.4, 53.4);
                cur.men.push(Man {
                    p,
                    team,
                    pose: o.sprite,
                    gk,
                    ..Man::default()
                });
            }
            let mut pairs = Vec::new();
            if let Some(prev) = frames.last() {
                cur.cut = (cur.ball - prev.ball).len() > 15.;
                for (j, m) in cur.men.iter().enumerate() {
                    for (k, old) in prev.men.iter().enumerate() {
                        if m.team != old.team || m.gk != old.gk {
                            continue;
                        }
                        let diff = m.p - old.p;
                        let cost = (diff - old.v * 0.45).len()
                            + 0.3 * diff.len()
                            + if m.pose == old.pose { 0. } else { 0.15 };
                        pairs.push((cost, j, k));
                    }
                }
                pairs.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
                let mut used = [false; 27];
                for (_, j, k) in pairs {
                    if used[k] || cur.men[j].num != 0 {
                        continue;
                    }
                    used[k] = true;
                    let m = &mut cur.men[j];
                    let old = prev.men[k];
                    m.num = old.num;
                    m.v = m.p - old.p;
                    if m.v.len() > 6. {
                        m.v = V::default();
                    }
                    m.phase = old.phase + m.v.len() * 2.75;
                }
            }
            for j in 0..cur.men.len() {
                if cur.men[j].num == 0 {
                    let team = cur.men[j].team;
                    cur.men[j].num = (if cur.men[j].gk { 1 } else { 2 }..=31)
                        .find(|n| !cur.men.iter().any(|m| m.team == team && m.num == *n))
                        .unwrap_or(1);
                }
            }
            for m in &mut cur.men {
                let id = m.pose % 59;
                let mode = if id >= 34 { 58 - id } else { id };
                let old = frames
                    .last()
                    .and_then(|f| f.men.iter().find(|p| m.num == p.num && m.team == p.team));
                let towards = (cur.ball - m.p).flat();
                let mut dir = if m.gk || towards.len() < 0.83 {
                    towards.unit()
                } else if m.v.len() > 0.16 {
                    m.v.unit()
                } else {
                    match id {
                        28..=30 => -Z,
                        31..=33 => Z,
                        _ => {
                            (X * (if id >= 34 { -0.8 } else { 0.8 }) + towards.unit() * 0.55).unit()
                        }
                    }
                };
                if dir.len() < 0.1 {
                    dir = X * (if m.team == 0 { 1. } else { -1. })
                }
                m.heading = if let Some(prev) = old.filter(|_| !cur.cut) {
                    prev.heading
                        .lerp(dir, if m.gk { 0.39 } else { 0.62 })
                        .unit()
                } else {
                    dir
                };
                if m.team < 2 {
                    m.fall = match mode {
                        10 | 11 | 12 | 22 => 0.62,
                        13 | 23 => 0.89,
                        14 | 24 => 1.,
                        _ => 0.,
                    } * (if id >= 34 { -1. } else { 1. });
                    m.lift = if matches!(mode, 19 | 20) { 0.41 } else { 0. };
                    m.cheer = if id == 27 { 1. } else { 0. };
                    m.reach = if !m.gk
                        && ((15..=18).contains(&mode) || towards.len() < 0.82 && cur.ball.1 < 1.)
                    {
                        1.
                    } else {
                        0.
                    };
                }
            }
            frames.push(cur);
        }
        // Lock the finish to the recorded result. The old artwork allows the ball
        // centre to sit on or just behind the net, which is not a valid 3D position.
        let len = frames.len();
        let target = frames.last().unwrap().ball.0.signum();
        let arrival = (0..len)
            .rev()
            .take_while(|i| frames[*i].ball.0 * target > 48.)
            .last()
            .unwrap_or(len - 1);
        let cross = (arrival..len)
            .find(|i| frames[*i].ball.0 * target >= 52.4)
            .unwrap_or(len.saturating_sub(2));
        for (i, f) in frames.iter_mut().enumerate() {
            let p = &mut f.ball;
            if goal && i >= cross && p.0 * target > 46. {
                let dt = (i - cross) as f32;
                p.0 = target
                    * (52.64
                        + (dt * 1.13).min(1.48)
                        + 0.24 * (dt * 1.5).sin() * (-dt * 0.32).exp());
                p.2 = p.2.clamp(-3.42, 3.42);
                p.1 = p.1.min(2.23);
                f.net = (dt * 1.2).sin() * (-dt * 0.28).exp();
            } else if p.0.abs() > 52.32 && p.2.abs() < 3.78 && p.1 < 2.58 {
                p.0 = p.0.signum() * 52.31;
            }
        }
        for i in 0..len {
            let mut sum = V::default();
            let mut total = 0.;
            for k in i.saturating_sub(3)..=(i + 3).min(len - 1) {
                if frames[i.min(k) + 1..i.max(k) + 1].iter().any(|a| a.cut) {
                    continue;
                }
                let weight = (4 - i.abs_diff(k)) as f32;
                sum = sum + frames[k].ball * weight;
                total += weight;
            }
            frames[i].focus = sum * (1. / total);
        }
        Self { frames }
    }
    fn at(&self, n: usize, t: f32) -> Sample {
        let a = &self.frames[n];
        let b = &self.frames[(n + 1).min(self.frames.len() - 1)];
        let t = if b.cut { 0. } else { t };
        let men = a
            .men
            .iter()
            .map(|m| {
                let mut q = *m;
                if let Some(next) = b.men.iter().find(|k| k.num == m.num && k.team == m.team) {
                    if (next.p - m.p).len() < 6. {
                        q.p = m.p.lerp(next.p, t);
                        q.v = m.v.lerp(next.v, t);
                        q.phase = m.phase + (next.phase - m.phase) * t;
                        let s = t * t * (3. - 2. * t);
                        let turn = (m.heading.cross(next.heading).1)
                            .atan2(m.heading.dot(next.heading))
                            * s;
                        q.heading = m.heading * turn.cos() + Y.cross(m.heading) * turn.sin();
                        q.fall += (next.fall - q.fall) * s;
                        q.lift += (next.lift - q.lift) * s;
                        q.cheer += (next.cheer - q.cheer) * s;
                        q.reach += (next.reach - q.reach) * s;
                    }
                }
                q
            })
            .collect();
        Sample {
            men,
            ball: a.ball.lerp(b.ball, t),
            focus: a.focus.lerp(b.focus, t),
            net: a.net + (b.net - a.net) * t,
            cut: false,
        }
    }
}
pub const CAMS: [&str; 4] = ["TV", "Hintertor", "Spielfeld", "Frei"];
pub const LIGHTS: [&str; 3] = ["Tag", "Abend", "Flutlicht"];
pub const LEVELS: [&str; 3] = ["Tempo", "Hoch", "Ultra"];
pub const WIDTH: [usize; 3] = [960, 1280, 1920];
pub struct Engine {
    pub camera: usize,
    pub light: usize,
    pub quality: usize,
    pub yaw: f32,
    pub elevation: f32,
    pub distance: f32,
    pub pan: (f32, f32),
    cached: usize,
    world: Mesh,
    tex: Vec<Tex>,
    pub ms: f32,
    pub triangles: usize,
    pub threads: usize,
}
impl Engine {
    pub fn new() -> Self {
        Self {
            camera: 0,
            light: 0,
            quality: 1,
            yaw: 0.5,
            elevation: 0.35,
            distance: 23.,
            pan: (0., 0.),
            cached: 100,
            world: Mesh::new(0, 0),
            tex: vec![],
            ms: 0.,
            triangles: 0,
            threads: std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(1)
                .min(12),
        }
    }
    pub fn resize_free(&mut self, dx: i32, dy: i32, pan: bool) {
        if pan {
            let k = self.distance * 0.00094;
            self.pan.0 -= dx as f32 * k;
            self.pan.1 -= dy as f32 * k;
        } else {
            self.yaw -= dx as f32 * 0.006;
            self.elevation = (self.elevation + dy as f32 * 0.006).clamp(0.026, 1.49);
        }
    }
    pub fn render(
        &mut self,
        face: &ttf_parser::Face,
        motion: &Motion,
        n: usize,
        t: f32,
        kits: Option<[usize; 2]>,
        width: usize,
    ) -> sk::Pixmap {
        if self.light != self.cached {
            (self.world, self.tex) = ground::build(self.light, face);
            self.cached = self.light;
        }
        let start = Instant::now();
        let f = motion.at(n, t);
        let p = f.focus;
        let sign = motion.frames.last().unwrap().ball.0.signum();
        let (eye, aim, angle) = match self.camera {
            1 => {
                let focus = V(p.0.clamp(-51., 51.), 1.3 + p.1 * 0.2, p.2 * 0.72);
                (V(sign * 59.4, 5.25, p.2 * 0.38 + sign * 3.6), focus, 66.)
            }
            2 => {
                let eye = V(
                    (p.0 * 0.89 - 6.4 * sign).clamp(-55., 55.),
                    1.79,
                    (p.2 + 10.2).min(37.),
                );
                (eye, V(p.0, p.1 * 0.45 + 1.05, p.2), 56.)
            }
            3 => {
                let (sy, cy) = self.yaw.sin_cos();
                let (se, ce) = self.elevation.sin_cos();
                let focus = V(p.0 + self.pan.0, 0.97, p.2 + self.pan.1);
                let mut eye = focus + V(sy * ce, se, cy * ce) * self.distance;
                eye.1 = eye.1.max(0.28);
                eye.0 = eye.0.clamp(-56., 56.);
                eye.2 = eye.2.clamp(-38., 38.);
                (eye, focus, 52.)
            }
            _ => {
                let focus = V(p.0 * 0.96, 0.8 + p.1 * 0.26, p.2 * 0.91);
                let eye = V(p.0 * 0.67, 10.6, (p.2 + 24.).min(38.));
                (eye, focus, 53. - ((p.0.abs() - 30.) * 0.46).clamp(0., 7.))
            }
        };
        let aim = if (eye - aim).flat().len() < 0.1 {
            aim + X * 0.25
        } else {
            aim
        };
        let cam = Camera::new(eye, aim, angle, width, width * 9 / 16);
        let kit = kits
            .and_then(|[h, a]| scene_kits::row_colours(h, a))
            .unwrap_or([
                [211, 22, 44],
                [161, 19, 32],
                [245, 245, 243],
                [35, 79, 197],
                [19, 58, 162],
                [32, 52, 115],
                [251, 181, 27],
                [194, 112, 25],
                [31, 39, 48],
                [44, 192, 103],
                [28, 139, 92],
                [28, 43, 51],
            ]);
        let mut actors = Mesh::new(self.light, if width > 1920 { 3 } else { self.quality });
        ground::goals(&mut actors, &f);
        model::build(&mut actors, &cam, &f, &kit, n as f32 + t);
        let (out, count) = cpu::render(&cam, &self.world, &actors, &self.tex, self.threads);
        self.triangles = count;
        self.ms = start.elapsed().as_secs_f32() * 1000.;
        out
    }
}
pub fn demo(face: &ttf_parser::Face, items: &[Item], test: bool) {
    let mut engine = Engine::new();
    let mut report = String::new();
    let mut count = 0;
    let mut total = 0;
    for (i, item) in items.iter().enumerate() {
        if !test && i != 0 && i != 1 && i != 24 {
            continue;
        }
        let clip = Clip::new(item.scene.clone(), test && i % 2 == 1);
        let motion = Motion::from(&clip, item.name.contains(".T"));
        let kits = Some([0, 1]);
        if test {
            engine.camera = i % 4;
            engine.quality = 0;
            for n in 0..motion.frames.len() {
                let sample = motion.at(n, 0.5);
                assert!(sample.ball.len().is_finite());
                for m in &sample.men {
                    assert!(m.p.len().is_finite() && m.num > 0);
                }
                if std::env::args().any(|a| a == "--all3d") {
                    let _ = engine.render(face, &motion, n, 0.5, kits, 320);
                }
                total += 1;
            }
            let img = engine.render(face, &motion, motion.frames.len() * 2 / 3, 0., kits, 384);
            assert!(img.data().chunks_exact(4).any(|p| p[1] > 75));
            count += 1;
            continue;
        }
        for c in 0..4 {
            engine.camera = c;
            engine.light = if c == 0 {
                0
            } else if c == 2 {
                1
            } else {
                2
            };
            let n = if i == 0 {
                [35, 32, 14, 39][c]
            } else {
                motion.frames.len() * 2 / 3
            };
            let img = engine.render(
                face,
                &motion,
                n.min(motion.frames.len() - 1),
                0.25,
                kits,
                1280,
            );
            img.save_png(format!("Screenshots/Test-{i}-{c}.png"))
                .unwrap();
        }
        if i == 0 {
            engine.light = 0;
            engine.camera = 0;
            for q in 0..3 {
                engine.quality = q;
                let mut sum = 0.;
                for k in 0..12 {
                    let _ = engine.render(face, &motion, 20 + k, 0.4, kits, WIDTH[q]);
                    sum += engine.ms;
                }
                report += &format!(
                    "{} px: {:.2} ms, {} tris\n",
                    WIDTH[q],
                    sum / 12.,
                    engine.triangles
                );
            }
        }
    }
    if test {
        report += &format!("{count} Szenen, {total} Positionsprüfungen\n");
    }
    fs::write(if test { "Test3D.txt" } else { "Benchmark.txt" }, report).unwrap();
}
