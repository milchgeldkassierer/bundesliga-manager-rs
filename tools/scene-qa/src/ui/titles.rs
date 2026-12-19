use super::*;
use pixel2::{
    Competition::*,
    movement::flow::title::{Award, NAMES, Show},
};

#[derive(Copy, Clone, PartialEq)]
pub(super) enum Control {
    Start,
    Exit,
    Classic,
    Draw,
    NextCup,
    Choose(usize),
    Skip,
}
use Control::*;

impl State {
    pub(super) fn title_cmd(&mut self, c: Control) {
        if !self.is_current() {
            return;
        }
        if matches!(c, Exit | Classic) {
            if c == Classic && self.title.as_ref().is_some_and(Show::locked) {
                return;
            }
            self.title = None;
            self.clean_title = false;
            if c == Classic {
                self.mode = 2;
                self.active = 0;
                self.other = CURRENT;
            }
            return;
        }
        let mut award = Award {
            cup: self.venue.competition,
            triple: false,
        };
        let mut winner = self.mirrored as usize;
        if let Some(s) = &mut self.title {
            if c == Skip {
                s.time = s.whistle - 0.18;
                s.paused = false;
                return;
            }
            award = s.award;
            winner = s.winner;
        }
        let mut exact = None;
        match c {
            Choose(id) => {
                exact = Some(id);
                award.triple = id == 7;
                if id >= 5 {
                    award.cup = Champions;
                } else if award.cup == Champions {
                    award.cup = Liga;
                }
            }
            NextCup => {
                award = match award.cup {
                    Champions if !award.triple => Award {
                        cup: Champions,
                        triple: true,
                    },
                    cup => Award {
                        cup: match cup {
                            Liga => Dfb,
                            Dfb => Conference,
                            Conference => Europa,
                            Europa => Champions,
                            Champions => Liga,
                        },
                        triple: false,
                    },
                };
            }
            _ => {}
        }
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .subsec_nanos();
        self.start_title(award, winner, seed, exact);
    }
    fn start_title(&mut self, award: Award, winner: usize, seed: u32, forced: Option<usize>) {
        let teams = self
            .kits
            .then_some([self.clubs[self.home].0, self.clubs[self.away].0]);
        self.title = Some(Show::new(self.venue, teams, award, winner, seed, forced));
    }
    pub(super) fn title_input(&mut self, c: Cmd) {
        let s = self.title.as_mut().unwrap();
        match c {
            Cmd::Title(control) => self.title_cmd(control),
            Cmd::View => self.clean_title = !self.clean_title,
            Cmd::Mirror => {
                let args = (s.award, 1 - s.winner, s.seed, Some(s.id));
                self.start_title(args.0, args.1, args.2, args.3);
            }
            Cmd::Play => {
                if !s.locked() {
                    s.time = 0.;
                    s.paused = false;
                } else {
                    s.paused = !s.paused;
                }
            }
            Cmd::Restart => {
                s.time = 0.;
                s.paused = false;
            }
            Cmd::Back | Cmd::Step => {
                s.paused = true;
                s.time = (s.time + if c == Cmd::Back { -1. / 30. } else { 1. / 30. })
                    .clamp(0., s.duration());
            }
            Cmd::Save => self.snapshot = true,
            Cmd::Full => self.full = !self.full,
            _ => {}
        }
    }
    pub(super) fn title_frame(&self, font: &ttf_parser::Face) -> sk::Pixmap {
        let s = self.title.as_ref().unwrap();
        let club = if self.kits {
            &self.clubs[[self.home, self.away][s.winner]].1
        } else if s.winner == 0 {
            "HEIM"
        } else {
            "GAST"
        };
        s.frame(font, club)
    }
}
pub(super) fn keypress(k: Key) -> Cmd {
    match k {
        Key::Num1 => Cmd::Title(Choose(0)),
        Key::Num2 => Cmd::Title(Choose(1)),
        Key::Num3 => Cmd::Title(Choose(2)),
        Key::Num4 => Cmd::Title(Choose(3)),
        Key::Num5 => Cmd::Title(Choose(4)),
        Key::Num6 => Cmd::Title(Choose(5)),
        Key::Num7 => Cmd::Title(Choose(6)),
        Key::Num8 => Cmd::Title(Choose(7)),
        Key::K | Key::Escape => Cmd::Title(Exit),
        Key::V => Cmd::View,
        Key::N => Cmd::Title(Classic),
        Key::H => Cmd::Title(Skip),
        Key::E => Cmd::Title(NextCup),
        Key::S => Cmd::Title(Draw),
        Key::Space => Cmd::Play,
        Key::M => Cmd::Mirror,
        Key::Left => Cmd::Back,
        Key::Right => Cmd::Step,
        Key::R => Cmd::Restart,
        Key::F11 => Cmd::Full,
        Key::F12 => Cmd::Save,
        _ => Cmd::None,
    }
}
impl Ui<'_> {
    pub(super) fn titles(&mut self, a: &State, s: &Show) {
        let z = self.z;
        let u = |v: i32| (v as f32 * z).round() as i32;
        let (w, h) = (self.p.width() as i32, self.p.height() as i32);
        if a.clean_title {
            let width = w.min(h * 728 / 384);
            let height = width * 384 / 728;
            render::fit(
                &mut self.p,
                ((w - width) / 2) as usize,
                ((h - height) / 2) as usize,
                &a.title_frame(self.f),
                width as usize,
                height as usize,
                false,
            );
            return;
        }
        self.label("PIXEL-HD   /   005", u(22), u(24), 20, GOLD, false);
        self.label(
            if s.award.triple {
                "Triple"
            } else {
                s.award.cup.title()
            },
            w / 2,
            u(24),
            21,
            ICE,
            true,
        );
        self.label(
            if s.locked() {
                "N  Classic gesperrt"
            } else {
                "N  Classic"
            },
            w - u(135),
            u(24),
            17,
            PALE,
            true,
        );
        let width = (w - 2 * u(22)).min((h - u(158)) * 728 / 384);
        let height = width * 384 / 728;
        let left = (w - width) / 2;
        let top = u(45) + (h - u(158) - height) / 2;
        let img = a.title_frame(self.f);
        render::fit(
            &mut self.p,
            left as usize,
            top as usize,
            &img,
            width as usize,
            height as usize,
            false,
        );
        self.rect(Rect::new(left, top + height, width as u32, 3), PANEL);
        let px = (width as f32 * s.time / s.duration()) as u32;
        if px > 0 {
            self.rect(Rect::new(left, top + height, px, 3), GOLD);
        }
        let buttons: Vec<_> = NAMES
            .iter()
            .enumerate()
            .map(|(i, name)| format!("{} {}", i + 1, name))
            .collect();
        let choices: Vec<_> = buttons
            .iter()
            .enumerate()
            .map(|(i, name)| {
                (
                    name.as_str(),
                    Cmd::Title(Choose(i)),
                    name.len() as i32 + 3,
                    s.id == i,
                )
            })
            .collect();
        self.row(h - u(96), &choices);
        self.row(
            h - u(51),
            &[
                ("K Zurück", Cmd::Title(Exit), 115, false),
                ("E Wettbewerb", Cmd::Title(NextCup), 156, false),
                ("S Zufall", Cmd::Title(Draw), 112, false),
                ("M Seiten", Cmd::Mirror, 116, false),
                ("H Abpfiff", Cmd::Title(Skip), 125, false),
                ("R Neustart", Cmd::Restart, 130, false),
                (
                    if s.paused || !s.locked() {
                        "Start"
                    } else {
                        "Pause"
                    },
                    Cmd::Play,
                    94,
                    s.paused,
                ),
                ("V Nur Bild", Cmd::View, 113, false),
                ("PNG F12", Cmd::Save, 102, false),
                ("Vollbild", Cmd::Full, 106, a.full),
            ],
        );
    }
}

