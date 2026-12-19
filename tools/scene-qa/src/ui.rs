use super::*;
mod titles;
use sdl2::{
    event::Event, keyboard::Keycode as Key, mouse::MouseButton, pixels::PixelFormatEnum,
    rect::Rect, video::FullscreenType,
};
const GOLD: Col = [255, 205, 100];
const ICE: Col = [227, 238, 251];
const PALE: Col = [154, 181, 212];
const NAVY: Col = [9, 20, 37];
const PANEL: Col = [22, 43, 70];
const SPEED: [f64; 5] = [0.25, 0.5, 1., 2., 4.];
const FILTER: [&str; 4] = ["Alle Szenen", "Nur Tore", "Nur Chancen", "Testauswahl"];
const MODES: [&str; 3] = ["3 Ansichten", "2 Ansichten", "Einzelansicht"];
const LOOP: [&str; 3] = ["Schleife", "Automatik", "Einmal"];

const CURRENT: usize = 5;
const STYLE_MENU: usize = 4;
const STYLE_ORDER: [usize; 3] = [0, CURRENT, PREVIOUS];
// Keep on-disk identifiers stable. Removed styles 1..=3 cannot alias new styles.
const SAVED: [usize; 7] = [0, 5, 6, 7, 4, 8, 9];

fn decode(v: usize) -> Option<usize> {
    SAVED
        .iter()
        .position(|&id| id == v)
        .filter(|i| STYLE_ORDER.contains(i))
}

#[derive(Copy, Clone, PartialEq)]
enum Cmd {
    Title(titles::Control),
    Swap,
    Preset(usize),

    Quarter(i32),
    Contact,
    Cinema,
    Camera,
    Light,
    Quality,
    Photo,
    Filter,
    None,
    Open(usize),
    Pick(usize),
    Prev,
    Next,
    Random,
    Mirror,
    Kits,
    Capacity,
    Condition,
    Competition,
    Overview,
    Final,
    Atmos(u8),
    View,
    Loop,
    Play,
    Back,
    Step,
    Restart,
    Speed,
    Smooth,
    Jubel,
    ShowJubel,
    Debug,
    Save,
    Full,
    Select(usize),
    Seek,
    Replay,
    Page(i32),
    Folder,
}

