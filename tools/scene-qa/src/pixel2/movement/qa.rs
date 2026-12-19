//! Offline regression and motion measurements. Interval statistics compare
//! quarter-frame samples, using only links shared by both renderers.
use super::*;
use crate::{Item, fs, pixel2::Renderer};
use std::{fmt::Write, path::PathBuf, time::Instant};

pub fn folder(count: usize) -> PathBuf {
    let path = PathBuf::from("Screenshots/Pixel-HD-2.5").join(count.to_string());
    fs::create_dir_all(&path).unwrap();
    path
}

#[derive(Default)]
struct Metrics {
    frames: usize,
    cuts: usize,
    links: usize,
    filled: usize,
    steps: usize,
    jumps: [usize; 2],
    worst: [f32; 2],
    slip: [f64; 2],
    feet: [usize; 2],
    planted: usize,
    drift: f64,
    peak: f32,
    touches: usize,
    gaps: [f64; 2],
    misses: [usize; 2],
    gloves: usize,
    times: [Vec<u128>; 2],
    actions: std::collections::BTreeMap<&'static str, usize>,
    exceptions: String,
}

fn joints(p: Pose) -> [Pt; 11] {
    [
        p.head,
        p.neck,
        p.hip,
        p.hands[0],
        p.hands[1],
        p.feet[0],
        p.feet[1],
        p.elbows[0],
        p.elbows[1],
        p.knees[0],
        p.knees[1],
    ]
}

impl Metrics {
    fn scene(&mut self, renderer: &Renderer, item: &Item, mirror: bool, log: &mut String) {
        let c = Clip::new(item.scene.clone(), mirror);
        let goal = item.name.contains(".T");
        let m = Motion::new(&c, goal);
        let a = Movement::new(&c, &m, goal);
        let id = &item.name;
        self.frames += m.frames.len();
        write!(
            log,
            "{id:<14} {:<9} {:3} Bilder ",
            if mirror { "Spiegel" } else { "normal" },
            m.frames.len()
        )
        .unwrap();
        for tr in &a.tracks {
            for event in &tr.actions {
                *self.actions.entry(event.kind.label()).or_default() += 1;
            }
        }
        let mut last: [Option<([Pose; 2], [Pt; 2], [bool; 2])>; 27] = [None; 27];
        for (n, f) in m.frames.iter().enumerate() {
            if let Some(label) = a.contacts[n] {
                write!(log, " {} {label}", n + 1).unwrap()
            }
            if f.contact().is_some() {
                assert!(a.contacts[n].is_some())
            }
            let cut = m
                .frames
                .get(n + 1)
                .is_some_and(|b| !connected(f.ball, b.ball));
            if f.ball.valid && cut {
                self.cuts += 1
            }
            for step in 0..4 {
                let t = step as f32 / 4.;
                let (s, rigs) = a.sample(&m, n, t);
                let old = m.sample(&c, n, t);
                assert_eq!(s.cam, old.cam);
                assert_eq!(s.ball.valid, f.ball.valid);
                if cut || step == 0 {
                    assert_eq!(s.ball.p, f.ball.p);
                    assert_eq!(s.ball.ground, f.ball.ground);
                } else if let Some(g) = m.frames.get(n + 1) {
                    let inside = |x: i32, a: i32, b: i32| (a.min(b)..=a.max(b)).contains(&x);
                    assert!(inside(s.ball.p.0, f.ball.p.0, g.ball.p.0));
                    assert!(inside(s.ball.p.1, f.ball.p.1, g.ball.p.1));
                }
                let mut next = [None; 27];
                for (k, &actor) in s.actors.iter().enumerate() {
                    let o = &c.scene.frames[n].objects[k];
                    assert_eq!(actor.is_some(), o.sprite < 142);
                    let Some((root, man)) = actor else { continue };
                    let r = rigs[k].unwrap();
                    let tr = &a.tracks[a.by_slot[n][k].unwrap()];
                    let i = n - tr.start;
                    assert_eq!(tr.keys[i].slot, k);
                    let (p0, m0) = old.actors[k].unwrap();
                    let oldpose = orient(figures::pose(m0), m0);
                    if step == 0 {
                        assert_eq!(root, pos(o));
                        assert_eq!(man.id, o.sprite);
                        assert_eq!(man.role, f.men[k].role);
                        if let Some(j) = f.next[k] {
                            assert_eq!(tr.keys[i + 1].slot, j);
                            self.links += 1;
                        } else if i < tr.end() {
                            self.filled += 1
                        }
                        if let Some(hit) = r.touch {
                            assert!(s.ball.valid);
                            let b = delta(s.ball.p, root);
                            let header = man.act == Action::Header;
                            let nearest =
                                |pair: [Pt; 2]| len(delta(pair[0], b)).min(len(delta(pair[1], b)));
                            let d0 = if header {
                                len(delta(oldpose.head, b))
                            } else if man.keeper() {
                                nearest(oldpose.hands)
                            } else {
                                nearest(oldpose.feet)
                            };
                            let radius = if header { 11. } else { 8. };
                            if len(delta(hit, b)) > radius {
                                writeln!(
                                    self.exceptions,
                                    "{id:<14} {:<9} Bild {:3}  {:?}  Abstand {:.1} px",
                                    if mirror { "Spiegel" } else { "normal" },
                                    n + 1,
                                    man.act,
                                    len(delta(hit, b))
                                )
                                .unwrap();
                            }
                            for (v, d) in [d0, len(delta(hit, b))].into_iter().enumerate() {
                                self.gaps[v] += d as f64;
                                if d > radius {
                                    self.misses[v] += 1;
                                }
                            }
                            if man.keeper() {
                                self.gloves += 1;
                            }
                            self.touches += 1;
                        }
                    }
                    if tr.end() == i {
                        assert_eq!(root, pos(o));
                    }
                    let poses = [oldpose, r.pose];
                    let points = [p0, root];
                    if let Some((prev, origins, plant)) = last[k] {
                        self.steps += 1;
                        for v in 0..2 {
                            let jump = joints(poses[v])
                                .into_iter()
                                .zip(joints(prev[v]))
                                .map(|(x, y)| len(delta(x, y)))
                                .fold(0., f32::max);
                            self.worst[v] = self.worst[v].max(jump);
                            if jump > 12. {
                                self.jumps[v] += 1
                            }
                            if points[v] == origins[v] {
                                continue;
                            }
                            for j in 0..2 {
                                let (x, y) = (prev[v].feet[j], poses[v].feet[j]);
                                let drift = len(delta(add(points[v], y), add(origins[v], x)));
                                if y.1 >= 39 && x.1 >= 39 {
                                    self.feet[v] += 1;
                                    self.slip[v] += drift as f64;
                                }
                                if v == 1 && plant[j] && r.planted[j] {
                                    self.planted += 1;
                                    self.drift += drift as f64;
                                    self.peak = self.peak.max(drift);
                                }
                            }
                        }
                    }
                    if i < tr.end() && f.next[k].is_some() {
                        let j = if step == 3 { f.next[k].unwrap() } else { k };
                        assert!(next[j].is_none());
                        next[j] = Some((poses, points, r.planted));
                    }
                }
                last = next;
            }
            // Interleaved measurement avoids favouring the second pass.
            if n % 4 == 0 || a.contacts[n].is_some() {
                for j in 0..2 {
                    let v = (j + n / 4) % 2;
                    let begin = Instant::now();
                    let t = if a.contacts[n].is_some() { 0. } else { 0.375 };
                    let img = renderer.render(&c, &m, (v == 1).then_some(&a), n, t, None);
                    self.times[v].push(begin.elapsed().as_micros());
                    assert_eq!((img.width(), img.height()), (728, 384));
                    assert!(img.data().chunks_exact(4).step_by(173).all(|p| p[3] == 255));
                }
            }
        }
        writeln!(log).unwrap();
    }
}

