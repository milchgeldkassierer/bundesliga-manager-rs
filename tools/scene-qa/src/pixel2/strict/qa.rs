//! Automatic structural validation on every folder load. --testpixel30
//! additionally exercises the renderer and all ten Mod 2026 scene families.
use super::*;
use crate::{Item, Path, Scene, fs, tore};
use std::fmt::Write;

pub struct Report {
    passed: usize,
    failures: usize,
}
impl Report {
    pub fn include_motion(&mut self, errors: usize) {
        self.failures += errors;
    }
    pub fn ok(&self) -> bool {
        self.passed > 0 && self.failures == 0
    }
    pub fn label(&self) -> String {
        if self.ok() {
            format!("QA {0}/{0}", self.passed)
        } else {
            format!("QA · {} Fehler", self.failures)
        }
    }
}
#[derive(Default)]
struct Counts {
    keys: usize,
    sub: usize,
    links: usize,
    held: usize,
    blends: usize,
    rendered: usize,
}
type Render<'a> = Option<(&'a Renderer, &'a Stage)>;

fn geometry(p: Pose) -> [Pt; 11] {
    [
        p.hip,
        p.neck,
        p.head,
        p.knees[0],
        p.knees[1],
        p.feet[0],
        p.feet[1],
        p.elbows[0],
        p.elbows[1],
        p.hands[0],
        p.hands[1],
    ]
}
// Reference ranges independent of the animation lookup. No analysis of the
// ball path supplies a pose, foot target, goalkeeper reaction or facing.
fn matches_cell(man: Man, id: u16, keeper: bool) -> bool {
    let cell = match id {
        0..=117 => id % 59,
        118..=125 => id - 118,
        126..=131 => id - 98,
        132..=139 => id - 81,
        _ => 28,
    };
    let (left, k) = if cell > 33 {
        (true, 58 - cell)
    } else {
        (false, cell)
    };
    let face = match k {
        1 | 2 => {
            if left {
                5
            } else {
                7
            }
        }
        6..=9 => {
            if left {
                3
            } else {
                1
            }
        }
        26 | 27 | 31..=33 => 2,
        28..=30 => 6,
        _ => {
            if left {
                4
            } else {
                0
            }
        }
    };
    let role = if id >= 118 {
        4
    } else {
        usize::from(id >= 59) + if keeper { 2 } else { 0 }
    };
    let action = match k {
        0 if man.act == Action::Run => Action::Run,
        0 | 21 | 25 => Action::Stand,
        1..=9 | 28..=33 => Action::Run,
        15..=18 => Action::Kick,
        10 | 11 => Action::Slide,
        12..=14 | 22..=24 => Action::Dive,
        19 | 20 => Action::Header,
        26 => Action::Arms,
        27 => Action::Cheer,
        _ => return false,
    };
    let direction = if k == 0 && action == Action::Run {
        if left { 5 } else { 7 }
    } else {
        face
    };
    let phase = match k {
        0..=8 => 2 - k % 3,
        28..=33 => (k - 28) % 3,
        _ => 0,
    };
    man.id == id
        && man.role == role
        && man.face == direction
        && man.act == action
        && man.phase as u16 % 3 == phase
}