struct Pixel {
    renderer: pixel2::Renderer,
    motion: std::cell::OnceCell<pixel2::Motion>,
    strict: std::cell::OnceCell<pixel2::strict::Strict>,
    movement: std::cell::OnceCell<pixel2::movement::Movement>,
    flow: std::cell::OnceCell<pixel2::movement::flow::Flow>,
}
struct State {
    clean_title: bool,
    title: Option<pixel2::movement::flow::title::Show>,
    pixel: std::cell::OnceCell<Pixel>,
    previous: std::cell::OnceCell<Previous>,
    venue: pixel2::Venue,
    engine: std::cell::RefCell<broadcast::Engine>,
    motion: broadcast::Motion,
    photo: bool,
    cinema: bool,
    list: Vec<Item>,
    idx: usize,
    filter: usize,
    clubs: Vec<(usize, String)>,
    home: usize,
    away: usize,
    kits: bool,
    mirrored: bool,
    active: usize,
    other: usize,
    mode: usize,
    repeat: usize,
    speed: usize,
    smooth: bool,
    smooth3: bool,
    overview: bool,
    jubel: bool,
    debug: bool,
    playing: bool,
    pass: u8,
    at: f64,
    clip: Clip,
    menu: usize,
    offset: usize,
    drag: bool,
    status: String,
    fps: usize,
    dir: PathBuf,
    st: Stage,
    qa: pixel2::strict::qa::Report,
    snapshot: bool,
    full: bool,
}
impl State {
    fn new(dir: PathBuf, list: Vec<Item>, qa: pixel2::strict::qa::Report) -> Self {
        let rows: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("../../../docs/mod2026/data/kits.json"))
                .unwrap();
        let clubs = rows
            .iter()
            .enumerate()
            .filter(|(i, _)| scene_kits::row_colours(*i, *i).is_some())
            .map(|(i, c)| (i, c["name"].as_str().unwrap_or("?").to_owned()))
            .collect();
        let st = Stage::load(&dir, None).unwrap();
        let clip = Clip::new(list[0].scene.clone(), false);
        let mut a = Self {
            clean_title: false,
            title: None,
            pixel: Default::default(),
            previous: Default::default(),
            venue: Default::default(),
            engine: std::cell::RefCell::new(broadcast::Engine::new()),
            motion: broadcast::Motion::from(&clip, list[0].name.contains(".T")),
            photo: false,
            cinema: false,
            list,
            idx: 0,
            filter: 0,
            clubs,
            home: 0,
            away: 1,
            kits: true,
            mirrored: false,
            active: CURRENT,
            other: 0,
            mode: 1,
            repeat: 0,
            speed: 2,
            smooth: false,
            smooth3: true,
            overview: false,
            jubel: true,
            debug: false,
            playing: true,
            pass: 0,
            at: 0.,
            clip,
            menu: 0,
            offset: 0,
            drag: false,
            status: String::new(),
            fps: 0,
            dir,
            st,
            qa,
            snapshot: false,
            full: false,
        };
        a.read_settings(&fs::read_to_string("Einstellungen.ini").unwrap_or_default());
        a.dress();
        a
    }
    fn read_settings(&mut self, ini: &str) {
        for l in ini.lines() {
            if let Some((key, value)) = l.split_once('=') {
                let v = value.parse::<usize>().unwrap_or(0);
                match key {
                    "jubel" => self.jubel = v != 0,
                    "wetter" => {
                        self.venue.weather =
                            pixel2::Weather::ALL.get(v).copied().unwrap_or_default()
                    }
                    "publikum" => self.venue.fill = v.min(100) as u8,
                    "licht" => {
                        self.venue.lights = match v {
                            1 => Some(true),
                            2 => Some(false),
                            _ => None,
                        }
                    }
                    "effekte" => {
                        self.venue.staff = v & 1 != 0;
                        self.venue.fans = v & 2 != 0;
                        self.venue.effects = v & 4 != 0;
                        self.venue.branding = v & 8 != 0;
                        self.venue.derby = v & 16 != 0;
                        self.venue.final_match = v & 32 != 0;
                    }
                    "stadion" => self.venue.size = v.min(3),
                    "zustand" => self.venue.condition = v.min(2),
                    "international" | "wettbewerb" => {
                        self.venue.competition = pixel2::Competition::ALL
                            .get(v)
                            .copied()
                            .unwrap_or(pixel2::Competition::Liga)
                    }
                    "heim" => self.home = v.min(self.clubs.len() - 1),
                    "gast" => self.away = v.min(self.clubs.len() - 1),
                    "trikots" => self.kits = v == 1,
                    "stil" => self.active = decode(v).unwrap_or(CURRENT),
                    "modus" => self.mode = v % 3,
                    "zweiter" => self.other = decode(v).unwrap_or(0),

                    _ => (),
                }
            }
        }
        if self.active == self.other {
            self.other = if self.active == 0 { CURRENT } else { 0 };
        }
        self.smooth = self.advanced();
    }
    fn save(&self) {
        let _ = fs::write("Einstellungen.ini", self.settings());
    }
    fn settings(&self) -> String {
        let mut ini = format!(
            "daten={}\nheim={}\ngast={}\ntrikots={}\nstil={}\nmodus={}\nzweiter={}\n",
            self.dir.display(),
            self.home,
            self.away,
            self.kits as u8,
            SAVED[self.active],
            self.mode,
            SAVED[self.other]
        );
        ini.push_str(&format!(
            "stadion={}\nzustand={}\nwettbewerb={}\n",
            self.venue.size, self.venue.condition, self.venue.competition as u8
        ));
        let v = self.venue;
        ini.push_str(&format!("jubel={}\n", self.jubel as u8));
        let flags = v.staff as u8
            + 2 * v.fans as u8
            + 4 * v.effects as u8
            + 8 * v.branding as u8
            + 16 * v.derby as u8
            + 32 * v.final_match as u8;
        ini.push_str(&format!(
            "wetter={}\npublikum={}\nlicht={}\neffekte={}\n",
            v.weather as u8,
            v.fill,
            match v.lights {
                None => 0,
                Some(true) => 1,
                Some(false) => 2,
            },
            flags
        ));

        ini
    }
    fn dress(&mut self) {
        let teams = self
            .kits
            .then_some([self.clubs[self.home].0, self.clubs[self.away].0]);
        self.st = Stage::load(&self.dir, teams).unwrap();
        self.update_pixel();
    }
    fn subset(&self) -> Vec<usize> {
        if self.filter == 3 {
            return pixel2::PILOT
                .iter()
                .filter_map(|&(name, _)| self.list.iter().position(|v| v.name == name))
                .take(6)
                .collect();
        }
        self.list
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                self.filter == 0 || r.name.contains(if self.filter == 1 { ".T" } else { ".V" })
            })
            .map(|(k, _)| k)
            .collect()
    }
    fn change(&mut self, k: usize) {
        self.idx = k;
        self.clip = Clip::new(self.list[k].scene.clone(), self.mirrored);
        self.motion = broadcast::Motion::from(&self.clip, self.list[self.idx].name.contains(".T"));
        self.update_pixel();
        self.at = 0.;
        self.pass = 0;
    }
    fn update_pixel(&mut self) {
        self.pixel.take();
        self.previous.take();
    }
    // Rendering resources belong to the clip, not to the comparison
    // preset. Swapping the two columns never resets the scene or clock.
    fn pixel(&self) -> &Pixel {
        self.pixel.get_or_init(|| {
            let teams = self
                .kits
                .then_some([self.clubs[self.home].0, self.clubs[self.away].0]);
            Pixel {
                renderer: pixel2::Renderer::at(teams, self.venue),
                motion: Default::default(),
                strict: Default::default(),
                movement: Default::default(),
                flow: Default::default(),
            }
        })
    }
    fn movement(&self) -> &pixel2::movement::Movement {
        let p = self.pixel();
        p.movement.get_or_init(|| {
            pixel2::movement::Movement::new(
                &self.clip,
                self.old_motion(),
                self.list[self.idx].name.contains(".T"),
            )
        })
    }
    fn pair(&self) -> [usize; 2] {
        [self.other, self.active]
    }
    fn split(&self) -> bool {
        self.mode == 1
    }
    fn uses(&self, style: usize) -> bool {
        if self.mode == 1 {
            self.pair().contains(&style)
        } else if self.mode == 0 {
            GRID.contains(&style)
        } else {
            self.active == style
        }
    }

    fn is_current(&self) -> bool {
        self.uses(CURRENT)
    }
    fn flow(&self) -> &pixel2::movement::flow::Flow {
        self.pixel()
            .flow
            .get_or_init(|| pixel2::movement::flow::Flow::new(self.movement(), self.old_motion()))
    }
    fn advanced(&self) -> bool {
        self.uses(PREVIOUS) || self.is_current()
    }
    fn has_pixel(&self) -> bool {
        self.advanced()
    }
    fn strict(&self) -> &pixel2::strict::Strict {
        self.pixel()
            .strict
            .get_or_init(|| pixel2::strict::Strict::new(&self.clip))
    }
    fn old_motion(&self) -> &pixel2::Motion {
        self.pixel().motion.get_or_init(|| {
            pixel2::Motion::new(&self.clip, self.list[self.idx].name.contains(".T"))
        })
    }
    fn contact(&self, i: usize) -> Option<&'static str> {
        if self.has_pixel() {
            self.flow().contacts[i]
        } else {
            None
        }
    }
    fn set_pair(&mut self, pair: [usize; 2]) {
        if !self.advanced() {
            self.smooth = true;
        }
        [self.other, self.active] = pair;
    }
    fn choose_style(&mut self, side: usize, style: usize) {
        let mut pair = self.pair();
        if style == pair[1 - side] {
            pair.swap(0, 1)
        } else {
            pair[side] = style
        }
        self.set_pair(pair);
    }

    fn style_image(&self, style: usize, face: &ttf_parser::Face) -> sk::Pixmap {
        let (n, t) = self.pos();
        let debug = self.debug.then_some(face);
        match style {
            CURRENT if self.overview => self.pixel().renderer.overview(),
            PREVIOUS if self.overview => self
                .previous
                .get_or_init(|| Previous::new(self))
                .renderer
                .overview(),
            PREVIOUS | CURRENT if self.strict().fallback(n) => {
                resize(&self.clip.classic(&self.st, n, None), 728, 384, false)
            }
            PREVIOUS => {
                let p = self.previous.get_or_init(|| Previous::new(self));
                if let Some(age) = self.jubel_age() {
                    p.flow.celebrate(
                        &p.renderer,
                        &self.clip,
                        &p.motion,
                        self.mirrored as usize,
                        age,
                        debug,
                    )
                } else {
                    p.flow.draw(&p.renderer, &self.clip, &p.motion, n, t, debug)
                }
            }
            CURRENT if self.jubel_age().is_some() => self.flow().celebrate(
                &self.pixel().renderer,
                &self.clip,
                self.old_motion(),
                self.mirrored as usize,
                self.jubel_age().unwrap(),
                debug,
            ),
            CURRENT => self.flow().draw(
                &self.pixel().renderer,
                &self.clip,
                self.old_motion(),
                n,
                t,
                debug,
            ),

            _ => self.clip.classic(&self.st, n, debug),
        }
    }
    fn side_image(&self, right: bool, face: &ttf_parser::Face) -> sk::Pixmap {
        self.style_image(self.pair()[usize::from(right)], face)
    }
    fn advance(&mut self, d: i32) {
        let list = self.subset();
        let j = list.iter().position(|k| *k == self.idx).unwrap_or(0) as i32;
        self.change(list[(j + d).rem_euclid(list.len() as i32) as usize]);
    }
    fn last(&self) -> usize {
        self.clip.scene.frames.len() - 1
    }
    fn rate(&self) -> tore::Playback {
        tore::playback(&self.clip.scene, self.pass)
    }
    fn end(&self) -> f64 {
        let r = self.rate();
        (self.last() + 1 - r.first_frame as usize) as f64 * r.ticks_per_frame as f64
            + r.first_frame_hold as f64
    }
    fn can_cheer(&self) -> bool {
        self.jubel
            && self.advanced()
            && self.list[self.idx].name.contains(".T")
            && !self.strict().fallback(self.last())
    }
    fn jubel_age(&self) -> Option<f32> {
        let ticks = self.at - self.end();
        (ticks >= 0. && self.can_cheer()).then_some((ticks / 18.2065).min(0.8) as f32)
    }
    fn tick(&mut self, dt: f64) {
        if let Some(s) = &mut self.title {
            s.tick(dt as f32);
            return;
        }
        if self.overview || !self.playing || self.menu != 0 || self.drag {
            return;
        }
        self.at += dt * 18.2065 * SPEED[self.speed];
        let end = self.end()
            + if self.at >= self.end() && self.can_cheer() {
                0.8 * 18.2065
            } else {
                0.
            };
        if self.at >= end {
            let extra = self.at - end;
            if self.repeat == 2 {
                self.playing = false;
                self.at = end - 0.0001;
            } else {
                if self.repeat == 1 {
                    self.advance(1)
                }
                self.at = extra;
            }
        }
    }
    fn pos(&self) -> (usize, f32) {
        if self.at >= self.end() {
            return (self.last(), 0.);
        }
        let r = self.rate();
        let v = ((self.at - r.first_frame_hold as f64) / r.ticks_per_frame as f64).max(0.)
            + r.first_frame as f64;
        (
            (v as usize).min(self.last()),
            if self.smoothing() {
                v.fract() as f32
            } else {
                0.
            },
        )
    }
    fn seek(&mut self, n: usize) {
        self.overview = false;
        self.pass = 0;
        self.at = if n == 0 {
            0.
        } else {
            self.rate().first_frame_hold as f64
                + self.rate().ticks_per_frame as f64 * n.min(self.last()) as f64
        };
        self.playing = false;
    }
    fn options(&self) -> Vec<usize> {
        if self.menu >= STYLE_MENU {
            STYLE_ORDER.to_vec()
        } else if self.menu == 1 {
            self.subset()
        } else {
            (0..self.clubs.len()).collect()
        }
    }
    fn page(&mut self, delta: i32) {
        let n = self.options().len();
        self.offset = (self.offset as i32 + delta).clamp(0, n.saturating_sub(12) as i32) as usize;
    }
    fn command(&mut self, c: Cmd) {
        if self.title.is_some() {
            self.title_input(c);
            return;
        }
        let (frame, _) = self.pos();
        self.status.clear();
        if matches!(c, Cmd::ShowJubel | Cmd::Replay | Cmd::Restart | Cmd::Seek) {
            self.overview = false;
        }
        match c {
            Cmd::Title(control) => self.title_cmd(control),
            Cmd::Overview => self.overview = !self.overview,
            Cmd::Play if self.overview => {
                self.overview = false;
                self.playing = true;
            }
            Cmd::Preset(left) => {
                self.mode = 1;
                self.set_pair([left, CURRENT]);
            }
            Cmd::Swap => {
                if self.split() {
                    let [left, right] = self.pair();
                    self.set_pair([right, left]);
                }
            }

            Cmd::Quarter(direction) => {
                let (n, t) = self.pos();
                let offset = (4 * n as i32 + (4. * t).round() as i32 + direction)
                    .clamp(0, 4 * self.last() as i32);
                self.seek((offset / 4) as usize);
                self.smooth = true;
                if offset % 4 != 0 {
                    if offset < 4 {
                        self.at = self.rate().first_frame_hold as f64
                    }
                    self.at += (offset % 4) as f64 * self.rate().ticks_per_frame as f64 / 4.;
                }
                self.status = format!("Bild {}  +  {}/4", offset / 4 + 1, offset % 4);
            }
            Cmd::Contact => {
                if self.has_pixel() {
                    let next = (frame + 1..=self.last())
                        .chain(0..=frame)
                        .find_map(|i| self.contact(i).map(|kind| (i, kind)));
                    if let Some((i, kind)) = next {
                        self.seek(i);
                        self.status = format!("{kind}  ·  Bild {}    C  Weiter", i + 1);
                    } else {
                        self.status = "Kein Ballkontakt erkannt".into();
                    }
                }
            }
            Cmd::Camera => {
                let e = self.engine.get_mut();
                e.camera = (e.camera + 1) % 4;
            }
            Cmd::Light => {
                let e = self.engine.get_mut();
                e.light = (e.light + 1) % 3;
            }
            Cmd::Quality => {
                let e = self.engine.get_mut();
                e.quality = (e.quality + 1) % 3;
            }
            Cmd::Cinema => self.cinema = !self.cinema,
            Cmd::Photo => {
                self.photo = true;
                self.snapshot = true;
            }
            Cmd::Open(m) => {
                self.menu = m;
                let cur = match m {
                    1 => self.idx,
                    2 => self.home,
                    _ if m >= STYLE_MENU => self.pair()[m - STYLE_MENU],
                    _ => self.away,
                };
                self.offset = self
                    .options()
                    .iter()
                    .position(|i| *i == cur)
                    .unwrap_or(0)
                    .saturating_sub(5);
                self.page(0);
            }
            Cmd::Pick(i) => {
                if self.menu >= STYLE_MENU {
                    self.choose_style(self.menu - STYLE_MENU, i);
                } else if self.menu == 1 {
                    self.change(i)
                } else {
                    if self.menu == 2 {
                        self.home = i
                    } else {
                        self.away = i
                    }
                    self.kits = true;
                    self.dress()
                }
                self.menu = 0;
            }
            Cmd::Page(d) => self.page(d),
            Cmd::Prev => self.advance(-1),
            Cmd::Next => self.advance(1),
            Cmd::Random => {
                let n = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .subsec_nanos();
                self.advance(
                    1 + (n as usize % self.subset().len().saturating_sub(1).max(1)) as i32,
                );
            }
            Cmd::Mirror => {
                self.mirrored = !self.mirrored;
                self.clip = Clip::new(self.list[self.idx].scene.clone(), self.mirrored);
                self.motion =
                    broadcast::Motion::from(&self.clip, self.list[self.idx].name.contains(".T"));
                self.update_pixel();
            }
            Cmd::Final => {
                use pixel2::Competition::*;
                let v = &mut self.venue;
                v.derby = false;
                v.competition = if !v.final_match {
                    if v.competition == Liga {
                        Dfb
                    } else {
                        v.competition
                    }
                } else {
                    match v.competition {
                        Liga => Dfb,
                        Dfb => Champions,
                        Champions => Europa,
                        Europa => Conference,
                        Conference => Dfb,
                    }
                };
                v.final_match = true;
                self.update_pixel();
            }
            Cmd::Atmos(i) => {
                let v = &mut self.venue;
                match i {
                    0 => v.weather = pixel2::Weather::ALL[(v.weather as usize + 1) % 5],
                    1 => {
                        v.fill = if v.fill >= 100 {
                            0
                        } else {
                            (v.fill / 25 + 1) * 25
                        }
                    }
                    2 => {
                        v.lights = match v.lights {
                            None => Some(true),
                            Some(true) => Some(false),
                            Some(false) => None,
                        }
                    }
                    3 => {
                        (v.derby, v.final_match) = match (v.derby, v.final_match) {
                            (false, false) => (true, false),
                            (true, false) => {
                                if v.competition == pixel2::Competition::Liga {
                                    v.competition = pixel2::Competition::Dfb;
                                }
                                (false, true)
                            }
                            _ => (false, false),
                        }
                    }
                    4 => v.fans = !v.fans,
                    5 => v.staff = !v.staff,
                    6 => v.effects = !v.effects,
                    _ => v.branding = !v.branding,
                }
                if let Some(pixel) = self.pixel.get_mut() {
                    pixel.renderer.set_venue(*v);
                }
                self.previous.take();
            }
            option @ (Cmd::Capacity | Cmd::Condition | Cmd::Competition) => {
                match option {
                    Cmd::Capacity => self.venue.size = (self.venue.size + 1) % 4,
                    Cmd::Condition => self.venue.condition = (self.venue.condition + 1) % 3,
                    _ => {
                        self.venue.competition =
                            pixel2::Competition::ALL[(self.venue.competition as usize + 1)
                                % pixel2::Competition::ALL.len()];
                        if self.venue.competition == pixel2::Competition::Liga {
                            self.venue.final_match = false;
                        }
                    }
                }
                self.previous.take();
                if let Some(pixel) = self.pixel.get_mut() {
                    pixel.renderer.set_venue(self.venue);
                }
            }
            Cmd::Kits => {
                self.kits = !self.kits;
                self.dress()
            }
            Cmd::View => self.mode = (self.mode + 1) % 3,
            Cmd::Loop => self.repeat = (self.repeat + 1) % 3,
            Cmd::Play => self.playing = !self.playing,
            Cmd::Back => self.seek(frame.saturating_sub(1)),
            Cmd::Step => self.seek(frame + 1),
            Cmd::Restart => {
                self.at = 0.;
                self.playing = true;
                self.pass = 0;
            }
            Cmd::Replay => {
                self.at = 0.;
                self.pass = (self.pass + 1) % 3;
                self.playing = true
            }
            Cmd::Smooth => {
                if self.uses(4) && !self.has_pixel() {
                    self.smooth3 = !self.smooth3
                } else {
                    self.smooth = !self.smooth
                }
            }
            Cmd::Speed => self.speed = (self.speed + 1) % 5,
            Cmd::Jubel => {
                if self.jubel_age().is_some() {
                    self.at = self.end() - 0.0001;
                }
                self.jubel = !self.jubel;
            }
            Cmd::ShowJubel => {
                if let Some(i) = (0..self.list.len())
                    .map(|d| (self.idx + d) % self.list.len())
                    .find(|&i| self.list[i].name.contains(".T"))
                {
                    if !self.subset().contains(&i) {
                        self.filter = 0;
                    }
                    if i != self.idx {
                        self.change(i);
                    }
                    if !self.advanced() {
                        self.command(Cmd::Preset(PREVIOUS));
                    }
                    self.jubel = true;
                    self.pass = 0;
                    self.at = self.end();
                    self.playing = true;
                }
            }
            Cmd::Debug => self.debug = !self.debug,
            Cmd::Save => self.snapshot = true,
            Cmd::Full => self.full = !self.full,
            Cmd::Select(k) => {
                if self.mode != 1 {
                    self.mode = 2;
                }
                self.choose_style(1, k);
            }
            Cmd::Seek => self.drag = true,
            Cmd::Folder => {
                if let Some(path) = choose() {
                    if valid(&path) {
                        let (items, qa) = library(&path, false, false);
                        self.qa = qa;
                        self.dir = path;
                        self.list = items;
                        self.filter = 0;
                        self.change(0);
                        self.dress();
                        self.save()
                    } else {
                        self.status = "Ungültiger Datenordner".into()
                    }
                }
            }
            Cmd::None => self.menu = 0,
            Cmd::Filter => {
                self.filter = (self.filter + 1) % 4;
                let sub = self.subset();
                if sub.is_empty() {
                    self.filter = 0;
                } else if !sub.contains(&self.idx) {
                    self.change(sub[0]);
                }
            }
        }
        if !self.advanced() {
            self.overview = false;
        }
        // Changing to a pair without the current build must not carry
        // elapsed post-roll time into the next clip.
        if self.at >= self.end() && !self.can_cheer() {
            self.at = self.end() - 0.0001;
        }
    }
    fn smoothing(&self) -> bool {
        if self.uses(4) && !self.has_pixel() {
            self.smooth3
        } else {
            self.smooth
        }
    }
    fn has3d(&self) -> bool {
        false
    }
    fn image3d(&self, face: &ttf_parser::Face, photo: bool) -> sk::Pixmap {
        let (n, t) = self.pos();
        let teams = self
            .kits
            .then_some([self.clubs[self.home].0, self.clubs[self.away].0]);
        let mut e = self.engine.borrow_mut();
        let w = if photo {
            7680
        } else {
            broadcast::WIDTH[e.quality]
        };
        let p = e.render(face, &self.motion, n, t, teams, w);
        if photo {
            resize(&p, 3840, 2160, true)
        } else {
            p
        }
    }
    fn snapshots(&self, face: &ttf_parser::Face) -> Result<(), String> {
        let (n, _) = self.pos();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis();
        if let Some(s) = &self.title {
            return self
                .title_frame(face)
                .save_png(format!("Screenshots/Titel-{}-{now}.png", s.id + 1))
                .map_err(|e| e.to_string());
        }
        let base = format!(
            "Screenshots/{}-F{:03}-{now}",
            self.list[self.idx].name,
            n + 1
        );
        if !self.photo && (self.mode == 1) {
            let pair = self.pair();
            let left = self.side_image(false, face);
            let right = self.side_image(true, face);
            for (p, style) in [&left, &right].into_iter().zip(pair) {
                let name = NAMES[style].replace(' ', "-");
                let path = format!("{base}-{name}.png");
                if style == 4 {
                    p.save_png(path)
                } else {
                    resize(p, 2184, 1152, false).save_png(path)
                }
                .map_err(|e| e.to_string())?;
            }
            return pixel2::comparison(
                face,
                &left,
                &right,
                &self.list[self.idx].name,
                n,
                pair.map(|i| NAMES[i]),
            )
            .save_png(format!("{base}-Pixelvergleich.png"))
            .map_err(|e| e.to_string());
        }
        if self.mode == 2 && !self.has3d() && !self.photo {
            return self
                .style_image(self.active, face)
                .save_png(format!("{base}-{}.png", NAMES[self.active]))
                .map_err(|e| e.to_string());
        }
        if self.photo || self.has3d() {
            let p = self.image3d(face, self.photo);
            let e = self.engine.borrow();
            return p
                .save_png(format!(
                    "{base}-3D-{}-{}-{}p.png",
                    broadcast::CAMS[e.camera],
                    broadcast::LIGHTS[e.light],
                    p.height()
                ))
                .map_err(|e| e.to_string());
        }
        let frames: Vec<_> = GRID
            .into_iter()
            .map(|i| self.style_image(i, face))
            .collect();
        for (i, p) in frames.iter().enumerate() {
            let target = format!("{base}-{}.png", NAMES[GRID[i]]);
            if GRID[i] == 0 {
                resize(p, 2184, 1152, false).save_png(target)
            } else {
                p.save_png(target)
            }
            .map_err(|e| e.to_string())?;
        }
        compare(&frames, face, 3840, 800)
            .save_png(format!("{base}-Vergleich.png"))
            .map_err(|e| e.to_string())
    }
}
struct Ui<'a> {
    p: sk::Pixmap,
    f: &'a ttf_parser::Face<'a>,
    hit: Vec<(Rect, Cmd)>,
    z: f32,
    mouse: (i32, i32),
    bar: Rect,
}
impl<'a> Ui<'a> {
    fn rect(&mut self, r: Rect, c: Col) {
        let mut ink = sk::Paint::default();
        ink.set_color_rgba8(c[0], c[1], c[2], 255);
        self.p.fill_rect(
            sk::Rect::from_xywh(
                r.x() as f32,
                r.y() as f32,
                r.width() as f32,
                r.height() as f32,
            )
            .unwrap(),
            &ink,
            sk::Transform::identity(),
            None,
        );
    }
    fn label(&mut self, s: &str, x: i32, y: i32, size: i32, c: Col, center: bool) {
        text(
            &mut self.p,
            self.f,
            s,
            x,
            y,
            (size as f32 * self.z) as u32,
            c,
            center,
        )
    }
    fn button(&mut self, r: Rect, s: &str, cmd: Cmd, active: bool) {
        self.hit.push((r, cmd));
        let over = r.contains_point(self.mouse);
        let bg = if active {
            GOLD
        } else if over {
            [51, 83, 121]
        } else {
            PANEL
        };
        self.rect(r, bg);
        let size =
            (((r.width() - 6) as f32 * 2. / (s.chars().count() as f32 * self.z)) as i32).min(18);
        self.label(
            s,
            r.center().x(),
            r.center().y(),
            size,
            if active { NAVY } else { ICE },
            true,
        )
    }
    fn row(&mut self, y: i32, buttons: &[(&str, Cmd, i32, bool)]) {
        let n = buttons.len() as i32;
        let gap = (7. * self.z) as i32;
        let pad = (22. * self.z) as i32;
        let space = self.p.width() as i32 - 2 * pad - gap * (n - 1);
        let tot: i32 = buttons.iter().map(|b| b.2).sum();
        let mut offset = 0;
        for (i, &(s, c, units, on)) in buttons.iter().enumerate() {
            let l = space * offset / tot;
            offset += units;
            let r = space * offset / tot;
            self.button(
                Rect::new(
                    pad + l + i as i32 * gap,
                    y,
                    (r - l) as u32,
                    (36. * self.z) as u32,
                ),
                s,
                c,
                on,
            );
        }
    }
    fn screen(&mut self, a: &State) {
        let (w, h) = (self.p.width() as i32, self.p.height() as i32);
        let z = self.z;
        let u = |n: i32| (n as f32 * z).round() as i32;
        let pad = u(22);
        let (n, t) = a.pos();
        self.hit.clear();
        self.p.fill(sk::Color::from_rgba8(8, 18, 33, 255));
        if let Some(s) = &a.title {
            self.titles(a, s);
            return;
        }
        if a.cinema && a.has3d() && a.menu == 0 {
            let frame = a.image3d(self.f, false);
            let fw = w.min(h * 16 / 9);
            let fh = fw * 9 / 16;
            render::fit(
                &mut self.p,
                ((w - fw) / 2) as usize,
                ((h - fh) / 2) as usize,
                &frame,
                fw as usize,
                fh as usize,
                true,
            );
            return;
        }
        self.rect(Rect::new(pad, u(16), u(50) as u32, u(29) as u32), GOLD);
        self.label("BMP", pad + u(25), u(30), 22, NAVY, true);
        self.label(
            if a.split() {
                "VERGLEICH"
            } else {
                "SZENENLABOR"
            },
            pad + u(64),
            u(30),
            26,
            ICE,
            false,
        );
        let item = &a.list[a.idx];
        let event = if item.name.contains(".T") {
            "TOR"
        } else {
            "CHANCE"
        };
        let (index, total) = if a.filter != 0 {
            let list = a.subset();
            (
                list.iter().position(|&i| i == a.idx).unwrap_or(0) + 1,
                list.len(),
            )
        } else {
            (a.idx + 1, a.list.len())
        };
        self.label(
            &format!("{}  /  {}    ·    {}   {}", index, total, event, item.name),
            w / 2,
            u(30),
            21,
            GOLD,
            true,
        );
        let label = if a.overview {
            "Tribüne   ·   B zurück   A Auslastung".into()
        } else if !a.qa.ok() {
            format!("{} · Prüfbericht beachten", a.qa.label())
        } else if !a.status.is_empty() {
            a.status.clone()
        } else if a.has_pixel() && a.strict().fallback(n) {
            "Classic · unbekannte Bilddaten".into()
        } else if a.is_current() && a.debug {
            "Gold Standfuß · Rot Kontakt".into()
        } else if a.is_current() {
            format!("{}   ·   B Tribüne   H Jubel   F Finale", a.qa.label())
        } else if a.split() {
            if a.has_pixel() {
                "C Kontakt    X Tauschen    V Ansicht".into()
            } else {
                "X Tauschen    V Ansicht    F11 Vollbild".into()
            }
        } else if a.debug {
            let f = &a.clip.scene.frames[n];
            format!("{} FPS   KAMERA {},{}", a.fps, f.camera_x, f.camera_y)
        } else if a.has_pixel() {
            "C Kontakt  I Posen  V Ansicht".into()
        } else {
            "TAB  Stil    V  Ansicht    F11  Vollbild".into()
        };
        self.label(&label, w - pad - u(193), u(30), 17, PALE, true);
        self.row(
            u(58),
            &[
                ("<", Cmd::Prev, 35, false),
                (&format!("Szene {} v", item.name), Cmd::Open(1), 122, false),
                (">", Cmd::Next, 35, false),
                (FILTER[a.filter], Cmd::Filter, 133, a.filter != 0),
                ("Zufall", Cmd::Random, 85, false),
                (
                    &format!("H  {}", a.clubs[a.home].1),
                    Cmd::Open(2),
                    218,
                    false,
                ),
                (
                    &format!("A  {}", a.clubs[a.away].1),
                    Cmd::Open(3),
                    218,
                    false,
                ),
                (
                    if a.kits {
                        "Vereinsfarben"
                    } else {
                        "Originalfarben"
                    },
                    Cmd::Kits,
                    149,
                    false,
                ),
                (
                    if a.mirrored { "Auswärts" } else { "Heim" },
                    Cmd::Mirror,
                    101,
                    a.mirrored,
                ),
                ("Daten ...", Cmd::Folder, 106, false),
            ],
        );
        let mode = a.mode;
        let cols = [3, 2, 1][mode];
        let rows = 1;
        let gap = u(14);
        let top = if a.has_pixel() {
            let v = a.venue;
            self.row(
                u(101),
                &[
                    (
                        if a.is_current() && v.arena().is_some() {
                            v.arena().unwrap()
                        } else {
                            [
                                "G  Stadion bis 14.000",
                                "G  Stadion 14.001 - 34.000",
                                "G  Stadion 34.001 - 54.000",
                                "G  Stadion ab 54.001",
                            ][v.size]
                        },
                        if a.is_current() && v.arena().is_some() {
                            Cmd::Final
                        } else {
                            Cmd::Capacity
                        },
                        410,
                        false,
                    ),
                    (
                        [
                            "Z  Zustand: marode",
                            "Z  Zustand: gebraucht",
                            "Z  Zustand: neu",
                        ][v.condition],
                        Cmd::Condition,
                        325,
                        false,
                    ),
                    (
                        &format!(
                            "E  {}  /  {}",
                            v.competition.title(),
                            if v.night() { "Flutlicht" } else { "Tag" }
                        ),
                        Cmd::Competition,
                        410,
                        v.night(),
                    ),
                ],
            );
            self.row(
                u(144),
                &[
                    (
                        &format!("T  {}", v.weather.label()),
                        Cmd::Atmos(0),
                        151,
                        v.weather != pixel2::Weather::Clear,
                    ),
                    (&format!("A  {} %", v.fill), Cmd::Atmos(1), 110, false),
                    (
                        match v.lights {
                            None => "Licht Auto",
                            Some(true) => "Licht an",
                            Some(false) => "Licht aus",
                        },
                        Cmd::Atmos(2),
                        129,
                        v.lights.is_some(),
                    ),
                    (
                        if v.derby {
                            "Derby"
                        } else if v.final_match {
                            "Finale"
                        } else {
                            "Standard"
                        },
                        Cmd::Atmos(3),
                        122,
                        v.derby || v.final_match,
                    ),
                    ("Fanbewegung", Cmd::Atmos(4), 141, v.fans),
                    ("Personal", Cmd::Atmos(5), 117, v.staff),
                    ("Ball + Netz", Cmd::Atmos(6), 136, v.effects),
                    ("Pokalbanden", Cmd::Atmos(7), 134, v.branding),
                    ("J Torjubel", Cmd::Jubel, 125, a.jubel),
                ],
            );
            u(191)
        } else {
            u(112)
        };
        let bottom = h - u(154);
        let cw = (w - 2 * pad - (cols - 1) * gap) / cols;
        let ch = (bottom - top - (rows - 1) * gap) / rows;
        let vw = (cw - 2).min((ch - u(34)) * 182 / 96).max(10);
        let vh = vw * 96 / 182;
        for cell in 0..rows * cols {
            let right = cell == 1;
            let i = if mode == 0 {
                GRID[cell as usize]
            } else if mode == 1 {
                a.pair()[usize::from(right)]
            } else {
                a.active
            };
            let left = (w - cols * vw - (cols - 1) * gap) / 2 + cell % cols * (vw + gap);
            let area = vw;
            let (vw, vh) = if i == 4 && mode == 1 {
                // Fit the broadcast aspect into the same row as the
                // pixel renderer, keeping both style selectors aligned.
                (vh * 16 / 9, vh)
            } else if i == 4 {
                let width = vw.min((ch - u(34)) * 16 / 9);
                (width, width * 9 / 16)
            } else {
                (vw, vh)
            };
            let x = left + (area - vw) / 2;
            let y = top + cell / cols * (ch + gap) + (ch - vh - u(32)) / 2;
            let cap = Rect::new(x, y, vw as u32, u(32) as u32);
            self.rect(cap, PANEL);
            let title_w = if mode == 1 {
                u(272).min(vw - u(155))
            } else {
                u(198)
            };
            if mode == 1 {
                let side = cell as usize;
                let r = Rect::new(x, y, title_w as u32, u(32) as u32);
                let cmd = Cmd::Open(STYLE_MENU + side);
                let over = r.contains_point(self.mouse) || a.menu == STYLE_MENU + side;
                self.hit.push((r, cmd));
                self.rect(r, if over { [57, 90, 128] } else { [34, 59, 88] });
                self.label(
                    ["LINKS", "RECHTS"][side],
                    x + u(10),
                    r.center().y(),
                    15,
                    PALE,
                    false,
                );
                self.label(
                    NAMES[i],
                    x + u(76),
                    r.center().y(),
                    19,
                    if side == 1 { GOLD } else { ICE },
                    false,
                );
                let cx = x + title_w - u(17);
                for dy in 0..5 {
                    let width = u(11 - 2 * dy).max(1);
                    self.rect(
                        Rect::new(
                            cx - width / 2,
                            y + u(14 + dy),
                            width as u32,
                            u(2).max(1) as u32,
                        ),
                        GOLD,
                    );
                }
            } else {
                let title = if mode == 0 {
                    format!("0{}   {}", cell + 1, NAMES[i])
                } else {
                    NAMES[i].to_string()
                };
                self.label(
                    &title,
                    x + u(12),
                    y + u(16),
                    19,
                    if i == 0 { ICE } else { GOLD },
                    false,
                );
            }
            if i == 4 {
                let e = a.engine.borrow();
                let step = (vw - title_w) / 3;
                if step > u(48) {
                    for (j, (txt, c)) in [
                        (format!("K {}", broadcast::CAMS[e.camera]), Cmd::Camera),
                        (format!("L {}", broadcast::LIGHTS[e.light]), Cmd::Light),
                        (
                            format!("Q {}p", broadcast::WIDTH[e.quality] * 9 / 16),
                            Cmd::Quality,
                        ),
                    ]
                    .iter()
                    .enumerate()
                    {
                        self.button(
                            Rect::new(
                                x + title_w + j as i32 * step,
                                y + 1,
                                (step - 1) as u32,
                                (u(32) - 2) as u32,
                            ),
                            txt,
                            *c,
                            false,
                        );
                    }
                }
            } else {
                self.label(
                    if mode == 0 {
                        ""
                    } else if i == 0 {
                        "182 x 96"
                    } else if a.smoothing() {
                        "HD  /  FLÜSSIG"
                    } else {
                        "HD"
                    },
                    x + vw - u(81),
                    y + u(16),
                    15,
                    PALE,
                    true,
                );
            }
            let src = a.style_image(i, self.f);
            render::fit(
                &mut self.p,
                x as usize,
                (y + u(32)) as usize,
                &src,
                vw as usize,
                vh as usize,
                i == 4,
            );
            self.hit.push((
                Rect::new(x, y + u(32), vw as u32, vh as u32),
                Cmd::Select(i),
            ));
        }
        let y = h - u(126);
        self.label(
            &format!("Bild {:03} / {:03}", n + 1, a.last() + 1),
            pad,
            y,
            18,
            ICE,
            false,
        );
        let x = pad + u(158);
        let len = w - x - pad - u(136);
        self.bar = Rect::new(x, y - u(12), len as u32, u(24) as u32);
        self.hit.push((self.bar, Cmd::Seek));
        let cur = ((len as f32 * (n as f32 + t) / a.last().max(1) as f32) as i32).min(len);
        self.rect(Rect::new(x, y - 2, len as u32, 4), [49, 74, 103]);
        self.rect(Rect::new(x, y - 2, cur.max(1) as u32, 4), GOLD);
        if a.has_pixel() {
            for i in 0..=a.last() {
                if a.contact(i).is_some() {
                    let dx = len * i as i32 / a.last().max(1) as i32;
                    self.rect(
                        Rect::new(x + dx - u(2), y - u(12), u(4) as u32, u(6) as u32),
                        [96, 230, 202],
                    );
                }
            }
        }
        self.rect(
            Rect::new(x + cur - u(4), y - u(8), u(8) as u32, u(16) as u32),
            GOLD,
        );
        self.label(
            if a.menu != 0 || !a.playing || a.overview {
                "PAUSE"
            } else if a.jubel_age().is_some() {
                "TORJUBEL"
            } else if a.pass > 0 {
                "ZEITLUPE"
            } else {
                "WIEDERGABE"
            },
            w - pad - u(57),
            y,
            17,
            GOLD,
            true,
        );
        let speed = format!("{} x", SPEED[a.speed]);
        let mut controls = vec![
            ("Neustart", Cmd::Restart, 110, false),
            ("-1", Cmd::Back, 52, false),
            (
                if a.playing && !a.overview {
                    "Pause"
                } else {
                    "Start"
                },
                Cmd::Play,
                95,
                true,
            ),
            ("+1", Cmd::Step, 52, false),
            (speed.as_str(), Cmd::Speed, 88, false),
            (
                ["Zeitlupe", "Wdh. kurz", "Wdh. ganz"][a.pass as usize],
                Cmd::Replay,
                115,
                a.pass != 0,
            ),
            (LOOP[a.repeat], Cmd::Loop, 117, false),
            (
                if a.smoothing() {
                    "Zwischenbilder an"
                } else {
                    "Zwischenbilder aus"
                },
                Cmd::Smooth,
                182,
                a.smoothing(),
            ),
            (MODES[mode], Cmd::View, 149, false),
        ];
        if mode == 1 {
            controls.push(("X Tauschen", Cmd::Swap, 106, false));
        }
        controls.extend([
            ("Debug", Cmd::Debug, 90, a.debug),
            ("PNG  F12", Cmd::Save, 110, false),
        ]);
        self.row(h - u(100), &controls);
        let current = |i| a.mode != 0 && a.active == i;
        self.row(
            h - u(55),
            &[
                ("1  Classic", Cmd::Select(0), 120, current(0)),
                (
                    "2  Pixel-HD · Build 005",
                    Cmd::Select(CURRENT),
                    242,
                    current(CURRENT),
                ),
                (
                    "3  Vorgänger · Build 004",
                    Cmd::Select(PREVIOUS),
                    250,
                    current(PREVIOUS),
                ),
                (
                    "4  Classic / Aktuell",
                    Cmd::Preset(0),
                    200,
                    a.split() && a.pair() == [0, CURRENT],
                ),
                (
                    "5  Beide Builds",
                    Cmd::Preset(PREVIOUS),
                    180,
                    a.split() && a.pair() == [PREVIOUS, CURRENT],
                ),
                (
                    if a.is_current() {
                        "K Titel"
                    } else {
                        "Titel · HD"
                    },
                    if a.is_current() {
                        Cmd::Title(titles::Control::Start)
                    } else {
                        Cmd::Select(CURRENT)
                    },
                    120,
                    false,
                ),
                ("Vollbild", Cmd::Full, 100, a.full),
            ],
        );
        if a.menu >= STYLE_MENU {
            let side = a.menu - STYLE_MENU;
            let pair = a.pair();
            let trigger = self
                .hit
                .iter()
                .find(|(_, cmd)| *cmd == Cmd::Open(a.menu))
                .map(|(r, _)| *r);
            self.hit
                .retain(|(_, c)| matches!(c, Cmd::Open(m) if *m>=STYLE_MENU && *m!=a.menu));
            if let Some(trigger) = trigger {
                let line = u(35);
                let x = trigger.x();
                let y = trigger.bottom();
                let width = trigger.width();
                let height = line * STYLE_ORDER.len() as i32;
                self.rect(
                    Rect::new(x - u(2), y, width + 2 * u(2) as u32, (height + u(2)) as u32),
                    [62, 91, 123],
                );
                for (j, &style) in STYLE_ORDER.iter().enumerate() {
                    let r = Rect::new(x, y + j as i32 * line, width, (line - 1) as u32);
                    let selected = style == pair[side];
                    let over = r.contains_point(self.mouse);
                    self.hit.push((r, Cmd::Pick(style)));
                    self.rect(
                        r,
                        if selected {
                            GOLD
                        } else if over {
                            [51, 83, 121]
                        } else {
                            PANEL
                        },
                    );
                    self.label(
                        NAMES[style],
                        x + u(12),
                        r.center().y(),
                        18,
                        if selected { NAVY } else { ICE },
                        false,
                    );
                    if style == pair[1 - side] {
                        self.label(
                            "Tauschen",
                            r.right() - u(46),
                            r.center().y(),
                            15,
                            PALE,
                            true,
                        );
                    }
                }
            }
        } else if a.menu != 0 {
            self.hit.clear();
            let list = a.options();
            let line = u(31);
            let x = w / 2 - u(228);
            let y = (h - line * 14) / 2;
            let mw = u(456);
            self.rect(
                Rect::new(x - 3, y - 3, (mw + 6) as u32, (14 * line + 6) as u32),
                GOLD,
            );
            self.rect(Rect::new(x, y, mw as u32, (14 * line) as u32), NAVY);
            self.label(
                ["", "SZENE", "HEIM", "GAST"][a.menu],
                x + u(13),
                y + line / 2,
                19,
                GOLD,
                false,
            );
            self.label(
                &format!(
                    "{} - {} / {}",
                    a.offset + 1,
                    (a.offset + 12).min(list.len()),
                    list.len()
                ),
                w / 2 + u(48),
                y + line / 2,
                17,
                ICE,
                true,
            );
            self.button(
                Rect::new(x + mw - line, y, line as u32, line as u32),
                "X",
                Cmd::None,
                false,
            );
            for (k, &ix) in list.iter().skip(a.offset).take(12).enumerate() {
                let inner = if a.menu == 1 {
                    let item = &a.list[ix];
                    format!(
                        "{}     {}    {} Bilder",
                        item.name,
                        if item.name.contains(".T") {
                            "Tor"
                        } else {
                            "Chance"
                        },
                        item.scene.frames.len()
                    )
                } else {
                    a.clubs[ix].1.clone()
                };
                self.button(
                    Rect::new(x, y + line * (k as i32 + 1), mw as u32, (line - 1) as u32),
                    &inner,
                    Cmd::Pick(ix),
                    ix == [0, a.idx, a.home, a.away][a.menu],
                );
            }
            for (j, label) in ["< Zurück", "Weiter >"].iter().enumerate() {
                self.button(
                    Rect::new(
                        x + j as i32 * mw / 2,
                        y + line * 13,
                        (mw / 2) as u32,
                        line as u32,
                    ),
                    label,
                    Cmd::Page(if j == 0 { -12 } else { 12 }),
                    false,
                )
            }
        }
    }
    fn scrub(&self, a: &mut State, x: i32) {
        let p = ((x - self.bar.x()) as f64 / self.bar.width() as f64).clamp(0., 1.);
        a.seek((a.last() as f64 * p).round() as usize);
    }
}
fn ui<'a>(f: &'a ttf_parser::Face<'a>, w: u32, h: u32) -> Ui<'a> {
    Ui {
        p: sk::Pixmap::new(w, h).unwrap(),
        f,
        hit: vec![],
        z: (w as f32 / 1380.).min(h as f32 / 775.).max(0.7),
        mouse: (-1, -1),
        bar: Rect::new(0, 0, 1, 1),
    }
}
fn key(k: Key, a: &State) -> Cmd {
    if a.title.is_some() {
        return titles::keypress(k);
    }
    if a.menu >= STYLE_MENU {
        return match k {
            Key::Num1 => Cmd::Pick(0),
            Key::Num2 => Cmd::Pick(CURRENT),
            Key::Num3 => Cmd::Pick(PREVIOUS),
            _ => Cmd::None,
        };
    }
    if a.menu != 0 {
        return match k {
            Key::Up => Cmd::Page(-1),
            Key::Down => Cmd::Page(1),
            Key::PageUp => Cmd::Page(-12),
            Key::PageDown => Cmd::Page(12),
            _ => Cmd::None,
        };
    }
    match k {
        Key::T if a.has_pixel() => Cmd::Atmos(0),
        Key::A if a.has_pixel() => Cmd::Atmos(1),
        Key::K if a.is_current() => Cmd::Title(titles::Control::Start),
        Key::B if a.advanced() => Cmd::Overview,
        Key::F if a.is_current() => Cmd::Final,
        Key::G if a.has_pixel() => Cmd::Capacity,
        Key::Z if a.has_pixel() => Cmd::Condition,
        Key::E if a.has_pixel() => Cmd::Competition,
        Key::Space => Cmd::Play,
        Key::Num4 => Cmd::Preset(0),
        Key::Num5 => Cmd::Preset(PREVIOUS),
        Key::Comma if a.advanced() => Cmd::Quarter(-1),
        Key::Period if a.advanced() => Cmd::Quarter(1),
        Key::C if a.has_pixel() => Cmd::Contact,
        Key::X if a.split() => Cmd::Swap,
        Key::I => Cmd::Smooth,
        Key::F12 => Cmd::Save,
        Key::F11 => Cmd::Full,
        Key::V => Cmd::View,
        Key::J => Cmd::Jubel,
        Key::H => Cmd::ShowJubel,
        Key::D => Cmd::Debug,
        Key::Up => Cmd::Prev,
        Key::Down => Cmd::Next,
        Key::Left => Cmd::Back,
        Key::Right => Cmd::Step,
        Key::R => Cmd::Restart,
        Key::W => Cmd::Replay,
        Key::Num1 => Cmd::Select(0),
        Key::Num2 => Cmd::Select(CURRENT),
        Key::Num3 => Cmd::Select(PREVIOUS),
        Key::Tab => {
            let id = STYLE_ORDER.iter().position(|&id| id == a.active).unwrap();
            Cmd::Select(STYLE_ORDER[(id + 1) % STYLE_ORDER.len()])
        }
        Key::M => Cmd::Mirror,
        Key::S => Cmd::Random,
        _ => Cmd::None,
    }
}

