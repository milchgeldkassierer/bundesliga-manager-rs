//! Pixel-HD 3.1. The 2.5 solver provides the action timing, pose guides,
//! planted feet and contacts. Compile a continuous joint curve from it.
//! Rendering is a pure function of (clip, source frame, fraction).
use super::super::{Renderer, sk};
use super::*;
use figures::Profile;
mod celebrate;
pub mod title;

mod spline;

struct Path {
    start: usize,
    keys: Vec<Key>,
    knots: Vec<spline::Knot>,
    look: usize,
    profile: Profile,
}
pub struct Flow {
    paths: Vec<Path>,
    pub(in crate::hd::pixel2) slots: Vec<[Option<usize>; 27]>,
    pub contacts: Vec<Option<&'static str>>,
}

// Use only the ends that 2.5 left open. Sorting by Y means that array
// positions are never player identities. Compare both incoming and outgoing
// velocities and require an unambiguous choice in BOTH directions.
fn continuation(a: &Track, b: &Track) -> Option<f32> {
    let x = a.keys.last()?;
    let y = b.keys.first()?;
    if x.man.role != y.man.role {
        return None;
    }
    let d = delta(y.root, x.root);
    if len(d) > 32. {
        return None;
    }
    let before = a
        .end()
        .checked_sub(1)
        .map(|i| delta(x.root, a.keys[i].root));
    let after = b.keys.get(1).map(|v| delta(v.root, y.root));
    let mut score = 0.;
    let mut count = 0;
    for v in [before, after].into_iter().flatten() {
        score += len(delta(v, d));
        count += 1;
    }
    if count == 0 && (d != (0, 0) || x.man.id != y.man.id) {
        return None;
    }
    let turn = (x.man.face - y.man.face).abs();
    let turn = turn.min(8 - turn);
    let same = x.man.id == y.man.id;
    if score > if count == 2 { 22. } else { 9. } || (turn > 2 && !same && len(d) > 12.) {
        return None;
    }
    Some(score + len(d) * 0.45 + turn as f32 * 1.6 + if same { 0. } else { 1. })
}
fn joins(base: &Movement, timeline: &Motion) -> Vec<Option<usize>> {
    let mut next = vec![None; base.tracks.len()];
    let mut boundary = vec![(Vec::new(), Vec::new()); base.by_slot.len() + 1];
    for (i, p) in base.tracks.iter().enumerate() {
        boundary[p.start].1.push(i);
        boundary[p.start + p.keys.len()].0.push(i);
    }
    for (n, (ends, starts)) in boundary.iter().enumerate() {
        if ends.is_empty() || starts.is_empty() {
            continue;
        }
        let (a, b) = (&timeline.frames[n - 1], &timeline.frames[n]);
        if !connected(a.ball, b.ball) || len(delta(a.cam, b.cam)) > 128. {
            continue;
        }
        let mut options = vec![];
        for &i in ends {
            for &j in starts {
                if let Some(cost) = continuation(&base.tracks[i], &base.tracks[j]) {
                    options.push((i, j, cost));
                }
            }
        }
        for &(i, j, cost) in &options {
            if !options
                .iter()
                .any(|&(u, v, w)| (i == u || j == v) && (i, j) != (u, v) && w < cost + 3.0)
            {
                next[i] = Some(j);
            }
        }
    }
    next
}
impl Flow {
    pub fn new(base: &Movement, timeline: &Motion) -> Self {
        let tails = joins(base, timeline);
        let mut fresh = vec![true; tails.len()];
        for &id in tails.iter().flatten() {
            fresh[id] = false
        }
        let mut paths = Vec::new();
        let mut slots = vec![[None; 27]; base.by_slot.len()];
        for (i, first) in base.tracks.iter().enumerate() {
            if !fresh[i] {
                continue;
            }
            let start = first.start;
            let mut keys = Vec::new();
            let mut guides: Vec<(Man, Rig)> = Vec::new();
            let mut at = Some(i);
            while let Some(id) = at {
                let track = &base.tracks[id];
                debug_assert_eq!(start + keys.len(), track.start);
                if let Some(&(a, left)) = guides.last() {
                    let (b, right) = track.poses[0];
                    for j in 1..4 {
                        let f = j as f32 * 0.25;
                        let pose = rig::mix_pose(left.pose, right.pose, f);
                        guides.push((
                            if j < 2 { a } else { b },
                            Rig {
                                pose,
                                ..Default::default()
                            },
                        ));
                    }
                }
                guides.extend_from_slice(&track.poses);
                keys.extend_from_slice(&track.keys);
                at = tails[id];
            }
            for (n, k) in keys.iter().enumerate() {
                debug_assert!(slots[start + n][k.slot].is_none());
                slots[start + n][k.slot] = Some(paths.len());
            }
            let man = keys[0].man;
            let profile = Profile::new(man.look, man.role);
            let knots = spline::compile(&guides, &keys, profile);
            paths.push(Path {
                start,
                keys,
                knots,
                look: man.look,
                profile,
            });
        }
        Self {
            paths,
            slots,
            contacts: base.contacts.clone(),
        }
    }

    pub(in crate::hd::pixel2) fn sample(&self, timeline: &Motion, n: usize, t: f32) -> (Sample, [Option<Rig>; 27]) {
        let (n, t) = if t >= 1. {
            ((n + 1).min(self.slots.len() - 1), 0.)
        } else {
            (n, t.max(0.))
        };
        let f = &timeline.frames[n];
        let g = timeline.frames.get(n + 1).unwrap_or(f);
        let cam = lerp(f.cam, g.cam, t);
        let ball = ball_at(timeline, n, t, &self.contacts);
        let mut actors = [None; 27];
        let mut rigs = [None; 27];
        for (k, &id) in self.slots[n].iter().enumerate() {
            let Some(id) = id else { continue };
            let path = &self.paths[id];
            let i = n - path.start;
            let (root, m, rig) = path.sample(i, t);
            actors[k] = Some((root, m));
            rigs[k] = Some(rig);
        }
        (Sample { cam, actors, ball }, rigs)
    }
    pub fn draw(
        &self,
        r: &Renderer,
        c: &Clip,
        timeline: &Motion,
        n: usize,
        t: f32,
        debug: Option<&ttf_parser::Face>,
    ) -> sk::Pixmap {
        // A seek at the interval endpoint must switch the painter's order too.
        let (n, t) = if t >= 1. {
            ((n + 1).min(self.slots.len() - 1), 0.)
        } else {
            (n, t.max(0.))
        };
        let (s, rigs) = self.sample(timeline, n, t);
        r.paint_sample(c, timeline, n, t, debug, s, rigs, true, None)
    }
}
