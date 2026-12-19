use super::*;

pub(super) fn mix_pose(a: Pose, b: Pose, t: f32) -> Pose {
    let pair = |a: [Pt; 2], b: [Pt; 2]| std::array::from_fn(|i| lerp(a[i], b[i], t));
    Pose {
        hip: lerp(a.hip, b.hip, t),
        neck: lerp(a.neck, b.neck, t),
        head: lerp(a.head, b.head, t),
        feet: pair(a.feet, b.feet),
        knees: pair(a.knees, b.knees),
        hands: pair(a.hands, b.hands),
        elbows: pair(a.elbows, b.elbows),
        prone: if t < 0.5 { a.prone } else { b.prone },
    }
}

// Two projected limb segments; at full extension the bend vanishes.
// A depth-facing limb is foreshortened instead of bending sideways.
pub(super) fn joint(a: Pt, b: Pt, reach: f32, bend: f32) -> Pt {
    let (x, y) = delta(b, a);
    let (x, y) = (x as f32, y as f32);
    let d = x.hypot(y);
    // At small projected separations the limb points into the screen.
    // The projected bend must fade instead of flipping across the hip.
    let r = (reach * reach - d * d).max(0.).sqrt() * 0.5 * bend / d.max(reach * 0.49);
    add(a, pt(0.5 * x + y * r, 0.5 * y - x * r))
}

impl Track {
    // Locate the midpoint of a support phase in world space. This remains
    // stable through speed changes and through skipped render frames.
    fn anchor(&self, phase: f32, k: usize) -> Pt {
        let j = self
            .keys
            .partition_point(|a| a.phase < phase)
            .min(self.end());
        let i = j.saturating_sub(1);
        let (a, b) = (self.keys[i], self.keys[j]);
        let f = ((phase - a.phase) / (b.phase - a.phase).max(0.001)).clamp(0., 1.);
        let at = self.root(i as f32 + f);
        let heading = angle(a.heading, b.heading, f);
        let spread = if a.man.keeper() {
            7.
        } else {
            2. + 2.5 * heading.sin().abs()
        };
        add(
            at,
            pt(
                23.5 + spread * (2. * k as f32 - 1.),
                40. - 2. * heading.sin().abs(),
            ),
        )
    }

    fn gait(&self, root: Pt, m: Man, face: f32, speed: f32, accel: f32, phase: f32) -> Rig {
        let mut r = Rig::default();
        let b = &mut r.pose;
        let keeper = m.keeper();
        let (depth, forward) = face.sin_cos();
        let moving = ease(speed / 5.);
        let run = ease((speed - 3.) / 9.);
        let sprint = ease((speed - 10.) / 10.);
        let wave = phase * TAU;
        let bounce = (wave * 2.).cos() * moving * (0.6 + run * 0.8);
        let rise = if keeper {
            2.3 + bounce * 0.55
        } else {
            bounce + accel.max(0.)
        };
        let lean = if keeper {
            2.
        } else {
            moving * (1. + run * 1.6 + sprint + 1.6 * accel)
        };
        b.hip = pt(23.5 + moving * wave.sin() * depth * 0.9, 23. + rise);
        b.neck = add(b.hip, pt(lean * forward, if keeper { -11. } else { -12. }));
        b.head = add(b.neck, pt(forward * (1. + lean * 0.25), -5.));
        let stride = if keeper {
            0.205
        } else {
            0.24 - 0.058 * run - 0.042 * sprint
        };
        for k in 0..2 {
            let sign = k as i32 * 2 - 1;
            let z = phase + 0.5 * k as f32;
            let mid = z.round() - 0.5 * k as f32;
            let offset = z - z.round();
            let at_rest = pt(
                23.5 + sign as f32 * if keeper { 7. } else { 3.4 + depth.abs() * 1.25 },
                40.,
            );
            let mut foot;
            if offset.abs() <= stride {
                foot = delta(self.anchor(mid, k), root);
                r.planted[k] =
                    moving == 1. && (6..=41).contains(&foot.0) && (30..=41).contains(&foot.1);
            } else {
                let from = mid - if offset < 0. { 1. } else { 0. };
                let f = (phase - from - stride) / (1. - 2. * stride);
                let rear = self.anchor(from, k);
                let front = self.anchor(from + 1., k);
                let travel = delta(front, rear);
                let direction = travel.0 as f32 / len(travel).max(1.);
                let lift = (PI * f).sin();
                let heel = if keeper {
                    0.
                } else {
                    3. + 5. * run + 2. * sprint
                };
                // Delay the heel, then bring the knee through. The
                // phase endpoints and their velocities meet the turf.
                foot = delta(lerp(rear, front, ease(f)), root);
                foot = add(
                    foot,
                    pt(
                        -direction * heel * lift * (1. - f).powi(2),
                        -lift * if keeper { 4. } else { 3. + heel * (1.18 - f) },
                    ),
                );
            }
            // The screen's Y component is both depth and height. Do not
            // stretch a leg outside the sprite on steep depth runs.
            foot.0 = foot.0.clamp(6, 41);
            foot.1 = foot.1.clamp(if keeper { 31 } else { 28 }, 41);
            b.feet[k] = lerp(at_rest, foot, moving);
            let leg = add(b.hip, (sign * 2, 0));
            let bend = if keeper {
                0.45 * forward + 0.35 * sign as f32
            } else {
                forward * (0.36 + moving * 0.52) + 0.13 * sign as f32
            };
            b.knees[k] = joint(leg, b.feet[k], 18.3, bend);
            let swing = (z * TAU).sin() * moving;
            let span = if keeper { 7. } else { 4. + depth.abs() * 2. };
            let arm = (if keeper {
                2.5
            } else {
                4. + run * 4. + sprint * 1.4
            }) * swing;
            let shoulder = add(b.neck, pt(span * 0.6 * sign as f32, 2.));
            let hand = if keeper {
                pt(span * sign as f32 + forward * (5. + arm), 8. + swing * 2.)
            } else {
                pt(
                    span * sign as f32 + forward * (arm + moving * 1.5),
                    13. - moving * (3. + 2. * run) - swing * 3.4 + depth * swing * 1.8,
                )
            };
            b.hands[k] = add(b.neck, hand);
            b.elbows[k] = joint(
                shoulder,
                b.hands[k],
                14.,
                -0.74 * forward + 0.26 * sign as f32,
            );
        }
        r
    }