pub fn run(
    dir: PathBuf,
    list: Vec<Item>,
    qa: pixel2::strict::qa::Report,
    face: &ttf_parser::Face,
    check: bool,
    smoke: bool,
) -> Result<(), String> {
    let mut a = State::new(dir, list, qa);
    if std::env::args().any(|s| s == "--checktitle") {
        return titles::check(&mut a, face);
    }
    if std::env::args().any(|s| s == "--checkfinal") {
        return check_final(&mut a, face);
    }
    if std::env::args().any(|s| s == "--checkjubel") {
        return check_jubel(&mut a, face);
    }
    if std::env::args().any(|s| s == "--checkstadium") {
        return venue_check(&mut a, face);
    }
    if check || std::env::args().any(|s| s == "--checkcompare") {
        return build_check(&mut a, face);
    }
    let bench3 = false;
    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    let b = video.display_usable_bounds(0)?;
    let (w, h) = (
        (b.width() * 9 / 10).clamp(960, 1680),
        (b.height() * 9 / 10).clamp(600, 1020),
    );
    let mut maker = video.window("BMP  /  Szenenlabor  ·  Build 005", w, h);
    maker.position_centered().resizable();
    if smoke || bench3 {
        maker.hidden();
    }
    let mut win = maker.build().map_err(|e| e.to_string())?;
    win.set_minimum_size(960, 600).map_err(|e| e.to_string())?;
    let mut canvas = win
        .into_canvas()
        .software()
        .build()
        .map_err(|e| e.to_string())?;
    let tc = canvas.texture_creator();
    let mut audio: Option<sdl2::audio::AudioQueue<f32>> = None;
    let mut events = sdl.event_pump()?;
    let mut panel = ui(face, w, h);
    let mut tex = tc
        .create_texture_streaming(PixelFormatEnum::RGBA32, w, h)
        .map_err(|e| e.to_string())?;
    let mut run3 = Instant::now();
    let mut result = format!("SDL: {}\n", canvas.info().name);
    let mut prev = Instant::now();
    let mut meter = prev;
    let mut ticks = 0;
    let mut dirty = true;
    let mut count = 0;
    'outer: loop {
        let now = Instant::now();
        let dt = (now - prev).as_secs_f64();
        prev = now;
        let before = a.pos();
        let before_age = a.jubel_age();
        let old_time = a.title.as_ref().map(|s| s.time);
        a.tick(dt);
        if let Some(s) = &a.title {
            if old_time != Some(s.time) {
                dirty = true;
            }
            if old_time.is_some_and(|t| t < s.whistle) && s.time >= s.whistle {
                if let Some(q) = &audio {
                    let _ = q.queue_audio(&titles::whistle(q.spec().freq));
                }
            }
        }
        if bench3 {
            a.seek(6 + count % 36);
        }
        let mut cmd;
        for e in events.poll_iter() {
            cmd = match e {
                Event::Quit { .. } => break 'outer,
                Event::KeyDown {
                    keycode: Some(k),
                    keymod,
                    repeat,
                    ..
                } => {
                    if repeat && k != Key::Left && k != Key::Right {
                        continue;
                    }
                    if k == Key::F12
                        && a.has3d()
                        && keymod.intersects(
                            sdl2::keyboard::Mod::LSHIFTMOD | sdl2::keyboard::Mod::RSHIFTMOD,
                        )
                    {
                        Cmd::Photo
                    } else if k == Key::Escape && a.menu == 0 && a.title.is_none() {
                        if a.cinema && a.has3d() {
                            Cmd::Cinema
                        } else if a.full {
                            Cmd::Full
                        } else {
                            break 'outer;
                        }
                    } else {
                        key(k, &a)
                    }
                }
                Event::MouseButtonDown {
                    x,
                    y,
                    mouse_btn: MouseButton::Left,
                    ..
                } => {
                    panel.mouse = (x, y);
                    panel
                        .hit
                        .iter()
                        .rev()
                        .find(|(r, _)| r.contains_point((x, y)))
                        .map(|(_, c)| *c)
                        .unwrap_or(Cmd::None)
                }
                Event::MouseButtonUp { .. } => {
                    a.drag = false;
                    continue;
                }
                Event::MouseMotion {
                    x,
                    y,
                    xrel,
                    yrel,
                    mousestate,
                    ..
                } => {
                    if a.has3d()
                        && a.menu == 0
                        && a.engine.get_mut().camera == 3
                        && (mousestate.right() || mousestate.middle())
                    {
                        a.engine
                            .get_mut()
                            .resize_free(xrel, yrel, mousestate.middle());
                        dirty = true;
                        continue;
                    }
                    panel.mouse = (x, y);
                    if a.drag && a.title.is_none() {
                        panel.scrub(&mut a, x)
                    }
                    dirty = true;
                    continue;
                }
                Event::MouseWheel { y, .. } if a.menu != 0 => Cmd::Page(-y * 3),
                Event::MouseWheel { y, .. }
                    if a.has3d() && a.menu == 0 && a.engine.get_mut().camera == 3 =>
                {
                    let e = a.engine.get_mut();
                    e.distance = (e.distance * 0.88f32.powi(y)).clamp(2., 74.);
                    dirty = true;
                    continue;
                }
                Event::Window { .. } => {
                    dirty = true;
                    continue;
                }
                _ => continue,
            };
            let was_title = a.title.is_some();
            a.command(cmd);
            if !was_title && a.title.is_some() && audio.is_none() {
                audio = sdl.audio().ok().and_then(|a| {
                    a.open_queue::<f32, _>(
                        None,
                        &sdl2::audio::AudioSpecDesired {
                            freq: Some(44100),
                            channels: Some(1),
                            samples: Some(512),
                        },
                    )
                    .ok()
                });
                if let Some(q) = &audio {
                    q.resume();
                }
            }
            if was_title || a.title.is_some() {
                if let Some(q) = &audio {
                    if a.title.as_ref().is_none_or(|s| s.time < s.whistle) {
                        q.clear();
                    }
                    if a.title.as_ref().is_some_and(|s| s.paused) {
                        q.pause();
                    } else {
                        q.resume();
                    }
                }
                prev = Instant::now();
            }
            if cmd == Cmd::Seek {
                panel.scrub(&mut a, panel.mouse.0)
            }
            if cmd == Cmd::Folder {
                prev = Instant::now()
            }
            if cmd == Cmd::Full {
                canvas.window_mut().set_fullscreen(if a.full {
                    FullscreenType::Desktop
                } else {
                    FullscreenType::Off
                })?;
            }
            dirty = true;
        }
        if a.snapshot {
            a.status = if a.snapshots(face).is_ok() {
                if !a.photo && (a.mode == 1) {
                    "Vergleich gespeichert".into()
                } else if a.photo || a.has3d() {
                    "3D-Bild gespeichert".into()
                } else if a.has_pixel() {
                    "PNG gespeichert".into()
                } else {
                    "5 PNG unter Screenshots gespeichert".into()
                }
            } else {
                "PNG-Export fehlgeschlagen".into()
            };
            prev = Instant::now();
            a.snapshot = false;
            a.photo = false;
        }
        let (w, h) = canvas.output_size()?;
        if w > 0 && h > 0 && (w, h) != (panel.p.width(), panel.p.height()) {
            panel = ui(face, w, h);
            tex = tc
                .create_texture_streaming(PixelFormatEnum::RGBA32, w, h)
                .map_err(|e| e.to_string())?;
            dirty = true;
        }
        if before != a.pos() || before_age != a.jubel_age() || dirty || smoke || bench3 {
            panel.screen(&a);
            tex.update(None, panel.p.data(), panel.p.width() as usize * 4)
                .map_err(|e| e.to_string())?;
            canvas.copy(&tex, None, None)?;
            canvas.present();
            dirty = false;
            ticks += 1;
            count += 1;
            if bench3 {
                let j = (count - 1) % 36;
                if j == 0 {
                    run3 = Instant::now();
                }
                if j == 35 {
                    let e = a.engine.get_mut();
                    result += &format!(
                        "{}  {}x{}  {:.1} FPS (SDL Software, Fenster {}x{})\n",
                        broadcast::LEVELS[e.quality],
                        broadcast::WIDTH[e.quality],
                        broadcast::WIDTH[e.quality] * 9 / 16,
                        35. / run3.elapsed().as_secs_f32(),
                        w,
                        h
                    );
                    if count >= 108 {
                        fs::write("Live3D.txt", result).unwrap();
                        return Ok(());
                    }
                    e.quality = (e.quality + 1) % 3;
                }
            }
            if smoke {
                if count == 1 {
                    panel.p.save_png("Screenshots/Start.png").unwrap();
                }
                if count == 4 {
                    return Ok(());
                }
            }
        }
        if meter.elapsed().as_secs_f32() >= 1. {
            a.fps = ticks;
            ticks = 0;
            meter = Instant::now();
        }
        if bench3 {
            continue;
        }
        std::thread::sleep(Duration::from_secs_f64(
            (1. / 60. - now.elapsed().as_secs_f64()).max(0.001),
        ));
    }
    a.save();
    Ok(())
}

