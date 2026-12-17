use super::*;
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
const FILTER: [&str; 3] = ["Alle Szenen", "Nur Tore", "Nur Chancen"];
const MODES: [&str; 3] = ["4 Ansichten", "2 Ansichten", "Einzelansicht"];
const LOOP: [&str; 3] = ["Schleife", "Automatik", "Einmal"];
#[derive(Copy, Clone, PartialEq)]
enum Cmd {
    Filter,
    None,
    Open(usize),
    Pick(usize),
    Prev,
    Next,
    Random,
    Mirror,
    Kits,
    View,
    Loop,
    Play,
    Back,
    Step,
    Restart,
    Speed,
    Smooth,
    Debug,
    Save,
    Full,
    Select(usize),
    Seek,
    Replay,
    Page(i32),
    Folder,
}
struct State {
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
    arts: Vec<ArtSet>,
    preview: Vec<ArtSet>,
    snapshot: bool,
    full: bool,
}
impl State {
    fn new(dir: PathBuf, list: Vec<Item>, arts: Vec<ArtSet>) -> Self {
        let rows: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("../../../docs/mod2026/data/kits.json")).unwrap();
        let clubs = rows
            .iter()
            .enumerate()
            .filter(|(i, _)| scene_kits::row_colours(*i, *i).is_some())
            .map(|(i, c)| (i, c["name"].as_str().unwrap_or("?").to_owned()))
            .collect();
        let st = Stage::load(&dir, None).unwrap();
        let clip = Clip::new(list[0].scene.clone(), false);
        let mut a = Self {
            list,
            idx: 0,
            filter: 0,
            clubs,
            home: 0,
            away: 1,
            kits: true,
            mirrored: false,
            active: 1,
            other: 0,
            mode: 0,
            repeat: 0,
            speed: 2,
            smooth: false,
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
            arts,
            preview: vec![],
            snapshot: false,
            full: false,
        };
        for l in fs::read_to_string("Einstellungen.ini")
            .unwrap_or_default()
            .lines()
        {
            if let Some((key, value)) = l.split_once('=') {
                let v = value.parse::<usize>().unwrap_or(0);
                match key {
                    "heim" => a.home = v.min(a.clubs.len() - 1),
                    "gast" => a.away = v.min(a.clubs.len() - 1),
                    "trikots" => a.kits = v == 1,
                    "stil" => a.active = v % 4,
                    "modus" => a.mode = v % 3,
                    "zweiter" => a.other = v % 4,
                    _ => (),
                }
            }
        }
        if a.active == a.other {
            a.other = (a.active + 1) % 4;
        }
        a.dress();
        a
    }
    fn save(&self) {
        let _ = fs::write(
            "Einstellungen.ini",
            format!(
                "daten={}\nheim={}\ngast={}\ntrikots={}\nstil={}\nmodus={}\nzweiter={}\n",
                self.dir.display(),
                self.home,
                self.away,
                self.kits as u8,
                self.active,
                self.mode,
                self.other
            ),
        );
    }
    fn dress(&mut self) {
        let teams = self
            .kits
            .then_some([self.clubs[self.home].0, self.clubs[self.away].0]);
        self.st = Stage::load(&self.dir, teams).unwrap();
        for set in &mut self.arts {
            set.dress(teams);
        }
        if self.preview.is_empty() {
            self.preview = self.arts.iter().map(ArtSet::preview).collect();
        } else {
            for (src, dst) in self.arts.iter().zip(&mut self.preview) {
                dst.update_preview(src);
            }
        }
    }
    fn subset(&self) -> Vec<usize> {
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
        self.at = 0.;
        self.pass = 0;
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
    fn tick(&mut self, dt: f64) {
        if !self.playing || self.menu != 0 || self.drag {
            return;
        }
        self.at += dt * 18.2065 * SPEED[self.speed];
        let r = self.rate();
        let end = (self.last() + 1 - r.first_frame as usize) as f64 * r.ticks_per_frame as f64
            + r.first_frame_hold as f64;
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
        let r = self.rate();
        let v = ((self.at - r.first_frame_hold as f64) / r.ticks_per_frame as f64).max(0.)
            + r.first_frame as f64;
        (
            (v as usize).min(self.last()),
            if self.smooth { v.fract() as f32 } else { 0. },
        )
    }
    fn seek(&mut self, n: usize) {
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
        if self.menu == 1 {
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
        let (frame, _) = self.pos();
        self.status.clear();
        match c {
            Cmd::Open(m) => {
                self.menu = m;
                let cur = match m {
                    1 => self.idx,
                    2 => self.home,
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
                if self.menu == 1 {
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
            Cmd::Smooth => self.smooth = !self.smooth,
            Cmd::Speed => self.speed = (self.speed + 1) % 5,
            Cmd::Debug => self.debug = !self.debug,
            Cmd::Save => self.snapshot = true,
            Cmd::Full => self.full = !self.full,
            Cmd::Select(k) => {
                if self.mode == 1 {
                    if k == self.other {
                        self.other = self.active
                    }
                } else {
                    self.mode = 2;
                }
                self.active = k;
            }
            Cmd::Seek => self.drag = true,
            Cmd::Folder => {
                if let Some(path) = choose() {
                    if valid(&path) {
                        let items = library(&path);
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
                self.filter = (self.filter + 1) % 3;
                let sub = self.subset();
                if sub.is_empty() {
                    self.filter = 0;
                } else if !sub.contains(&self.idx) {
                    self.change(sub[0]);
                }
            }
        }
    }
    fn snapshots(&self, face: &ttf_parser::Face) -> Result<(), String> {
        let (n, t) = self.pos();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis();
        let base = format!(
            "Screenshots/{}-F{:03}-{now}",
            self.list[self.idx].name,
            n + 1
        );
        let frames: Vec<_> = (0..4)
            .map(|i| {
                self.clip
                    .draw(&self.st, &self.arts, i, n, t, self.debug.then_some(face))
            })
            .collect();
        for (i, p) in frames.iter().enumerate() {
            let target = format!("{base}-{}.png", NAMES[i]);
            if i < 2 {
                resize(p, 2184, 1152, false).save_png(target)
            } else {
                p.save_png(target)
            }
            .map_err(|e| e.to_string())?;
        }
        compare(&frames, face, 3840, 2160)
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
        self.rect(Rect::new(pad, u(16), u(50) as u32, u(29) as u32), GOLD);
        self.label("BMP", pad + u(25), u(30), 22, NAVY, true);
        self.label("SZENENLABOR", pad + u(64), u(30), 26, ICE, false);
        let item = &a.list[a.idx];
        let event = if item.name.contains(".T") {
            "TOR"
        } else {
            "CHANCE"
        };
        self.label(
            &format!(
                "{}  /  {}    ·    {}   {}",
                a.idx + 1,
                a.list.len(),
                event,
                item.name
            ),
            w / 2,
            u(30),
            21,
            GOLD,
            true,
        );
        let label = if !a.status.is_empty() {
            a.status.clone()
        } else if a.debug {
            let f = &a.clip.scene.frames[n];
            format!("{} FPS   KAMERA {},{}", a.fps, f.camera_x, f.camera_y)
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
        let cols = if a.mode == 2 { 1 } else { 2 };
        let rows = if a.mode == 0 { 2 } else { 1 };
        let gap = u(14);
        let top = u(112);
        let bottom = h - u(154);
        let cw = (w - 2 * pad - (cols - 1) * gap) / cols;
        let ch = (bottom - top - (rows - 1) * gap) / rows;
        let vw = (cw - 2).min((ch - u(34)) * 182 / 96).max(10);
        let vh = vw * 96 / 182;
        for cell in 0..rows * cols {
            let i = if a.mode == 0 {
                cell as usize
            } else if a.mode == 1 && cell == 0 {
                a.other
            } else {
                a.active
            };
            let x = (w - cols * vw - (cols - 1) * gap) / 2 + cell % cols * (vw + gap);
            let y = top + cell / cols * (ch + gap) + (ch - vh - u(32)) / 2;
            let cap = Rect::new(x, y, vw as u32, u(32) as u32);
            self.rect(cap, PANEL);
            self.label(
                &format!("0{}   {}", i + 1, NAMES[i]),
                x + u(12),
                y + u(16),
                19,
                if i == 0 { ICE } else { GOLD },
                false,
            );
            self.label(
                if i == 0 {
                    "182 x 96"
                } else if a.smooth {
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
            let sets = if i >= 2 && vw <= 1092 {
                &a.preview
            } else {
                &a.arts
            };
            let src = a.clip.draw(&a.st, sets, i, n, t, a.debug.then_some(self.f));
            render::fit(
                &mut self.p,
                x as usize,
                (y + u(32)) as usize,
                &src,
                vw as usize,
                vh as usize,
                i >= 2,
            );
            self.hit.push((
                Rect::new(x, y, vw as u32, (vh + u(32)) as u32),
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
        let cur = (len as f32 * (n as f32 + t) / a.last().max(1) as f32) as i32;
        self.rect(Rect::new(x, y - 2, len as u32, 4), [49, 74, 103]);
        self.rect(Rect::new(x, y - 2, cur.max(1) as u32, 4), GOLD);
        self.rect(
            Rect::new(x + cur - u(4), y - u(8), u(8) as u32, u(16) as u32),
            GOLD,
        );
        self.label(
            if a.menu != 0 || !a.playing {
                "PAUSE"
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
        self.row(
            h - u(100),
            &[
                ("Neustart", Cmd::Restart, 110, false),
                ("-1", Cmd::Back, 52, false),
                (
                    if a.playing { "Pause" } else { "Start" },
                    Cmd::Play,
                    95,
                    true,
                ),
                ("+1", Cmd::Step, 52, false),
                (&format!("{} x", SPEED[a.speed]), Cmd::Speed, 88, false),
                (
                    ["Zeitlupe", "Wdh. kurz", "Wdh. ganz"][a.pass as usize],
                    Cmd::Replay,
                    115,
                    a.pass != 0,
                ),
                (LOOP[a.repeat], Cmd::Loop, 117, false),
                (
                    if a.smooth {
                        "Zwischenbilder an"
                    } else {
                        "Zwischenbilder aus"
                    },
                    Cmd::Smooth,
                    182,
                    a.smooth,
                ),
                (MODES[a.mode], Cmd::View, 149, false),
                ("Debug", Cmd::Debug, 90, a.debug),
                ("PNG  F12", Cmd::Save, 110, false),
            ],
        );
        self.row(
            h - u(55),
            &[
                (
                    "1  Classic",
                    Cmd::Select(0),
                    100,
                    a.mode != 0 && a.active == 0,
                ),
                (
                    "2  Pixel-HD",
                    Cmd::Select(1),
                    100,
                    a.mode != 0 && a.active == 1,
                ),
                (
                    "3  Handgezeichnet",
                    Cmd::Select(2),
                    100,
                    a.mode != 0 && a.active == 2,
                ),
                (
                    "4  Retro-2,5D",
                    Cmd::Select(3),
                    100,
                    a.mode != 0 && a.active == 3,
                ),
                ("Vollbild", Cmd::Full, 68, a.full),
            ],
        );
        if a.menu != 0 {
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
        Key::Space => Cmd::Play,
        Key::I => Cmd::Smooth,
        Key::F12 => Cmd::Save,
        Key::F11 => Cmd::Full,
        Key::V => Cmd::View,
        Key::D => Cmd::Debug,
        Key::Up => Cmd::Prev,
        Key::Down => Cmd::Next,
        Key::Left => Cmd::Back,
        Key::Right => Cmd::Step,
        Key::R => Cmd::Restart,
        Key::W => Cmd::Replay,
        Key::Num1 => Cmd::Select(0),
        Key::Num2 => Cmd::Select(1),
        Key::Num3 => Cmd::Select(2),
        Key::Num4 => Cmd::Select(3),
        Key::Tab => Cmd::Select((a.active + 1) % 4),
        Key::M => Cmd::Mirror,
        Key::S => Cmd::Random,
        _ => Cmd::None,
    }
}
pub fn run(
    dir: PathBuf,
    list: Vec<Item>,
    arts: Vec<ArtSet>,
    face: &ttf_parser::Face,
    check: bool,
    smoke: bool,
) -> Result<(), String> {
    let mut a = State::new(dir, list, arts);
    if check {
        a.seek(36);
        render::pose_chart(&a.arts, face, &a.st);
        let bench = Instant::now();
        let mut ui_test = ui(face, 1920, 1080);
        for _ in 0..20 {
            ui_test.screen(&a);
        }
        fs::write("Messung.txt", format!("{:?}", bench.elapsed() / 20)).unwrap();
        for (w, h) in [(1920, 1080), (2560, 1440), (3840, 2160), (960, 600)] {
            let mut panel = ui(face, w, h);
            panel.screen(&a);
            panel
                .p
                .save_png(format!("Screenshots/Fenster-{h}p.png"))
                .unwrap();
        }
        for cmd in [
            Cmd::View,
            Cmd::Select(2),
            Cmd::Smooth,
            Cmd::Mirror,
            Cmd::Debug,
            Cmd::Play,
        ] {
            a.command(cmd)
        }
        a.tick(0.035);
        assert!(a.pos().1 > 0.);
        let mut panel = ui(face, 1280, 720);
        panel.screen(&a);
        panel.p.save_png("Screenshots/Zweifach.png").unwrap();
        a.command(Cmd::View);
        a.command(Cmd::Open(2));
        panel.screen(&a);
        a.command(Cmd::Pick(2));
        a.command(Cmd::Step);
        assert_eq!(a.pos().0, 37);
        a.command(Cmd::Filter);
        a.command(Cmd::Filter);
        assert!(a.list[a.idx].name.contains(".V"));
        a.command(Cmd::Replay);
        assert_eq!(a.pos().0, a.last().saturating_sub(18));
        a.command(Cmd::Loop);
        a.tick(100.);
        assert_eq!(a.pass, 0);
        a.command(Cmd::Restart);
        a.command(Cmd::Back);
        assert_eq!(a.pos().0, 0);
        a.command(Cmd::Debug);
        a.snapshots(face)?;
        return Ok(());
    }
    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    let b = video.display_usable_bounds(0)?;
    let (w, h) = (
        (b.width() * 9 / 10).clamp(960, 1680),
        (b.height() * 9 / 10).clamp(600, 1020),
    );
    let mut maker = video.window("BMP  /  Spielszenen · QA", w, h);
    maker.position_centered().resizable();
    if smoke {
        maker.hidden();
    }
    let mut win = maker.build().map_err(|e| e.to_string())?;
    win.set_minimum_size(960, 600).map_err(|e| e.to_string())?;
    let mut canvas = win.into_canvas().build().map_err(|e| e.to_string())?;
    let tc = canvas.texture_creator();
    let mut events = sdl.event_pump()?;
    let mut panel = ui(face, w, h);
    let mut tex = tc
        .create_texture_streaming(PixelFormatEnum::RGBA32, w, h)
        .map_err(|e| e.to_string())?;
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
        a.tick(dt);
        let mut cmd;
        for e in events.poll_iter() {
            cmd = match e {
                Event::Quit { .. } => break 'outer,
                Event::KeyDown {
                    keycode: Some(k),
                    repeat,
                    ..
                } => {
                    if repeat && k != Key::Left && k != Key::Right {
                        continue;
                    }
                    if k == Key::Escape && a.menu == 0 {
                        if a.full { Cmd::Full } else { break 'outer }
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
                Event::MouseMotion { x, y, .. } => {
                    panel.mouse = (x, y);
                    if a.drag {
                        panel.scrub(&mut a, x)
                    }
                    dirty = true;
                    continue;
                }
                Event::MouseWheel { y, .. } if a.menu != 0 => Cmd::Page(-y * 3),
                Event::Window { .. } => {
                    dirty = true;
                    continue;
                }
                _ => continue,
            };
            a.command(cmd);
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
                "5 PNG unter Screenshots gespeichert".into()
            } else {
                "PNG-Export fehlgeschlagen".into()
            };
            prev = Instant::now();
            a.snapshot = false;
        }
        let (w, h) = canvas.output_size()?;
        if w > 0 && h > 0 && (w, h) != (panel.p.width(), panel.p.height()) {
            panel = ui(face, w, h);
            tex = tc
                .create_texture_streaming(PixelFormatEnum::RGBA32, w, h)
                .map_err(|e| e.to_string())?;
            dirty = true;
        }
        if before != a.pos() || dirty || smoke {
            panel.screen(&a);
            tex.update(None, panel.p.data(), panel.p.width() as usize * 4)
                .map_err(|e| e.to_string())?;
            canvas.copy(&tex, None, None)?;
            canvas.present();
            dirty = false;
            ticks += 1;
            count += 1;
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
        std::thread::sleep(Duration::from_secs_f64(
            (1. / 60. - now.elapsed().as_secs_f64()).max(0.001),
        ));
    }
    a.save();
    Ok(())
}
