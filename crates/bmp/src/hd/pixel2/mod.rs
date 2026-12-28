//! Pixel-HD match renderer. Artwork is on a four-times integer grid,
//! drawn directly with swatches. No filtering, GPU, source images or new TORE files.
mod atmosphere;
pub mod clubs;
pub use atmosphere::{MatchContext, Weather};
mod figures;
mod finals;
pub(crate) mod motion;
pub mod movement;

mod grass;
mod seating;
mod stadium;
mod stands;
mod supporters;
mod venue;
pub use venue::{Competition, Venue};

use super::sk;
use bmp_formats::tore::Scene;
use bmp_game::scene_kits;
type Col = [u8; 3];
pub(crate) struct Clip {
    scene: Scene,
    keepers: Vec<[Option<usize>; 2]>,
}
impl Clip {
    fn new(mut scene: Scene, mirror: bool) -> Self {
        bmp_formats::tore::mirror_scene(&mut scene, mirror);
        let keepers = scene_kits::keeper_objects(&scene);
        Self { scene, keepers }
    }
}
use motion::{Action, Man, Motion};
use movement::{Movement, flow::Flow};
mod settings;
pub(crate) use settings::Settings;
type Pt = (i32, i32);
fn add(a: Pt, b: Pt) -> Pt {
    (a.0 + b.0, a.1 + b.1)
}
fn lerp(a: Pt, b: Pt, t: f32) -> Pt {
    (
        a.0 + ((b.0 - a.0) as f32 * t).round() as i32,
        a.1 + ((b.1 - a.1) as f32 * t).round() as i32,
    )
}
fn mix(a: Col, b: Col, t: i32) -> Col {
    std::array::from_fn(|i| {
        (a[i] as i32 + ((b[i] as i32 - a[i] as i32) * t + 50) / 100).clamp(0, 255) as u8
    })
}
fn hash(mut v: u32) -> u32 {
    v = v.wrapping_mul(0x9e3779b9);
    v = (v ^ (v >> 16)).wrapping_mul(0x21f0aaad);
    v ^ (v >> 15)
}
struct Canvas<'a> {
    buf: &'a mut [u8],
    w: i32,
    h: i32,
    origin: Pt,
}
impl<'a> Canvas<'a> {
    fn new(img: &'a mut sk::Pixmap, origin: Pt) -> Self {
        Self {
            w: img.width() as i32,
            h: img.height() as i32,
            buf: img.data_mut(),
            origin,
        }
    }
    #[inline]
    fn put(&mut self, x: i32, y: i32, c: Col) {
        let (x, y) = (x - self.origin.0, y - self.origin.1);
        if x >= 0 && x < self.w && y >= 0 && y < self.h {
            let at = ((y * self.w + x) * 4) as usize;
            self.buf[at..at + 4].copy_from_slice(&[c[0], c[1], c[2], 255])
        }
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Col) {
        for j in y.max(self.origin.1)..(y + h).min(self.origin.1 + self.h) {
            for i in x.max(self.origin.0)..(x + w).min(self.origin.0 + self.w) {
                self.put(i, j, c)
            }
        }
    }
    fn line(&mut self, a: Pt, b: Pt, c: Col) {
        let (mut x, mut y) = a;
        let (dx, dy) = ((b.0 - x).abs(), -(b.1 - y).abs());
        let (sx, sy) = ((b.0 - x).signum(), (b.1 - y).signum());
        let mut err = dx + dy;
        loop {
            self.put(x, y, c);
            if (x, y) == b {
                break;
            }
            let e = err * 2;
            if e >= dy {
                err += dy;
                x += sx
            }
            if e <= dx {
                err += dx;
                y += sy
            }
        }
    }
    fn shade(&mut self, x: i32, y: i32, amount: u8) {
        let (x, y) = (x - self.origin.0, y - self.origin.1);
        if x >= 0 && x < self.w && y >= 0 && y < self.h {
            let at = ((y * self.w + x) * 4) as usize;
            for (p, s) in self.buf[at..at + 3].iter_mut().zip([10, 26, 38]) {
                *p = (((*p as u16) * (255 - amount as u16) + s * amount as u16) / 255) as u8;
            }
        }
    }
}
pub struct Renderer {
    pitch: sk::Pixmap,
    seats: seating::Seats,
    venue: Venue,
    kits: [Col; 12],
}
impl Renderer {
    pub fn at(kits: Option<[Col; 12]>, venue: Venue) -> Self {
        let kits = kits.unwrap_or([
            [181, 13, 35],
            [114, 5, 21],
            [127, 9, 24],
            [76, 83, 151],
            [20, 25, 109],
            [24, 28, 102],
            [181, 13, 35],
            [114, 5, 21],
            [127, 9, 24],
            [76, 83, 151],
            [20, 25, 109],
            [24, 28, 102],
        ]);
        let seats = seating::Seats::new(venue);
        let pitch = stadium::pitch(&kits, venue, &seats);
        Self {
            pitch,
            kits,
            venue,
            seats,
        }
    }
    fn background(&self, cam: Pt, time: f32, goal: Option<(usize, bool, Pt)>) -> sk::Pixmap {
        self.backdrop(cam, time, goal, None)
    }
    fn backdrop(
        &self,
        cam: Pt,
        time: f32,
        goal: Option<(usize, bool, Pt)>,
        cheer: Option<(usize, f32)>,
    ) -> sk::Pixmap {
        let mut img = sk::Pixmap::new(728, 384).unwrap();

        for (i, row) in img.data_mut().chunks_exact_mut(728 * 4).enumerate() {
            let start = ((cam.1 as usize + i) * 1280 + cam.0 as usize) * 4;
            row.copy_from_slice(&self.pitch.data()[start..start + row.len()]);
        }
        let mut canvas = Canvas::new(&mut img, cam);

        let mut venue = self.venue;
        if let Some((side, _)) = cheer {
            venue.scoring_home = Some(side == 0);
        }
        // Keep the wave moving through the transition into the celebration.
        let impact_age = goal.map(|v| time - v.0 as f32);
        let celebration_age = cheer.map(|(_, age)| age);
        let crowd_age = if venue.supporter_blocks {
            impact_age.or(celebration_age)
        } else {
            celebration_age.or(impact_age)
        };
        stadium::crowd(
            &mut canvas,
            &self.seats,
            &self.kits,
            time,
            crowd_age,
            venue,
        );
        for right in [false, true] {
            let impact = goal
                .filter(|(_, side, _)| *side == right)
                .map(|(f, _, p)| (time - f as f32, p));
            stadium::net(
                &mut canvas,
                right,
                false,
                impact.filter(|_| self.venue.effects),
            );
        }
        img
    }
    fn paint_sample(
        &self,
        c: &Clip,
        timeline: &Motion,
        n: usize,
        t: f32,
        debug: Option<&ttf_parser::Face>,
        s: motion::Sample,
        rigs: [Option<movement::Rig>; 27],
        skeleton: bool,
        cheer: Option<(usize, f32)>,
    ) -> sk::Pixmap {
        let cam = (s.cam.0.clamp(0, 552), s.cam.1.clamp(0, 64));
        let mut img = self.backdrop(
            cam,
            n as f32 + t,
            timeline.goal.filter(|(f, _, _)| n >= *f),
            cheer,
        );
        let mut canvas = Canvas::new(&mut img, cam);
        let visible =
            |(x, y): Pt| x + 48 >= cam.0 && x < cam.0 + 728 && y + 44 >= cam.1 && y < cam.1 + 384;
        for (k, actor) in s.actors.iter().enumerate() {
            if let Some((p, m)) = actor.filter(|&(p, _)| visible(p)) {
                if let Some(r) = rigs[k] {
                    figures::shadow_pose(&mut canvas, p, m, r.local(m))
                } else {
                    figures::shadow(&mut canvas, p, m)
                }
            }
        }
        if s.ball.valid {
            figures::ball_shadow(&mut canvas, s.ball)
        }
        for (k, o) in c.scene.frames[n].objects.iter().enumerate() {
            match o.sprite {
                1000.. => stadium::net(&mut canvas, o.sprite != 1000, true, None),
                142..=144 => figures::match_ball(&mut canvas, s.ball, self.venue),
                _ => {
                    if let Some((p, m)) = s.actors[k].filter(|&(p, _)| visible(p)) {
                        if let Some(r) = rigs[k] {
                            r.paint(&mut canvas, p, m, &self.kits, cheer.is_some())
                        } else {
                            figures::draw(&mut canvas, p, m, &self.kits)
                        }
                    }
                }
            }
        }
        self.venue.particles(&mut canvas, n as f32 + t, s.ball.p);
        if let Some(font) = debug {
            if skeleton {
                for (k, rig) in rigs.iter().enumerate() {
                    if let (Some((p, _)), Some(r)) = (s.actors[k], rig) {
                        r.overlay(&mut canvas, p);
                    }
                }
                return img;
            }
            for (k, o) in c.scene.frames[n].objects.iter().enumerate() {
                if o.sprite > 145 {
                    continue;
                }
                let (x, y) = s.actors[k].map_or(motion::pos(o), |v| v.0);
                if visible((x, y)) {
                    let label = format!("{} {},{}", o.sprite, o.x, o.y);
                    let (x, y) = (x - cam.0, (y - cam.1 - 9).max(0));
                    Canvas::new(&mut img, (0, 0)).rect(
                        x,
                        y,
                        label.len() as i32 * 5 + 4,
                        11,
                        [9, 21, 33],
                    );
                    text(
                        &mut img,
                        font,
                        &label,
                        x + 2,
                        y + 5,
                        10,
                        [255, 224, 108],
                        false,
                    );
                }
            }
        }
        img
    }
}
struct Pen(sk::PathBuilder);
impl ttf_parser::OutlineBuilder for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, y)
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, y)
    }
    fn quad_to(&mut self, x: f32, y: f32, a: f32, b: f32) {
        self.0.quad_to(x, y, a, b)
    }
    fn curve_to(&mut self, x: f32, y: f32, a: f32, b: f32, u: f32, v: f32) {
        self.0.cubic_to(x, y, a, b, u, v)
    }
    fn close(&mut self) {
        self.0.close()
    }
}
fn text(
    p: &mut sk::Pixmap,
    face: &ttf_parser::Face,
    t: &str,
    x: i32,
    y: i32,
    size: u32,
    c: Col,
    center: bool,
) {
    let s = size as f32 / face.units_per_em() as f32;
    let mut paint = sk::Paint::default();
    paint.set_color_rgba8(c[0], c[1], c[2], 255);
    let advance = |c| {
        face.glyph_index(c)
            .and_then(|g| face.glyph_hor_advance(g))
            .unwrap_or(face.units_per_em() / 2) as f32
    };
    let width = t.chars().map(advance).sum::<f32>().max(1.);
    let s = s.min((if size == 23 { 450. } else { 380. }) / width);
    let mut dx = x as f32 - if center { width * s * 0.5 } else { 0. };
    for ch in t.chars() {
        if let Some(g) = face.glyph_index(ch) {
            let mut pen = Pen(sk::PathBuilder::new());
            face.outline_glyph(g, &mut pen);
            if let Some(path) = pen.0.finish() {
                p.fill_path(
                    &path,
                    &paint,
                    sk::FillRule::Winding,
                    sk::Transform::from_row(s, 0., 0., -s, dx, y as f32 + size as f32 * 0.32),
                    None,
                );
            }
        }
        dx += advance(ch) * s;
    }
}
// PIC 8 shows midfield before the TORE player starts, including its initial delay.
pub(super) fn midfield(venue: Venue, kits: Option<[Col; 12]>) -> sk::Pixmap {
    Renderer::at(kits, venue).background((276, 32), 0., None)
}