fn venue_check(a: &mut State, face: &ttf_parser::Face) -> Result<(), String> {
    let out = Path::new("Screenshots/Stadien");
    fs::create_dir_all(out).map_err(|e| e.to_string())?;
    a.mode = 1;
    a.active = CURRENT;
    a.other = PREVIOUS;
    a.change(0);
    a.seek(a.last().min(32));
    let now = a.pos();
    let mut hashes = std::collections::HashSet::new();
    a.venue = Default::default();
    a.pixel.take();
    a.previous.take();
    let mut boards = sk::Pixmap::new(728, 4 * 144).unwrap();
    for cup in pixel2::Competition::ALL {
        let night = cup.night();
        let name = cup.title().replace(' ', "-");
        let mut sheet = sk::Pixmap::new(1536, 1112).unwrap();
        sheet.fill(sk::Color::from_rgba8(8, 18, 33, 255));
        text(
            &mut sheet,
            face,
            &format!(
                "PIXEL-HD    /    {}    +    {}",
                cup.title().to_uppercase(),
                if night { "FLUTLICHT" } else { "TAG" }
            ),
            20,
            29,
            25,
            GOLD,
            false,
        );
        for (i, places) in [14000, 34000, 54000, 75000].into_iter().enumerate() {
            for j in 0..3 {
                let code = match cup {
                    pixel2::Competition::Liga => 0,
                    pixel2::Competition::Dfb => 10,
                    pixel2::Competition::Champions => 11,
                    pixel2::Competition::Conference => 12,
                    pixel2::Competition::Europa => 13,
                };
                let target = pixel2::MatchContext {
                    capacity: Some(places),
                    condition: Some(1 + 2 * j as u8),
                    ..Default::default()
                }
                .for_chance(code, 0, false)
                .venue();
                for (key, n) in [(Key::G, 4), (Key::Z, 3), (Key::E, 5)] {
                    for _ in 0..n {
                        if match key {
                            Key::G => a.venue.size == target.size,
                            Key::Z => a.venue.condition == target.condition,
                            _ => a.venue.competition == cup,
                        } {
                            break;
                        }
                        a.command(self::key(key, a));
                    }
                }
                assert_eq!(a.venue, target);
                assert_eq!(now, a.pos());
                for k in [0, a.last() / 2, a.last()] {
                    a.seek(k);
                    let im = a.style_image(CURRENT, face);
                    assert_eq!((im.width(), im.height()), (728, 384));
                }
                a.seek(now.0);
                let img = a.style_image(CURRENT, face);
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                img.data().hash(&mut h);
                assert!(hashes.insert(h.finish()));
                let x = j * 506 + 46;
                let y = i * 261 + 53;
                text(
                    &mut sheet,
                    face,
                    &format!(
                        "{}   /   {}",
                        [
                            "BIS 14.000",
                            "14.001 - 34.000",
                            "34.001 - 54.000",
                            "AB 54.001"
                        ][i],
                        ["MARODE", "GEBRAUCHT", "NEU"][j]
                    ),
                    x as i32,
                    y as i32 + 12,
                    18,
                    ICE,
                    false,
                );
                render::fit(&mut sheet, x, y + 29, &img, 432, 228, false);
                if night && i == 2 && j == 2 {
                    let offset = (cup as usize - 1) * 144 * 728 * 4;
                    boards.data_mut()[offset..offset + 144 * 728 * 4]
                        .copy_from_slice(&img.data()[45 * 728 * 4..189 * 728 * 4]);
                }
                if j == 2 {
                    img.save_png(out.join(format!(
                        "{}-{}.png",
                        i + 1,
                        if night { name.as_str() } else { "Tag" }
                    )))
                    .unwrap();
                }
            }
        }
        sheet.save_png(out.join(format!("{name}.png"))).unwrap();
    }
    assert_eq!(hashes.len(), 60);
    let mut gallery = sk::Pixmap::new(1472, 1190).unwrap();
    gallery.fill(sk::Color::from_rgba8(8, 18, 33, 255));
    let classic = a.style_image(0, face);
    for (i, (cup, weather, att)) in [
        (pixel2::Competition::Liga, pixel2::Weather::Clear, 12000),
        (pixel2::Competition::Liga, pixel2::Weather::Cloud, 30000),
        (pixel2::Competition::Europa, pixel2::Weather::Rain, 48000),
        (pixel2::Competition::Conference, pixel2::Weather::Fog, 45000),
        (
            pixel2::Competition::Champions,
            pixel2::Weather::Clear,
            60000,
        ),
        (pixel2::Competition::Dfb, pixel2::Weather::Snow, 14000),
    ]
    .into_iter()
    .enumerate()
    {
        let ctx = pixel2::MatchContext {
            capacity: Some(if i == 5 { 14000 } else { 60000 }),
            attendance: Some(att),
            weather: Some(weather),
            competition: Some(cup),
            final_match: i == 4,
            derby: i == 5,
            ..Default::default()
        };
        a.venue = ctx.venue();
        a.pixel.take();
        a.previous.take();
        let pic = a.style_image(CURRENT, face);
        assert_eq!(pic.data(), a.style_image(CURRENT, face).data());
        assert_eq!(classic.data(), a.style_image(0, face).data());
        render::fit(
            &mut gallery,
            4 + (i % 2) * 736,
            4 + (i / 2) * 397,
            &pic,
            728,
            384,
            false,
        );
    }
    gallery.save_png(out.join("Atmosphaere.png")).unwrap();
    for i in 0..8 {
        let original = a.venue;
        for _ in 0..[5, 5, 3, 3, 2, 2, 2, 2][i] {
            a.command(Cmd::Atmos(i as u8));
        }
        assert_eq!(original, a.venue);
    }
    assert_eq!(now, a.pos());
    boards.save_png(out.join("Banden.png")).unwrap();
    let mut panel = ui(face, 1280, 720);
    panel.screen(a);
    panel.p.save_png(out.join("Labor.png")).unwrap();
    let settings = a.settings();
    let last = a.venue;
    a.venue = Default::default();
    a.read_settings(&settings);
    assert_eq!(a.venue, last);
    Ok(())
}

