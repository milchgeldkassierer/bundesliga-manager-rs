use super::*;
// Floating-point joints until the final pixel write. Index order also
// defines the two independent support constraints on feet 3 and 4.
type V = [f32; 2];
type Joints = [V; 11];
pub(super) fn points(b: Pose) -> [Pt; 11] {
    [
        b.hip,
        b.neck,
        b.head,
        b.feet[0],
        b.feet[1],
        b.knees[0],
        b.knees[1],
        b.hands[0],
        b.hands[1],
        b.elbows[0],
        b.elbows[1],
    ]
}
fn pose(p: [Pt; 11], prone: bool) -> Pose {
    Pose {
        hip: p[0],
        neck: p[1],
        head: p[2],
        feet: [p[3], p[4]],
        knees: [p[5], p[6]],
        hands: [p[7], p[8]],
        elbows: [p[9], p[10]],
        prone,
    }
}
fn f(p: Pt) -> V {
    [p.0 as f32, p.1 as f32]
}
fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1]]
}
fn plus(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1]]
}
fn scale(a: V, s: f32) -> V {
    [a[0] * s, a[1] * s]
}
fn magnitude(a: V) -> f32 {
    a[0].hypot(a[1])
}
fn pixel(a: V) -> Pt {
    pt(a[0], a[1])
}