fn scene(source: &Scene, mirror: bool, counts: &mut Counts, render: Render) -> Result<(), String> {
    let mut reference = source.clone();
    tore::mirror_scene(&mut reference, mirror);
    let clip = Clip::new(source.clone(), mirror);
    let strict = Strict::new(&clip);
    if clip.scene != reference
        || strict.frames.len() != source.frames.len()
        || source.sound_frames != clip.scene.sound_frames
    {
        return Err("Bildfolge oder Tonmarken abweichend".into());
    }
    for pass in 0..=2 {
        if tore::playback(source, pass) != tore::playback(&clip.scene, pass) {
            return Err(format!("Zeitablauf in Durchlauf {pass}"));
        }
    }
    let keepers = scene_kits::keeper_objects(&reference);
    for (n, f) in reference.frames.iter().enumerate() {
        let fail = |k: usize, msg: &str| format!("Bild {}, Objekt {}: {msg}", n + 1, k + 1);
        if strict.fallback(n) {
            return Err(format!(
                "Bild {} benötigt Classic (Kamera, Sprite, Ball, Schatten oder Tore)",
                n + 1
            ));
        }
        let (cam, keys) = strict.sample(n, 0.);
        let xy = |o: &SceneObject| {
            (
                i32::from(o.x) * 4,
                (i32::from(o.y) + i32::from(tore::PITCH_TOP)) * 4,
            )
        };
        let view = |v: &Frame| (i32::from(v.camera_x) * 4, i32::from(v.camera_y) * 4);
        if cam != view(f) {
            return Err(fail(0, "Kamera"));
        }
        let ball = ball_at(&keys);
        let mut used = [false; 27];
        for (i, (k, o)) in keys.iter().zip(f.objects.iter()).enumerate() {
            if k.at != xy(o) || k.id != o.sprite {
                return Err(fail(i, "Koordinate, Sprite oder Reihenfolge"));
            }
            if k.id < 142 {
                if !matches_cell(k.man, o.sprite, keepers[n].contains(&Some(i))) {
                    return Err(fail(i, "Rolle, Richtung oder Pose"));
                }
                if geometry(k.pose)
                    .iter()
                    .any(|&(x, y)| !(0..48).contains(&x) || !(0..44).contains(&y))
                {
                    return Err(fail(i, "Gelenk außerhalb der Zelle"));
                }
                if n + 1 < strict.frames.len() {
                    if k.next.is_some() {
                        counts.links += 1
                    } else {
                        counts.held += 1
                    }
                }
            } else if (142..=144).contains(&k.id) {
                if !ball.valid
                    || ball.p != add(xy(o), (10, 18))
                    || ball.spin != (o.sprite - 142) as f32 * 4.
                {
                    return Err(fail(i, "Ball"));
                }
            } else if k.id == 145 && ball.ground != add(xy(o), (10, 22)) {
                return Err(fail(i, "Ballschatten"));
            }
            if let Some(j) = k.next {
                if std::mem::replace(&mut used[j], true) {
                    return Err(fail(i, "doppeltes Ziel"));
                }
                let b = strict.frames[n + 1].keys[j];
                if k.id < 142 {
                    // Independent of the renderer's search: both ends must
                    // beat every other same-role candidate by at least 1 px.
                    let d = (distance(k.at, b.at) as f64).sqrt();
                    for (src, other, index) in [(k, &strict.frames[n + 1].keys, j), (&b, &keys, i)]
                    {
                        if other.iter().enumerate().any(|(idx, v)| {
                            idx != index
                                && v.id < 142
                                && v.man.role == src.man.role
                                && (distance(src.at, v.at) as f64).sqrt() + 1e-6 < d + 4.
                        }) {
                            return Err(fail(i, "mehrdeutiger Spielerwechsel"));
                        }
                    }
                    if b.id >= 142
                        || k.man.role != b.man.role
                        || k.man.look != b.man.look
                        || distance(k.at, b.at) > 36 * 36
                    {
                        return Err(fail(i, "unzulässiger Übergang"));
                    }
                    if poses::compatible(k.man, b.man) {
                        counts.blends += 1;
                    }
                } else if !matches!((k.id, b.id), (142..=144, 142..=144) | (145, 145))
                    || distance(k.at, b.at) > 144 * 144
                {
                    return Err(fail(i, "Sprung bei Ball oder Schatten"));
                }
            }
        }
        counts.keys += 1;
        if let Some(next) = reference.frames.get(n + 1) {
            let next_cam = view(next);
            let (end_cam, end) = strict.sample(n, 1.);
            if end_cam != next_cam
                || end
                    .iter()
                    .zip(next.objects.iter())
                    .any(|(k, o)| k.id != o.sprite || k.at != xy(o))
            {
                return Err(fail(0, "Übergang zum nächsten Originalbild"));
            }
            for t in [0.25, 0.5, 0.75] {
                let (sub, objects) = strict.sample(n, t);
                let interp = |a: Pt, b: Pt| {
                    (
                        a.0 + ((b.0 - a.0) as f32 * t).round() as i32,
                        a.1 + ((b.1 - a.1) as f32 * t).round() as i32,
                    )
                };
                if sub
                    != if distance(cam, next_cam) > 128 * 128 {
                        cam
                    } else {
                        interp(cam, next_cam)
                    }
                {
                    return Err(fail(0, "Kamerapfad"));
                }
                for (i, k) in keys.iter().enumerate() {
                    let v = objects[i];
                    let target = k.next.map_or(k.at, |j| xy(&next.objects[j]));
                    if v.at != interp(k.at, target)
                        || k.id != v.id
                        || k.man.act != v.man.act
                        || k.man.face != v.man.face
                    {
                        return Err(fail(i, "Zwischenposition oder vorgezogene Aktion"));
                    }
                    if k.id < 142 {
                        let to = k
                            .next
                            .map(|j| strict.frames[n + 1].keys[j])
                            .filter(|b| poses::compatible(k.man, b.man));
                        let end = to.map_or(k.pose, |b| b.pose);
                        for ((a, b), c) in geometry(k.pose)
                            .into_iter()
                            .zip(geometry(end))
                            .zip(geometry(v.pose))
                        {
                            if c != interp(a, b) {
                                return Err(fail(i, "Abweichung zwischen zwei Posen"));
                            }
                        }
                    }
                }
                counts.sub += 1;
            }
        }
        if let Some((r, st)) = render {
            for t in [0., 0.5] {
                if t > 0. && n + 1 == strict.frames.len() {
                    continue;
                }
                let p = strict.draw(r, &clip, st, n, t, false);
                if p.width() != 728
                    || p.height() != 384
                    || p.pixels().iter().all(|v| *v == p.pixels()[0])
                {
                    return Err(fail(0, "Ausgabebild"));
                }
                counts.rendered += 1;
            }
        }
    }
    Ok(())
}