// One renderer per attack. Only the current four-times pixel surface is
// retained once the game has finished playing the original frames.
pub(crate) struct Playback {
    clip: Clip,
    motion: Motion,
    flow: Flow,
    celebration: Option<(u32, usize)>,
    renderer: Renderer,
    frame: usize,
    start: u32,
    duration: u16,
    drawn: Option<(usize, f32)>,
}
#[cfg(bmp_editor)]
include!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/scenes/renderer.rs"));

impl Playback {
    pub fn new(
        venue: Venue,
        scene: &Scene,
        goal: bool,
        kits: Option<[Col; 12]>,
        keepers: &[[Option<usize>; 2]],
    ) -> Self {
        let clip = Clip {
            scene: scene.clone(),
            keepers: if keepers.is_empty() {
                scene_kits::keeper_objects(scene)
            } else {
                keepers.to_vec()
            },
        };
        let motion = Motion::new(&clip, goal);
        let flow = Flow::new(&Movement::new(&clip, &motion, goal), &motion);
        Self {
            motion,
            flow,
            celebration: None,
            clip,
            renderer: Renderer::at(kits, venue),
            frame: 0,
            start: 0,
            duration: 0,
            drawn: None,
        }
    }

    /// Only the contact frame, never a tween, approach or follow-through.
    pub fn contact(&self, n: usize) -> Option<(bool, bool)> {
        let f = self.motion.frames.get(n)?;
        let m = f
            .men
            .iter()
            .find(|m| m.age == 0. && matches!(m.act, Action::Kick | Action::Header))?;
        let next = self.motion.frames.get(n + 1)?.ball;
        let speed = (next.p.0 - f.ball.p.0).abs() + (next.p.1 - f.ball.p.1).abs();
        Some((matches!(m.act, Action::Header), speed >= 40))
    }

