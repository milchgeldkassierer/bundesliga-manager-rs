//! Pixel-HD 2.5. Tracks are built once per clip. Sampling is stateless, so
//! seeking, replaying and stepping backwards produce exactly the same poses.
use super::{
    Action, Canvas, Clip, Man, Motion, Pt, add,
    figures::{self, Pose},
    lerp,
    motion::{Ball, Sample, delta, pos},
};
use std::f32::consts::{FRAC_PI_4, PI, TAU};
mod events;
pub mod flow;

mod rig;

fn len(p: Pt) -> f32 {
    (p.0 as f32).hypot(p.1 as f32)
}
fn blend(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn pt(x: f32, y: f32) -> Pt {
    (x.round() as i32, y.round() as i32)
}
fn angle(a: f32, b: f32, t: f32) -> f32 {
    a + ((b - a + PI).rem_euclid(TAU) - PI) * t
}

// Monotone Hermite tangents. Stop at a reversal, never cross the end
// points, and never smooth across a missing object or a cut.
fn curve(p: Option<Pt>, a: Pt, b: Pt, q: Option<Pt>, t: f32) -> Pt {
    let tangent = |a: f32, b: f32| {
        if a * b <= 0. {
            0.
        } else {
            2. * a * b / (a + b)
        }
    };
    let one = |p: i32, a: i32, b: i32, q: i32| {
        let v = (b - a) as f32;
        let l = tangent((a - p) as f32, v);
        let r = tangent(v, (q - b) as f32);
        (a as f32 + v * ease(t) + t * (1. - t) * ((1. - t) * l - t * r)).round() as i32
    };
    let p = p.unwrap_or(add(a, delta(a, b)));
    let q = q.unwrap_or(add(b, delta(b, a)));
    (one(p.0, a.0, b.0, q.0), one(p.1, a.1, b.1, q.1))
}

fn connected(a: Ball, b: Ball) -> bool {
    a.valid && b.valid && len(delta(a.p, b.p)) < 192. && len(delta(a.ground, b.ground)) < 192.
}

fn ball_at(m: &Motion, n: usize, t: f32, contacts: &[Option<&'static str>]) -> Ball {
    let mut a = m.frames[n].ball;
    let Some(b) = m
        .frames
        .get(n + 1)
        .map(|f| f.ball)
        .filter(|&b| connected(a, b))
    else {
        return a;
    };
    let p = n
        .checked_sub(1)
        .map(|i| m.frames[i].ball)
        .filter(|&p| connected(p, a) && contacts[n].is_none());
    let q = m
        .frames
        .get(n + 2)
        .map(|f| f.ball)
        .filter(|&q| connected(b, q) && contacts[n + 1].is_none());
    a.p = curve(p.map(|x| x.p), a.p, b.p, q.map(|x| x.p), t);
    a.ground = curve(
        p.map(|x| x.ground),
        a.ground,
        b.ground,
        q.map(|x| x.ground),
        t,
    );
    // No invented bounce: only curve genuine aerial motion. Protect
    // against a shadow overtaking the ball through independent rounding.
    if m.frames[n].ball.ground.1 >= m.frames[n].ball.p.1 && b.ground.1 >= b.p.1 {
        a.p.1 = a.p.1.min(a.ground.1)
    }
    // Keep the original angular endpoints. A slowing ground ball should
    // not keep spinning at the velocity of its first subframe.
    let start = m.frames[n].ball;
    let d = len(delta(b.p, start.p));
    let roll = if d > 0. && start.ground.1 - start.p.1 <= 12 && b.ground.1 - b.p.1 <= 12 {
        len(delta(a.p, start.p)) / d
    } else {
        t
    };
    a.spin = blend(a.spin, b.spin, roll);
    a
}

#[cfg(test)]
#[test]
fn generated_carries_roll_forward_between_touches() {
    use super::motion::parse_ball;
    use bmp_game::scene_gen::{self, Kind::*};
    let mut reversals = 0;
    let mut cycles = 0;
    for seed in 0..32 {
        for kind in scene_gen::KINDS {
            for goal in [true, false] {
                for mirror in [true, false] {
                    let mut clip = Clip::new(scene_gen::scene(kind, goal, seed), mirror);
                    let source: Vec<_> = clip.scene.frames.iter().map(parse_ball).collect();
                    let m = Motion::new(&clip, goal);
                    let dir = if mirror { -1 } else { 1 };
                    let mut changed = 0;
                    let contacts = vec![None; source.len()];
                    for (n, original) in source.iter().enumerate() {
                        let b = m.frames[n].ball;
                        assert_eq!(b.p.1, original.p.1);
                        assert_eq!(b.ground.1, original.ground.1);
                        if n % 3 == 0 || matches!(kind, Corner | FreeKick) || n + 1 == source.len()
                        {
                            assert_eq!(b.p, original.p);
                        }
                        if b.p != original.p {
                            assert_eq!(b.p.0, b.ground.0);
                            changed += 1;
                        }
                    }
                    if matches!(kind, Corner | FreeKick) {
                        continue;
                    }
                    assert!(changed > 0, "{kind:?} {seed} {goal} {mirror}");
                    for i in (0..source.len() - 3).step_by(3) {
                        if m.frames[i + 2].ball.p == source[i + 2].p {
                            break;
                        }
                        cycles += 1;
                        if (source[i + 3].p.0 - source[i + 2].p.0) * dir < 0 {
                            reversals += 1
                        }
                        let mut prev = m.frames[i].ball;
                        for k in 0..3 {
                            for j in 1..=8 {
                                let b = ball_at(&m, i + k, j as f32 / 8., &contacts);
                                assert!((b.p.0 - prev.p.0) * dir >= 0);
                                assert!((b.spin - prev.spin) * dir as f32 >= -0.0001);
                                prev = b;
                            }
                        }
                    }
                    clip.scene.author = b"Other\0".to_vec();
                    let unmodified = Motion::new(&clip, goal);
                    for (f, b) in unmodified.frames.iter().zip(source) {
                        assert_eq!((f.ball.p, f.ball.ground), (b.p, b.ground));
                    }
                }
            }
        }
    }
    eprintln!("{cycles} carry cycles, {reversals} original reversals");
    assert!(reversals > 0);
}

#[derive(Clone, Copy)]
struct Key {
    slot: usize,
    root: Pt,
    man: Man,
    phase: f32,
    heading: f32,
    speed: f32,
    accel: f32,
}
struct Track {
    start: usize,
    keys: Vec<Key>,
    actions: Vec<events::Event>,
    poses: Vec<(Man, Rig)>,
}

impl Track {
    fn end(&self) -> usize {
        self.keys.len() - 1
    }
    fn interval(&self, t: f32) -> (usize, usize, f32) {
        let t = t.clamp(0., self.end() as f32);
        let i = t as usize;
        (i, (i + 1).min(self.end()), t - i as f32)
    }
    fn root(&self, t: f32) -> Pt {
        let (i, j, f) = self.interval(t);
        if f == 0. {
            return self.keys[i].root;
        }
        curve(
            i.checked_sub(1).map(|i| self.keys[i].root),
            self.keys[i].root,
            self.keys[j].root,
            self.keys.get(j + 1).map(|v| v.root),
            f,
        )
    }
    fn prepare(&mut self) {
        let end = self.end();
        let speeds: Vec<_> = self
            .keys
            .windows(2)
            .map(|p| len(delta(p[1].root, p[0].root)))
            .collect();
        let velocity = |n: usize| {
            speeds
                .get(n.min(end.saturating_sub(1)))
                .copied()
                .unwrap_or(0.)
                .min(26.)
        };
        for n in 0..=end {
            let l = velocity(n.saturating_sub(1));
            let r = velocity(n);
            let k = self.keys[n];
            let speed = (velocity(n.saturating_sub(2)) + 3. * l + 3. * r + velocity(n + 1)) / 8.;
            self.keys[n].speed = speed;
            self.keys[n].accel = (r - l).clamp(-8., 8.) / 8.;
            if n > 0 {
                let previous = self.keys[n - 1];
                let mean = (speed + previous.speed) * 0.5;
                // Phase is in strides, not frames. The quicker the run the
                // longer the step. Shuffling keepers use shorter strides.
                let stride = if k.man.keeper() {
                    (24. + mean * 1.35).min(46.)
                } else {
                    (24. + mean * 2.7).min(75.)
                };
                self.keys[n].phase = previous.phase + (l / stride).min(0.39);
                self.keys[n].man.look = previous.man.look;
            }
            let d = delta(
                self.keys[(n + 1).min(end)].root,
                self.keys[n.saturating_sub(1)].root,
            );
            let raw = if !k.man.keeper()
                && d != (0, 0)
                && matches!(k.man.act, Action::Stand | Action::Run)
            {
                (d.1 as f32).atan2(d.0 as f32)
            } else {
                k.man.face as f32 * FRAC_PI_4
            };
            self.keys[n].heading = if n == 0 {
                raw
            } else {
                let a = self.keys[n - 1].heading;
                let turn = angle(a, raw, 1.) - a;
                a + turn.clamp(-1.25, 1.25)
            };
        }
        // Centre turns over the approach, including a one-frame direction
        // change at a standstill. A backwards pass avoids steering lag.
        for n in (0..end).rev() {
            self.keys[n].heading = angle(self.keys[n].heading, self.keys[n + 1].heading, 0.28);
        }
    }
}

// Fill only uniquely supported gaps. During a crossing the drawing order
// is unreliable. Both neighbours must predict the same continuation.
fn links(c: &Clip, m: &Motion) -> Vec<[Option<usize>; 27]> {
    let mut out: Vec<_> = m.frames.iter().map(|f| f.next).collect();
    let at = |n: usize, k: usize| pos(&c.scene.frames[n].objects[k]);
    for n in 1..out.len().saturating_sub(2) {
        let mut scores = [[f32::INFINITY; 27]; 27];
        for (prev, &k) in out[n - 1].iter().enumerate() {
            let Some(k) = k.filter(|&k| out[n][k].is_none()) else {
                continue;
            };
            let v = delta(at(n, k), at(n - 1, prev));
            for (j, &next) in out[n + 1].iter().enumerate() {
                let Some(next) = next else { continue };
                if out[n].contains(&Some(j))
                    || m.frames[n].men[k].role != m.frames[n + 1].men[j].role
                {
                    continue;
                }
                let d = delta(at(n + 1, j), at(n, k));
                let w = delta(at(n + 2, next), at(n + 1, j));
                let cost = len(delta(d, v)) + len(delta(d, w));
                if cost <= 16. && len(d) < 32. {
                    scores[k][j] = cost;
                }
            }
        }
        for k in 0..27 {
            for j in 0..27 {
                let cost = scores[k][j];
                if cost.is_finite()
                    && !(0..27).any(|l| {
                        (l != k && scores[l][j] < cost + 3.) || (l != j && scores[k][l] < cost + 3.)
                    })
                {
                    out[n][k] = Some(j);
                }
            }
        }
    }
    out
}

pub struct Movement {
    tracks: Vec<Track>,
    by_slot: Vec<[Option<usize>; 27]>,
    pub contacts: Vec<Option<&'static str>>,
}
impl Movement {
    pub fn new(c: &Clip, m: &Motion, goal: bool) -> Self {
        let mut by_slot = vec![[None; 27]; m.frames.len()];
        let mut tracks = Vec::new();
        let join = links(c, m);
        for (n, f) in c.scene.frames.iter().enumerate() {
            for (k, o) in f.objects.iter().enumerate() {
                if o.sprite >= 142 || by_slot[n][k].is_some() {
                    continue;
                }
                let mut tr = Track {
                    start: n,
                    keys: vec![],
                    actions: vec![],
                    poses: vec![],
                };
                let (mut i, mut j) = (n, k);
                loop {
                    debug_assert!(by_slot[i][j].is_none());
                    by_slot[i][j] = Some(tracks.len());
                    let man = m.frames[i].men[j];
                    tr.keys.push(Key {
                        slot: j,
                        man,
                        root: pos(&c.scene.frames[i].objects[j]),
                        heading: 0.,
                        speed: 0.,
                        accel: 0.,
                        phase: (man.look % 8) as f32 / 8.,
                    });
                    let Some(next) = join[i][j] else { break };
                    i += 1;
                    j = next;
                }
                tr.prepare();
                tracks.push(tr);
            }
        }
        let mut contacts = vec![None; m.frames.len()];
        events::find(&mut tracks, m, goal, &mut contacts);
        for tr in &mut tracks {
            tr.bake(m, &contacts);
        }
        Self {
            tracks,
            by_slot,
            contacts,
        }
    }
}
// The paint code works in a right-facing cell. Solve in unmirrored
// screen space so turning around cannot teleport the planted boot.
#[derive(Clone, Copy, Default)]
pub(super) struct Rig {
    pose: Pose,
    planted: [bool; 2],
    touch: Option<Pt>,
    profile: Option<figures::Profile>,
}
fn orient(mut p: Pose, m: Man) -> Pose {
    if figures::flip(m) {
        let mirror = |p: Pt| (47 - p.0, p.1);
        p.hip = mirror(p.hip);
        p.head = mirror(p.head);
        p.neck = mirror(p.neck);
        for pair in [&mut p.knees, &mut p.feet, &mut p.hands, &mut p.elbows] {
            *pair = pair.map(mirror);
            pair.swap(0, 1);
        }
    }
    p
}
impl Rig {
    pub(super) fn local(self, m: Man) -> Pose {
        orient(self.pose, m)
    }
    // Slide only the 48x44 scratch buffer for a fully extended limb.
    // Subtracting the same offset from every joint leaves the world pose
    // and the shadow unchanged, including on the mirrored side.
    pub(super) fn paint(
        self,
        c: &mut Canvas,
        origin: Pt,
        m: Man,
        kits: &[super::Col; 12],
        postroll: bool,
    ) {
        let mut p = self.local(m);
        let x = p.hands.iter().map(|h| h.0 - 44).max().unwrap().clamp(0, 2);
        // Follow a jumping player with the scratch buffer, keeping the shadow on the grass.
        let y = p
            .feet
            .iter()
            .map(|f| f.1 - 41)
            .max()
            .unwrap()
            .clamp(if postroll && !p.prone { -9 } else { 0 }, 2);
        if x != 0 || y != 0 {
            let shift = |q| delta(q, (x, y));
            p.hip = shift(p.hip);
            p.neck = shift(p.neck);
            p.head = shift(p.head);
            for pair in [&mut p.knees, &mut p.feet, &mut p.hands, &mut p.elbows] {
                *pair = pair.map(shift);
            }
        }
        let offset = (if figures::flip(m) { -x } else { x }, y);
        figures::paint_person(c, add(origin, offset), m, kits, p, self.profile);
    }
    pub(super) fn overlay(self, c: &mut Canvas, o: Pt) {
        let b = self.pose;
        let mut bone = |a: Pt, d: Pt| c.line(add(o, a), add(o, d), [90, 250, 250]);
        bone(b.head, b.neck);
        bone(b.neck, b.hip);
        for k in 0..2 {
            bone(b.neck, b.elbows[k]);
            bone(b.elbows[k], b.hands[k]);
            bone(b.hip, b.knees[k]);
            bone(b.knees[k], b.feet[k]);
        }
        for k in 0..2 {
            if self.planted[k] {
                let (x, y) = add(o, b.feet[k]);
                c.rect(x - 3, y + 1, 7, 2, [255, 209, 46]);
            }
        }
        if let Some(p) = self.touch {
            let (x, y) = add(o, p);
            c.rect(x - 4, y, 9, 1, [255, 93, 106]);
            c.rect(x, y - 4, 1, 9, [255, 93, 106]);
        }
    }
}