fn check_both(
    name: &str,
    src: &Scene,
    counts: &mut Counts,
    render: Render,
    errors: &mut Vec<String>,
    details: &mut String,
) -> bool {
    let mut ok = true;
    for mirror in [false, true] {
        if let Err(e) = scene(src, mirror, counts, render) {
            errors.push(format!("{name} (Spiegelung {mirror}): {e}"));
            ok = false;
        }
    }
    writeln!(
        details,
        "{name:17} {:>3} Bilder    {}",
        src.frames.len(),
        if ok { "OK" } else { "FEHLER" }
    )
    .unwrap();
    ok
}

pub fn check(dir: &Path, items: &[Item], mut errors: Vec<String>, full: bool) -> Report {
    let start = std::time::Instant::now();
    let mut counts = Counts::default();
    let mut details = String::new();
    let mut passed = 0;
    let graphics = full.then(|| {
        (
            Renderer::new(None),
            Stage::load(dir, None).expect("Classic-Daten"),
        )
    });
    let render = graphics.as_ref().map(|(r, s)| (r, s));
    let manifest = dir.join("TORE/ANZAHL");
    if manifest.exists() {
        match fs::read(&manifest)
            .ok()
            .and_then(|b| tore::parse_anzahl(&b).ok())
        {
            Some(a) => {
                for (typ, limit) in [
                    ("", i32::from(a.max_scene)),
                    ("E", a.e_count),
                    ("J", a.j_count),
                ] {
                    if !(0..=32767).contains(&limit) {
                        errors.push("Unplausible ANZAHL".into());
                        continue;
                    }
                    for i in 2..=limit {
                        for family in ["T", "V"] {
                            let name = format!("{i}.{family}{typ}");
                            if !items.iter().any(|a| a.name == name)
                                && !errors.iter().any(|e| e.starts_with(&format!("{name}:")))
                            {
                                errors.push(format!("{name}: laut ANZAHL erwartet, fehlt"))
                            }
                        }
                    }
                }
            }
            None => errors.push("TORE/ANZAHL unlesbar".into()),
        }
    }
    for item in items {
        if check_both(
            &item.name,
            &item.scene,
            &mut counts,
            render,
            &mut errors,
            &mut details,
        ) {
            passed += 1
        }
    }
    let disk_frames = items.iter().map(|i| i.scene.frames.len()).sum::<usize>();
    let mut extra = 0;
    if full {
        use bmp_game::scene_gen;
        details.push_str("\nZusatzprüfung mit dem Generator aus 1.2.0\n");
        for (i, kind) in scene_gen::KINDS.into_iter().enumerate() {
            for goal in [false, true] {
                let s = scene_gen::scene(kind, goal, 2026 + i as u32);
                if check_both(
                    &format!("Typ {:02} {}", i + 1, if goal { "Tor" } else { "Chance" }),
                    &s,
                    &mut counts,
                    render,
                    &mut errors,
                    &mut details,
                ) {
                    extra += 1;
                }
            }
        }
    }
    let label = if full { "Volltest" } else { "Kompatibilitaet" };
    let path = format!("{}-{}.txt", label, items.len());
    let supplement = if full {
        format!("{extra} zusätzliche Generatorfälle bestanden.")
    } else {
        String::from("Automatische Prüfung ohne Bildexport.")
    };
    let mut text = format!(
        "TORE-Struktur | {label}\n{}\n\n{} Szenendateien bestanden, {} Originalbilder vor Spiegelung.\n{supplement} Fehler insgesamt: {}.\n\nBeide Spielrichtungen, alle 27 Objekte je Bild, Kamera, Reihenfolge, Sprite,\nRolle, Richtung, Posenphase, Ball, Schatten, Tonmarken und drei Abspielpläne.\n{} Schlüsselbilder, {} Viertelschritte, {} gerenderte Bilder.\n{} eindeutige Spielerübergänge, {} davon mit Posenüberblendung.\n{} Spielerübergänge vorsichtshalber gehalten. Laufzeit {:.2} s.\n\nDer Test prüft die Daten und die Interpolation. Eine visuelle Beurteilung\nder neu gezeichneten Körperhaltungen bleibt separat erforderlich.\n\n",
        dir.display(),
        passed,
        disk_frames,
        errors.len(),
        counts.keys,
        counts.sub,
        counts.rendered,
        counts.links,
        counts.blends,
        counts.held,
        start.elapsed().as_secs_f32()
    );
    for e in &errors {
        writeln!(text, "FEHLER  {e}").unwrap()
    }
    text += &details;
    if let Err(e) = fs::write(&path, text) {
        eprintln!("{path}: {e}");
        errors.push(e.to_string())
    }
    Report {
        passed,
        failures: errors.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ambiguous_and_reordered() {
        let mut a = [Key {
            id: 145,
            ..Key::default()
        }; 27];
        let mut b = a;
        a[0] = Key {
            at: (40, 40),
            ..Key::default()
        };
        a[1] = Key {
            at: (64, 40),
            ..Key::default()
        };
        b[4] = Key {
            at: (52, 40),
            ..Key::default()
        };
        connect(&mut a, &b);
        assert!(a[0].next.is_none() && a[1].next.is_none());
        b[4].at = (60, 40);
        b[7] = Key {
            at: (44, 40),
            ..Key::default()
        };
        connect(&mut a, &b);
        assert_eq!((a[0].next, a[1].next), (Some(7), Some(4)));
        b[7].man.role = 1;
        connect(&mut a, &b);
        assert_eq!(a[0].next, None);
    }
    #[test]
    fn both_cycle_orders_keep_the_supporting_boot() {
        for run in [[3, 4, 5, 3, 4, 5], [5, 4, 3, 5, 4, 3]] {
            let mut keys: Vec<_> = run
                .iter()
                .enumerate()
                .map(|(i, &sprite)| {
                    Key::new(
                        &SceneObject {
                            x: i as u16 * 2,
                            sprite,
                            ..Default::default()
                        },
                        false,
                    )
                })
                .collect();
            for i in 0..keys.len() {
                let (p, r) = keys.split_at_mut(i);
                let (key, n) = r.split_first_mut().unwrap();
                poses::prepare(&mut key.man, p.last(), n.first());
                key.stride = poses::stride(key, p.last(), n.first());
                key.pose = poses::body(key.man, key.stride);
            }
            for i in [1, 4] {
                let leg = usize::from(keys[i].stride.near);
                assert_eq!(
                    add(keys[i].at, keys[i].pose.feet[leg]),
                    add(keys[i + 1].at, keys[i + 1].pose.feet[leg])
                );
            }
            assert_ne!(keys[1].stride.near, keys[4].stride.near);
        }
    }
    #[test]
    fn no_invented_pose() {
        for id in 0..142 {
            let m = poses::decode(id, if id >= 118 { 4 } else { usize::from(id >= 59) });
            assert!(matches_cell(m, id, false));
            assert!(!poses::compatible(m, m));
        }
    }
    #[test]
    fn discontinuities_keep_ball_and_shadow_together() {
        let mut a = [Key {
            id: 1000,
            ..Key::default()
        }; 27];
        a[0].id = 144;
        a[1].id = 145;
        let mut b = a;
        b[1].at = (4, 0);
        b[0].at = (400, 0);
        connect(&mut a, &b);
        assert!(a[0].next.is_none() && a[1].next.is_none());
        b[0].at = (40, 0);
        b.swap(0, 1);
        connect(&mut a, &b);
        assert_eq!((a[0].next, a[1].next), (Some(1), Some(0)));
    }
    #[test]
    fn unknown_cell_holds_neighbours() {
        let mut raw = bmp_game::scene_gen::scene(bmp_game::scene_gen::KINDS[0], true, 42);
        raw.frames[1].objects[0].sprite = 999;
        let s = Strict::new(&Clip::new(raw, false));
        assert!(s.fallback(1));
        assert!(s.frames[0].keys.iter().all(|v| v.next.is_none()));
        assert!(s.frames[1].keys.iter().all(|v| v.next.is_none()));
    }
}