struct Previous {
    renderer: build004::Renderer,
    motion: build004::Motion,
    flow: build004::movement::flow::Flow,
}
impl Previous {
    fn new(a: &State) -> Self {
        let teams = a.kits.then_some([a.clubs[a.home].0, a.clubs[a.away].0]);
        let v = a.venue;
        let renderer = build004::Renderer::at(
            teams,
            build004::Venue {
                size: v.size,
                condition: v.condition,
                competition: build004::Competition::ALL[v.competition as usize],
                weather: build004::Weather::ALL[v.weather as usize],
                fill: v.fill,
                lights: v.lights,
                derby: v.derby,
                final_match: v.final_match,
                scoring_home: v.scoring_home,
                staff: v.staff,
                fans: v.fans,
                effects: v.effects,
                branding: v.branding,
            },
        );
        let goal = a.list[a.idx].name.contains(".T");
        let motion = build004::Motion::new(&a.clip, goal);
        let movement = build004::movement::Movement::new(&a.clip, &motion, goal);
        let flow = build004::movement::flow::Flow::new(&movement, &motion);
        Self {
            renderer,
            motion,
            flow,
        }
    }
}
fn build_check(a: &mut State, face: &ttf_parser::Face) -> Result<(), String> {
    let out = Path::new("Screenshots/Build-005");
    fs::create_dir_all(out).map_err(|e| e.to_string())?;
    a.mode = 1;
    a.seek(a.last().min(32));
    let now = a.pos();
    for l in STYLE_ORDER {
        for r in STYLE_ORDER {
            if l == r {
                continue;
            }
            a.command(Cmd::Open(STYLE_MENU));
            a.command(Cmd::Pick(l));
            a.command(Cmd::Open(STYLE_MENU + 1));
            a.command(Cmd::Pick(r));
            assert_eq!(a.pair(), [l, r]);
            a.command(Cmd::Swap);
            assert_eq!(a.pair(), [r, l]);
            assert_eq!(a.pos(), now);
            let mut panel = ui(face, 1280, 720);
            panel.screen(a);
        }
    }
    a.command(key(Key::Num5, a));
    assert_eq!(a.pair(), [PREVIOUS, CURRENT]);
    let prev = a.style_image(PREVIOUS, face);
    let initial = a.style_image(CURRENT, face);
    a.command(key(Key::T, a));
    assert!(prev.data() != a.style_image(PREVIOUS, face).data());
    assert_ne!(initial.data(), a.style_image(CURRENT, face).data());
    a.venue.weather = pixel2::Weather::Snow;
    a.venue.competition = pixel2::Competition::Dfb;
    a.update_pixel();
    for (w, h) in [
        (960, 600),
        (1280, 720),
        (1920, 1080),
        (2560, 1440),
        (3840, 2160),
    ] {
        let mut panel = ui(face, w, h);
        for mode in [2, 0, 1] {
            a.mode = mode;
            panel.screen(a);
            if w == 1280 || w == 960 {
                panel
                    .p
                    .save_png(out.join(format!("{w}-{mode}.png")))
                    .unwrap();
            }
        }
    }
    a.command(Cmd::Mirror);
    a.command(Cmd::Quarter(1));
    a.snapshots(face)?;
    a.command(Cmd::Preset(0));
    assert_eq!(a.pair(), [0, CURRENT]);
    a.command(Cmd::Kits);
    a.style_image(PREVIOUS, face);
    a.mode = 0;
    a.snapshots(face)?;
    a.mode = 1;
    let settings = a.settings();
    a.read_settings(&settings);
    assert_eq!(a.pair(), [0, CURRENT]);
    Ok(())
}

