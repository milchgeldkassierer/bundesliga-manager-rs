//! Pixel-HD 2.0 for the 182 x 96 match window. The port supplies the final,
//! already mirrored object stream for file-based and generated attacks alike.
mod figures;
mod motion;
mod stadium;
use super::sk;
use bmp_formats::tore::Scene;
use bmp_game::scene_kits;
use motion::{Action, Man, Motion};
type Col = [u8; 3];
struct Clip {
    scene: Scene,
    keepers: Vec<[Option<usize>; 2]>,
}

type Pt = (i32, i32);
fn add(a: Pt, b: Pt) -> Pt {
    (a.0 + b.0, a.1 + b.1)
}
fn lerp(a: Pt, b: Pt, t: f32) -> Pt {
    (
        a.0 + ((b.0 - a.0) as f32 * t).round() as i32,
        a.1 + ((b.1 - a.1) as f32 * t).round() as i32,
    )
}
fn mix(a: Col, b: Col, t: i32) -> Col {
    std::array::from_fn(|i| {
        (a[i] as i32 + ((b[i] as i32 - a[i] as i32) * t + 50) / 100).clamp(0, 255) as u8
    })
}
fn hash(mut v: u32) -> u32 {
    v = v.wrapping_mul(0x9e3779b9);
    v = (v ^ (v >> 16)).wrapping_mul(0x21f0aaad);
    v ^ (v >> 15)
}
struct Canvas<'a> {
    buf: &'a mut [u8],
    w: i32,
    h: i32,
    origin: Pt,
}
impl<'a> Canvas<'a> {
    fn new(img: &'a mut sk::Pixmap, origin: Pt) -> Self {
        Self {
            w: img.width() as i32,
            h: img.height() as i32,
            buf: img.data_mut(),
            origin,
        }
    }
    #[inline]
    fn put(&mut self, x: i32, y: i32, c: Col) {
        let (x, y) = (x - self.origin.0, y - self.origin.1);
        if x >= 0 && x < self.w && y >= 0 && y < self.h {
            let at = ((y * self.w + x) * 4) as usize;
            self.buf[at..at + 4].copy_from_slice(&[c[0], c[1], c[2], 255])
        }
    }
    /// Covers `percent` of a pixel with `c`.
    fn blend(&mut self, x: i32, y: i32, c: Col, percent: i32) {
        let (i, j) = (x - self.origin.0, y - self.origin.1);
        if i >= 0 && i < self.w && j >= 0 && j < self.h {
            let at = ((j * self.w + i) * 4) as usize;
            let under = [self.buf[at], self.buf[at + 1], self.buf[at + 2]];
            self.put(x, y, mix(under, c, percent))
        }
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Col) {
        for j in y.max(self.origin.1)..(y + h).min(self.origin.1 + self.h) {
            for i in x.max(self.origin.0)..(x + w).min(self.origin.0 + self.w) {
                self.put(i, j, c)
            }
        }
    }
    fn line(&mut self, a: Pt, b: Pt, c: Col) {
        let (mut x, mut y) = a;
        let (dx, dy) = ((b.0 - x).abs(), -(b.1 - y).abs());
        let (sx, sy) = ((b.0 - x).signum(), (b.1 - y).signum());
        let mut err = dx + dy;
        loop {
            self.put(x, y, c);
            if (x, y) == b {
                break;
            }
            let e = err * 2;
            if e >= dy {
                err += dy;
                x += sx
            }
            if e <= dx {
                err += dx;
                y += sy
            }
        }
    }
    fn shade(&mut self, x: i32, y: i32, amount: u8) {
        let (x, y) = (x - self.origin.0, y - self.origin.1);
        if x >= 0 && x < self.w && y >= 0 && y < self.h {
            let at = ((y * self.w + x) * 4) as usize;
            for (p, s) in self.buf[at..at + 3].iter_mut().zip([10, 26, 38]) {
                *p = (((*p as u16) * (255 - amount as u16) + s * amount as u16) / 255) as u8;
            }
        }
    }
}
struct Renderer {
    pitch: sk::Pixmap,
    kits: [Col; 12],
}
impl Renderer {
    fn new(kits: Option<[Col; 12]>) -> Self {
        let kits = kits.unwrap_or([
            [181, 13, 35],
            [114, 5, 21],
            [127, 9, 24],
            [76, 83, 151],
            [20, 25, 109],
            [24, 28, 102],
            [181, 13, 35],
            [114, 5, 21],
            [127, 9, 24],
            [76, 83, 151],
            [20, 25, 109],
            [24, 28, 102],
        ]);
        let pitch = stadium::pitch(&kits);
        Self { pitch, kits }
    }
    fn background(&self, cam: Pt, time: f32, cheer: Option<f32>) -> sk::Pixmap {
        let mut img = sk::Pixmap::new(728, 384).unwrap();
        for (i, row) in img
            .data_mut()
            .as_chunks_mut::<{ 728 * 4 }>()
            .0
            .iter_mut()
            .enumerate()
        {
            let start = ((cam.1 as usize + i) * 1280 + cam.0 as usize) * 4;
            let end = start + row.len();
            row.copy_from_slice(&self.pitch.data()[start..end]);
        }
        stadium::crowd(&mut Canvas::new(&mut img, cam), &self.kits, time, cheer);
        img
    }

