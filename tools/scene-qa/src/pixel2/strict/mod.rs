//! Pixel-HD 3.0. No gameplay inference: one sample for each object in the
//! original painter's order. Only unambiguous edges can have in-betweens.
use super::*;
use crate::{
    Stage,
    tore::{Frame, SceneObject},
};
use figures::Pose;
use motion::{Ball, delta, pos};
mod poses;
pub mod qa;

#[derive(Clone, Copy, Default)]
struct Key {
    id: u16,
    at: Pt,
    man: Man,
    pose: Pose,
    stride: poses::Stride,
    next: Option<usize>,
}
impl Key {
    fn new(o: &SceneObject, keeper: bool) -> Self {
        let id = o.sprite;
        let mut key = Key {
            id,
            at: pos(o),
            ..Self::default()
        };
        if id < 142 {
            let role = if id >= 118 {
                4
            } else {
                usize::from(id / 59) + 2 * usize::from(keeper)
            };
            key.man = poses::decode(id, role);
        }
        key
    }
}
type Slots = [Key; 27];

fn camera(f: &Frame) -> Pt {
    (4 * f.camera_x as i32, 4 * f.camera_y as i32)
}
fn distance(a: Pt, b: Pt) -> i64 {
    let (x, y) = delta(a, b);
    i64::from(x) * i64::from(x) + i64::from(y) * i64::from(y)
}
fn nearest(a: Key, candidates: &Slots) -> Option<usize> {
    let mut best = None;
    let (mut first, mut second) = (i64::MAX, i64::MAX);
    for (j, b) in candidates.iter().enumerate() {
        if b.id >= 142 || b.man.role != a.man.role {
            continue;
        }
        let d = distance(a.at, b.at);
        if d < first {
            second = first;
            first = d;
            best = Some(j)
        } else {
            second = second.min(d)
        }
    }
    // A TORE slot is a depth sort position, never a persistent player ID.
    // Reject even near ties (difference in actual distance < one source px).
    best.filter(|_| first <= 36 * 36 && (second as f32).sqrt() - (first as f32).sqrt() >= 4.)
}
fn connect(a: &mut Slots, b: &Slots) {
    let reverse: [Option<usize>; 27] = std::array::from_fn(|j| {
        if b[j].id < 142 {
            nearest(b[j], a)
        } else {
            None
        }
    });
    for (i, key) in a.iter_mut().enumerate() {
        key.next = match key.id {
            0..=141 => nearest(*key, b).filter(|&j| reverse[j] == Some(i)),
            142..=145 => b
                .iter()
                .position(|v| match key.id {
                    145 => v.id == 145,
                    _ => (142..=144).contains(&v.id),
                })
                .filter(|&j| distance(key.at, b[j].at) <= 144 * 144),
            _ => None,
        };
    }
    // Keep an abrupt ball cut and its shadow in the very same frame.
    if a.iter()
        .any(|k| (142..=145).contains(&k.id) && k.next.is_none())
    {
        for k in a.iter_mut().filter(|v| (142..=145).contains(&v.id)) {
            k.next = None
        }
    }
}
fn valid(f: &Frame) -> bool {
    let mut count = [0; 4];
    for o in &f.objects {
        match o.sprite {
            0..=141 => continue,
            142..=144 => count[0] += 1,
            145 => count[1] += 1,
            1000 => count[2] += 1,
            1024 => count[3] += 1,
            _ => return false,
        }
    }
    count == [1; 4] && f.camera_x <= 138 && f.camera_y <= 16
}