fn check_jubel(a: &mut State, face: &ttf_parser::Face) -> Result<(), String> {
    let out = Path::new("Screenshots/Build-005");
    fs::create_dir_all(out).map_err(|e| e.to_string())?;
    a.command(Cmd::Preset(PREVIOUS));
    a.venue = Default::default();
    a.repeat = 2;
    a.speed = 2;
    a.debug = false;
    let miss = a.list.iter().position(|v| v.name.contains(".V")).unwrap();
    let goal = a.list.iter().position(|v| v.name == "2.T").unwrap();
    for mirrored in [false, true] {
        a.mirrored = mirrored;
        a.change(miss);
        a.jubel = true;
        a.at = a.end();
        assert_eq!(a.jubel_age(), None);
        a.filter = 2;
        a.command(key(Key::H, a));
        assert!(a.subset().contains(&a.idx) && a.jubel_age().is_some());
        a.change(goal);
        a.seek(a.last());
        let previous = a.style_image(PREVIOUS, face);
        let reference = a.style_image(CURRENT, face);
        let classic = a.style_image(0, face);
        assert!(reference.data() == a.style_image(CURRENT, face).data());
        a.command(key(Key::H, a));
        assert_eq!(a.jubel_age(), Some(0.));
        assert!(reference.data() == a.style_image(CURRENT, face).data());
        a.tick(0.36);
        assert_ne!(reference.data(), a.style_image(CURRENT, face).data());
        assert!(previous.data() != a.style_image(PREVIOUS, face).data());
        assert_eq!(classic.data(), a.style_image(0, face).data());
        let mut panel = ui(face, 1600, 900);
        panel.screen(a);
        panel
            .p
            .save_png(out.join(if mirrored {
                "Auswaerts.png"
            } else {
                "Heim.png"
            }))
            .unwrap();
        a.command(key(Key::J, a));
        assert!(!a.jubel && a.jubel_age().is_none());
        assert!(reference.data() == a.style_image(CURRENT, face).data());
        a.command(key(Key::H, a));
        a.tick(0.79);
        assert!(a.playing);
        a.tick(0.02);
        assert!(!a.playing);
    }
    a.mirrored = false;
    a.change(goal);
    a.command(key(Key::H, a));
    let file = fs::File::create(out.join("Torjubel.png")).unwrap();
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), 728, 384);
    enc.set_color(png::ColorType::Rgba);
    enc.set_animated(48, 0).unwrap();
    enc.set_frame_delay(1, 30).unwrap();
    let mut writer = enc.write_header().unwrap();
    let end = a.end();
    for i in 0..48 {
        a.at = end + ((i as f64 - 18.) / 30.).min(0.8) * 18.2065;
        writer
            .write_image_data(a.style_image(CURRENT, face).data())
            .unwrap();
    }
    writer.finish().unwrap();
    Ok(())
}

