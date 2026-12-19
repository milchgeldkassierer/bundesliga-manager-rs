//! Offline checks for the optional comparison. No changes to the game or
//! the saved lab settings. Use --testpixel for the full script library.
use super::*;
use crate::{Item, Path, fs};
use std::fmt::Write;

pub fn validate(items: &[Item]) {
    let dir = Path::new("Screenshots/Pixel-HD-2");
    fs::create_dir_all(dir).unwrap();
    let mut report = String::new();
    let renderer = Renderer::new(Some([6, 1]));
    let mut draws = 0;
    let mut hits = 0;
    let mut goals = 0;
    let mut jumps = 0;
    let mut links = 0;
    let mut missing = Vec::new();
    for scene in items {
        let goal = scene.name.contains(".T");
        for mirror in [false, true] {
            let c = Clip::new(scene.scene.clone(), mirror);
            let motion = Motion::new(&c, goal);
            assert_eq!(motion.frames.len(), scene.scene.frames.len());
            assert!(goal || motion.goal.is_none());
            if goal && motion.goal.is_none() {
                missing.push(format!(
                    "{} ({})",
                    scene.name,
                    if mirror { "links" } else { "rechts" }
                ))
            }
            if motion.goal.is_some() {
                goals += 1
            }
            let mut contacts = Vec::new();
            for (n, f) in c.scene.frames.iter().enumerate() {
                let u = &motion.frames[n];
                let key = motion.sample(&c, n, 0.);
                assert_eq!(key.cam, (4 * f.camera_x as i32, 4 * f.camera_y as i32));
                let b = f.objects.iter().find(|o| matches!(o.sprite, 142..=144));
                assert_eq!(key.ball.valid, b.is_some());
                if let Some(b) = b {
                    assert_eq!(key.ball.p, add(motion::pos(b), (10, 18)))
                }
                let mid = motion.sample(&c, n, 0.5);
                let mut used = [false; 27];
                if let Some(g) = motion.frames.get(n + 1) {
                    let d = motion::delta(g.ball.p, u.ball.p);
                    if d.0.abs() >= 192 || d.1.abs() >= 192 {
                        assert_eq!(mid.ball.p, key.ball.p);
                        jumps += 1;
                    }
                }
                for (k, o) in f.objects.iter().enumerate() {
                    if o.sprite >= 142 {
                        assert!(key.actors[k].is_none());
                        continue;
                    }
                    let (p, m) = key.actors[k].unwrap();
                    assert_eq!(motion::pos(o), p);
                    assert_eq!(m.id, o.sprite);
                    assert!((0..8).contains(&m.face));
                    if matches!(m.act, Action::Kick | Action::Header) && m.age == 0. {
                        assert_eq!(add(p, m.aim), key.ball.p);
                        contacts.push(n + 1);
                        hits += 1;
                    }
                    if let Some(j) = u.next[k] {
                        assert!(!used[j]);
                        used[j] = true;
                        let next = motion.frames[n + 1].men[j];
                        assert_eq!((next.role, next.look), (m.role, m.look));
                        assert_eq!(
                            mid.actors[k].unwrap().0,
                            lerp(p, motion::pos(&c.scene.frames[n + 1].objects[j]), 0.5)
                        );
                        links += 1;
                    } else {
                        assert_eq!(mid.actors[k].unwrap().0, p)
                    }
                }
                for t in [0., 0.5] {
                    let image = renderer.draw(&c, &motion, n, t, None);
                    assert_eq!((image.width(), image.height()), (728, 384));
                    assert!(
                        image
                            .data()
                            .chunks_exact(4)
                            .step_by(521)
                            .all(|p| p[3] == 255)
                    );
                    draws += 1;
                }
            }
            writeln!(
                report,
                "{:<7} {:<9} {:3} Bilder    Kontakte {:?}    Netz {:?}",
                scene.name,
                if mirror { "gespiegelt" } else { "normal" },
                motion.frames.len(),
                contacts,
                motion.goal.map(|v| v.0 + 1)
            )
            .unwrap();
        }
    }
    let frames: usize = items.iter().map(|s| s.scene.frames.len()).sum();
    let header = format!(
        "Pixel-HD 2.0  /  Softwaretest\n{} Szenen mit {} Originalbildern in beiden Richtungen\n{draws} gerenderte Bilder einschließlich Zwischenphasen\n{links} eindeutige Zuordnungen, {hits} erkannte Ballkontakte, {jumps} große Ballsprünge ohne Interpolation\n{goals} Netzreaktionen. Tore ohne sichere Position {missing:?}\nKamera, Positionen, Spielertypen, Ballbahn und Zwischenbilder geprüft. Sichtprüfung separat.\n\n",
        items.len(),
        frames
    );
    fs::write(dir.join("Szenentest.txt"), header + &report).unwrap()
}
