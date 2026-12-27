//! Timed artwork for the original object stream. The TORE script always owns
//! the camera, ball and player positions. A slot in a frame is NOT a player ID.
use super::*;
use bmp_formats::tore::{Frame, SceneObject};

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Action {
    #[default]
    Stand,
    Run,
    Ready,
    Dive,
    Slide,
    Arms,
    Cheer,
    Kick,
    Header,
    Wall,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Man {
    pub id: u16,
    pub role: usize, // 0/1 field, 2/3 keeper, 4 referee
    pub look: usize,
    pub face: i32,  // E, SE, S, SW, W, NW, N, NE
    pub phase: f32, // eight steps per stride
    pub act: Action,
    pub age: f32,
    pub aim: Pt,
    pub moving: bool,
}
impl Man {
    pub fn keeper(self) -> bool {
        matches!(self.role, 2 | 3)
    }
}
#[derive(Clone, Copy, Default, Debug)]
pub struct Ball {
    pub p: Pt,
    pub ground: Pt,
    pub spin: f32,
    pub valid: bool,
}
#[derive(Default)]
pub struct Moment {
    pub ball: Ball,
    pub men: [Man; 27],
    pub next: [Option<usize>; 27],
    pub cam: Pt,
}
pub struct Motion {
    pub frames: Vec<Moment>,
    pub goal: Option<(usize, bool, Pt)>,
}

pub fn base(id: u16) -> u16 {
    let n = if id < 118 {
        id % 59
    } else {
        [
            0, 1, 2, 3, 4, 5, 6, 7, 28, 29, 30, 31, 32, 33, 51, 52, 53, 54, 55, 56, 57, 58, 28, 28,
        ][(id - 118).min(23) as usize]
    };
    if n >= 34 { 58 - n } else { n }
}
pub(super) fn direction((x, y): Pt, fallback: i32) -> i32 {
    if x == 0 && y == 0 {
        return fallback;
    }
    if y.abs() * 5 < x.abs() * 2 {
        if x > 0 { 0 } else { 4 }
    } else if x.abs() * 5 < y.abs() * 2 {
        if y > 0 { 2 } else { 6 }
    } else {
        match (x > 0, y > 0) {
            (true, true) => 1,
            (false, true) => 3,
            (false, false) => 5,
            _ => 7,
        }
    }
}
pub fn pos(o: &SceneObject) -> Pt {
    (o.x as i32 * 4, (o.y as i32 + 35) * 4)
}
pub fn delta(a: Pt, b: Pt) -> Pt {
    (a.0 - b.0, a.1 - b.1)
}
fn length(a: Pt) -> f32 {
    (a.0 as f32).hypot(a.1 as f32)
}
pub(super) fn parse_ball(f: &Frame) -> Ball {
    let Some(b) = f.objects.iter().find(|o| matches!(o.sprite, 142..=144)) else {
        return Ball::default();
    };
    let s = f.objects.iter().find(|o| o.sprite == 145);
    let p = add(pos(b), (10, 18));
    Ball {
        p,
        ground: s.map_or(add(p, (0, 7)), |v| add(pos(v), (10, 22))),
        spin: 0.,
        valid: true,
    }
}
fn shift(b: Ball, a: Ball) -> Option<Pt> {
    let d = delta(b.p, a.p);
    (b.valid && a.valid && length(d) < 192.).then_some(d)
}

// The Mod generator advances the carrier by about two cells per frame but
// resets the lead from six to three on each third frame. Interpolating that
// literally makes both the ball and its spin reverse. Only retime the two
// interior positions of an identifiable opening carry, before deriving spin,
// contact poses and sound cues. Never edit the TORE frames themselves.
fn dribble(scene: &Scene, balls: &mut [Ball]) {
    if scene.author_text() != b"MOD 2026" {
        return;
    }
    for i in (0..balls.len().saturating_sub(3)).step_by(3) {
        let run = &mut balls[i..=i + 3];
        let start = run[0].p.0;
        let advance = run[3].p.0 - start;
        let dir = advance.signum();
        if !(12..=44).contains(&advance.abs())
            || !(8..=20).contains(&((run[1].p.0 - start) * dir))
            || !(8..=20).contains(&((run[2].p.0 - run[1].p.0) * dir))
            || !(-8..=4).contains(&((run[3].p.0 - run[2].p.0) * dir))
        {
            break;
        }
        // Check the 3, 4.5, 6, 3 offset pattern in original sprite cells.
        // Rounding can put the middle lead on either side of 4.5. A kick
        // may start on the last frame at distance four.
        let leads = [3..=3, 4..=5, 6..=6, 3..=4];
        let carried = run.iter().enumerate().all(|(j, b)| {
            b.valid
                && b.p.0 == b.ground.0
                && (4..=8).contains(&(b.ground.1 - b.p.1))
                && scene.frames[i + j].objects.iter().any(|o| {
                    if o.sprite >= 118 {
                        return false;
                    }
                    let (x, y) = pos(o);
                    b.p.1 == y + 34 && leads[j].contains(&((b.p.0 - x - 26) * dir / 4))
                })
        });
        if !carried {
            break;
        }
        // Small push, then a gradual catch-up. The actual contact points
        // stay fixed in both directions, including at replay speed.
        for (j, percent) in [(1, 40), (2, 73)] {
            let x = start + dir * ((advance.abs() * percent + 50) / 100);
            run[j].p.0 = x;
            run[j].ground.0 = x;
        }
    }
}
fn role(c: &Clip, n: usize, k: usize) -> usize {
    let team = (c.scene.frames[n].objects[k].sprite / 59) as usize;
    if team >= 2 {
        4
    } else if c.keepers[n].contains(&Some(k)) {
        team + 2
    } else {
        team
    }
}

// During a cross two players often exchange their drawing order. Predict
// the next foot position from the previous step, then keep reciprocal
// matches. If two candidates are equally plausible, hold that original
// image instead of blending a player into his neighbour.
fn track(c: &Clip, i: usize, prev: Option<&Moment>) -> [Option<usize>; 27] {
    let mut links = [None; 27];
    let Some(next) = c.scene.frames.get(i + 1) else {
        return links;
    };
    let f = &c.scene.frames[i];
    let mut costs = [[i32::MAX; 27]; 27];
    for (k, o) in f.objects.iter().enumerate() {
        if o.sprite >= 142 {
            continue;
        }
        let last = prev.and_then(|m| m.next.iter().position(|&s| s == Some(k)));
        let p = pos(o);
        let v = last
            .map(|l| delta(p, pos(&c.scene.frames[i - 1].objects[l])))
            .unwrap_or_default();
        let r = role(c, i, k);
        for (j, b) in next.objects.iter().enumerate() {
            if b.sprite >= 142 || role(c, i + 1, j) != r {
                continue;
            }
            let d = delta(pos(b), p);
            let len = d.0 * d.0 + d.1 * d.1;
            if len >= 48 * 48 {
                continue;
            }
            let e = delta(d, v);
            let cycle = |s| match base(s) {
                0..=2 => 0,
                3..=5 => 1,
                6..=8 => 2,
                10..=14 | 22..=24 => 3,
                28..=30 => 4,
                31..=33 => 5,
                _ => 6,
            };
            let same = cycle(o.sprite) == cycle(b.sprite);
            costs[k][j] = len + 3 * (e.0 * e.0 + e.1 * e.1) + if same { 0 } else { 48 };
        }
    }
    let mut used = [false; 27];
    for _ in 0..4 {
        let mut changed = false;
        for k in 0..27 {
            if links[k].is_some() {
                continue;
            }
            let Some(j) = (0..27).filter(|&j| !used[j]).min_by_key(|&j| costs[k][j]) else {
                continue;
            };
            let score = costs[k][j];
            if score == i32::MAX {
                continue;
            }
            let ambiguous = (0..27).any(|l| {
                l != j && !used[l] && costs[k][l] <= score + 8
                    || l != k && links[l].is_none() && costs[l][j] <= score + 8
            });
            if !ambiguous {
                links[k] = Some(j);
                used[j] = true;
                changed = true
            }
        }
        if !changed {
            break;
        }
    }
    links
}
impl Motion {
    pub fn new(c: &Clip, is_goal: bool) -> Self {
        let frames = &c.scene.frames;
        let mut balls: Vec<_> = frames.iter().map(parse_ball).collect();
        dribble(&c.scene, &mut balls);
        let mut moments: Vec<Moment> = Vec::with_capacity(frames.len());
        let mut appearance = 0;
        for (i, f) in frames.iter().enumerate() {
            let mut u = Moment {
                cam: (f.camera_x as i32 * 4, f.camera_y as i32 * 4),
                ball: balls[i],
                ..Default::default()
            };
            if let Some(last) = moments.last() {
                if let Some(d) = shift(u.ball, last.ball) {
                    u.ball.spin = last.ball.spin + length(d) / 4.3 * if d.0 < 0 { -1. } else { 1. };
                }
            }
            u.next = track(c, i, moments.last());
            for (k, o) in f.objects.iter().enumerate() {
                if o.sprite >= 142 {
                    continue;
                }
                let r = role(c, i, k);
                let next = u.next[k];
                let prev = moments
                    .last()
                    .and_then(|u| u.next.iter().position(|&p| p == Some(k)));
                let old = prev.map(|j| moments[i - 1].men[j]);
                let p = pos(o);
                let d1 = prev.map(|j| delta(p, pos(&frames[i - 1].objects[j])));
                let d2 = next.map(|j| delta(pos(&frames[i + 1].objects[j]), p));
                let d = d2.or(d1).unwrap_or_default();
                let ball = delta(u.ball.ground, add(p, (24, 40)));
                let kind = base(o.sprite);
                let right = if o.sprite < 118 {
                    o.sprite % 59 < 34
                } else {
                    o.sprite < 132
                };
                let default = match kind {
                    28..=30 => 6,
                    31..=33 => 2,
                    _ if right => 0,
                    _ => 4,
                };
                let keeper = r == 2 || r == 3;
                let mut m = Man {
                    id: o.sprite,
                    role: r,
                    face: default,
                    moving: d != (0, 0),
                    ..Default::default()
                };
                if let Some(last) = old {
                    m.look = last.look;
                    m.phase = last.phase + length(d1.unwrap()) / 6.5;
                } else {
                    appearance += 1;
                    m.look = if keeper {
                        r + 3
                    } else if r == 4 {
                        0
                    } else {
                        appearance * 7 % 13
                    };
                    m.phase = (m.look % 8) as f32;
                }
                if matches!(kind,10..=14|22..=24) {
                    m.act = if keeper { Action::Dive } else { Action::Slide };
                    m.face = if right { 0 } else { 4 };
                    m.age = match kind {
                        10 | 11 | 12 | 22 => 0.,
                        13 | 23 => 1.,
                        _ => 2.,
                    };
                    m.aim = delta(u.ball.p, p);
                } else if keeper {
                    m.act = Action::Ready;
                    m.face = direction((ball.0, ball.1 / 2), if r == 2 { 0 } else { 4 });
                    m.age = if matches!(kind, 26 | 27) { 1. } else { 0. };
                } else if kind == 26 || kind == 27 {
                    m.face = if r == 0 { 1 } else { 3 };
                    m.act = if kind == 26 {
                        Action::Arms
                    } else {
                        Action::Cheer
                    };
                } else if matches!(kind, 19 | 20) {
                    m.act = Action::Header;
                    m.age = if kind == 19 { -0.5 } else { 0.5 };
                    m.aim = (24, 4);
                } else if m.moving {
                    m.act = Action::Run;
                    let smooth = add(d, d1.unwrap_or(d));
                    m.face = direction(smooth, default);
                } else {
                    m.face = direction(ball, default);
                    if let Some(last) = old.filter(|l| l.act == Action::Stand && length(ball) < 12.)
                    {
                        m.face = last.face;
                    }
                }
                u.men[k] = m;
            }
            moments.push(u);
        }
        let mut a = Self {
            frames: moments,
            goal: None,
        };
        a.contacts(c);
        if is_goal {
            // Trace back from the actual finish. A few old scripts contain
            // single-frame outliers, so never infer a goal from velocity alone.
            let last = a.frames.len().saturating_sub(1);
            let right = a.frames.last().is_some_and(|s| s.ball.p.0 > 640);
            for i in last.saturating_sub(22)..=last {
                let b = a.frames[i].ball;
                let x = if right { 1276 - b.p.0 } else { b.p.0 };
                let dy = (294 - b.ground.1).clamp(0, 40);
                if b.valid
                    && x <= 28 + dy * 19 / 10
                    && (201..=305).contains(&b.p.1)
                    && (i == last
                        || a.frames[i + 1..]
                            .iter()
                            .take(3)
                            .any(|s| (s.ball.p.0 - b.p.0).abs() < 96))
                {
                    a.goal = Some((i, right, b.p));
                    break;
                }
            }
        }
        a
    }
    // A kick is often encoded as an ordinary run cycle. Look for an impulse
    // near the foot or head and follow only reciprocal links in the two
    // adjacent intervals. No contact is invented during a cut.
    fn contacts(&mut self, c: &Clip) {
        let count = self.frames.len();
        for i in 1..count.saturating_sub(1) {
            let b = self.frames[i].ball;
            let (Some(v), Some(w)) = (
                shift(b, self.frames[i - 1].ball),
                shift(self.frames[i + 1].ball, b),
            ) else {
                continue;
            };
            if length(w) < 12. || length(delta(w, v)) < 9. {
                continue;
            }
            let high = b.ground.1 - b.p.1 >= 21;
            let mut candidates = Vec::new();
            for (k, o) in c.scene.frames[i].objects.iter().enumerate() {
                if o.sprite >= 118 || self.frames[i].men[k].keeper() {
                    continue;
                }
                let local = delta(b.p, pos(o));
                let h = high && local.1 <= 20;
                // In a crowd prefer the player whose forehead is at the
                // height of the ball. A slight horizontal lean is possible.
                let dist = if h {
                    length((local.0 - 24, 2 * (local.1 - 7)))
                } else {
                    length(delta(local, (24, 38)))
                };
                if dist <= if h { 16. } else { 19. } && (h || local.1 >= 23) {
                    candidates.push((dist, k, h, local));
                }
            }
            candidates.sort_by(|x, y| x.0.total_cmp(&y.0));
            let Some(&(dist, k, head, local)) = candidates.first() else {
                continue;
            };
            if candidates.get(1).is_some_and(|x| x.0 < dist + 1.5) {
                continue;
            }
            let face = direction((w.0, w.1 / 2), self.frames[i].men[k].face);
            let action = if head { Action::Header } else { Action::Kick };
            let before = self.frames[i - 1].next.iter().position(|&j| j == Some(k));
            let after = self.frames[i].next[k];
            for (j, slot, age) in [(i - 1, before, -1.), (i, Some(k), 0.), (i + 1, after, 1.)] {
                if let Some(slot) = slot {
                    let man = &mut self.frames[j].men[slot];
                    if age != 0. && matches!(man.act, Action::Kick | Action::Header | Action::Slide)
                    {
                        continue;
                    }
                    man.face = face;
                    man.age = age;
                    man.aim = local;
                    man.act = action;
                }
            }
            // Recognise a compact, stationary wall between the free kick
            // and the goal. Raise the players together on the approach.
            if (v == (0, 0) && length(w) >= 16.) || length(w) > 36. {
                for j in i..(i + 7).min(count) {
                    let f = &c.scene.frames[j];
                    let ball = self.frames[j].ball;
                    for (l, obj) in f.objects.iter().enumerate() {
                        let m = self.frames[j].men[l];
                        if obj.sprite >= 118 || m.role >= 2 || m.act != Action::Stand {
                            continue;
                        }
                        let dp = delta(add(pos(obj), (24, 38)), ball.ground);
                        if length(dp) > 90. {
                            continue;
                        }
                        let neighbours = f
                            .objects
                            .iter()
                            .filter(|z| {
                                z.sprite / 59 == obj.sprite / 59
                                    && length(delta(pos(z), pos(obj))) < 44.
                            })
                            .count();
                        if neighbours >= 3 {
                            self.frames[j].men[l].act = Action::Wall;
                            self.frames[j].men[l].age = (1. - length(dp) / 90.).max(0.);
                        }
                    }
                }
            }
        }
    }
}
pub struct Sample {
    pub cam: Pt,
    pub actors: [Option<(Pt, Man)>; 27],
    pub ball: Ball,
}