fn check_final(a: &mut State, face: &ttf_parser::Face) -> Result<(), String> {
    use pixel2::Competition::*;
    let out = Path::new("Screenshots/Build-005");
    fs::create_dir_all(out).map_err(|e| e.to_string())?;
    a.command(Cmd::Preset(PREVIOUS));
    a.venue = Default::default();
    a.change(0);
    a.seek(a.last() / 2);
    a.debug = false;
    let mut gallery = sk::Pixmap::new(1480, 486).unwrap();
    let mut tiers = sk::Pixmap::new(744, 1200).unwrap();
    for sheet in [&mut gallery, &mut tiers] {
        sheet.fill(sk::Color::from_rgba8(8, 18, 33, 255));
    }
    let mut prints = std::collections::HashSet::new();
    for (i, cup) in [Dfb, Champions, Europa, Conference].into_iter().enumerate() {
        a.command(key(Key::F, a));
        assert_eq!(a.venue.competition, cup);
        let title = a.venue.arena().unwrap();
        let pos = a.pos();
        let original = a.style_image(CURRENT, face);
        a.command(key(Key::B, a));
        assert!(a.style_image(CURRENT, face).data() == a.pixel().renderer.overview().data());
        let mut panel = ui(face, 1280, 720);
        panel.screen(a);
        if i == 1 {
            panel.p.save_png(out.join("Labor-Finale.png")).unwrap();
        }
        a.command(key(Key::B, a));
        assert_eq!(a.pos(), pos);
        assert!(original.data() == a.style_image(CURRENT, face).data());
        let x = 8 + (i % 2) * 736;
        let y = 8 + (i / 2) * 240;
        text(
            &mut gallery,
            face,
            &format!("{}  /  {}", &title[3..], cup.title()),
            x as i32,
            y as i32 + 14,
            22,
            GOLD,
            false,
        );
        let preview = a.pixel().renderer.overview();
        let strip = preview
            .clone_rect(sk::IntRect::from_xywh(0, 0, 728, 202).unwrap())
            .unwrap();
        render::fit(&mut gallery, x, y + 28, &strip, 728, 202, false);
        for mirrored in [false, true] {
            if a.mirrored != mirrored {
                a.command(Cmd::Mirror);
            }
            let classic = a.style_image(0, face);
            for _ in 0..5 {
                a.command(key(Key::A, a));
                let img = a.style_image(CURRENT, face);
                assert!(img.data() == a.style_image(CURRENT, face).data());
                assert!(classic.data() == a.style_image(0, face).data());
                assert!(
                    img.data()[200 * 728 * 4..]
                        == a.style_image(PREVIOUS, face).data()[200 * 728 * 4..]
                );
                let mut h = std::collections::hash_map::DefaultHasher::new();
                std::hash::Hash::hash(&img.data(), &mut h);
                prints.insert(std::hash::Hasher::finish(&h));
                if !mirrored && a.venue.fill == 100 {
                    img.save_png(out.join(format!("Finale-{}.png", i + 1)))
                        .unwrap();
                }
            }
        }
    }
    assert_eq!(prints.len(), 40);
    a.command(Cmd::Atmos(3));
    assert!(a.venue.arena().is_none());
    a.venue = Default::default();
    a.update_pixel();
    for i in 0..5 {
        a.command(key(Key::A, a));
        assert_eq!(a.venue.fill, i as u8 * 25);
        let y = i * 240;
        text(
            &mut tiers,
            face,
            &format!("Auslastung  {} %", a.venue.fill),
            8,
            y as i32 + 17,
            22,
            GOLD,
            false,
        );
        let preview = a.pixel().renderer.overview();
        let strip = preview
            .clone_rect(sk::IntRect::from_xywh(0, 0, 728, 202).unwrap())
            .unwrap();
        render::fit(&mut tiers, 8, y + 32, &strip, 728, 202, false);
    }
    gallery.save_png(out.join("Finalstadien.png")).unwrap();
    tiers.save_png(out.join("Auslastung.png")).unwrap();
    Ok(())
}