// Shape-preserving Hermite, with the shared derivative going to zero at
// a local extremum. No overrun at stops or direction changes.
fn tangent(l: f32, r: f32) -> f32 {
    if l * r <= 0. {
        0.
    } else {
        2. * l * r / (l + r)
    }
}
fn sample_curve(p: V, a: V, b: V, q: V, t: f32) -> V {
    std::array::from_fn(|j| {
        let v = b[j] - a[j];
        let l = tangent(a[j] - p[j], v);
        let r = tangent(v, q[j] - b[j]);
        a[j] + v * ease(t) + t * (1. - t) * ((1. - t) * l - t * r)
    })
}
pub(super) struct Knot {
    man: Man,
    pub(super) rig: Rig,
    joints: Joints,
}
impl Knot {
    fn pinned(&self, j: usize) -> bool {
        self.rig.touch.is_some() || ((3..=4).contains(&j) && self.rig.planted[j - 3])
    }
}
// Smooth over a half-frame on either side. Ankle positions during a stance
// and every joint at a contact frame are hard constraints. Work in a fixed
// world-facing cell so a direction change never swaps left and right limbs.
pub(super) fn compile(guides: &[(Man, Rig)], keys: &[Key], profile: Profile) -> Vec<Knot> {
    let end = guides.len() - 1;
    let src: Vec<_> = guides.iter().map(|(_, r)| points(r.pose).map(f)).collect();
    let mut dst = Vec::with_capacity(end + 1);
    for (i, &(mut man, rig)) in guides.iter().enumerate() {
        let mut v = Knot {
            man,
            rig,
            joints: src[i],
        };
        let l = i.saturating_sub(1);
        let r = (i + 1).min(end);
        if guides[l].0.face == guides[r].0.face && rig.touch.is_none() {
            man.face = guides[l].0.face;
            v.man = man;
        }
        let speed = keys[i / 4].speed;
        let idle = matches!(man.act, Action::Stand | Action::Ready) && speed < 1.6;
        for j in 0..11 {
            if v.pinned(j) {
                continue;
            }
            // A 1-4-6-4-1 kernel damps single-pose pops without introducing
            // phase lag. Body parts accelerate towards protected contacts.
            let (a, b, c) = (src[l][j], src[i][j], src[r][j]);
            let (p, q) = (src[i.saturating_sub(2)][j], src[(i + 2).min(end)][j]);
            let target = scale(
                plus(plus(p, q), plus(scale(plus(a, c), 4.), scale(b, 6.))),
                1. / 16.,
            );
            let sharp = magnitude(sub(plus(a, c), scale(b, 2.)));
            let weight = (0.62 + sharp * 0.055).min(1.);
            let mut x = plus(b, scale(sub(target, b), weight));
            if !rig.pose.prone && matches!(man.act, Action::Run | Action::Stand | Action::Ready) {
                // Very small personal stance, with asynchronous breathing
                // only when stationary. Never move a planted foot.
                let bob = if idle {
                    (i as f32 * 0.069 + profile.offset()).sin() * 0.62
                } else {
                    0.
                };
                let length = profile.height();
                match j {
                    0 => x[1] -= 0.25 * length,
                    1 | 2 => x[1] += bob - length,
                    7..=10 => {
                        x[1] += 0.55 * (bob - length);
                        // A little arm lag during acceleration and braking.
                        x[0] += (a[0] - c[0]) * 0.065;
                    }
                    _ => {}
                }
            }
            v.joints[j] = x;
        }
        dst.push(v);
    }

    // Constrain the fastest changes on BOTH sides of a key. This avoids
    // shifting an entire gesture one frame late, e.g. after a goalkeeper
    // has deflected a shot. The boundaries, ball and clock never move.
    for pass in 0..4 {
        for k in 0..end {
            let i = if pass % 2 == 0 { k } else { end - 1 - k };
            let (first, rest) = dst.split_at_mut(i + 1);
            let (a, b) = (&mut first[i], &mut rest[0]);
            for j in 0..11 {
                let d = sub(b.joints[j], a.joints[j]);
                let cap = match j {
                    0..=2 => 4.25,
                    3 | 4 => 8.0,
                    _ => 7.5,
                };
                let d2 = d[0] * d[0] + d[1] * d[1];
                if d2 <= cap * cap {
                    continue;
                }
                let correction = scale(d, 1. - cap / d2.sqrt());
                let w = match (a.pinned(j), b.pinned(j)) {
                    (true, true) => continue,
                    (true, false) => 0.,
                    (false, true) => 1.,
                    _ => 0.5,
                };
                a.joints[j] = plus(a.joints[j], scale(correction, w));
                b.joints[j] = sub(b.joints[j], scale(correction, 1. - w));
            }
        }
    }
    dst
}
impl Path {
    fn position(&self, i: usize, t: f32) -> V {
        let keys = &self.keys;
        let a = f(keys[i].root);
        if t == 0. || i + 1 == keys.len() {
            return a;
        }
        let b = f(keys[i + 1].root);
        let p = if i == 0 {
            sub(scale(a, 2.), b)
        } else {
            f(keys[i - 1].root)
        };
        let q = keys.get(i + 2).map_or(sub(scale(b, 2.), a), |k| f(k.root));
        sample_curve(p, a, b, q, t)
    }
    pub(super) fn sample(&self, n: usize, t: f32) -> (Pt, Man, Rig) {
        let t = if n + 1 == self.keys.len() { 0. } else { t };
        let u = t * 4.;
        let i = n * 4 + u as usize;
        let w = u.fract();
        let k = &self.knots;
        let end = k.len() - 1;
        let a = &k[i];
        let b = &k[(i + 1).min(end)];
        let nearest = if w < 0.5 { a } else { b };
        let mut man = nearest.man;
        man.id = self.keys[n].man.id;
        man.look = self.look;
        let mut rig = nearest.rig;
        rig.profile = Some(self.profile);
        if w != 0. {
            rig.touch = None
        }
        let world = self.position(n, t);
        let root = pixel(world);
        let p = &k[i.saturating_sub(1)];
        let q = &k[(i + 2).min(end)];
        let mut joints = std::array::from_fn(|j| {
            let x = if w == 0. {
                a.joints[j]
            } else {
                sample_curve(p.joints[j], a.joints[j], b.joints[j], q.joints[j], w)
            };
            // Round once after projection instead of rounding the root
            // and then each limb independently.
            delta(pixel(plus(world, x)), root)
        });
        for leg in 0..2 {
            if w != 0. {
                rig.planted[leg] = a.rig.planted[leg] && b.rig.planted[leg];
            }
            if rig.planted[leg] {
                let anchor = pixel(self.position(i / 4, (i % 4) as f32 * 0.25));
                joints[3 + leg] = delta(add(anchor, a.rig.pose.feet[leg]), root);
            }
        }
        rig.pose = pose(joints, nearest.rig.pose.prone);
        (root, man, rig)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_interpolation_and_holds() {
        for raw in [
            [1., 1., 1., 1.],
            [2., 8., 3., 5.],
            [-5., 0., 1., 22.],
            [0., 3., 3., 2.],
        ] {
            let [p, a, b, q] = raw;
            for step in 0..=32 {
                let v = sample_curve([p; 2], [a; 2], [b; 2], [q; 2], step as f32 / 32.)[0];
                assert!((a.min(b)..=a.max(b)).contains(&v));
                if step == 0 {
                    assert_eq!(a, v)
                }
                if step == 32 {
                    assert_eq!(b, v)
                }
            }
        }
    }
}
