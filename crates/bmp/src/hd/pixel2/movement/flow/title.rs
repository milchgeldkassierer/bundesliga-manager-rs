//! A separate HD-only post-match sequence. No scene counters or results are written.
use super::*;
use crate::hd::pixel2::{Canvas, Col, Competition, Venue, hash, motion, stadium};
use Competition::*;
use bmp_game::scene_gen::{self, Kind};
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Award {
    pub cup: Competition,
    pub triple: bool,
}
impl Award {
    pub fn draw(self, seed: u32) -> usize {
        if self.triple {
            7
        } else if self.cup == Champions {
            5 + (hash(seed) % 2) as usize
        } else {
            (hash(seed) % 5) as usize
        }
    }
    pub fn accepts(self, id: usize) -> bool {
        if self.triple {
            id == 7
        } else if self.cup == Champions {
            matches!(id, 5 | 6)
        } else {
            id < 5
        }
    }
    pub fn label(self) -> &'static str {
        let lang = bmp_i18n::language();
        if self.triple {
            return match lang {
                "en" => "TREBLE WINNERS",
                "it" => "TRIPLETE",
                _ => "TRIPLE GEWONNEN",
            };
        }
        if let Some(profile) = crate::package::profile::active() {
            match self.cup {
                Liga => return profile.leagues[0].winner(lang),
                Dfb => return profile.cup.winner(lang),
                _ => {}
            }
        }
        if lang == "en" {
            return match self.cup {
                Liga => "GERMAN CHAMPIONS",
                Dfb => "DFB-POKAL WINNERS",
                Champions => "CHAMPIONS LEAGUE WINNERS",
                Conference => "CONFERENCE LEAGUE WINNERS",
                Europa => "EUROPA LEAGUE WINNERS",
            };
        }
        if lang == "it" {
            return match self.cup {
                Liga => "CAMPIONI DI GERMANIA",
                Dfb => "COPPA DI GERMANIA",
                Champions => "CHAMPIONS LEAGUE VINTA",
                Conference => "CONFERENCE LEAGUE VINTA",
                Europa => "EUROPA LEAGUE VINTA",
            };
        }
        match self.cup {
            Liga => "DEUTSCHER MEISTER",
            Dfb => "DFB-POKALSIEGER",
            Europa => "EUROPA LEAGUE GEWONNEN",
            Conference => "CONFERENCE LEAGUE GEWONNEN",

            Champions => "CHAMPIONS LEAGUE GEWONNEN",
        }
    }
}

