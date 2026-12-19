//! Compare the actual sampled skeletons before pixel painting. Restrict
//! comparisons to the same player and same interval in all three engines.
use super::*;
use crate::{Item, fs, pixel2::strict::Strict};
use std::fmt::Write;

#[derive(Default)]
struct Stats {
    keys: usize,
    steps: usize,
    midpoints: usize,
    actors: usize,
    joined: usize,
    held: usize,
    touches: usize,
    over8: [usize; 3],
    over12: [usize; 3],
    worst: [f32; 3],
    planted: usize,
    slip: f32,
    peak: f32,
    rendered: usize,
    cheers: usize,
}
fn actor(path: &Movement, n: usize, k: usize) -> Option<usize> {
    let p = &path.tracks[path.by_slot[n][k]?];
    p.keys.get(n - p.start + 1).map(|k| k.slot)
}
fn next(path: &Flow, n: usize, k: usize) -> Option<usize> {
    let p = &path.paths[path.slots[n][k]?];
    p.keys.get(n - p.start + 1).map(|k| k.slot)
}
fn inside(q: Pt, a: Pt, b: Pt) -> bool {
    (a.0.min(b.0)..=a.0.max(b.0)).contains(&q.0) && (a.1.min(b.1)..=a.1.max(b.1)).contains(&q.1)
}
#[derive(Clone, Copy)]
struct Prev {
    pose: [Pose; 3],
    root: Pt,
    planted: [bool; 2],
}

