//! Optional Pixel-HD 2.0 comparison. Artwork is on a four-times integer grid,
//! drawn directly with swatches. No filtering, GPU, source images or new TORE files.
mod atmosphere;
pub use atmosphere::{MatchContext, Weather};
mod figures;
mod finals;
pub(crate) mod motion;
pub mod movement;
pub mod qa;
mod seating;
mod stadium;
mod venue;
pub use venue::{Competition, Venue};
pub mod strict;
use super::{Clip, Col, scene_kits, sk};
pub use motion::Motion;
use motion::{Action, Man};

// First six available clips. Smaller TORE folders omit 58.T and 81.V.
pub const PILOT: [(&str, usize); 8] = [
    ("2.T", 34),
    ("2.TE", 29),
    ("2.VE", 33),
    ("32.V", 16),
    ("58.T", 37),
    ("81.V", 17),
    ("42.T", 28),
    ("43.V", 23),
];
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
    pub fn new(teams: Option<[usize; 2]>) -> Self {
        Self::at(teams, Venue::default())
    }
    pub fn at(teams: Option<[usize; 2]>, venue: Venue) -> Self {
        let kits = teams
            .and_then(|[h, a]| scene_kits::row_colours(h, a))
            .unwrap_or([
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
    pub(crate) fn overview(&self) -> sk::Pixmap {
        self.background((276, 0), 12., None)
    }
    pub fn set_venue(&mut self, venue: Venue) {
        self.seats = seating::Seats::new(venue);
        self.pitch = stadium::pitch(&self.kits, venue, &self.seats);
        self.venue = venue;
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
        stadium::crowd(
            &mut canvas,
            &self.seats,
            &self.kits,
            time,
            cheer
                .map(|(_, age)| age)
                .or_else(|| goal.map(|v| time - v.0 as f32)),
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
    pub fn draw(
        &self,
        c: &Clip,
        timeline: &Motion,
        n: usize,
        t: f32,
        debug: Option<&ttf_parser::Face>,
    ) -> sk::Pixmap {
        self.render(c, timeline, None, n, t, debug)
    }
    pub fn render(
        &self,
        c: &Clip,
        timeline: &Motion,
        movement: Option<&movement::Movement>,
        n: usize,
        t: f32,
        debug: Option<&ttf_parser::Face>,
    ) -> sk::Pixmap {
        let (s, rigs) = match movement {
            Some(m) => m.sample(timeline, n, t),
            None => (timeline.sample(c, n, t), [None; 27]),
        };
        self.paint_sample(c, timeline, n, t, debug, s, rigs, movement.is_some(), None)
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
                    super::text(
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
pub fn comparison(
    face: &ttf_parser::Face,
    old: &sk::Pixmap,
    new: &sk::Pixmap,
    name: &str,
    n: usize,
    titles: [&str; 2],
) -> sk::Pixmap {
    let mut img = sk::Pixmap::new(1492, 454).unwrap();
    img.fill(sk::Color::from_rgba8(10, 21, 39, 255));
    for (x, p, title, col) in [
        (12, old, titles[0], [187, 204, 220]),
        (752, new, titles[1], [255, 205, 100]),
    ] {
        super::text(&mut img, face, title, x, 29, 25, col, false);
        super::text(
            &mut img,
            face,
            &format!("{name}    /    Bild {:03}", n + 1),
            x + 496,
            29,
            19,
            [155, 180, 205],
            false,
        );
        let w = (384 * p.width() / p.height()).min(728) as usize;
        super::render::fit(
            &mut img,
            x as usize + (728 - w) / 2,
            54,
            p,
            w,
            384,
            p.width() > 728 || w != 728,
        );
    }
    img
}
