//! Optional post-roll. No extra keys, ball extrapolation or scene mutations.
use super::*;

impl Flow {
    // Slots are depth sorted. Only single out a player if the last attacking
    // contact has a unique path that still exists in the final picture.
    fn finisher(&self, side: usize, until: usize) -> Option<usize> {
        let mut latest = None;
        let mut player = None;
        for (id, path) in self.paths.iter().enumerate() {
            if path.keys[0].man.role != side || path.start > until {
                continue;
            }
            let end = ((until - path.start) * 4 + 1).min(path.knots.len());
            if let Some(i) = path.knots[..end]
                .iter()
                .rposition(|k| k.rig.touch.is_some())
            {
                let at = Some(path.start * 4 + i);
                if at > latest {
                    latest = at;
                    player = Some(id);
                } else if at == latest {
                    player = None;
                }
            }
        }
        player.filter(|id| self.slots.last().unwrap().contains(&Some(*id)))
    }

    pub fn celebrate(
        &self,
        r: &Renderer,
        c: &Clip,
        timeline: &Motion,
        side: usize,
        seconds: f32,
        debug: Option<&ttf_parser::Face>,
    ) -> sk::Pixmap {
        let n = timeline.frames.len() - 1;
        if seconds <= 0. {
            return self.draw(r, c, timeline, n, 0., debug);
        }
        let (s, mut rigs) = self.sample(timeline, n, 0.);
        let star = self.finisher(side, timeline.goal.map_or(n, |g| g.0));
        for (k, entry) in rigs.iter_mut().enumerate() {
            let (Some(b), Some((_, m)), Some(id)) = (entry, s.actors[k], self.slots[n][k]) else {
                continue;
            };
            if m.role == 4 {
                continue;
            }
            let lead = star == Some(id);
            let delay = if lead {
                0.
            } else {
                0.055 + 0.026 * (m.look % 6) as f32
            };
            let t = seconds - delay;
            if t <= 0. {
                continue;
            }
            let won = m.role % 2 == side;
            b.touch = None;
            if b.pose.prone {
                b.pose.head.1 += (ease(t / 0.32) * if won { -2. } else { 1. }).round() as i32;
                continue;
            }
            let mut target = orient(
                figures::pose(Man {
                    act: if won { Action::Cheer } else { Action::Stand },
                    moving: false,
                    ..m
                }),
                m,
            );
            if won {
                // Dip, spring and land. The two arms do not lock in synchrony.
                let jump = ((t - 0.09) / 0.38).clamp(0., 1.);
                let lift =
                    (4. * jump * (1. - jump) * if lead { 7. } else { 3. + (m.look % 3) as f32 })
                        .round() as i32;
                let dip = (2. * (PI * (t / 0.15).min(1.)).sin()).round() as i32;
                let dy = dip - lift;
                for p in [&mut target.hip, &mut target.head, &mut target.neck] {
                    p.1 += dy;
                }
                for j in 0..2 {
                    let sign = if j == 0 { -1 } else { 1 };
                    let pump = (2.5 * (t * 16. + j as f32 * 0.65).sin()).round() as i32;
                    let wide = !lead && (m.look + j) % 3 == 0;
                    target.feet[j].1 -= lift;
                    target.knees[j].1 -= lift;
                    target.knees[j].0 += sign * lift / 3;
                    target.hands[j] = add(
                        target.neck,
                        (
                            sign * if wide { 15 } else { 9 + pump },
                            if wide { -3 + pump } else { -7 + pump },
                        ),
                    );
                    target.elbows[j] = add(
                        target.neck,
                        (sign * 9, if wide { 1 } else { -2 + pump / 2 }),
                    );
                }
            } else {
                target.head.1 += 3;
                target.head.0 += if figures::flip(m) { -2 } else { 2 };
                target.neck.1 += 2;
                for p in target.elbows.iter_mut().chain(&mut target.hands) {
                    p.1 += 2;
                }
            }
            b.pose = rig::mix_pose(b.pose, target, ease(t / if won { 0.23 } else { 0.44 }));
            b.planted = [false; 2];
        }
        let age = seconds * 9.10325;
        r.paint_sample(c, timeline, n, age, debug, s, rigs, true, Some((side, age)))
    }
}