// Short referee whistle: turbulent air and a narrow, wavering resonance.
pub(super) fn whistle(rate: i32) -> Vec<f32> {
    let mut phase = 0f32;
    let mut noise = 7u32;
    (0..rate * 9 / 10)
        .map(|i| {
            noise = noise.wrapping_mul(1664525).wrapping_add(1013904223);
            let n = (noise >> 8) as f32 / 8388608. - 1.;
            let t = i as f32 / rate as f32;
            let envelope = |start: f32, end: f32| {
                ((t - start) * 140.).clamp(0., 1.) * ((end - t) * 32.).clamp(0., 1.)
            };
            let gate = envelope(0., 0.19) + envelope(0.27, 0.86);
            phase += (3380. + 95. * (t * 147.).sin() + n * 175. - t * 130.) * std::f32::consts::TAU
                / rate as f32;
            gate * (0.092 * phase.sin() + 0.019 * (phase * 1.117).sin() + 0.012 * n)
        })
        .collect()
}

pub(super) fn check(a: &mut State, font: &ttf_parser::Face) -> Result<(), String> {
    let out = Path::new("Screenshots/Build-005/Titel");
    fs::create_dir_all(out).map_err(|e| e.to_string())?;
    a.mode = 2;
    a.active = 0;
    a.command(key(Key::K, a));
    assert!(a.title.is_none());
    a.command(Cmd::Preset(PREVIOUS));
    a.venue = Default::default();
    let before = a.pos();
    a.command(key(Key::K, a));
    for _ in 0..6 {
        a.command(key(Key::S, a));
        let s = a.title.as_ref().unwrap();
        assert!(s.award.accepts(s.id));
        a.command(key(Key::E, a));
    }
    for k in [
        Key::Num1,
        Key::Num2,
        Key::Num3,
        Key::Num4,
        Key::Num5,
        Key::Num6,
        Key::Num7,
        Key::Num8,
    ]
    .into_iter()
    .enumerate()
    {
        a.command(key(k.1, a));
        let s = a.title.as_ref().unwrap();
        assert_eq!(k.0, s.id);
        assert!(s.award.accepts(s.id));
    }
    a.command(key(Key::V, a));
    assert!(a.clean_title);
    a.command(key(Key::Escape, a));
    assert!(!a.clean_title);
    let sound = whistle(44100);
    assert!(sound.iter().all(|x| x.abs() < 0.15) && sound.iter().any(|x| x.abs() > 0.07));
    assert!(sound[9000..11000].iter().all(|&x| x == 0.));
    let mut gallery = sk::Pixmap::new(1480, 1696).unwrap();
    gallery.fill(sk::Color::from_rgba8(8, 18, 33, 255));
    for (id, cup) in [
        Liga, Dfb, Conference, Europa, Liga, Champions, Champions, Champions,
    ]
    .into_iter()
    .enumerate()
    {
        let award = Award {
            cup,
            triple: id == 7,
        };
        for winner in 0..2 {
            a.start_title(award, winner, 3571 + id as u32, Some(id));
            a.command(key(Key::N, a));
            assert!(a.title.is_some());
            a.command(key(Key::Space, a));
            a.tick(0.05);
            assert_eq!(a.title.as_ref().unwrap().time, 0.);
            a.command(key(Key::Space, a));
            let s = a.title.as_ref().unwrap();
            assert_eq!(s.id, id);
            let stop = s.whistle;
            for t in [-0.5, 0., 0.04, 0.5, 1.3, 2.6, 4.2, 5.9, 6.6] {
                a.title.as_mut().unwrap().time = stop + t;
                let image = a.title_frame(font);
                assert!(image.data() == a.title_frame(font).data());
                if winner == 0 && t == 5.9 {
                    let x = 8 + (id % 2) * 736;
                    let y = (id / 2) * 424;
                    text(
                        &mut gallery,
                        font,
                        &format!("{}   {}", id + 1, NAMES[id]),
                        x as i32,
                        y as i32 + 17,
                        21,
                        GOLD,
                        false,
                    );
                    render::fit(&mut gallery, x, y + 32, &image, 728, 384, false);
                }
                if id == 7 && winner == 0 && (t == 0.5 || t == 2.6 || t == 5.9) {
                    let mut panel = ui(font, 1280, 720);
                    panel.screen(a);
                    panel
                        .p
                        .save_png(out.join(format!("Labor-{t}.png")))
                        .unwrap();
                }
            }
            a.command(key(Key::Escape, a));
            assert!(a.title.is_none());
            assert_eq!(a.pos(), before);
        }
    }
    gallery.save_png(out.join("Alle-acht.png")).unwrap();
    a.start_title(
        Award {
            cup: Champions,
            triple: true,
        },
        0,
        3578,
        Some(7),
    );
    let rate = 15;
    let frames = (a.title.as_ref().unwrap().duration() * rate as f32).ceil() as u32;
    let file = fs::File::create(out.join("Triple.png")).unwrap();
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), 728, 384);
    enc.set_color(png::ColorType::Rgba);
    enc.set_animated(frames, 0).unwrap();
    enc.set_frame_delay(1, rate).unwrap();
    enc.set_blend_op(png::BlendOp::Over).unwrap();
    let mut writer = enc.write_header().unwrap();
    let mut prev = Vec::new();
    for i in 0..frames {
        a.title.as_mut().unwrap().time = i as f32 / rate as f32;
        let frame = a.title_frame(font);
        let mut diff = frame.data().to_vec();
        for (now, old) in diff.chunks_exact_mut(4).zip(prev.chunks_exact(4)) {
            if now == old {
                now.fill(0);
            }
        }
        writer.write_image_data(&diff).unwrap();
        prev = frame.data().to_vec();
    }
    writer.finish().unwrap();
    a.tick(0.1);
    a.command(key(Key::N, a));
    assert!(a.title.is_none() && !a.advanced());
    Ok(())
}