impl Stats {
    fn scene(
        &mut self,
        c: &Clip,
        goal: bool,
        mirror: bool,
        renderer: Option<&Renderer>,
    ) -> Result<(), String> {
        let m = Motion::new(c, goal);
        let a = Movement::new(c, &m, goal);
        let flow = Flow::new(&a, &m);
        let reference = renderer.map(|_| Strict::new(c));
        if a.contacts != flow.contacts {
            return Err("Kontaktzeit".into());
        }
        let mut prev: [Option<Prev>; 27] = [None; 27];
        for (n, f) in c.scene.frames.iter().enumerate() {
            let fail = |k: usize, s: &str| format!("Bild {}, Objekt {}: {s}", n + 1, k + 1);
            let future = c.scene.frames.get(n + 1);
            let mut used = [false; 27];
            let mut common = [None; 27];
            self.keys += 1;
            for k in 0..27 {
                let link = next(&flow, n, k);
                let old = actor(&a, n, k);
                if old.is_some() && old != link {
                    return Err(fail(k, "Verbindung aus 2.5 verloren"));
                }
                if let Some(j) = link {
                    if std::mem::replace(&mut used[j], true)
                        || m.frames[n].men[k].role != m.frames[n + 1].men[j].role
                    {
                        return Err(fail(k, "Rollenwechsel oder doppelte Zuordnung"));
                    }
                    if old.is_none() {
                        self.joined += 1
                    }
                } else if future.is_some() && f.objects[k].sprite < 142 {
                    self.held += 1
                }
                common[k] = old;
            }
            // Odd eighths exercise the actual live curve between the quarter
            // guides. Keep displacement statistics on the common quarter grid.
            let samples = if renderer.is_some() && future.is_some() {
                8
            } else {
                1
            };
            for step in 0..samples {
                let t = step as f32 * 0.125;
                let midpoint = step % 2 != 0;
                let (s, r) = flow.sample(&m, n, t);
                let (old, rigs) = a.sample(&m, n, t);
                if s.cam != old.cam
                    || s.ball.valid != old.ball.valid
                    || s.ball.p != old.ball.p
                    || s.ball.ground != old.ball.ground
                {
                    return Err(fail(0, "Kamera, Ball oder Schatten gegenüber 2.5"));
                }
                if step == 0 && s.cam != (4 * f.camera_x as i32, 4 * f.camera_y as i32) {
                    return Err(fail(0, "Kamera"));
                }
                let strict = reference
                    .as_ref()
                    .filter(|_| !midpoint)
                    .map(|q| q.guides(n, t));
                let mut after = [None; 27];
                for (k, o) in f.objects.iter().enumerate() {
                    if step == 0 {
                        if (142..=144).contains(&o.sprite) && s.ball.p != add(pos(o), (10, 18)) {
                            return Err(fail(k, "Ballposition"));
                        }
                        if o.sprite == 145 && s.ball.ground != add(pos(o), (10, 22)) {
                            return Err(fail(k, "Schattenposition"));
                        }
                    }
                    if s.actors[k].is_some() != (o.sprite < 142) {
                        return Err(fail(k, "fehlender Spieler"));
                    }
                    let Some((origin, man)) = s.actors[k] else {
                        continue;
                    };
                    let rig = r[k].unwrap();
                    let before = rigs[k].unwrap();
                    let link = next(&flow, n, k);
                    let dest = link.map_or(pos(o), |j| pos(&future.unwrap().objects[j]));
                    if !inside(origin, pos(o), dest)
                        || man.id != o.sprite
                        || man.role != m.frames[n].men[k].role
                    {
                        return Err(fail(k, "Spielerpfad, Rolle oder Sprite"));
                    }
                    if step == 0 {
                        self.actors += 1;
                        if origin != pos(o) {
                            return Err(fail(k, "Startposition"));
                        }
                        if rig.touch != before.touch {
                            return Err(fail(k, "Kontaktpunkt"));
                        }
                        if rig.touch.is_some() {
                            self.touches += 1;
                            if spline::points(rig.pose) != spline::points(before.pose) {
                                return Err(fail(k, "Kontaktpose"));
                            }
                        }
                    }
                    if midpoint {
                        self.midpoints += 1;
                        if let Some(id) = flow.slots[n][k].filter(|_| link.is_some()) {
                            let path = &flow.paths[id];
                            let (left, _, a) = path.sample(n - path.start, t - 0.125);
                            let (right, _, b) = path.sample(n - path.start, t + 0.125);
                            if !inside(origin, left, right) {
                                return Err(fail(k, "Überschwingen zwischen den Viertelbildern"));
                            }
                            for leg in 0..2 {
                                if a.planted[leg]
                                    && b.planted[leg]
                                    && (!rig.planted[leg]
                                        || add(origin, rig.pose.feet[leg])
                                            != add(left, a.pose.feet[leg]))
                                {
                                    return Err(fail(k, "Standfuß zwischen den Viertelbildern"));
                                }
                            }
                        }
                    }
                    let Some(view) = &strict else { continue };
                    let (j, refman, refpose) = view[k];
                    let pose = [orient(refpose, refman), before.pose, rig.pose];
                    if let Some(p) = prev[k] {
                        self.steps += 1;
                        for v in 0..3 {
                            let jump = spline::points(pose[v])
                                .into_iter()
                                .zip(spline::points(p.pose[v]))
                                .map(|(x, y)| len(delta(x, y)))
                                .fold(0., f32::max);
                            self.worst[v] = self.worst[v].max(jump);
                            self.over8[v] += usize::from(jump > 8.);
                            self.over12[v] += usize::from(jump > 12.);
                        }
                        for leg in 0..2 {
                            if p.planted[leg] && rig.planted[leg] {
                                let slip = len(delta(
                                    add(p.root, p.pose[2].feet[leg]),
                                    add(origin, rig.pose.feet[leg]),
                                ));
                                self.planted += 1;
                                self.slip += slip;
                                self.peak = self.peak.max(slip);
                            }
                        }
                    }
                    if let Some(j) = j.filter(|&j| common[k] == Some(j)) {
                        after[if step == 6 { j } else { k }] = Some(Prev {
                            pose,
                            root: origin,
                            planted: rig.planted,
                        });
                    }
                }
                if midpoint {
                    continue;
                }
                prev = after;
                if let Some(r) = renderer.filter(|_| step == 0 || step == 4) {
                    let image = flow.draw(r, c, &m, n, t, None);
                    if (image.width(), image.height()) != (728, 384)
                        || image
                            .pixels()
                            .iter()
                            .step_by(101)
                            .all(|p| p == &image.pixels()[0])
                    {
                        return Err(fail(0, "Ausgabebild"));
                    }
                    self.rendered += 1;
                }
            }
        }
        if let Some(r) = renderer.filter(|_| goal) {
            let n = m.frames.len() - 1;
            let render = |t| flow.celebrate(r, c, &m, mirror as usize, t, None);
            if render(0.).data() != flow.draw(r, c, &m, n, 0., None).data()
                || render(0.35).data() != render(0.35).data()
            {
                return Err("Torjubel: Übergang oder Reproduzierbarkeit".into());
            }
            self.cheers += 1;
        }
        Ok(())
    }
}

fn batch(items: &[Item], renderer: Option<&Renderer>) -> (Stats, String, usize) {
    let mut stats = Stats::default();
    let mut log = String::new();
    let mut errors = 0;
    for item in items {
        for mirror in [false, true] {
            let c = Clip::new(item.scene.clone(), mirror);
            let status = match stats.scene(&c, item.name.contains(".T"), mirror, renderer) {
                Ok(()) => "OK".to_string(),
                Err(e) => {
                    errors += 1;
                    format!("FEHLER  {e}")
                }
            };
            writeln!(
                log,
                "{:<20} {:<9} {:>3} Bilder    {status}",
                item.name,
                if mirror { "Spiegel" } else { "normal" },
                c.scene.frames.len()
            )
            .unwrap()
        }
    }
    (stats, log, errors)
}