pub struct Show {
    pub award: Award,
    pub id: usize,
    pub winner: usize,
    pub seed: u32,
    pub time: f32,
    pub whistle: f32,
    pub paused: bool,
    r: Renderer,
    c: Clip,
    m: Motion,
    flow: Flow,
    first: usize,
    last: usize,
}
impl Show {
    pub fn new(
        mut v: Venue,
        teams: Option<[Col; 12]>,
        award: Award,
        winner: usize,
        seed: u32,
        forced: Option<usize>,
    ) -> Self {
        let id = forced
            .filter(|&i| award.accepts(i))
            .unwrap_or_else(|| award.draw(seed));
        v.competition = award.cup;
        v.final_match = award.cup != Liga;
        if v.final_match {
            v.club = None;
            v.condition = 2;
        }
        v.derby = false;
        v.scoring_home = Some(winner == 0);
        let kind = [
            Kind::Solo,
            Kind::FreeKick,
            Kind::Corner,
            Kind::Cross,
            Kind::ThroughPass,
            Kind::Rebound,
            Kind::LongShot,
            Kind::Lob,
        ][id];
        let scene = scene_gen::scene(kind, false, seed);
        let attacking = if id == 4 { winner } else { 1 - winner };
        let c = Clip::new(scene, attacking == 1);
        let m = Motion::new(&c, false);
        let flow = Flow::new(&Movement::new(&c, &m, false), &m);
        let last = (c.scene.sound_frames[3] as usize + 2).min(m.frames.len() - 1);
        let first = last.saturating_sub(31);
        Self {
            award,
            id,
            winner,
            seed,
            time: 0.,
            whistle: (last - first + 1) as f32 / 9.10325,
            paused: false,
            r: Renderer::at(teams, v),
            c,
            m,
            flow,
            first,
            last,
        }
    }
    pub fn duration(&self) -> f32 {
        self.whistle + 6.6
    }
    pub fn locked(&self) -> bool {
        self.time < self.duration()
    }
    pub fn tick(&mut self, dt: f32) {
        if !self.paused {
            self.time = (self.time + dt.min(0.1)).min(self.duration());
        }
    }
    pub fn frame(&self, font: &ttf_parser::Face, club: &str) -> sk::Pixmap {
        let t = self.time - self.whistle;
        if t <= 0. {
            let u = (self.first as f32 + self.time * 9.10325).min(self.last as f32);
            return self
                .flow
                .draw(&self.r, &self.c, &self.m, u as usize, u.fract(), None);
        }
        let (s, rigs) = self.flow.sample(&self.m, self.last, 0.);
        let from = (s.cam.0.clamp(0, 552), s.cam.1.clamp(0, 64));
        let home = self.winner == 0;
        let focus = [405, 390, 425, 302, 435, 440, 432, 441][self.id];
        let center = if home { focus } else { 1276 - focus };
        let cam = lerp(
            from,
            ((center - 364).clamp(0, 552), 10),
            ease((t - 0.42) / 3.4),
        );
        let mut img = self.r.backdrop(
            cam,
            self.last as f32 + t * 9.10325,
            None,
            Some((self.winner, t * 1.8)),
        );
        let mut d = Canvas::new(&mut img, cam);
        let mut people = Vec::with_capacity(30);
        let mut winners = Vec::new();
        for (k, entry) in s.actors.iter().enumerate() {
            let (Some((origin, mut m)), Some(mut b)) = (*entry, rigs[k]) else {
                continue;
            };
            if m.role != 4 && m.role % 2 == self.winner {
                winners.push((origin, m, b));
            } else {
                let target = disappointed(m, b.pose, t);
                let mut pos = origin;
                b.pose = rig::mix_pose(
                    b.pose,
                    target,
                    ease((t - 0.03 * (m.look % 6) as f32) / 0.55),
                );
                if !b.pose.prone
                    && (m.role == 4
                        || m.look % 3 == 2
                        || (origin.1 < 213 && (origin.0 - center).abs() < 210))
                {
                    let away = if home { 1 } else { -1 };
                    let u = ease((t - 0.85 - (m.look % 5) as f32 * 0.08) / 4.3);
                    let step = if m.role == 4 {
                        135
                    } else {
                        55 + (m.look % 4) as i32 * 14
                    };
                    pos = lerp(
                        origin,
                        add(origin, (away * step, (234 - origin.1).clamp(-25, 98))),
                        u,
                    );
                    if u > 0. {
                        let mut walk = m;
                        walk.face = motion::direction((away * step, 234 - origin.1), m.face);
                        walk.phase = u * step as f32 / 3.;
                        walk.act = Action::Ready;
                        walk.moving = true;
                        let mut stance = orient(figures::pose(walk), walk);
                        if m.role != 4 {
                            stance.head.1 += 2;
                        }
                        m.face = walk.face;
                        b.pose =
                            rig::mix_pose(b.pose, stance, (u * 9.).min(1.).min((1. - u) * 12.));
                    }
                }
                people.push((pos, m, b, false));
            }
        }
        // Send the nearest players to the nearest open lanes in the fan end.
        winners.sort_by_key(|(p, _, _)| if home { p.0 } else { -p.0 });
        for j in 0..5 {
            let x = if home { 236 + j * 81 } else { 994 - j * 81 };
            let m = Man {
                role: self.winner,
                look: (j as usize * 3 + self.id) % 13,
                face: 6,
                ..Default::default()
            };
            winners.push((
                (x, 453 + 10 * (j % 3)),
                m,
                Rig {
                    pose: orient(figures::pose(m), m),
                    profile: Some(Profile::new(m.look, m.role)),
                    ..Default::default()
                },
            ));
        }
        for (i, (start, mut m, mut b)) in winners.into_iter().enumerate() {
            let sub = i >= 11;
            let (dx, dy) = destination(self.id, i, t);
            let jitter = hash(self.seed.wrapping_add(i as u32));
            let jitter_x = (jitter % 9) as i32 - 4;
            let jitter_y = (jitter / 9 % 11) as i32 - 5;
            let dest = (
                center - 23 + if home { dx + jitter_x } else { -dx - jitter_x },
                dy + jitter_y,
            );
            let delay = if sub {
                0.25 + (i - 11) as f32 * 0.095
            } else {
                0.5 + (m.look % 6) as f32 * 0.075 + if b.pose.prone { 0.46 } else { 0. }
            };
            let dist = len(delta(dest, start));
            let span = (dist / 147.).clamp(1.35, 4.24);
            let u = ((t - delay) / span).clamp(0., 1.);
            let travel = u * u * (3. - 2. * u) * 0.46 + 0.54 * u;
            let mut p = lerp(start, dest, travel);
            p.1 += ((PI * u).sin() * if sub { -10. } else { (i % 3) as f32 * 16. }) as i32;
            let facing = motion::direction(delta(dest, start), 6);
            let finish = if self.id == 4 {
                if home { 0 } else { 4 }
            } else if self.id == 2 || self.id == 5 || self.id == 3 {
                motion::direction(
                    delta((center - 23, if self.id == 5 { 186 } else { 173 }), dest),
                    6,
                )
            } else {
                6
            };
            if t > delay {
                m.face = if u < 0.92 { facing } else { finish };
            }
            m.phase = dist * travel / 6.0 + i as f32;
            let run = orient(
                figures::pose(Man {
                    act: Action::Run,
                    moving: true,
                    ..m
                }),
                m,
            );
            let mut first = orient(
                figures::pose(Man {
                    act: Action::Cheer,
                    ..m
                }),
                m,
            );
            if m.look % 3 == 0 {
                first.hands[0] = add(first.neck, (-13, 6));
                first.elbows[0] = add(first.neck, (-7, 4));
            }
            if m.look % 3 == 1 {
                first.hands[1] = add(first.neck, (12, 2));
                first.elbows[1] = add(first.neck, (7, 2));
            }
            let mut pose = rig::mix_pose(
                b.pose,
                first,
                ease((t - 0.07 * (i % 4) as f32) / if b.pose.prone { 0.9 } else { 0.32 }),
            );
            let mut stride = run;
            if i % 3 != 1 || sub {
                stride.hands[0] = add(stride.neck, (-12, -4));
                stride.elbows[0] = add(stride.neck, (-8, -1));
                if i % 2 == 0 {
                    stride.hands[1] = add(stride.neck, (12, -4));
                    stride.elbows[1] = add(stride.neck, (8, -1));
                }
            }
            pose = rig::mix_pose(pose, stride, ease((t - delay) / 0.28));
            let end = salute(m, self.id, i, t);
            b.pose = rig::mix_pose(pose, end, ease((u - 0.82) / 0.18));
            people.push((p, m, b, sub));
        }
        people.sort_by_key(|a| a.0.1);
        let mut bibs = self.r.kits;
        bibs[self.winner * 3] = [238, 132, 34];
        bibs[self.winner * 3 + 1] = self.r.kits[self.winner * 3];
        for &(p, m, b, _) in &people {
            figures::shadow_pose(&mut d, p, m, b.local(m));
        }
        if s.ball.valid {
            // An overhit ball must leave the picture beyond the goal,
            // never drop back onto the goal line. For saves and rebounds
            // finish the generated trajectory independently of the runners.
            let line = self.last.saturating_sub(2);
            let dir = if (self.winner == 0) ^ (self.id == 4) {
                -1
            } else {
                1
            };
            let exit = (s.ball.ground.0 - self.m.frames[line].ball.ground.0) * dir;
            let mut ball = if exit > 4 {
                let mut b = s.ball;
                let travel = (t * 9.10325 * (exit as f32 / 2.).max(17.)).round() as i32 * dir;
                b.ground.0 += travel;
                b.p.0 += travel;
                b
            } else {
                let sample = (self.last as f32 + t * 9.10325).min((self.m.frames.len() - 1) as f32);
                ball_at(
                    &self.m,
                    sample as usize,
                    sample.fract(),
                    &self.flow.contacts,
                )
            };
            // A keeper who caught the ball releases it before joining the
            // team. Roll it away from the goal so the save remains legible.
            if exit == 0 && self.m.frames.last().unwrap().ball.ground == s.ball.ground {
                let u = ((t - 0.18) / 1.5).clamp(0., 1.);
                let offset = (-dir * (82. * u * (2. - u)).round() as i32, (9. * u) as i32);
                ball.ground = add(ball.ground, offset);
                ball.p = lerp(add(ball.p, offset), add(ball.ground, (0, -6)), ease(u * 5.));
                ball.spin += u * (2. - u) * 13.;
            }
            figures::ball_shadow(&mut d, ball);
            figures::match_ball(&mut d, ball, self.r.venue);
        }
        for (p, m, b, sub) in people {
            b.paint(&mut d, p, m, if sub { &bibs } else { &self.r.kits }, true);
        }
        for right in [false, true] {
            stadium::net(&mut d, right, true, None);
        }
        self.r
            .venue
            .particles(&mut d, self.last as f32 + t * 9.10325, s.ball.p);
        if self.r.venue.fill > 0 {
            festive(&mut d, self.id, t, self.r.kits[3 * self.winner], center);
        }
        if t < 0.95 {
            caption(
                &mut img,
                font,
                match bmp_i18n::language() {
                    "en" => "FULL TIME",
                    "it" => "FISCHIO FINALE",
                    _ => "ABPFIFF",
                },
                "",
                0,
            );
        } else if t > 1.18 {
            caption(
                &mut img,
                font,
                self.award.label(),
                club,
                if self.award.triple {
                    1 + ((t - 1.18) / 0.76).min(2.) as usize
                } else {
                    0
                },
            );
        }
        img
    }
}