    fn draw(&self, c: &Clip, timeline: &Motion, n: usize, t: f32) -> sk::Pixmap {
        let s = timeline.sample(c, n, t);
        let cam = (s.cam.0.clamp(0, 552), s.cam.1.clamp(0, 64));
        let time = n as f32 + t;
        let goal = timeline.goal.filter(|(f, _, _)| n >= *f);
        let mut img = self.background(cam, time, goal.map(|v| time - v.0 as f32));
        let mut canvas = Canvas::new(&mut img, cam);
        for right in [false, true] {
            let impact = goal
                .filter(|(_, side, _)| *side == right)
                .map(|(f, _, p)| (time - f as f32, p));
            stadium::net(&mut canvas, right, false, impact);
        }
        let visible =
            |(x, y): Pt| x + 48 >= cam.0 && x < cam.0 + 728 && y + 44 >= cam.1 && y < cam.1 + 384;
        for &(p, m) in s.actors.iter().flatten() {
            if visible(p) {
                figures::shadow(&mut canvas, p, m)
            }
        }
        if s.ball.valid {
            figures::ball_shadow(&mut canvas, s.ball)
        }
        for (k, o) in c.scene.frames[n].objects.iter().enumerate() {
            match o.sprite {
                1000.. => stadium::net(&mut canvas, o.sprite != 1000, true, None),
                142..=144 => figures::ball(&mut canvas, s.ball),
                _ => {
                    if let Some((p, m)) = s.actors[k].filter(|&(p, _)| visible(p)) {
                        figures::draw(&mut canvas, p, m, &self.kits)
                    }
                }
            }
        }
        img
    }
}

// PIC 8 shows midfield before the TORE player starts, including its initial delay.
pub(super) fn midfield(kits: Option<[Col; 12]>) -> sk::Pixmap {
    Renderer::new(kits).background((276, 32), 0., None)
}

// One renderer per attack. Only the current four-times pixel surface is
// retained once the game has finished playing the original frames.
pub(crate) struct Playback {
    clip: Clip,
    motion: Motion,
    renderer: Renderer,
    frame: usize,
    start: u32,
    duration: u16,
    drawn: Option<(usize, f32)>,
}
impl Playback {
    pub fn new(
        scene: &Scene,
        goal: bool,
        kits: Option<[Col; 12]>,
        keepers: &[[Option<usize>; 2]],
    ) -> Self {
        let clip = Clip {
            scene: scene.clone(),
            keepers: if keepers.is_empty() {
                scene_kits::keeper_objects(scene)
            } else {
                keepers.to_vec()
            },
        };
        Self {
            motion: Motion::new(&clip, goal),
            clip,
            renderer: Renderer::new(kits),
            frame: 0,
            start: 0,
            duration: 0,
            drawn: None,
        }
    }

    /// Only the contact frame, never a tween, approach or follow-through.
    pub fn contact(&self, n: usize) -> Option<(bool, bool)> {
        let f = self.motion.frames.get(n)?;
        let m = f
            .men
            .iter()
            .find(|m| m.age == 0. && matches!(m.act, Action::Kick | Action::Header))?;
        let next = self.motion.frames.get(n + 1)?.ball;
        let speed = (next.p.0 - f.ball.p.0).abs() + (next.p.1 - f.ball.p.1).abs();
        Some((matches!(m.act, Action::Header), speed >= 40))
    }

    pub fn set_frame(&mut self, n: usize, start: u32, ticks: u16) {
        self.frame = n;
        self.start = start;
        self.duration = ticks;
    }

    fn phase(&self, now: f64, smooth: bool) -> f32 {
        if !smooth || self.duration == 0 || self.frame + 1 >= self.motion.frames.len() {
            return 0.;
        }
        ((now - f64::from(self.start)) / f64::from(self.duration)).clamp(0., 1.) as f32
    }

    pub fn update(&mut self, now: f64, smooth: bool) -> Option<sk::Pixmap> {
        let t = self.phase(now, smooth);
        if self.drawn == Some((self.frame, t)) || self.frame >= self.motion.frames.len() {
            return None;
        }
        self.drawn = Some((self.frame, t));
        Some(self.renderer.draw(&self.clip, &self.motion, self.frame, t))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bmp_formats::tore;
    use bmp_game::scene_gen::{self, Kind::*};

    #[test]
    fn generated_attacks_and_replays() {
        let kits = scene_kits::row_colours(6, 1).unwrap();
        for kind in [
            Solo,
            ThroughPass,
            Cross,
            Corner,
            FreeKick,
            LongShot,
            CutBack,
            Lob,
            Rebound,
            KeeperError,
        ] {
            for goal in [false, true] {
                for mirror in [false, true] {
                    let mut scene = scene_gen::scene(kind, goal, 45817);
                    tore::mirror_scene(&mut scene, mirror);
                    let keepers = scene_kits::keeper_objects(&scene);
                    let mut p = Playback::new(&scene, goal, Some(kits), &keepers);
                    let last = scene.frames.len() - 1;
                    for n in 0..=last {
                        p.set_frame(n, 100, tore::TICKS_NORMAL);
                        assert_eq!(p.phase(101., false), 0.);
                        assert_eq!(p.phase(101., true), if n == last { 0. } else { 0.5 });
                        let img = p.update(101., true).unwrap();
                        assert_eq!((img.width(), img.height()), (728, 384));
                        assert!(p.update(101., true).is_none());
                    }
                    p.set_frame(last / 2, 200, tore::TICKS_REPLAY);
                    assert_eq!(p.phase(202.5, true), 0.5);
                    let original = p.update(200., true).unwrap();
                    assert!(p.update(202.5, true).is_some());
                    assert_eq!(original.data(), p.update(202.5, false).unwrap().data());
                }
            }
        }
    }
}