pub fn validate(items: &[Item]) {
    let renderer = Renderer::new(Some([6, 1]));
    let mut metrics = Metrics::default();
    let mut log = String::new();
    for scene in items {
        for mirror in [false, true] {
            metrics.scene(&renderer, scene, mirror, &mut log)
        }
    }
    let mut extra = 0;
    for (i, kind) in bmp_game::scene_gen::KINDS.into_iter().enumerate() {
        for goal in [false, true] {
            let scene = Item {
                name: format!("{kind:?}.{}", if goal { "T" } else { "V" }),
                scene: bmp_game::scene_gen::scene(kind, goal, 2026 + i as u32),
            };
            for mirror in [false, true] {
                metrics.scene(&renderer, &scene, mirror, &mut log)
            }
            extra += 1;
        }
    }
    let a = &mut metrics;
    let mut report = format!(
        "Pixel-HD 2.5  /  Bewegungsprüfung\n{} TORE-Szenen + {extra} generierte Varianten aus 1.2.0, jeweils normal und gespiegelt\n{} Originalbilder, {} stabile Zuordnungen, {} zusätzlich verbunden, {} Ballschnitte/-enden\n{} gemeinsame Spielerintervalle (Viertelbilder)\nKamera, Spielerpositionen, Kontaktzeiten, Ball und Schatten an den Schlüsselbildern geprüft.\n{} erkannte Kontakte mit Gelenk, davon {} mit Handschuh.\n\n",
        items.len(),
        a.frames,
        a.links,
        a.filled,
        a.cuts,
        a.steps,
        a.touches,
        a.gloves
    );
    for v in 0..2 {
        let t = &mut a.times[v];
        t.sort_unstable();
        writeln!(report,"Pixel-HD {}\n  {} CPU-Bilder, Median {} µs, P95 {} µs\n  Größter lokaler Gelenkversatz {:.1} px, {} Intervalle über 12 px\n  Bewegung bodennaher Schuhe (y >= 39, Spieler in Bewegung) {:.2} px / Viertelbild bei {} Messungen\n  Mittlerer Abstand zum Ballzentrum {:.2} px, {} außerhalb des Kontaktradius\n",["2.0","2.5"][v],t.len(),t[t.len()/2],t[t.len()*95/100],a.worst[v],a.jumps[v],a.slip[v]/a.feet[v].max(1) as f64,a.feet[v],a.gaps[v]/a.touches.max(1) as f64,a.misses[v]).unwrap();
    }
    writeln!(report,"Standfuß 2.5 ({} Messungen) im Mittel {:.2} px / Viertelbild, Spitze {:.2} px\n\nSchätzungen aus der Ballbahn, keine Spielereignisse aus der Simulation",a.planted,a.drift/a.planted.max(1) as f64,a.peak).unwrap();
    for (kind, num) in &a.actions {
        writeln!(report, "{kind:<20} {num}").unwrap()
    }
    writeln!(report,"\nKontaktradius ab Ballmitte 8 px für Schuh oder Handschuh und 11 px für Kopf.\nPosition des nächstgelegenen Gelenks in 2.0 und des aktiven Gelenks in 2.5.\nZeitmessung je Bild ohne Anzeige und ohne einmalige Szenenvorbereitung.\n").unwrap();
    if !a.exceptions.is_empty() {
        writeln!(
            report,
            "Außerhalb des Kontaktradius in 2.5\n{}",
            a.exceptions
        )
        .unwrap();
    }
    writeln!(report, "Geprüfte Szenen und erkannte Aktionen").unwrap();
    fs::write(folder(items.len()).join("Szenentest.txt"), report + &log).unwrap();
}
