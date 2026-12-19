use super::{
    rig::{joint, mix_pose},
    *,
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Kind {
    Dribble,
    Trap,
    Pass,
    Shot,
    Cross,
    Volley,
    Header,
    Hold,
    Parry,
    Block,
    Miss,
}
use Kind::*;
impl Kind {
    pub(super) fn label(self) -> &'static str {
        match self {
            Dribble => "Dribbling",
            Trap => "Annahme",
            Pass => "Pass",
            Shot => "Schuss",
            Cross => "Flanke",
            Volley => "Volley",
            Header => "Kopfball",
            Hold => "Torwart hält",
            Parry => "Abwehr",
            Block => "Block",
            Miss => "Hechtsprung",
        }
    }
}

pub(super) struct Event {
    pub at: usize,
    pub kind: Kind,
    start: usize,
    end: usize,
    target: Pt,
    face: i32,
    foot: usize,
}

fn path(m: &Motion, i: usize) -> Option<(Pt, Pt)> {
    let a = m.frames.get(i.checked_sub(1)?)?.ball;
    let b = m.frames[i].ball;
    let c = m.frames.get(i + 1)?.ball;
    (connected(a, b) && connected(b, c)).then(|| (delta(b.p, a.p), delta(c.p, b.p)))
}

pub(super) fn find(
    tracks: &mut [Track],
    m: &Motion,
    goal: bool,
    marks: &mut [Option<&'static str>],
) {
    // The existing detector owns the frame of a strike or a header.
    // Infer strength from departure, never feed a correction back to the ball.
    for tr in tracks.iter_mut() {
        if tr.keys[0].man.keeper() {
            keeps(tr, m, goal, marks);
            continue;
        }
        for (i, key) in tr.keys.iter().enumerate() {
            let n = tr.start + i;
            let man = key.man;
            if !matches!(man.act, Action::Kick | Action::Header) || man.age != 0. {
                continue;
            }
            let Some((_, out)) = path(m, n) else { continue };
            let b = m.frames[n].ball;
            let next = m.frames[n + 1].ball;
            let height = b.ground.1 - b.p.1;
            let near_goal = if out.0 < 0 { b.p.0 < 330 } else { b.p.0 > 950 };
            let toward_goal = near_goal
                && out.0.abs() >= 12
                && out.0.abs() >= out.1.abs()
                && (146..=350).contains(&b.ground.1);
            // Ball carriers tap it ahead, then catch up several frames
            // later. Check the return to this runner, not just the first
            // frame of separation (which can look like a fast pass).
            let carried = height <= 14
                && len(out) < 26.
                && key.speed > 3.
                && (2..=4).any(|lag| {
                    let Some(k) = tr.keys.get(i + lag) else {
                        return false;
                    };
                    let f = m.frames[n + lag].ball;
                    (n..n + lag).all(|j| connected(m.frames[j].ball, m.frames[j + 1].ball))
                        && len(delta(f.p, add(k.root, (24, 37)))) < 21.
                        && f.ground.1 - f.p.1 <= 14
                });
            let kind = if man.act == Action::Header {
                Header
            } else if height >= 15 && man.aim.1 < 34 {
                Volley
            } else if carried {
                Dribble
            } else if toward_goal {
                Shot
            } else if next.ground.1 - next.p.1 > height + 5
                && (out.1.abs() > out.0.abs() / 2 || len(out) < 31.)
            {
                Cross
            } else if len(out) > 25. {
                Shot
            } else {
                Pass
            };
            marks[n] = Some(kind.label());
            tr.actions.push(strike(i, key, kind, man.aim, man.face));
        }
    }
    // A soft touch requires unique local ownership, a low ball, and a
    // change of relative velocity. Don't animate a nearby bystander.
    for n in 1..marks.len().saturating_sub(1) {
        if marks[n - 1..=n + 1].iter().any(Option::is_some) {
            continue;
        }
        let Some((v, w)) = path(m, n) else { continue };
        let b = m.frames[n].ball;
        if b.ground.1 - b.p.1 > 13 || len(w) > 20. || len(delta(w, v)) < 4. {
            continue;
        }
        let mut pick = None;
        let mut best = 17.;
        let mut second = f32::INFINITY;
        for (id, tr) in tracks.iter().enumerate() {
            if n <= tr.start || n >= tr.start + tr.end() {
                continue;
            }
            let i = n - tr.start;
            let k = tr.keys[i];
            if k.man.role > 1 || !matches!(k.man.act, Action::Run | Action::Stand) {
                continue;
            }
            let aim = delta(b.p, k.root);
            let d = len(delta(aim, (24, 37)));
            if d < best {
                second = if pick.is_some() { best } else { second };
                best = d;
                pick = Some((id, i, aim));
            } else {
                second = second.min(d)
            }
        }
        let Some((id, i, aim)) = pick else { continue };
        if second - best < 3. || aim.1 < 27 || aim.1 > 43 {
            continue;
        }
        let tr = &mut tracks[id];
        let k = tr.keys[i];
        let next = delta(tr.keys[i + 1].root, k.root);
        let kind = if len(v) > 11. && len(w) < len(v) * 0.58 {
            Trap
        } else if len(next) >= 4. && len(delta(next, w)) <= 9. && len(w) > 3. {
            Dribble
        } else {
            continue;
        };
        marks[n] = Some(kind.label());
        tr.actions.push(strike(i, &k, kind, aim, k.man.face));
    }
}

fn strike(i: usize, k: &Key, kind: Kind, target: Pt, face: i32) -> Event {
    let foot = if (target.0 - 24).abs() >= 5 {
        usize::from(target.0 >= 24)
    } else {
        usize::from(k.phase.fract() < 0.5)
    };
    Event {
        at: i,
        kind,
        start: i,
        end: i,
        target,
        face,
        foot,
    }
}

fn keeps(tr: &mut Track, m: &Motion, goal: bool, marks: &mut [Option<&'static str>]) {
    let mut i = 0;
    while i < tr.keys.len() {
        if tr.keys[i].man.act != Action::Dive {
            i += 1;
            continue;
        }
        let start = i;
        while i <= tr.end() && tr.keys[i].man.act == Action::Dive {
            i += 1;
        }
        let end = i - 1;
        let face = tr.keys[start].man.face;
        let mut at = start;
        let mut best = f32::INFINITY;
        let mut target = (42, 18);
        let mut kind = Miss;
        // Score in the diving keeper's local cell. Reach is measured
        // from the glove, not from the origin of the old bitmap.
        for j in start..=end {
            let n = tr.start + j;
            let b = m.frames[n].ball;
            if !b.valid {
                continue;
            }
            let mut p = delta(b.p, tr.keys[j].root);
            if face == 4 {
                p.0 = 47 - p.0
            }
            let d = len(delta(p, (p.0.clamp(28, 44), p.1.clamp(5, 38))));
            let (incoming, outgoing) = path(m, n).unwrap_or_default();
            // A near miss can cross the keeper's cell without slowing.
            // Require a change of trajectory before reaching for the ball.
            let speed = len(incoming);
            let away = len(outgoing);
            let held = away < 5.
                && m.frames
                    .get(n + 2)
                    .is_none_or(|f| f.ball.valid && len(delta(f.ball.p, b.p)) < 11.);
            let changed = speed > 6. && len(delta(incoming, outgoing)) > 9.;
            let dot = (incoming.0 * outgoing.0 + incoming.1 * outgoing.1) as f32;
            let candidate = if goal || d > 10. || !changed {
                Miss
            } else if held {
                Hold
            } else if dot < 0.6 * speed * away {
                Parry
            } else if away < 0.74 * speed {
                Block
            } else {
                Miss
            };
            let score = d - if candidate != Miss { 14. } else { 0. };
            if score < best {
                best = score;
                at = j;
                target = p;
                kind = candidate;
            }
        }
        if kind != Miss {
            marks[tr.start + at].get_or_insert(kind.label());
        }
        tr.actions.push(Event {
            at,
            kind,
            start,
            end,
            target,
            face,
            foot: 0,
        });
    }
}

impl Event {
    pub(super) fn apply(&self, tr: &Track, u: f32, root: Pt, ball: Ball, m: &mut Man, r: &mut Rig) {
        let age = u - self.at as f32;
        if m.keeper() {
            if u >= self.start as f32 - 2. && u < self.end as f32 + 2.5 {
                self.dive(tr, u, root, ball, m, r);
            }
            return;
        }
        let soft = matches!(self.kind, Dribble | Trap);
        let duration = if soft {
            1.38
        } else if self.kind == Header {
            2.25
        } else {
            2.1
        };
        if age.abs() >= duration {
            return;
        }
        let separation = tr
            .actions
            .iter()
            .filter(|e| e.at != self.at)
            .map(|e| (e.at as f32 - u).abs())
            .fold(1., f32::min);
        let w = ease((duration - age.abs()) / (duration - if soft { 0.12 } else { 0.55 }))
            * ease(separation);
        if w < 0.01 {
            return;
        }
        let sign = if matches!(self.face, 3..=5) { -1 } else { 1 };
        let direction = (self.face as f32 * FRAC_PI_4).cos();
        let mut b = r.pose;
        let k = self.foot;
        let leg = 1 - k;
        let key = tr.keys[self.at];
        let aim = self.target;
        let at_contact = age.abs() < 0.001;
        if self.kind == Header {
            let lift = 1. - ease(age.abs() / 1.18);
            let load = ease(age.abs() / 0.95);
            let nod = if age < 0. { -2 } else { 3 };
            let target = ((aim.0 - 6 * sign).clamp(16, 32), (aim.1 + 4).clamp(4, 13));
            b.head = lerp(target, (23 + sign * nod, 10), load);
            b.neck = add(b.head, (-2 * sign, 5));
            b.hip = (23 - sign, 27 - (8. * lift).round() as i32);
            b.hands = [(10, 14 + (6. * load) as i32), (37, 13 + (6. * load) as i32)];
            for f in 0..2 {
                let s = f as i32 * 2 - 1;
                b.feet[f] = lerp((23 + s * 5, 40), (23 + s * 6 - 4 * sign, 34 + s * 2), lift);
                b.knees[f] = joint(add(b.hip, (s * 2, 0)), b.feet[f], 18., sign as f32 * 0.8);
            }
            if at_contact {
                r.touch = Some(b.head)
            }
            r.planted = [false; 2];
        } else {
            let power = match self.kind {
                Shot => 1.,
                Cross => 0.86,
                Volley => 0.95,
                Pass => 0.6,
                Trap => 0.31,
                _ => 0.22,
            };
            let wind = ease(-age / 1.05);
            let follow = ease(age / 0.98);
            let s = 2 * k as i32 - 1;
            let h = if self.kind == Volley { 7 } else { 0 };
            let reach = if self.kind == Trap { -1. } else { 1. };
            let shot = direction * power * reach;
            // Keep the outside of the boot on the ball, including a
            // body-side contact where pushing the ankle through it looks wrong.
            let low = ease((aim.1 - 41) as f32 / 8.);
            let toe = (
                (aim.0 - ((5. - 2. * low) * direction).round() as i32).clamp(7, 40),
                (aim.1 + 1).clamp(22, 43),
            );
            let back = pt(23. + s as f32 * 2. - shot * 15., 39. - power * 13.);
            let through = pt(
                23. + s as f32 * 2. + shot * 15.,
                39. - power * 14. - h as f32,
            );
            b.feet[k] = lerp(lerp(toe, back, wind), through, follow);
            let anchor = add(key.root, (23 - s * 5, 40));
            let support = delta(anchor, root);
            b.feet[leg] = (support.0.clamp(12, 35), support.1.clamp(35, 41));
            b.hip = pt(
                23.5 - s as f32 * 1.5 + direction * (follow - wind) * 2.,
                23.5 + wind - h as f32 * 0.35 + low * 2. * (1. - wind - follow),
            );
            b.neck = add(
                b.hip,
                pt(
                    direction * (4. * follow - 3. * wind - h as f32 * 0.55),
                    -12.,
                ),
            );
            b.head = add(b.neck, (sign, -5));
            b.knees[k] = joint(
                add(b.hip, (s * 2, 0)),
                b.feet[k],
                18.8,
                0.8 * direction + 0.12 * s as f32,
            );
            b.knees[leg] = joint(add(b.hip, (-s * 2, 0)), b.feet[leg], 18., 0.46 * direction);
            let spread = 7. + 7. * power;
            b.hands[k] = add(
                b.neck,
                pt(
                    spread * s as f32 + direction * (5. * wind - 5. * follow),
                    6. + 4. * follow - 4. * wind,
                ),
            );
            b.hands[leg] = add(
                b.neck,
                pt(
                    -spread * s as f32 + direction * (4. * follow - 3. * wind),
                    3. + 4. * wind - 4. * follow,
                ),
            );
            if soft {
                // Keep the running upper body and counter-swing for
                // short touches instead of bracing like a long shot.
                b.hands = r.pose.hands;
                b.neck = lerp(r.pose.neck, b.neck, 0.3);
                b.head = lerp(r.pose.head, b.head, 0.3);
            }
            if at_contact {
                r.touch = Some(b.feet[k])
            }
            r.planted[k] = false;
            r.planted[leg] = w == 1. && support == b.feet[leg];
        }
        for j in 0..2 {
            b.elbows[j] = if soft {
                r.pose.elbows[j]
            } else {
                joint(
                    add(b.neck, (j as i32 * 6 - 3, 2)),
                    b.hands[j],
                    14.,
                    -0.45 * direction,
                )
            };
        }
        r.pose = mix_pose(r.pose, b, w);
        if w >= 0.5 {
            m.act = if self.kind == Header {
                Action::Header
            } else {
                Action::Kick
            };
            m.age = age;
            m.face = self.face;
            m.aim = aim;
        }
    }

    fn dive(&self, tr: &Track, u: f32, root: Pt, ball: Ball, m: &mut Man, r: &mut Rig) {
        let age = u - self.at as f32;
        let launch = u - self.start as f32;
        let after = u - self.end as f32;
        let mut keeper = *m;
        keeper.face = self.face;
        let high = ease((34. - self.target.1 as f32) / 23.);
        let load = ease((launch + 2.) / 1.1);
        // A long dive should still be opening as the ball arrives.
        // Limit the airborne time if the script repeats its dive sprite.
        let duration = (1.05 + (self.at - self.start) as f32).min(4.05);
        let progress = ((launch + 1.05) / duration).clamp(0., 1.);
        let flight = 1. - (1. - progress).powi(2);
        let land = ease((age + 0.18) / 1.65);
        // No recovery invented past the end of the recorded dive.
        let recovery = if tr.end() == self.end {
            0.
        } else {
            ease(after / (tr.end() - self.end).min(2) as f32)
        };
        let weight = load * (1. - recovery);
        if weight <= 0. {
            return;
        }
        let set = Pose {
            hip: (20, 28),
            neck: (25, 17),
            head: (28, 12),
            feet: [(11, 40), (30, 40)],
            knees: [(17, 34), (30, 33)],
            hands: [(24, 25), (37, 21)],
            elbows: [(17, 24), (31, 23)],
            prone: false,
        };
        let low = Pose {
            hip: (18, 31),
            neck: (30, 30),
            head: (35, 27),
            knees: [(10, 31), (12, 36)],
            feet: [(4, 27), (5, 40)],
            hands: [(43, 30), (43, 38)],
            elbows: [(37, 27), (35, 37)],
            prone: true,
        };
        let leap = Pose {
            hip: (17, 21),
            neck: (28, 15),
            head: (32, 12),
            knees: [(11, 25), (12, 29)],
            feet: [(4, 23), (6, 36)],
            hands: [(42, 5), (44, 13)],
            elbows: [(35, 8), (36, 17)],
            prone: true,
        };
        let down = Pose {
            hip: (19, 37),
            neck: (30, 34),
            head: (35, 32),
            knees: [(11, 36), (11, 39)],
            feet: [(4, 32), (4, 40)],
            hands: [(41, 32), (40, 39)],
            elbows: [(35, 31), (33, 39)],
            prone: true,
        };
        let mut b = mix_pose(set, mix_pose(low, leap, high), flight);
        let arc = 4. * progress * (1. - progress);
        let lift = |p: Pt, height: f32| add(p, pt(0., -height * arc));
        b.hip = lift(b.hip, 4.);
        b.neck = lift(b.neck, 3.);
        b.head = lift(b.head, 3.);
        for k in 0..2 {
            b.knees[k] = lift(b.knees[k], 4.);
            b.feet[k] = lift(b.feet[k], if k == 0 { 2. } else { 5. });
            b.elbows[k] = lift(b.elbows[k], 3.);
            b.hands[k] = lift(b.hands[k], 3.);
        }
        b = mix_pose(b, down, land);
        let mut local = delta(ball.p, root);
        if self.face == 4 {
            local.0 = 47 - local.0
        }
        let extent = match self.kind {
            Hold => 1. - ease((-age - 0.1) / 1.2),
            Parry => 1. - ease(age.abs() / 0.95),
            Block => 1. - ease(age.abs() / 1.18),
            _ => 0.,
        };
        if ball.valid && extent > 0. {
            let distance = len(delta(local, (local.0.clamp(28, 44), local.1.clamp(5, 38))));
            let close = extent * (1. - ease((distance - 10.) / 12.));
            // Lean into a fingertip save without moving the object or
            // allowing the forearm to stretch beyond its reach.
            let lean = pt(
                ((local.0 - 42) as f32 * 0.35).clamp(-2., 2.) * close,
                ((local.1 - b.neck.1) as f32 * 0.26).clamp(-2., 2.) * close,
            );
            b.neck = add(b.neck, lean);
            b.head = add(b.head, lean);
            for k in 0..2 {
                let s = k as i32 * 2 - 1;
                let gap = if distance >= 8. {
                    0
                } else if distance >= 4. {
                    2
                } else {
                    4
                };
                let leading = if local.1 < b.neck.1 { s < 0 } else { s > 0 };
                let glove = if leading {
                    (
                        (local.0 - 2).clamp(26, 46),
                        (local.1 + s * gap).clamp(3, 40),
                    )
                } else {
                    ((local.0 - 3).clamp(28, 43), (local.1 + s * 4).clamp(3, 40))
                };
                let shoulder = add(b.neck, (0, s * 3));
                let reach = (16. / len(delta(glove, shoulder)).max(1.)).min(1.);
                b.hands[k] = lerp(b.hands[k], lerp(shoulder, glove, reach), close);
                b.elbows[k] = joint(shoulder, b.hands[k], 15., -s as f32 * 0.56);
            }
        }
        // Push up through a bent knee and draw the hands back under
        // the shoulders before returning to the keeper's lateral step.
        if after > 0. {
            let support = Pose {
                hip: (18, 31),
                neck: (27, 23),
                head: (30, 18),
                knees: [(11, 36), (27, 34)],
                feet: [(5, 39), (23, 40)],
                hands: [(28, 38), (36, 35)],
                elbows: [(24, 31), (34, 29)],
                prone: false,
            };
            b = mix_pose(b, support, (PI * recovery).sin());
        }
        r.pose = mix_pose(r.pose, orient(b, keeper), weight);
        r.planted = [false; 2];
        if age.abs() < 0.001 && self.kind != Miss {
            let aim = delta(ball.p, root);
            r.touch = r
                .pose
                .hands
                .into_iter()
                .min_by(|&a, &b| len(delta(a, aim)).total_cmp(&len(delta(b, aim))));
        }
        if weight >= 0.5 {
            m.face = self.face;
            m.act = Action::Dive;
            m.aim = delta(ball.p, root);
            m.age = 2. * land;
        }
    }
}