    pub fn celebrate(&mut self, now: u32, side: u8) {
        if !self.motion.frames.is_empty() {
            self.celebration = Some((now, usize::from(side & 1)))
        }
    }
    pub fn set_frame(&mut self, n: usize, start: u32, ticks: u16) {
        self.frame = n;
        self.start = start;
        self.duration = ticks;
    }

    fn phase(&self, now: f64, smooth: bool) -> f32 {
        if !smooth || self.duration == 0 || self.frame + 1 >= self.motion.frames.len() {
            return 0.;
        }
        ((now - f64::from(self.start)) / f64::from(self.duration)).clamp(0., 1.) as f32
    }

    pub fn update(&mut self, now: f64, smooth: bool) -> Option<sk::Pixmap> {
        if let Some((start, side)) = self.celebration {
            let t = ((now - f64::from(start)) / 18.2065).clamp(0., 0.8) as f32;
            if self.drawn == Some((usize::MAX, t)) {
                return None;
            }
            self.drawn = Some((usize::MAX, t));
            return Some(self.flow.celebrate(
                &self.renderer,
                &self.clip,
                &self.motion,
                side,
                t,
                None,
            ));
        }
        let t = self.phase(now, smooth);
        if self.drawn == Some((self.frame, t)) || self.frame >= self.motion.frames.len() {
            return None;
        }
        self.drawn = Some((self.frame, t));
        Some(self.flow.draw(
            &self.renderer,
            &self.clip,
            &self.motion,
            self.frame,
            t,
            None,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bmp_formats::tore;
    use bmp_game::scene_gen::{self, Kind::*};

    #[test]
    fn supporter_blocks_are_local_and_replayable() {
        let scene = scene_gen::scene(Cross, true, 45817);
        let mut frames = Vec::new();
        for build in [8, 9] {
            let venue = Settings::parse(&format!("build={build}")).apply(Venue {
                derby: true,
                scoring_home: Some(true),
                ..Default::default()
            });
            let mut p = Playback::new(venue, &scene, true, None, &scene_kits::keeper_objects(&scene));
            p.set_frame(scene.frames.len() / 2, 100, tore::TICKS_NORMAL);
            let img = p.update(101., true).unwrap();
            #[cfg(not(bmp_editor))]
            if let Some(dir) = std::env::var_os("BMP_PIXEL009_QA") {
                let path = std::path::PathBuf::from(dir).join(format!("Build-00{build}.png"));
                let rgb: Vec<_> = img.data().chunks_exact(4).flat_map(|p| p[..3].iter().copied()).collect();
                crate::video::write_rgb_png(&path, 728, 384, &rgb).unwrap();
                // Same camera and timing for a side-by-side goal comparison.
                for i in 0..48 {
                    let shot = p.renderer.backdrop((276, 0), i as f32 * 0.5, Some((4, true, (1200,240))), None);
                    let strip: Vec<_> = shot.data().chunks_exact(4).take(728 * 144)
                        .flat_map(|p| p[..3].iter().copied()).collect();
                    crate::video::write_rgb_png(&path.with_file_name(format!("stand-{build}-{i}.png")), 728, 144, &strip).unwrap();
                }
            }
            frames.push(img);
        }
        assert_ne!(frames[0].data(), frames[1].data());
        let pitch = 126 * 728 * 4;
        assert_eq!(&frames[0].data()[pitch..], &frames[1].data()[pitch..]);

        for (fans, fill) in [(true,100), (false,100), (true,0)] {
            let r = Renderer::at(None, Venue { fans, fill, ..Default::default() });
            let draw = |side: Option<usize>| r.backdrop((276,0), 22., None, side.map(|s| (s, 8.)));
            let quiet = draw(None);
            for side in 0..2 {
                let img = draw(Some(side));
                assert_eq!(img.data(), draw(Some(side)).data());
                let mut changed = false;
                for (i,(a,b)) in img.data().iter().zip(quiet.data()).enumerate() {
                    if a != b {
                        assert_eq!((i/4%728)/364, side);
                        assert!(i < pitch);
                        changed = true;
                    }
                }
                assert_eq!(changed, fans && fill > 0);
            }
        }
    }

    #[test]
    fn generated_attacks_and_replays() {
        let kits = scene_kits::row_colours(6, 1).unwrap();
        for kind in [
            Solo,
            ThroughPass,
            Cross,
            Corner,
            FreeKick,
            LongShot,
            CutBack,
            Lob,
            Rebound,
            KeeperError,
        ] {
            for goal in [false, true] {
                for mirror in [false, true] {
                    let mut scene = scene_gen::scene(kind, goal, 45817);
                    tore::mirror_scene(&mut scene, mirror);
                    let keepers = scene_kits::keeper_objects(&scene);
                    let mut p = Playback::new(Venue::default(), &scene, goal, Some(kits), &keepers);
                    let last = scene.frames.len() - 1;
                    for n in 0..=last {
                        p.set_frame(n, 100, tore::TICKS_NORMAL);
                        assert_eq!(p.phase(101., false), 0.);
                        assert_eq!(p.phase(101., true), if n == last { 0. } else { 0.5 });
                        let img = p.update(101., true).unwrap();
                        assert_eq!((img.width(), img.height()), (728, 384));
                        assert!(p.update(101., true).is_none());
                    }
                    p.set_frame(last / 2, 200, tore::TICKS_REPLAY);
                    assert_eq!(p.phase(202.5, true), 0.5);
                    let original = p.update(200., true).unwrap();
                    assert!(p.update(202.5, true).is_some());
                    assert_eq!(original.data(), p.update(202.5, false).unwrap().data());
                }
            }
        }
    }
}