struct Step {
    cam: Pt,
    keys: Slots,
    fallback: bool,
    marker: Option<&'static str>,
}
// Costume continuity only. Carry colours across confirmed edges first.
// For ties, keep the remaining swatches in depth order within each side.
// This never creates an animation link or affects a player's coordinates.
fn colours(previous: Option<&Step>, keys: &mut Slots) {
    let mut look = [None; 27];
    let mut spare = [[0usize; 27]; 2];
    let mut count = [0; 2];
    if let Some(frame) = previous {
        for k in &frame.keys {
            if k.id >= 118 || k.man.role > 1 {
                continue;
            }
            if let Some(j) = k.next {
                look[j] = Some(k.man.look)
            } else {
                let r = k.man.role;
                spare[r][count[r]] = k.man.look;
                count[r] += 1;
            }
        }
    }
    let mut seen = [0; 2];
    let mut ordinal = 0;
    for (i, k) in keys.iter_mut().enumerate() {
        if k.id >= 142 {
            continue;
        }
        ordinal += 1;
        k.man.look = match k.man.role {
            4 => 0,
            r @ 2..=3 => r + 3,
            r => look[i].unwrap_or_else(|| {
                if seen[r] < count[r] {
                    seen[r] += 1;
                    spare[r][seen[r] - 1]
                } else {
                    ordinal * 7 % 13
                }
            }),
        };
    }
}
pub struct Strict {
    frames: Vec<Step>,
}
impl Strict {
    pub fn new(c: &Clip) -> Self {
        let mut frames: Vec<Step> = c
            .scene
            .frames
            .iter()
            .enumerate()
            .map(|(n, f)| Step {
                cam: camera(f),
                keys: std::array::from_fn(|i| {
                    Key::new(&f.objects[i], c.keepers[n].contains(&Some(i)))
                }),
                fallback: !valid(f),
                marker: None,
            })
            .collect();
        for n in 1..frames.len() {
            let (prev, next) = frames.split_at_mut(n);
            let (a, b) = (&mut prev[n - 1], &next[0]);
            if !a.fallback && !b.fallback && distance(a.cam, b.cam) <= 128 * 128 {
                connect(&mut a.keys, &b.keys);
            }
        }
        for n in 0..frames.len() {
            let (prev, rest) = frames.split_at_mut(n);
            let (cur, rest) = rest.split_first_mut().unwrap();
            colours(prev.last(), &mut cur.keys);
            for (i, key) in cur.keys.iter_mut().enumerate() {
                if key.id >= 142 {
                    continue;
                }
                let prev = prev
                    .last()
                    .and_then(|f| f.keys.iter().find(|p| p.next == Some(i)));
                let next = key.next.map(|j| &rest[0].keys[j]);
                poses::prepare(&mut key.man, prev, next);
                key.stride = poses::stride(key, prev, next);
                key.pose = poses::body(key.man, key.stride);
                if prev.is_none_or(|a| a.man.act != key.man.act) {
                    cur.marker = cur.marker.or(poses::marker(key.man));
                }
            }
        }
        Self { frames }
    }
    // Offline comparison reads the actual 3.0 poses before rasterization.
    pub(super) fn guides(&self, n: usize, t: f32) -> [(Option<usize>, Man, Pose); 27] {
        self.sample(n, t).1.map(|k| (k.next, k.man, k.pose))
    }
    pub fn fallback(&self, n: usize) -> bool {
        self.frames[n].fallback
    }
    fn sample(&self, n: usize, t: f32) -> (Pt, Slots) {
        let s = &self.frames[n];
        if t <= 0. || s.fallback || n + 1 == self.frames.len() {
            return (s.cam, s.keys);
        }
        let e = &self.frames[n + 1];
        if t >= 1. {
            return (e.cam, e.keys);
        }
        if e.fallback || distance(s.cam, e.cam) > 128 * 128 {
            return (s.cam, s.keys);
        }
        let mut keys = s.keys;
        for key in &mut keys {
            if let Some(j) = key.next {
                let b = e.keys[j];
                key.at = lerp(key.at, b.at, t);
                if key.id < 142 && poses::compatible(key.man, b.man) {
                    key.pose = poses::between(key.pose, b.pose, t);
                }
            }
        }
        (lerp(s.cam, e.cam, t), keys)
    }
    pub fn draw(
        &self,
        r: &Renderer,
        c: &Clip,
        st: &Stage,
        n: usize,
        t: f32,
        debug: bool,
    ) -> sk::Pixmap {
        let (n, t) = if t >= 1. {
            ((n + 1).min(self.frames.len() - 1), 0.)
        } else {
            (n, t.max(0.))
        };
        if self.fallback(n) {
            return crate::resize(&c.classic(st, n, None), 728, 384, false);
        }
        let (cam, keys) = self.sample(n, t);
        let mut img = r.background(cam, n as f32 + t, None);
        let mut canvas = Canvas::new(&mut img, cam);
        let ball = ball_at(&keys);
        let visible =
            |(x, y): Pt| x + 48 >= cam.0 && x < cam.0 + 728 && y + 44 >= cam.1 && y < cam.1 + 384;
        for k in &keys {
            if k.id < 142 && visible(k.at) {
                figures::shadow_pose(&mut canvas, k.at, k.man, k.pose);
            }
        }
        for k in &keys {
            match k.id {
                1000 | 1024 => stadium::net(&mut canvas, k.id == 1024, true, None),
                142..=144 => figures::match_ball(&mut canvas, ball, r.venue),
                145 => figures::ball_shadow(&mut canvas, ball),
                _ if visible(k.at) => figures::draw_pose(&mut canvas, k.at, k.man, &r.kits, k.pose),
                _ => (),
            }
        }
        r.venue.particles(&mut canvas, n as f32 + t, ball.p);
        if debug {
            for k in &keys {
                if k.id < 142 && visible(k.at) {
                    poses::overlay(&mut canvas, *k);
                }
            }
            for (x, y) in [ball.p, ball.ground] {
                canvas.line((x - 3, y), (x + 3, y), [255, 216, 83]);
                canvas.line((x, y - 3), (x, y + 3), [255, 216, 83]);
            }
        }
        img
    }
}

fn ball_at(keys: &Slots) -> Ball {
    let mut ball = Ball::default();
    for key in keys {
        match key.id {
            142..=144 => {
                ball.valid = true;
                ball.p = add(key.at, (10, 18));
                ball.spin = (key.id - 142) as f32 * 4.;
            }
            145 => ball.ground = add(key.at, (10, 22)),
            _ => {}
        }
    }
    ball
}