    pub(super) fn rig(&self, u: f32, root: Pt, ball: Ball) -> (Man, Rig) {
        let (i, j, t) = self.interval(u);
        let (a, b) = (self.keys[i], self.keys[j]);
        let phase = blend(a.phase, b.phase, t);
        let heading = angle(a.heading, b.heading, t);
        let speed = blend(a.speed, b.speed, t);
        let accel = blend(a.accel, b.accel, t);
        let mut m = a.man;
        m.phase = phase * 8.;
        m.moving = speed > 0.6;
        m.face = ((heading / FRAC_PI_4).round() as i32).rem_euclid(8);
        m.act = if m.keeper() {
            Action::Ready
        } else if m.moving {
            Action::Run
        } else {
            Action::Stand
        };
        let mut r = self.gait(root, m, heading, speed, accel, phase);
        let special = |key: Key| {
            let man = key.man;
            match man.act {
                Action::Slide | Action::Cheer | Action::Arms | Action::Wall => true,
                Action::Ready => man.age > 0.5,
                Action::Header => !self.actions.iter().any(|e| (e.at as f32 - u).abs() <= 2.),
                _ => false,
            }
        };
        // Keep authored gestures, including a wall or a slide, but
        // cross-fade the joints rather than swapping entire sprites.
        if special(a) || special(b) {
            let target = |key: Key| {
                if special(key) {
                    orient(figures::pose(key.man), key.man)
                } else {
                    r.pose
                }
            };
            r.pose = mix_pose(target(a), target(b), ease(t));
            if special(a) && t < 0.5 {
                m.act = a.man.act
            }
            if special(b) && t >= 0.5 {
                m.act = b.man.act
            }
            r.planted = [false; 2];
        }
        for event in &self.actions {
            event.apply(self, u, root, ball, &mut m, &mut r);
        }
        (m, r)
    }

    // Sample the continuous solver once, not once per redraw. A short
    // symmetric filter softens transitions between incompatible source
    // poses. The ball, root, contact poses and anchored feet stay pinned.
    pub(super) fn bake(&mut self, m: &Motion, contacts: &[Option<&'static str>]) {
        let keys: Vec<_> = (0..=4 * self.end())
            .map(|i| {
                let u = i as f32 * 0.25;
                let ball = ball_at(m, self.start + i / 4, u.fract(), contacts);
                self.rig(u, self.root(u), ball)
            })
            .collect();
        self.poses = keys
            .iter()
            .copied()
            .enumerate()
            .map(|(i, (man, mut r))| {
                if i > 0 && i + 1 < keys.len() && r.touch.is_none() {
                    let a = keys[i - 1].1.pose;
                    let b = keys[i + 1].1.pose;
                    let mut avg = mix_pose(r.pose, mix_pose(a, b, 0.5), 0.42);
                    for k in 0..2 {
                        if r.planted[k] {
                            avg.feet[k] = r.pose.feet[k];
                        }
                    }
                    r.pose = avg;
                }
                (man, r)
            })
            .collect();
    }

    pub(super) fn pose_at(&self, u: f32, root: Pt) -> (Man, Rig) {
        let i = (4. * u) as usize;
        let t = (4. * u).fract();
        let (mut man, mut r) = self.poses[i];
        if t == 0. {
            return (man, r);
        }
        let (b, next) = self.poses[i + 1];
        if t >= 0.5 {
            let id = man.id;
            man = b;
            man.id = id;
        }
        let mut pose = mix_pose(r.pose, next.pose, t);
        for k in 0..2 {
            r.planted[k] &= next.planted[k];
            if r.planted[k] {
                let anchor = add(self.root(i as f32 * 0.25), r.pose.feet[k]);
                pose.feet[k] = delta(anchor, root);
            }
        }
        r.pose = pose;
        r.touch = None;
        (man, r)
    }
}