pub fn validate(items: &[Item], full: bool) -> usize {
    let start = std::time::Instant::now();
    let renderer = full.then(|| Renderer::new(Some([6, 1])));
    let mut generated = Vec::new();
    if full {
        for (i, kind) in bmp_game::scene_gen::KINDS.into_iter().enumerate() {
            for goal in [false, true] {
                generated.push(Item {
                    name: format!("{kind:?}.{}", if goal { "T" } else { "V" }),
                    scene: bmp_game::scene_gen::scene(kind, goal, 2026 + i as u32),
                });
            }
        }
    }
    let extra = generated.len();
    // Bound the CPU work at launch. Collect batches in file order so reports
    // are reproducible even when one worker has longer scenes to process.
    let threads = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(4);
    let mut stats = Stats::default();
    let mut log = String::new();
    let mut errors = 0;
    let view = renderer.as_ref();
    let results = std::thread::scope(|scope| {
        let jobs: Vec<_> = items
            .chunks(items.len().div_ceil(threads).max(1))
            .chain(generated.chunks(extra.max(1)))
            .map(|part| scope.spawn(move || batch(part, view)))
            .collect();
        jobs.into_iter()
            .map(|job| job.join().unwrap())
            .collect::<Vec<_>>()
    });
    for (p, lines, failed) in results {
        errors += failed;
        log.push_str(&lines);
        stats.keys += p.keys;
        stats.actors += p.actors;
        stats.steps += p.steps;
        stats.midpoints += p.midpoints;
        stats.touches += p.touches;
        stats.joined += p.joined;
        stats.held += p.held;
        stats.rendered += p.rendered;
        stats.cheers += p.cheers;
        stats.planted += p.planted;
        stats.slip += p.slip;
        stats.peak = stats.peak.max(p.peak);
        for i in 0..3 {
            stats.over8[i] += p.over8[i];
            stats.over12[i] += p.over12[i];
            stats.worst[i] = stats.worst[i].max(p.worst[i]);
        }
    }
    let label = if full { "Volltest" } else { "Kompatibilitaet" };
    let mut out = format!(
        "Pixel-HD Build 005  /  {label}\n{} TORE-Dateien, {extra} zusätzliche Generatorfälle, jeweils in beiden Spielrichtungen\n{} Originalbilder, {} Spielerpositionen, {} geschützte Kontaktposen\n{} weitere Verbindungen, {} vorsichtshalber gehaltene Übergänge\nFehler insgesamt: {errors}. Laufzeit {:.2} s.\n\n",
        items.len(),
        stats.keys,
        stats.actors,
        stats.touches,
        stats.joined,
        stats.held,
        start.elapsed().as_secs_f32()
    );
    if full {
        writeln!(
            out,
            "{} Torjubel mit geprüftem Übergang und Wiederholbarkeit.",
            stats.cheers
        )
        .unwrap();
        writeln!(out,"{} gerenderte Bilder bei 728 × 384.\n{} zusätzliche Spielerpositionen bei 1/8, 3/8, 5/8 und 7/8 der Bilddauer geprüft.\n{} Viertelschritte mit übereinstimmender Zuordnung in allen drei Varianten.\nPro Spieler und Viertelschritt zählt der größte lokale Versatz eines Gelenks.\n\nVariante     über 8 px    über 12 px   Maximum",stats.rendered,stats.midpoints,stats.steps).unwrap();
        for (i, id) in ["Strikt", "Rohpose", "Build005"].iter().enumerate() {
            writeln!(
                out,
                "{id:<8} {:>13} {:>13}  {:>7.1} px",
                stats.over8[i], stats.over12[i], stats.worst[i]
            )
            .unwrap()
        }
        writeln!(out,"\nStandfuß Build 005 bei {} Messungen in der Stützphase, Mittelwert {:.3} px, Maximum {:.2} px.\nKontaktmarken sind Schätzungen aus der Bewegungsanalyse. Die Prüfung umfasst die Daten,\nBewegungsgrenzen und die Ausgabe. Die optische Beurteilung bleibt separat.\n",stats.planted,stats.slip/stats.planted.max(1)as f32,stats.peak).unwrap();
    }
    if fs::write(format!("{label}-Build005-{}.txt", items.len()), out + &log).is_err() {
        errors += 1
    }
    errors
}