fn destination(id: usize, i: usize, t: f32) -> Pt {
    let j = i as i32;
    let arc = j as f32 * TAU / 16.;
    match id {
        0 => ((j - 7) * 26, 152 + j % 3 * 13),
        1 => ((j % 8 - 4) * 39, 149 + j / 8 * 44 + (j % 2) * 6),
        2 => ((arc.cos() * 53.) as i32, 174 + (arc.sin() * 24.) as i32),
        3 => {
            let f = j as f32 * 2.4;
            let r = 15. * (j as f32).sqrt();
            ((f.cos() * r) as i32, 177 + (f.sin() * r * 0.64) as i32)
        }
        4 => (
            (j - 8) * 23 + ((t - 4.).clamp(0., 2.6) * 55.) as i32 - 60,
            155 + (j % 3) * 16,
        ),
        5 => ((arc.cos() * 112.) as i32, 186 + (arc.sin() * 39.) as i32),
        6 => ((j - 8) * 25, 155 + (j - 8).abs() * 3),
        _ => ((j - 8) * 23, 151 + (j - 8).abs() * 7),
    }
}
fn disappointed(m: Man, start: Pose, t: f32) -> Pose {
    if start.prone {
        return start;
    }
    let mut p = orient(
        figures::pose(Man {
            act: Action::Stand,
            moving: false,
            ..m
        }),
        m,
    );
    if m.role == 4 {
        p.hands[0] = add(p.head, (-2, 3));
        p.elbows[0] = add(p.neck, (-9, 6));
        p.hands[1] = add(p.neck, (15, 0));
        p.elbows[1] = add(p.neck, (8, 0));
        return rig::mix_pose(
            p,
            orient(
                figures::pose(Man {
                    act: Action::Stand,
                    ..m
                }),
                m,
            ),
            ease((t - 1.05) / 0.5),
        );
    }
    let drop = if m.look % 3 == 0 { 10 } else { 3 };
    p.head = add(p.head, (2, drop + 2));
    p.neck.1 += drop;
    if drop == 10 {
        p.hip.1 += 6;
        p.knees = [(16, 36), (30, 36)];
    }
    for j in 0..2 {
        let sign = if j == 0 { -1 } else { 1 };
        if m.look % 3 == 1 {
            p.hands[j] = add(p.head, (sign * 4, -2));
            p.elbows[j] = add(p.neck, (sign * 10, 1));
        } else {
            p.hands[j] = add(p.neck, (sign * 6, 14));
            p.elbows[j] = add(p.neck, (sign * 6, 8));
        }
    }
    p
}
fn salute(m: Man, id: usize, i: usize, t: f32) -> Pose {
    let cheer = orient(
        figures::pose(Man {
            act: Action::Cheer,
            ..m
        }),
        m,
    );
    let wave = (t * 8. + i as f32 * 1.6).sin();
    let mut p = cheer;
    match id {
        1 if i < 8 => {
            p.hip.1 += 10;
            p.head.1 += 10;
            p.neck.1 += 10;
            p.knees = [(17, 40), (30, 40)];
            p.feet = [(14, 37), (33, 37)];
            for j in 0..2 {
                p.hands[j].1 += 10;
                p.elbows[j].1 += 10;
            }
        }
        2 | 3 if i % 3 != 0 => {
            p.hands = [(8, 12), (38, 12)];
            p.elbows = [(15, 13), (31, 13)];
        }
        4 => {
            let run = orient(
                figures::pose(Man {
                    act: Action::Run,
                    phase: t * 10.,
                    face: if m.role % 2 == 0 { 0 } else { 4 },
                    ..m
                }),
                m,
            );
            p.knees = run.knees;
            p.feet = run.feet;
        }
        6 => {
            let u = (t * 5. - i as f32 * 0.52).sin();
            p = rig::mix_pose(
                orient(
                    figures::pose(Man {
                        act: Action::Stand,
                        ..m
                    }),
                    m,
                ),
                cheer,
                ease(0.5 + u * 0.8),
            );
        }
        _ => {
            p.hands[0].0 += (wave * 3.) as i32;
            p.hands[1].0 += (wave * 3.) as i32;
        }
    }
    if matches!(id, 0 | 1 | 5) && i % 4 == 1 && t > 3. {
        let w = ease((t - 3.) / 0.4);
        for j in 0..2 {
            let sign = if j == 0 { -1 } else { 1 };
            p.hands[j] = lerp(
                p.hands[j],
                add(p.neck, (sign * (2 + (wave * 2.) as i32), -8)),
                w,
            );
            p.elbows[j] = lerp(p.elbows[j], add(p.neck, (sign * 9, -3)), w);
        }
    }
    if matches!(id, 0 | 2 | 5 | 7) {
        let bounce = if id == 7 { (t * 9.).sin() } else { wave };
        let jump = (bounce.max(0.) * 5.).round() as i32;
        for v in [&mut p.head, &mut p.neck, &mut p.hip] {
            v.1 -= jump;
        }
        for pair in [&mut p.feet, &mut p.knees, &mut p.hands, &mut p.elbows] {
            for v in pair {
                v.1 -= jump;
            }
        }
    }
    p
}
fn festive(d: &mut Canvas, id: usize, t: f32, shirt: Col, x: i32) {
    let gold = [255, 203, 77];
    let white = [242, 248, 255];
    let colors = match id {
        5 => [white, [110, 165, 255], white],
        6 => [white, [97, 176, 255], shirt],
        7 => [gold, white, gold],
        _ => [shirt, white, gold],
    };
    let count = if id == 7 {
        400
    } else if id >= 5 {
        245
    } else {
        115
    };
    for j in 0..count {
        let q = hash(j + id as u32 * 101);
        let age = t - 0.18 - (q % if id >= 5 { 560 } else { 380 }) as f32 / 100.;
        if age < 0. {
            continue;
        }
        let side = if j % 2 == 0 { 1 } else { -1 };
        let px = x
            + side * (230 - ((20 + q / 400 % 110) as f32 * age) as i32)
            + (age * 7. + j as f32).sin().mul_add(6., 0.) as i32;
        let py = 147 + ((age * 62. - (108 + q / 113 % 104) as f32) * age) as i32;
        if py > 192 {
            continue;
        }
        let col = colors[j as usize % 3];
        d.rect(px, py, 2 + (j % 3) as i32, 2, col);
        if id == 5 && j % 6 == 0 {
            d.rect(px + 1, py - 2, 1, 6, white);
            d.rect(px - 1, py, 6, 1, white);
        }
    }
}
fn caption(img: &mut sk::Pixmap, font: &ttf_parser::Face, label: &str, club: &str, treble: usize) {
    let gold = [252, 204, 86];
    let white = [245, 249, 255];
    let mut d = Canvas::new(img, (0, 0));
    let w = if club.is_empty() { 246 } else { 468 };
    let x = (728 - w) / 2;
    let y = if club.is_empty() { 329 } else { 297 };
    d.rect(x + 3, y + 3, w, 363 - y, [15, 24, 37]);
    d.rect(x, y, w, 363 - y, [10, 26, 54]);
    d.rect(x, y, w, 2, gold);
    d.rect(x, y + 3, w, 1, [46, 79, 115]);
    if treble > 0 {
        for j in 0..treble as i32 {
            let x = x + 17 + 19 * j;
            let col = if j == 1 { gold } else { white };
            if j == 0 {
                for i in -7i32..=7 {
                    let h = (49. - (i * i) as f32).sqrt() as i32;
                    d.rect(x + i, 329 - h, 1, 2 * h + 1, col);
                }
                d.rect(x - 3, 326, 7, 7, [77, 107, 139]);
                d.rect(x - 1, 328, 3, 3, col);
            } else {
                for i in 0..12 {
                    let w = 6 - i / 3;
                    d.rect(x - w, 318 + i, 2 * w, 1, col);
                }
                d.rect(x - 1, 330, 2, 6, col);
                d.rect(x - 5, 335, 10, 2, col);
                if j == 2 {
                    for s in [-1, 1] {
                        d.line((x + 4 * s, 328), (x + 9 * s, 316), col);
                        d.line((x + 9 * s, 316), (x + 5 * s, 319), col);
                    }
                }
            }
        }
    }
    let mid = if treble > 0 { 394 } else { 364 };
    crate::hd::pixel2::text(img, font, label, mid, y + 18, 23, gold, true);
    if !club.is_empty() {
        let sz = (1170 / club.chars().count().max(1)).clamp(13, 25) as u32;
        crate::hd::pixel2::text(img, font, club, mid, y + 46, sz, white, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn render_all_awards() {
        let font = ttf_parser::Face::parse(crate::assets::bytes("Tektur.ttf"), 0).unwrap();
        for id in 0..8 {
            for side in 0..=1 {
                let award = Award {
                    cup: if id < 5 { Liga } else { Champions },
                    triple: id == 7,
                };
                let mut s = Show::new(Venue::default(), None, award, side, 7, Some(id));
                assert_eq!(s.id, id);
                for time in [0., s.whistle + 2.7] {
                    s.time = time;
                    let frame = s.frame(&font, "FC Test");
                    assert!(frame.width() > 0 && frame.height() > 0);
                }
            }
        }
    }
    #[test]
    fn exclusive_pools() {
        for cup in [Liga, Dfb, Conference, Europa, Champions] {
            for triple in [false, true] {
                let a = Award { cup, triple };
                let mut seen = [false; 8];
                for seed in 0..1024 {
                    let id = a.draw(seed);
                    assert!(a.accepts(id));
                    seen[id] = true;
                }
                for (id, hit) in seen.into_iter().enumerate() {
                    assert_eq!(
                        hit,
                        if triple {
                            id == 7
                        } else if cup != Champions {
                            id < 5
                        } else {
                            id == 5 || id == 6
                        }
                    );
                }
            }
        }
    }
}
